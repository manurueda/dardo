//! How fast a hand draws: quick where it goes straight, slowly around a bend.

use std::time::Duration;

use super::{Outline, Spot, distance};

/// A paint program joins the places that it hears of with straight lines. A hand that is faster
/// draws corners. In points of the screen, for each second.
const FASTEST: f64 = 1100.0;
/// Sideways in a bend, and along the way, for each second of a second.
const AROUND: f64 = 9000.0;
const AHEAD: f64 = 14_000.0;
/// Where it is put down and where it is lifted.
const SLOWEST: f64 = 60.0;
/// How far the bend at a place is felt, in steps.
const FELT: usize = 4;

/// Where the hand is at each frame of a screen, from the first of these places to the last. They
/// are a point or so apart. `rate`: frames in a second.
pub fn by_hand(places: &[Spot], rate: f64) -> Vec<Spot> {
    let [first, .., last] = places else {
        return places.to_vec();
    };
    let steps: Vec<f64> = places.windows(2).map(|pair| distance(pair[0], pair[1])).collect();
    let mut speeds: Vec<f64> = (0..places.len()).map(|n| through(places, n)).collect();
    speeds[0] = SLOWEST;
    speeds[places.len() - 1] = SLOWEST;
    // It gathers speed, and slows down in time.
    let gained = |speed: f64, step: f64| (speed * speed + 2.0 * AHEAD * step).sqrt();
    for (n, step) in steps.iter().enumerate() {
        speeds[n + 1] = speeds[n + 1].min(gained(speeds[n], *step));
    }
    for (n, step) in steps.iter().enumerate().rev() {
        speeds[n] = speeds[n].min(gained(speeds[n + 1], *step));
    }

    let (mut hand, mut since) = (vec![*first], 0.0);
    for (n, step) in steps.iter().enumerate() {
        since += 2.0 * step / (speeds[n] + speeds[n + 1]);
        if since * rate >= 1.0 {
            since -= 1.0 / rate;
            hand.push(places[n + 1]);
        }
    }
    if hand.last() != Some(last) {
        hand.push(*last);
    }
    hand
}

/// How long the pen is down in all of it, on a screen with a point for each pixel.
pub fn lasts(outline: &Outline) -> Duration {
    const RATE: f64 = 60.0;
    let strokes = outline.0.iter().map(|stroke| {
        let places: Vec<Spot> = stroke.marks(1.0).iter().map(|mark| mark.at).collect();
        by_hand(&places, RATE).len()
    });
    Duration::from_secs_f64(strokes.sum::<usize>() as f64 / RATE)
}

/// As fast as the bend there lets it.
fn through(places: &[Spot], n: usize) -> f64 {
    let (before, at) = (places[n.saturating_sub(FELT)], places[n]);
    let after = places[(n + FELT).min(places.len() - 1)];
    let (came, goes) = (distance(before, at), distance(at, after));
    if came < 0.5 || goes < 0.5 {
        return FASTEST / 4.0;
    }
    let way = |from: Spot, to: Spot| (to.1 - from.1).atan2(to.0 - from.0);
    let turned = way(at, after) - way(before, at);
    let turned = turned.sin().atan2(turned.cos()).abs();
    let bend = turned / ((came + goes) / 2.0);
    (AROUND / bend.max(1e-9)).sqrt().min(FASTEST)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::Outline;
    use crate::place::Scale;

    fn hand(d: &str) -> Vec<Spot> {
        let outline = Outline::read(d, Scale::Unknown).unwrap_or_else(|why| panic!("{d}: {why}"));
        let places: Vec<Spot> = outline.0[0].marks(1.0).iter().map(|mark| mark.at).collect();
        by_hand(&places, 60.0)
    }

    fn fastest(hand: &[Spot]) -> f64 {
        let steps = hand.windows(2).map(|pair| distance(pair[0], pair[1]));
        steps.fold(0.0, f64::max) * 60.0
    }

    #[test]
    fn it_is_quick_on_the_straight_and_slow_in_a_bend() {
        let straight = hand("M0 0L600 0");
        assert!(
            (1000.0..=1160.0).contains(&fastest(&straight)),
            "{}",
            fastest(&straight)
        );
        // The circle of an eye, a second time as large as a head.
        let eye = hand("M70 60A10 10 0 1 1 50 60A10 10 0 1 1 70 60Z");
        assert!((200.0..400.0).contains(&fastest(&eye)), "{}", fastest(&eye));
        let head = hand("M160 80A60 60 0 1 1 40 80A60 60 0 1 1 160 80Z");
        assert!((600.0..900.0).contains(&fastest(&head)), "{}", fastest(&head));
        // Half a second for the line, and as long as it takes for the others.
        for (hand, frames) in [(straight, 36..46), (eye, 12..24), (head, 28..44)] {
            assert!(frames.contains(&hand.len()), "{} frames", hand.len());
        }
    }

    #[test]
    fn a_line_lasts_as_long_as_its_way() {
        let lasts = |d: &str| super::lasts(&Outline::read(d, Scale::Unknown).unwrap()).as_secs_f64();
        assert!((0.5..0.8).contains(&lasts("M0 0L600 0")));
        let twice = lasts("M0 0L600 0M0 50L600 50") - 2.0 * lasts("M0 0L600 0");
        assert!(twice.abs() < 0.1, "{twice}");
        // One that goes from side to side ten times.
        let rows: String = (1..=10).map(|row| format!("L{} {row}", 1000 * (row % 2))).collect();
        assert!((9.0..13.0).contains(&lasts(&format!("M0 0{rows}"))));
    }

    #[test]
    fn a_corner_stays_one() {
        let hand = hand("M0 0L200 0L200 200");
        let nearest = hand
            .iter()
            .map(|at| distance(*at, (200.0, 0.0)))
            .fold(f64::MAX, f64::min);
        assert!(nearest < 4.0, "{nearest}");
    }

    #[test]
    fn it_begins_and_ends_where_the_line_does() {
        for d in ["M0 0L600 0", "M3 4L5 4", "M3 4Z", "M0 0L0 1"] {
            let hand = hand(d);
            let outline = Outline::read(d, Scale::Unknown).unwrap();
            let stroke = &outline.0[0];
            assert_eq!((hand[0], *hand.last().unwrap()), (stroke.from, stroke.end()), "{d}");
        }
        assert_eq!(by_hand(&[], 60.0), []);
        assert_eq!(by_hand(&[(1.0, 2.0)], 60.0), [(1.0, 2.0)]);
    }
}

//! How the small dart crosses off what is done: along its words, with the line
//! behind it, and then on to the sign of the next one.

use std::time::{Duration, Instant};

use dardo_system::Point;

use crate::life::share;

/// From before the words to the first of them, along all of them, and on to the
/// next sign. Where there is none it goes out of sight.
const GOES: Duration = Duration::from_millis(70);
const CROSSES: Duration = Duration::from_millis(250);
const GOES_ON: Duration = Duration::from_millis(260);
const FADES: Duration = Duration::from_millis(90);
/// So far beyond the last letter.
const BEYOND: f64 = 14.0;
/// From where it points at rest, which is up and left, to along the words.
const ALONG: f64 = 135.0;
/// How long the light behind it stays, and at how many places it is looked at.
const LINGERS: Duration = Duration::from_millis(84);
const PLACES: u32 = 14;

/// When it is at the next one.
pub(crate) const LANDS: Duration = GOES.saturating_add(CROSSES).saturating_add(GOES_ON);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Crossing {
    pub since: Instant,
    /// The middle of the sign before the words.
    pub from: Point,
    /// From where to where the line goes, once for each line of the words. None:
    /// nobody did it, and it is not crossed off.
    pub lines: Vec<(Point, Point)>,
    /// The middle of the next sign.
    pub next: Option<Point>,
}

/// The small dart at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placed {
    pub middle: Point,
    /// In degrees, clockwise.
    pub turn: f64,
    pub seen: f64,
}

/// How much of the words is crossed off, from 0 to 1. It gets faster: from there it
/// flies.
pub(crate) fn crossed(since: Instant, now: Instant) -> f64 {
    share(since + GOES, CROSSES, now).powf(1.4)
}

/// When the whole line is there.
pub(crate) fn is_through(since: Instant) -> Instant {
    since + GOES + CROSSES
}

impl Crossing {
    /// `None`: it is not on its way.
    pub fn at(&self, now: Instant) -> Option<Placed> {
        if now < self.since {
            return None;
        }
        let (Some((first, _)), Some((_, last))) = (self.lines.first(), self.lines.last()) else {
            return self.passes(now);
        };
        let through = is_through(self.since);
        if now < self.since + GOES {
            let way = soft(share(self.since, GOES, now));
            return Some(Placed {
                middle: self.from.toward(*first, way),
                turn: ALONG * way,
                seen: 1.0,
            });
        }
        if now < through {
            return Some(Placed {
                middle: self.along(crossed(self.since, now)),
                turn: ALONG,
                seen: 1.0,
            });
        }
        let Some(next) = self.next else {
            let way = share(through, FADES, now);
            return (way < 1.0).then(|| Placed {
                middle: last.moved(BEYOND * way, 0.0),
                turn: ALONG,
                seen: 1.0 - way,
            });
        };
        let way = share(through, GOES_ON, now);
        (way < 1.0).then(|| back(*last, next, way))
    }

    /// Where it was, the newest place first.
    pub fn trail(&self, now: Instant) -> Vec<Point> {
        let then = |n: u32| now.checked_sub(LINGERS * n / (PLACES - 1));
        (0..PLACES)
            .filter_map(|n| self.at(then(n)?))
            .map(|placed| placed.middle)
            .collect()
    }

    /// Whether anything of it is still seen.
    pub fn is_over(&self, now: Instant) -> bool {
        now >= self.since + LANDS + LINGERS
    }

    /// So much of the way along all of its lines.
    fn along(&self, way: f64) -> Point {
        let long = |(from, to): &(Point, Point)| from.distance(*to);
        let mut left = way * self.lines.iter().map(long).sum::<f64>();
        for line in &self.lines {
            let its = long(line);
            if left <= its {
                return line.0.toward(line.1, left / its.max(0.01));
            }
            left -= its;
        }
        self.lines.last().map_or(self.from, |(_, to)| *to)
    }

    /// From one sign to the next, past what nobody did.
    fn passes(&self, now: Instant) -> Option<Placed> {
        let way = share(self.since, LANDS, now);
        let next = self.next.filter(|_| way < 1.0)?;
        Some(Placed {
            middle: self.from.toward(next, soft(way)),
            turn: 0.0,
            seen: 1.0,
        })
    }
}

/// Out beyond the words, down, and back to where the next one begins. It comes to
/// rest as it stands there.
fn back(from: Point, to: Point, way: f64) -> Placed {
    let on = 1.0 - (1.0 - way).powi(2);
    let down = to.y - from.y;
    let bends = [
        from,
        from.moved(34.0, 0.0),
        Point::new(from.x + 22.0, from.y + 1.15 * down),
        to,
    ];
    let at = |on: f64| {
        let [a, b, c] = [0, 1, 2].map(|n| bends[n].toward(bends[n + 1], on));
        let (d, e) = (a.toward(b, on), b.toward(c, on));
        (d.toward(e, on), (e.y - d.y).atan2(e.x - d.x).to_degrees())
    };
    let (middle, heading) = at(on);
    // It turns to the right all the way around.
    let turn = heading.rem_euclid(360.0) + ALONG;
    let rests = soft(((way - 0.55) / 0.45).clamp(0.0, 1.0));
    Placed {
        middle,
        turn: turn + (360.0 - turn) * rests,
        seen: 1.0,
    }
}

/// Softly off and softly there.
fn soft(way: f64) -> f64 {
    way * way * (3.0 - 2.0 * way)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crossing(next: Option<Point>) -> Crossing {
        Crossing {
            since: Instant::now(),
            from: Point::new(26.0, 24.0),
            lines: vec![(Point::new(44.0, 26.0), Point::new(200.0, 26.0))],
            next,
        }
    }

    #[test]
    fn it_goes_along_the_words_and_then_to_the_next_sign() {
        let next = Point::new(26.0, 52.0);
        let crossing = crossing(Some(next));
        let at = |ms: u64| crossing.at(crossing.since + Duration::from_millis(ms));
        assert_eq!(at(0).unwrap().middle, crossing.from);
        assert_eq!(at(70).unwrap().middle, Point::new(44.0, 26.0));
        let along: Vec<f64> = (70..320).step_by(50).map(|ms| at(ms).unwrap().middle.x).collect();
        assert!(along.is_sorted(), "{along:?}");
        assert!(at(319).unwrap().middle.x > 198.0);
        let lands = LANDS.as_millis() as u64;
        let near = at(lands - 1).unwrap();
        assert!(
            near.middle.distance(next) < 1.0 && (near.turn - 360.0).abs() < 5.0,
            "{near:?}"
        );
        assert_eq!(at(lands), None, "there the sign of the next one takes its place");
    }

    #[test]
    fn it_goes_out_of_sight_where_nothing_comes_next() {
        let crossing = crossing(None);
        let seen = |ms: u64| {
            crossing
                .at(crossing.since + Duration::from_millis(ms))
                .map(|at| at.seen)
        };
        assert_eq!((seen(320), seen(410)), (Some(1.0), None));
        assert!(seen(365).unwrap() < 0.6);
    }
}

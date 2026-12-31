//! Strokes of a pen, event by event.

use std::iter;
use std::time::Duration;

use dardo_lines::Button;
use dardo_lines::outline::by_hand;
use dardo_system::Point;

use super::Input;

/// Of a screen. A paint program takes no more places than that.
const RATE: f64 = 60.0;
/// Each takes a moment to go out as well, and with that they are as many.
const FRAME: Duration = Duration::from_millis(15);
/// How far the pointer goes in one of them with the pen lifted, in points, and how many it takes at most: whoever looks
/// on sees where it goes.
const HOP: f64 = 90.0;
const HOPS: f64 = 4.0;
/// And at least, from one stroke to the next. A page is a frame or two behind.
const LIFTED: f64 = 3.0;

/// `strokes`: all the places that each goes through, a point or so apart. One of a single place is a dot.
pub(super) fn strokes(strokes: &[Vec<Point>], pointer: Point) -> Vec<Input> {
    let (mut inputs, mut at) = (vec![], pointer);
    for places in strokes {
        let (Some(first), Some(last)) = (places.first(), places.last()) else {
            continue;
        };
        if inputs.is_empty() {
            inputs.extend(hop(at, *first, 1.0));
        } else {
            // WebKit asks what is down only when it comes to an event. If the pen were down again by then, it would never
            // have gone up for a page, and two strokes would be one.
            inputs.push(Input::Rest(FRAME));
            inputs.extend(hop(at, *first, LIFTED));
            inputs.push(Input::Taken);
        }
        inputs.extend(stroke(places, *first, *last));
        at = *last;
    }
    // Nor would it before the click on the next tool, and a program drops a stroke that it is still at.
    if !inputs.is_empty() {
        inputs.extend([Input::Rest(FRAME.mul_f64(LIFTED)), Input::Taken]);
    }
    inputs
}

fn hop(from: Point, to: Point, least: f64) -> impl Iterator<Item = Input> {
    let steps = (from.distance(to) / HOP).ceil().clamp(least, HOPS);
    let there = move |step: f64| Input::Move(from.toward(to, step / steps));
    let on_the_way = (1..steps as u32).flat_map(move |step| [there(step.into()), Input::Rest(FRAME)]);
    on_the_way.chain([Input::Move(to)])
}

fn stroke(places: &[Point], first: Point, last: Point) -> impl Iterator<Item = Input> {
    let button = Button::Left;
    let spots: Vec<_> = places.iter().map(|place| (place.x, place.y)).collect();
    let hand = by_hand(&spots, RATE);
    let draws = hand.into_iter().skip(1).flat_map(move |(x, y)| {
        let at = Point::new(x, y);
        // An app that has no time meanwhile hears of all of them at once, and draws a corner.
        [
            Input::Rest(FRAME),
            Input::Taken,
            Input::Same(at),
            Input::Draw(button, at),
        ]
    });
    let down = Input::Down {
        button,
        at: first,
        count: 1,
    };
    let up = Input::Up {
        button,
        at: last,
        count: 1,
    };
    // A page draws what it has heard with its next picture, and forgets it when the pen goes up before.
    let seen = [Input::Rest(FRAME), Input::Taken, Input::Rest(FRAME)];
    let is_line = places.len() > 1;
    let seen = seen.into_iter().filter(move |_| is_line);
    iter::once(Input::Same(first))
        .chain([down])
        .chain(draws)
        .chain(seen)
        .chain([up])
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Point = Point::new(100.0, 100.0);
    /// So long is the pen up, at least.
    const UP: Duration = Duration::from_millis(45);

    fn line(from: Point, to: Point) -> Vec<Point> {
        let steps = from.distance(to).ceil();
        (0..=steps as u32)
            .map(|step| from.toward(to, f64::from(step) / steps))
            .collect()
    }

    fn drawn(inputs: &[Input]) -> Vec<Point> {
        let place = |input: &Input| match input {
            Input::Draw(_, at) => Some(*at),
            _ => None,
        };
        inputs.iter().filter_map(place).collect()
    }

    fn is_up(input: &Input) -> bool {
        matches!(input, Input::Up { .. })
    }

    /// How long its rests are.
    fn takes(inputs: &[Input]) -> Duration {
        let rest = |input: &Input| match input {
            Input::Rest(time) => *time,
            _ => Duration::ZERO,
        };
        inputs.iter().map(rest).sum()
    }

    #[test]
    fn a_pen_goes_down_follows_its_line_and_goes_up() {
        let to = Point::new(500.0, 100.0);
        let inputs = strokes(&[line(HERE, to)], HERE);
        let (button, count) = (Button::Left, 1);
        let begins = [
            Input::Move(HERE),
            Input::Same(HERE),
            Input::Down {
                button,
                at: HERE,
                count,
            },
            Input::Rest(FRAME),
            Input::Taken,
        ];
        assert_eq!(inputs[..5], begins);
        assert_eq!(inputs[inputs.len() - 3], Input::Up { button, at: to, count });
        let drawn = drawn(&inputs);
        assert_eq!(drawn.last(), Some(&to));
        assert!(drawn.windows(2).all(|pair| pair[0].x < pair[1].x && pair[0].y == 100.0));
        // No step is so long that a bend would become a corner.
        let far = drawn.windows(2).map(|pair| pair[0].distance(pair[1]));
        assert!(far.fold(0.0, f64::max) < 20.0);
        assert!((400..600).contains(&takes(&inputs).as_millis()), "{:?}", takes(&inputs));
        // Whatever is under the pen is looked at before each of its steps.
        for (n, input) in inputs.iter().enumerate() {
            if let Input::Draw(_, at) | Input::Down { at, .. } = input {
                assert_eq!(inputs[n - 1], Input::Same(*at));
            }
        }
    }

    #[test]
    fn a_dot_is_a_click_and_the_user_sees_the_way_to_it() {
        let there = Point::new(700.0, 100.0);
        let inputs = strokes(&[vec![HERE], vec![there]], HERE);
        let moves: Vec<_> = inputs.iter().filter(|input| matches!(input, Input::Move(_))).collect();
        assert_eq!(moves.len(), 1 + HOPS as usize);
        assert!(drawn(&inputs).is_empty());
        let ups = inputs.iter().filter(|input| matches!(input, Input::Up { .. })).count();
        assert_eq!((ups, takes(&inputs)), (2, FRAME * HOPS as u32 + UP));
        // It is there already.
        assert_eq!(takes(&strokes(&[vec![HERE]], HERE)), UP);
    }

    #[test]
    fn the_end_of_a_line_is_drawn_before_the_pen_goes_up() {
        let inputs = strokes(&[line(HERE, Point::new(120.0, 100.0))], HERE);
        let up = inputs.iter().position(is_up).unwrap();
        let waits = [Input::Rest(FRAME), Input::Taken, Input::Rest(FRAME)];
        assert_eq!(inputs[up - 3..up], waits);
    }

    #[test]
    fn the_app_has_seen_the_pen_go_up_before_it_goes_down_again() {
        let near = Point::new(120.0, 100.0);
        let inputs = strokes(&[vec![HERE], vec![near]], HERE);
        let up = inputs.iter().position(is_up).unwrap();
        let down = up
            + inputs[up..]
                .iter()
                .position(|input| matches!(input, Input::Down { .. }))
                .unwrap();
        assert_eq!(inputs[down - 2..down], [Input::Taken, Input::Same(near)]);
        assert_eq!(takes(&inputs[up..down]), UP);
        // And before the next line, which may click a tool.
        assert_eq!(inputs[inputs.len() - 2..], [Input::Rest(UP), Input::Taken]);
    }
}

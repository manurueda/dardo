//! What a pen draws: outlines, as the `d` of an SVG path has them.

mod by_hand;
mod read;

use std::fmt::{self, Display, Formatter};

pub use by_hand::{by_hand, lasts};

use crate::place::{Point, Scale};

/// In pixels of the picture, and between them.
pub type Spot = (f64, f64);

/// One after another. There is at least one, and each goes somewhere.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline(pub Vec<Stroke>);

/// The pen is put down, goes on, and is lifted.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub from: Spot,
    /// Each from where the one before it ended.
    pub ways: Vec<Way>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Way {
    Line(Spot),
    /// By two control points.
    Curve([Spot; 3]),
}

/// A place of a stroke, by the way that it is on and how much of that is behind it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub at: Spot,
    way: usize,
    share: f64,
}

impl Outline {
    /// The error is for the model.
    pub fn read(d: &str, scale: Scale) -> Result<Outline, String> {
        read::read(d, scale)
    }

    /// Of each stroke, where the pen is put down and where it is lifted.
    pub fn ends(&self) -> impl Iterator<Item = (Point, Point)> {
        self.0.iter().map(|stroke| (pixel(stroke.from), pixel(stroke.end())))
    }
}

/// The one that it is in.
pub fn pixel((x, y): Spot) -> Point {
    (x.round() as i64, y.round() as i64)
}

pub fn distance(a: Spot, b: Spot) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn between(a: Spot, b: Spot, share: f64) -> Spot {
    (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share)
}

impl Stroke {
    /// The pen goes down there and up again.
    pub fn dot(at: Spot) -> Stroke {
        Stroke {
            from: at,
            ways: vec![Way::Line(at)],
        }
    }

    pub fn is_dot(&self) -> bool {
        self.ways == [Way::Line(self.from)]
    }

    pub fn end(&self) -> Spot {
        self.ways.last().map_or(self.from, Way::end)
    }

    /// All along it, no two next to each other farther apart than that: from where it begins to
    /// where it ends.
    pub fn marks(&self, apart: f64) -> Vec<Mark> {
        let mut marks = vec![Mark {
            at: self.from,
            way: 0,
            share: 0.0,
        }];
        let mut from = self.from;
        for (n, way) in self.ways.iter().enumerate() {
            let steps = (way.reach(from) / apart - 1e-9).ceil().max(1.0);
            marks.extend((1..=steps as usize).map(|step| {
                let share = step as f64 / steps;
                Mark {
                    at: way.at(from, share),
                    way: n,
                    share,
                }
            }));
            from = way.end();
        }
        marks
    }

    /// What of it is between two of its marks.
    pub fn part(&self, start: Mark, end: Mark) -> Stroke {
        let mut ways = vec![];
        let mut from = self.from;
        for (n, way) in self.ways.iter().enumerate().take(end.way + 1) {
            let begins = if n == start.way { start.share } else { 0.0 };
            let ends = if n == end.way { end.share } else { 1.0 };
            if n >= start.way && begins < ends {
                ways.push(way.part(from, begins, ends));
            }
            from = way.end();
        }
        match ways.is_empty() {
            true => Stroke::dot(start.at),
            false => Stroke { from: start.at, ways },
        }
    }

    /// It goes on with another one, which begins where it ends.
    pub fn then(mut self, other: Stroke) -> Stroke {
        self.ways.extend(other.ways);
        self
    }

    /// Back to where it began.
    pub fn closed(mut self) -> Stroke {
        if distance(self.end(), self.from) > CLOSED {
            self.ways.push(Way::Line(self.from));
        }
        self
    }

    pub fn is_closed(&self) -> bool {
        distance(self.end(), self.from) <= CLOSED
    }
}

/// Nobody sees a gap of so many pixels: a line is wider.
const CLOSED: f64 = 1.5;

impl Way {
    pub fn end(&self) -> Spot {
        match self {
            Way::Line(to) | Way::Curve([_, _, to]) => *to,
        }
    }

    /// How far it would go, were it as fast all the time as it is at its fastest.
    fn reach(&self, from: Spot) -> f64 {
        match *self {
            Way::Line(to) => distance(from, to),
            Way::Curve([by, then, to]) => 3.0 * distance(from, by).max(distance(by, then)).max(distance(then, to)),
        }
    }

    fn at(&self, from: Spot, share: f64) -> Spot {
        self.part(from, 0.0, share).end()
    }

    /// From one share of it to another one, as a way of its own.
    fn part(&self, from: Spot, start: f64, end: f64) -> Way {
        match *self {
            Way::Line(to) => Way::Line(between(from, to, end)),
            Way::Curve(curve) => {
                let [_, by, then, to] = halves([from, curve[0], curve[1], curve[2]], end).0;
                match start > 0.0 {
                    true => {
                        let [_, by, then, to] = halves([from, by, then, to], start / end).1;
                        Way::Curve([by, then, to])
                    }
                    false => Way::Curve([by, then, to]),
                }
            }
        }
    }
}

/// A curve in two: until that share of it, and from there on.
fn halves([a, b, c, d]: [Spot; 4], share: f64) -> ([Spot; 4], [Spot; 4]) {
    let (ab, bc, cd) = (between(a, b, share), between(b, c, share), between(c, d, share));
    let (abc, bcd) = (between(ab, bc, share), between(bc, cd, share));
    let middle = between(abc, bcd, share);
    ([a, ab, abc, middle], [middle, bcd, cd, d])
}

impl Display for Outline {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|stroke| stroke.fmt(f))
    }
}

/// In tenths of a pixel.
impl Display for Stroke {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let spot = |(x, y): Spot| format!("{} {}", tenths(x), tenths(y));
        write!(f, "M{}", spot(self.from))?;
        if self.is_dot() {
            return f.write_str("Z");
        }
        for way in &self.ways {
            match *way {
                Way::Line(to) => write!(f, "L{}", spot(to))?,
                Way::Curve([by, then, to]) => write!(f, "C{} {} {}", spot(by), spot(then), spot(to))?,
            }
        }
        Ok(())
    }
}

fn tenths(number: f64) -> f64 {
    // Not `-0`.
    (number * 10.0).round() / 10.0 + 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(d: &str) -> Stroke {
        let outline = Outline::read(d, Scale::Unknown).unwrap_or_else(|why| panic!("{d}: {why}"));
        outline.0.into_iter().next().expect("it has one")
    }

    #[test]
    fn its_marks_go_all_along_it() {
        for (d, long) in [
            ("M0 0L30 40", 50.0),
            ("M0 0L30 0L30 40", 70.0),
            ("M100 0A100 100 0 0 1 0 100", 157.08),
            ("M0 0C0 100 100 100 100 0", 200.0),
        ] {
            let stroke = stroke(d);
            let marks = stroke.marks(1.0);
            let steps = marks.windows(2).map(|pair| distance(pair[0].at, pair[1].at));
            assert!(steps.clone().all(|step| step <= 1.0 + 1e-9), "{d}");
            let far: f64 = steps.sum();
            assert!((far - long).abs() < 0.5, "{d}: {far}");
            assert_eq!(
                (marks[0].at, marks.last().map(|mark| mark.at)),
                (stroke.from, Some(stroke.end()))
            );
        }
    }

    #[test]
    fn a_part_of_it_lies_on_it() {
        let whole = stroke("M10 10L40 10C70 10 90 30 90 60S70 110 40 110L10 110");
        let marks = whole.marks(1.0);
        let last = marks.len() - 1;
        for (start, end) in [(0, last), (0, 10), (5, 60), (40, 70), (90, last), (75, 76)] {
            let part = whole.part(marks[start], marks[end]);
            assert_eq!(part.from, marks[start].at);
            assert!(distance(part.end(), marks[end].at) < 1e-9, "{start} to {end}");
            for mark in part.marks(0.5) {
                let nearest = marks[start..=end].iter().map(|on| distance(on.at, mark.at));
                assert!(nearest.fold(f64::MAX, f64::min) < 0.6, "{start} to {end}: {mark:?}");
            }
        }
        assert_eq!(whole.part(marks[7], marks[7]), Stroke::dot(marks[7].at));
    }

    #[test]
    fn a_shape_closes_and_a_dot_is_one() {
        assert_eq!(stroke("M0 0L10 0L10 10").closed().to_string(), "M0 0L10 0L10 10L0 0");
        assert_eq!(stroke("M0 0L10 0L0 1").closed().to_string(), "M0 0L10 0L0 1");
        assert!(stroke("M5 5L9 9Z").is_closed() && !stroke("M5 5L9 9").is_closed());
        assert!(stroke("M5 5Z").is_dot() && !stroke("M5 5L9 9Z").is_dot());
        let ends = |d| Outline::read(d, Scale::Unknown).map(|outline| outline.ends().collect::<Vec<_>>());
        assert_eq!(ends("M5 5Z M1.6 2L9.4 9"), Ok(vec![((5, 5), (5, 5)), ((2, 2), (9, 9))]));
    }
}

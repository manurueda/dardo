//! The `d` of an SVG path, as a model writes it.

use std::f64::consts::{FRAC_PI_2, TAU};

use super::{CLOSED, Outline, Spot, Stroke, Way, distance, tenths};
use crate::place::Scale;

/// A model writes it, so nothing of it may be endless.
const MAX_LETTERS: usize = 4000;
const MAX_WAYS: usize = 240;
/// Nothing on a screen is farther away, in pixels.
const FARTHEST: f64 = 20_000.0;

const NEEDS_MOVE: &str = "path begins with M X Y";

pub(super) fn read(d: &str, scale: Scale) -> Result<Outline, String> {
    if d.len() > MAX_LETTERS {
        return Err(format!("path longer than {MAX_LETTERS} letters: write it as several"));
    }
    let mut pen = Pen::new(scale);
    let mut left = Left(d);
    let mut last = None;
    loop {
        let command = match left.command() {
            Some(command) => command,
            None if left.is_empty() => break,
            // What comes after a place to begin at are lines.
            None => match last.ok_or(NEEDS_MOVE)? {
                'M' => 'L',
                'm' => 'l',
                'Z' | 'z' => return Err(format!("path has {:?} after z", left.word())),
                other => other,
            },
        };
        if last.is_none() && !matches!(command, 'M' | 'm') {
            return Err(NEEDS_MOVE.into());
        }
        pen.go(command, &mut left)?;
        if pen.written > MAX_WAYS {
            return Err(format!("path with more than {MAX_WAYS} steps: write it as several"));
        }
        last = Some(command);
    }
    pen.strokes.retain(|stroke| !stroke.ways.is_empty());
    match pen.strokes.is_empty() {
        true => Err("path draws nothing".into()),
        false => Ok(Outline(pen.strokes)),
    }
}

struct Pen {
    scale: Scale,
    strokes: Vec<Stroke>,
    written: usize,
    /// In what the model counts.
    at: Spot,
    /// Where it was put down.
    from: Spot,
    is_lifted: bool,
    /// The last control point, of a curve with two of them or with one.
    by: Option<(Spot, bool)>,
}

impl Pen {
    fn new(scale: Scale) -> Pen {
        Pen {
            scale,
            strokes: vec![],
            written: 0,
            at: (0.0, 0.0),
            from: (0.0, 0.0),
            is_lifted: true,
            by: None,
        }
    }

    fn go(&mut self, command: char, left: &mut Left) -> Result<(), String> {
        let origin = if command.is_lowercase() { self.at } else { (0.0, 0.0) };
        let spot = |left: &mut Left| -> Result<Spot, String> {
            let (x, y) = (left.number(command)?, left.number(command)?);
            Ok((origin.0 + x, origin.1 + y))
        };
        // A curve that goes on smoothly leaves as the one before it came.
        let smooth = |by: Option<(Spot, bool)>, at: Spot, is_cubic: bool| match by {
            Some((by, was)) if was == is_cubic => (2.0 * at.0 - by.0, 2.0 * at.1 - by.1),
            _ => at,
        };
        let before = self.by.take();
        match command.to_ascii_uppercase() {
            'M' => {
                let to = spot(left)?;
                self.put_down(to)
            }
            'L' => {
                let to = spot(left)?;
                self.goes(Way::Line(to))
            }
            'H' => {
                let x = origin.0 + left.number(command)?;
                self.goes(Way::Line((x, self.at.1)))
            }
            'V' => {
                let y = origin.1 + left.number(command)?;
                self.goes(Way::Line((self.at.0, y)))
            }
            'C' => {
                let curve = [spot(left)?, spot(left)?, spot(left)?];
                self.by = Some((curve[1], true));
                self.goes(Way::Curve(curve))
            }
            'S' => {
                let curve = [smooth(before, self.at, true), spot(left)?, spot(left)?];
                self.by = Some((curve[1], true));
                self.goes(Way::Curve(curve))
            }
            'Q' | 'T' => {
                let by = match command.to_ascii_uppercase() {
                    'Q' => spot(left)?,
                    _ => smooth(before, self.at, false),
                };
                let to = spot(left)?;
                self.by = Some((by, false));
                let part = |end: Spot| (end.0 + (by.0 - end.0) * 2.0 / 3.0, end.1 + (by.1 - end.1) * 2.0 / 3.0);
                self.goes(Way::Curve([part(self.at), part(to), to]))
            }
            'A' => {
                let radii = (left.number(command)?.abs(), left.number(command)?.abs());
                let turned = left.number(command)?.to_radians();
                let (is_large, is_clockwise) = (left.flag()?, left.flag()?);
                let to = spot(left)?;
                let curves = arc(self.at, to, radii, turned, (is_large, is_clockwise));
                curves.into_iter().try_for_each(|curve| self.goes(Way::Curve(curve)))
            }
            'Z' => {
                let from = self.from;
                let is_there = !self.is_lifted && distance(self.at, from) <= CLOSED;
                let draws = self.strokes.last().is_some_and(|stroke| !stroke.ways.is_empty());
                if !(self.is_lifted || is_there && draws) {
                    self.goes(Way::Line(from))?;
                }
                self.at = from;
                self.is_lifted = true;
                Ok(())
            }
            _ => Err(format!("path has no command {command:?}")),
        }
    }

    fn put_down(&mut self, at: Spot) -> Result<(), String> {
        self.at = at;
        self.from = at;
        self.is_lifted = false;
        self.strokes.push(Stroke {
            from: self.on_picture(at)?,
            ways: vec![],
        });
        Ok(())
    }

    fn goes(&mut self, way: Way) -> Result<(), String> {
        if self.is_lifted {
            // After a `z` it goes on from where it was put down.
            self.put_down(self.at)?;
        }
        let to = way.end();
        let way = match way {
            Way::Line(to) => Way::Line(self.on_picture(to)?),
            Way::Curve([by, then, to]) => Way::Curve([self.near(by)?, self.near(then)?, self.on_picture(to)?]),
        };
        self.written += 1;
        self.at = to;
        self.strokes.last_mut().expect("it was put down").ways.push(way);
        Ok(())
    }

    /// In pixels, and as it is written again.
    fn on_picture(&self, at: Spot) -> Result<Spot, String> {
        let (right, bottom) = self.scale.ends();
        let is_there = |number: f64, end: i64| number >= 0.0 && number <= end as f64;
        match is_there(at.0, right) && is_there(at.1, bottom) {
            true => self.near(at),
            false => Err("path leaves the screenshot".into()),
        }
    }

    fn near(&self, (x, y): Spot) -> Result<Spot, String> {
        match x.abs() <= FARTHEST && y.abs() <= FARTHEST {
            true => Ok(self.scale.spot((x, y))).map(|(x, y)| (tenths(x), tenths(y))),
            false => Err("path leaves the screenshot".into()),
        }
    }
}

/// An arc of an ellipse, in curves of a quarter at most.
fn arc(from: Spot, to: Spot, radii: Spot, turned: f64, (is_large, is_clockwise): (bool, bool)) -> Vec<[Spot; 3]> {
    if from == to {
        return Vec::new();
    }
    let straight = |share: f64| super::between(from, to, share);
    if radii.0 < 1e-6 || radii.1 < 1e-6 {
        return vec![[straight(1.0 / 3.0), straight(2.0 / 3.0), to]];
    }

    // On a circle of one: turned back, and as wide as it is high.
    let (sin, cos) = turned.sin_cos();
    let onto = |(x, y): Spot| ((cos * x + sin * y) / radii.0, (cos * y - sin * x) / radii.1);
    let (start, end) = (onto(from), onto(to));
    let (half_x, half_y) = ((end.0 - start.0) / 2.0, (end.1 - start.1) / 2.0);
    let half = half_x.hypot(half_y);
    // One that is too small for the way between them grows until it fits.
    let size = half.max(1.0);
    let away = ((size * size - half * half).max(0.0)).sqrt() / half;
    let side = if is_large == is_clockwise { 1.0 } else { -1.0 };
    let middle = (
        (start.0 + end.0) / 2.0 + side * away * half_y,
        (start.1 + end.1) / 2.0 - side * away * half_x,
    );
    let angle = |(x, y): Spot| (y - middle.1).atan2(x - middle.0);
    let first = angle(start);
    let mut sweep = (angle(end) - first).rem_euclid(TAU);
    if !is_clockwise {
        sweep -= TAU;
    }

    let parts = (sweep.abs() / FRAC_PI_2 - 1e-9).ceil().max(1.0);
    let part = sweep / parts;
    let reach = 4.0 / 3.0 * (part / 4.0).tan();
    let back = |(x, y): Spot| {
        let (x, y) = ((middle.0 + size * x) * radii.0, (middle.1 + size * y) * radii.1);
        (cos * x - sin * y, sin * x + cos * y)
    };
    let curve = |n: usize| {
        let (a, b) = (first + part * n as f64, first + part * (n + 1) as f64);
        [
            back((a.cos() - reach * a.sin(), a.sin() + reach * a.cos())),
            back((b.cos() + reach * b.sin(), b.sin() - reach * b.cos())),
            back((b.cos(), b.sin())),
        ]
    };
    let mut curves: Vec<_> = (0..parts as usize).map(curve).collect();
    if let Some(last) = curves.last_mut() {
        last[2] = to;
    }
    curves
}

/// What nobody has read yet.
struct Left<'a>(&'a str);

impl<'a> Left<'a> {
    fn skip(&mut self) {
        self.0 = self.0.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }

    fn is_empty(&mut self) -> bool {
        self.skip();
        self.0.is_empty()
    }

    fn command(&mut self) -> Option<char> {
        self.skip();
        let letter = self.0.chars().next().filter(char::is_ascii_alphabetic)?;
        self.0 = &self.0[1..];
        Some(letter)
    }

    /// `.5.5` are two of them, and so are `3-4`.
    fn number(&mut self, command: char) -> Result<f64, String> {
        self.skip();
        let bytes = self.0.as_bytes();
        let digits = |from: usize| from + bytes[from..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        let sign = usize::from(matches!(bytes.first(), Some(b'-' | b'+')));
        let mut end = digits(sign);
        if bytes.get(end) == Some(&b'.') {
            end = digits(end + 1);
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let power = end + 1 + usize::from(matches!(bytes.get(end + 1), Some(b'-' | b'+')));
            if digits(power) > power {
                end = digits(power);
            }
        }
        let (number, left) = self.0.split_at(end);
        let read = number.parse::<f64>().ok().filter(|number| number.is_finite());
        let read = read.ok_or_else(|| match self.word() {
            "" => format!("path ends in the middle of {command:?}"),
            word => format!("path has {word:?} where {command:?} needs a number"),
        })?;
        self.0 = left;
        Ok(read)
    }

    /// Of an arc: they may stand without a gap, as in `a5 5 0 01 10 0`.
    fn flag(&mut self) -> Result<bool, String> {
        self.skip();
        let is_on = match self.0.as_bytes().first() {
            Some(b'0') => false,
            Some(b'1') => true,
            _ => return Err("path: an arc is RX RY TURN 0|1 0|1 X Y".into()),
        };
        self.0 = &self.0[1..];
        Ok(is_on)
    }

    fn word(&self) -> &'a str {
        let most = self.0.char_indices().nth(12).map_or(self.0.len(), |(at, _)| at);
        let shown = &self.0[..most];
        let end = shown.find(|c: char| c.is_whitespace() || c == ',');
        &shown[..end.unwrap_or(most)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(d: &str) -> String {
        read(d, Scale::Unknown).map_or_else(|why| why, |outline| outline.to_string())
    }

    #[test]
    fn it_reads_what_a_path_says() {
        for (d, says) in [
            ("M10 20L30 40", "M10 20L30 40"),
            ("m10 20 5 5 5-5z", "M10 20L15 25L20 20L10 20"),
            ("M10,20 h10 v-5 H0 V0", "M10 20L20 20L20 15L0 15L0 0"),
            ("M0 0c1 2 3 4 5 6s3 4 5 6", "M0 0C1 2 3 4 5 6C7 8 8 10 10 12"),
            ("M0 0S1 2 3 4", "M0 0C0 0 1 2 3 4"),
            ("M0 6q3 3 6 0t6 0", "M0 6C2 8 4 8 6 6C8 4 10 4 12 6"),
            ("M.5.5l-.5-.5 1e1 0", "M0.5 0.5L0 0L10 0"),
            // It goes on from where it was put down.
            ("M10 10l5 0 0 5z l-5 0", "M10 10L15 10L15 15L10 10M10 10L5 10"),
            ("M10 10L20 10L10 10Z", "M10 10L20 10L10 10"),
            ("M10 10zM20 20z", "M10 10ZM20 20Z"),
            ("M10 10M20 20l5 5", "M20 20L25 25"),
        ] {
            assert_eq!(written(d), says, "{d}");
        }
    }

    #[test]
    fn it_says_itself_again() {
        for d in ["M10 20C30.5 40.2 50 60 70 80L5 5", "M3 4Z", "M1 2L3 4M5 6Z"] {
            assert_eq!(written(d), d);
        }
    }

    #[test]
    fn a_model_may_count_in_thousandths() {
        let read = |d, scale| read(d, scale).map(|outline| outline.to_string());
        let grid = Scale::Grid(1280, 800);
        assert_eq!(read("M500 500l100 100", grid), Ok("M640 400L768 480".into()));
        assert_eq!(read("M0 0L1000 1000", grid), Ok("M0 0L1280 800".into()));
        let leaves = Err("path leaves the screenshot".to_owned());
        assert_eq!(read("M0 0L1100 500", grid), leaves);
        assert_eq!(read("M0 0L500 801", Scale::Pixels(1280, 800)), leaves);
        assert_eq!(read("M0 0L-1 5", Scale::Pixels(1280, 800)), leaves);
        // Only the curve has to be there, and not what pulls at it.
        let pulled = "M0 0C-50 300 -50 400 0 500";
        assert_eq!(read(pulled, Scale::Pixels(1280, 800)), Ok(pulled.into()));
    }

    #[test]
    fn an_arc_ends_where_it_says_and_keeps_its_distance() {
        for (d, middle, radius) in [
            ("M30 20A10 10 0 0 1 20 30", (20.0, 20.0), 10.0),
            ("M30 20A10 10 0 1 0 20 30", (20.0, 20.0), 10.0),
            ("M30 20A10 10 0 1 1 20 30", (30.0, 30.0), 10.0),
            ("M10 20a10 10 0 1020 0 10 10 0 10-20 0z", (20.0, 20.0), 10.0),
            // Too small for the way: it grows.
            ("M10 20a1 1 0 0 1 20 0", (20.0, 20.0), 10.0),
        ] {
            let outline = read(d, Scale::Unknown).unwrap_or_else(|why| panic!("{d}: {why}"));
            for mark in outline.0[0].marks(0.5) {
                assert!((distance(mark.at, middle) - radius).abs() < 0.1, "{d}: {mark:?}");
            }
        }
        assert_eq!(written("M0 0A5 5 0 0 0 0 0L1 1"), "M0 0L1 1");
        assert_eq!(written("M0 0A0 5 0 0 0 3 3"), "M0 0C1 1 2 2 3 3");
    }

    #[test]
    fn what_makes_no_path_is_told() {
        for (d, says) in [
            ("L10 10", "path begins with M X Y"),
            ("10 10", "path begins with M X Y"),
            ("", "path draws nothing"),
            ("M10 10", "path draws nothing"),
            ("M10 10 L20", "path ends in the middle of 'L'"),
            ("M10 10 L20 url(#a)", "path has \"url(#a)\" where 'L' needs a number"),
            ("M10 10 X20 20", "path has no command 'X'"),
            ("M10 10 L20 1e9", "path leaves the screenshot"),
            ("M10 10 C1e9 5 5 5 5 5", "path leaves the screenshot"),
            ("M10 10 A5 5 0 2 0 9 9", "path: an arc is RX RY TURN 0|1 0|1 X Y"),
            ("M10 10 L5 5 z 5", "path has \"5\" after z"),
        ] {
            assert_eq!(written(d), says, "{d}");
        }
        let long = format!("M0 0{}", "l1 1".repeat(MAX_WAYS + 1));
        assert_eq!(
            written(&long),
            format!("path with more than {MAX_WAYS} steps: write it as several")
        );
        assert!(written(&"M0 0".repeat(MAX_LETTERS)).starts_with("path longer than"));
    }
}

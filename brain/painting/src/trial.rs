//! Whether the pointer draws there at all. Nobody says where a canvas is, and what looks like one can be
//! a window, a card, a day of a calendar or a text: a drag moves it, makes something of it or chooses it.
//! So a picture begins with a touch that is too short for a drag, and goes on once a dot is seen there.

use std::f64::consts::FRAC_PI_4;

use dardo_lines::outline::{Mark, Outline, Spot, Stroke, distance, pixel};
use dardo_lines::{Area, Point};
use dardo_picture::Picture;

use crate::{POINTER, color_at, has_changed, has_changed_near, looks_like, middle, spot};

/// So far the pointer goes in it, in pixels. Browsers and apps take something along from three points on.
/// A click would leave nothing in a program that draws only while the pointer moves.
const TOUCH: f64 = 1.0;
/// So far around the dot nothing is drawn, however wide a brush is. A caret is higher, and so are the pin
/// of a map, an event and words that are chosen.
const AROUND: [f64; 4] = [9.0, 14.0, 18.0, 22.0];
/// All but this share of the edge of the canvas is as it was.
const WRONG: usize = 4;
/// The edge is looked at so far from it, inside and outside, and every so many pixels.
const EDGE: i64 = 4;
const EVERY: usize = 8;
/// The pointer waits so far inside a corner of the canvas.
const ASIDE: i64 = 16;

#[derive(Debug)]
pub struct Trial {
    /// The beginning of one of its lines.
    pub touch: Stroke,
    canvas: Area,
}

impl Trial {
    /// `canvas`: the area that all of the outline is on. `was`: the screen before it. On another line
    /// nobody sees a dot, so it is where one begins that lies on none.
    pub fn of(outline: &Outline, canvas: Area, was: &Picture) -> Option<Trial> {
        let marks = outline.0.iter().flat_map(|stroke| stroke.marks(1.0));
        let ground = middle(marks.filter_map(|mark| color_at(was, pixel(mark.at))).collect())?;
        let touches: Vec<Stroke> = outline.0.iter().map(touch).collect();
        let is_bare = |at: Spot| color_at(was, pixel(at)).is_some_and(|there| looks_like(there, ground));
        let is_clear = |touch: &&Stroke| is_bare(touch.from) && is_bare(touch.end());
        let touch = touches.iter().find(is_clear).or(touches.first())?.clone();
        Some(Trial { touch, canvas })
    }

    /// Where the pointer goes to be off the dot: it is in the pictures too.
    pub fn aside(&self) -> Point {
        let Area { x, y, w, h } = self.canvas;
        let [left, right] = [x + ASIDE, x + w - ASIDE];
        let [top, bottom] = [y + ASIDE, y + h - ASIDE];
        let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
        let far = |at: &Point| distance(self.touch.from, spot(*at)) as i64;
        corners.into_iter().max_by_key(far).unwrap_or((x + w / 2, y + h / 2))
    }

    /// All of the canvas but the dot, and but the pointer that waits aside.
    pub fn rest(&self) -> impl Iterator<Item = Point> {
        let Area { x, y, w, h } = self.canvas;
        let hidden = [self.touch.from, spot(self.aside())];
        let is_clear = move |at: &Point| hidden.iter().all(|it| distance(*it, spot(*at)) >= POINTER);
        let all = (y..y + h).flat_map(move |y| (x..x + w).map(move |x| (x, y)));
        all.filter(is_clear)
    }

    /// There is a dot, what is around it is as it was, and so is the edge of the canvas.
    pub fn shows(&self, was: &Picture, now: &Picture) -> bool {
        if (was.width, was.height) != (now.width, now.height) {
            return false;
        }
        let changed = |at: Point| has_changed(was, now, at);
        let is_drawn = |at: Spot| has_changed_near(was, now, pixel(at), 1);
        let around = AROUND.into_iter().flat_map(|far| ring(self.touch.from, far));
        let smeared = around.filter(|at| changed(*at)).count();
        let edge: Vec<Point> = self.edge().into_iter().filter(|at| is_on(was, *at)).collect();
        let moved = edge.iter().filter(|at| changed(**at)).count();
        is_drawn(self.touch.from) && is_drawn(self.touch.end()) && smeared <= 1 && moved * WRONG <= edge.len()
    }

    /// Places along the edge of the canvas that are far from the dot.
    fn edge(&self) -> Vec<Point> {
        let Area { x, y, w, h } = self.canvas;
        let is_far = |at: &Point| distance(self.touch.from, spot(*at)) >= POINTER;
        let [left, right, top, bottom] = [x, x + w - 1, y, y + h - 1];
        let along = |from: i64, to: i64| (from..=to).step_by(EVERY);
        let rows = [top - EDGE, top + EDGE, bottom - EDGE, bottom + EDGE];
        let columns = [left - EDGE, left + EDGE, right - EDGE, right + EDGE];
        let rows = rows.into_iter().flat_map(|y| along(left, right).map(move |x| (x, y)));
        let columns = columns
            .into_iter()
            .flat_map(|x| along(top, bottom).map(move |y| (x, y)));
        rows.chain(columns).filter(is_far).collect()
    }
}

/// The first pixel of a line.
fn touch(stroke: &Stroke) -> Stroke {
    let marks = stroke.marks(TOUCH);
    // A curve can begin with smaller steps.
    let is_far = |mark: &&Mark| distance(mark.at, stroke.from) > TOUCH * 0.9;
    let end = marks.iter().find(is_far).or(marks.last());
    end.map_or_else(|| stroke.clone(), |end| stroke.part(marks[0], *end))
}

/// Eight places that are so far from this one.
fn ring((x, y): Spot, far: f64) -> impl Iterator<Item = Point> {
    let turns = (0..8).map(|n| f64::from(n) * FRAC_PI_4);
    turns.map(move |turn| pixel((x + far * turn.cos(), y + far * turn.sin())))
}

fn is_on(picture: &Picture, (x, y): Point) -> bool {
    let is_in = |at: i64, size: usize| usize::try_from(at).is_ok_and(|at| at < size);
    is_in(x, picture.width) && is_in(y, picture.height)
}

#[cfg(test)]
mod tests {
    use dardo_lines::Scale;

    use super::*;
    use crate::Color;

    const CANVAS: Area = Area {
        x: 50,
        y: 20,
        w: 200,
        h: 160,
    };
    const GRAY: Color = [192; 3];
    const WHITE: Color = [255; 3];

    /// A gray window of 300 by 200 with a white canvas in it, and these squares.
    fn screen(squares: &[([i64; 4], Color)]) -> Picture {
        let mut picture = Picture {
            width: 300,
            height: 200,
            rgb: GRAY.repeat(300 * 200),
        };
        let canvas = ([CANVAS.x, CANVAS.y, CANVAS.w, CANVAS.h], WHITE);
        for ([left, top, wide, high], color) in [canvas].iter().chain(squares) {
            for y in *top..top + high {
                for x in *left..left + wide {
                    let at = 3 * (y as usize * 300 + x as usize);
                    picture.rgb[at..at + 3].copy_from_slice(color);
                }
            }
        }
        picture
    }

    fn trial_on(d: &str, was: &Picture) -> Trial {
        let outline = Outline::read(d, Scale::Pixels(300, 200)).unwrap();
        Trial::of(&outline, CANVAS, was).unwrap()
    }

    fn trial(d: &str) -> Trial {
        trial_on(d, &screen(&[]))
    }

    #[test]
    fn it_is_where_the_first_line_begins() {
        assert_eq!(trial("M60 60L64 60M100 100L200 100").touch.to_string(), "M60 60L61 60");
        assert_eq!(trial("M60 60L60 160").touch.to_string(), "M60 60L60 61");
        // The steps of a curve are not of one size.
        let curve = trial("M60 60C60 60 180 60 180 170").touch;
        assert!((0.9..2.0).contains(&distance(curve.from, curve.end())), "{curve}");
        // Another line is there already.
        let there = screen(&[([98, 99, 104, 3], [0; 3])]);
        let trial = trial_on("M100 100L200 100L200 60M80 150L180 150", &there);
        assert_eq!(trial.touch.to_string(), "M80 150L81 150");
        // The pointer goes far from it, and stays on the canvas.
        assert_eq!(trial.aside(), (234, 36));
    }

    #[test]
    fn a_dot_shows_that_it_draws() {
        let trial = trial("M100 100L200 100");
        let was = screen(&[]);
        let dot = |width: i64| ([100 - width / 2, 100 - width / 2, width, width], [0; 3]);
        for width in [2, 9, 11] {
            assert!(trial.shows(&was, &screen(&[dot(width)])), "{width}");
        }
        // The pointer and a sign of the program changed as well.
        let pointer = ([230, 160, 12, 20], [0; 3]);
        assert!(trial.shows(&was, &screen(&[dot(2), pointer])));
        assert!(!trial.shows(&was, &was), "nothing was drawn");
    }

    /// What a click does that draws nothing.
    #[test]
    fn what_a_click_moves_or_makes_is_no_dot() {
        let trial = trial("M100 100L200 100");
        // A card or a window that went along: what was white is gray.
        let was = screen(&[]);
        let moved = |by: i64| {
            let area = [CANVAS.x + by, CANVAS.y, CANVAS.w - by, CANVAS.h];
            screen(&[([CANVAS.x, CANVAS.y, by, CANVAS.h], GRAY), (area, WHITE)])
        };
        assert!([1, 32].iter().all(|by| !trial.shows(&was, &moved(*by))));
        // An event of a calendar as wide as its day, words that are chosen, a pin and a caret.
        let made = [
            [60, 90, 180, 40],
            [60, 60, 180, 90],
            [60, 95, 180, 11],
            [92, 76, 17, 26],
            [100, 89, 2, 24],
        ];
        for made in made {
            assert!(!trial.shows(&was, &screen(&[(made, [40, 120, 240])])), "{made:?}");
        }
        // The canvas is full, as by a bucket. And another page.
        assert!(!trial.shows(&was, &screen(&[([50, 20, 200, 160], [0; 3])])));
        assert!(!trial.shows(&was, &screen(&[([0, 0, 300, 200], [30; 3])])));
        let mut other = screen(&[]);
        other.width = 200;
        other.height = 300;
        assert!(!trial.shows(&was, &other));
    }
}

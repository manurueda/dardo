//! Whether the pointer draws there at all. Nobody says where a canvas is, and what looks like one can be
//! a window, a card, a day of a calendar or a text: a drag moves it, makes something of it or chooses it.
//! So the picture begins with a short piece of a line, and goes on once that is seen as a line.

use dardo_lines::outline::{Mark, Outline, Spot, Stroke, distance, pixel};
use dardo_lines::{Area, Point};
use dardo_picture::Picture;

use crate::{color_at, has_changed, looks_like, middle};

/// So long is that piece, in pixels: it is seen well, and moves little if it draws nothing.
const PIECE: f64 = 32.0;

/// All but this share of the piece has another color, and none but this share of what must not.
const WRONG: usize = 4;

/// So far beside the piece nothing is drawn, however wide a brush is: words that are chosen are higher.
const BESIDE: f64 = 9.0;

/// Nor so far before it and behind it: an event is as wide as its day.
const BEYOND: [f64; 3] = [14.0, 18.0, 22.0];

/// What is this near may have changed with it, as the shape of a brush under the pointer.
const NEAR: f64 = 28.0;

/// The edge of the canvas is looked at so far from it, inside and outside, and every so many pixels.
const EDGE: i64 = 4;
const EVERY: usize = 8;

/// The pointer waits so far inside a corner of the canvas.
const ASIDE: i64 = 16;

#[derive(Debug)]
pub struct Trial {
    pub piece: Stroke,
    /// What is drawn after it. `None`: it was all.
    pub rest: Option<Outline>,
    canvas: Area,
}

impl Trial {
    /// `canvas`: the area that all of the outline is on. `was`: the screen before it. On another line
    /// nobody sees one, so it begins somewhere else if it can.
    pub fn of(outline: &Outline, canvas: Area, was: &Picture) -> Option<Trial> {
        let marks: Vec<Vec<Mark>> = outline.0.iter().map(|stroke| stroke.marks(1.0)).collect();
        let lengths: Vec<f64> = marks.iter().map(|marks| length(marks)).collect();
        let color = |mark: &Mark| color_at(was, pixel(mark.at));
        let ground = middle(marks.iter().flatten().filter_map(color).collect())?;
        let is_long = |n: &usize| lengths[*n] > PIECE;
        let is_clear = |n: &usize| {
            let piece = &marks[*n][..cut(&marks[*n]).map_or(marks[*n].len(), |cut| cut + 1)];
            let is_bare = |mark: &&Mark| color(mark).is_some_and(|there| looks_like(there, ground));
            piece.iter().filter(is_bare).count() * WRONG >= piece.len() * (WRONG - 1)
        };
        let longest = |a: &usize, b: &usize| lengths[*a].total_cmp(&lengths[*b]);
        let all = 0..marks.len();
        let first = all.clone().find(|n| is_long(n) && is_clear(n));
        let first = first
            .or_else(|| all.clone().find(is_long))
            .or_else(|| all.max_by(longest))?;
        let mut others = outline.0.clone();
        let stroke = others.remove(first);
        let Some(cut) = cut(&marks[first]).filter(|cut| *cut + 1 < marks[first].len()) else {
            let rest = (!others.is_empty()).then_some(Outline(others));
            return Some(Trial {
                piece: stroke,
                rest,
                canvas,
            });
        };
        let (from, to) = (marks[first][0], marks[first][marks[first].len() - 1]);
        others.insert(0, stroke.part(marks[first][cut], to));
        Some(Trial {
            piece: stroke.part(from, marks[first][cut]),
            rest: Some(Outline(others)),
            canvas,
        })
    }

    /// Where the pointer goes to be off the line: it is in the pictures too.
    pub fn aside(&self) -> Point {
        let Area { x, y, w, h } = self.canvas;
        let [left, right] = [x + ASIDE, x + w - ASIDE];
        let [top, bottom] = [y + ASIDE, y + h - ASIDE];
        let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
        let far = |at: &Point| {
            let ends = [self.piece.from, self.piece.end()];
            ends.map(|end| distance(end, spot(*at)))
                .into_iter()
                .fold(f64::MAX, f64::min) as i64
        };
        corners.into_iter().max_by_key(far).unwrap_or((x + w / 2, y + h / 2))
    }

    /// The piece is there, what is around it is as it was, and so is the edge of the canvas.
    pub fn shows(&self, was: &Picture, now: &Picture) -> bool {
        if (was.width, was.height) != (now.width, now.height) {
            return false;
        }
        let changed = |at: Point| has_changed(was, now, at);
        let marks = self.piece.marks(1.0);
        let is_drawn = |mark: &Mark| {
            let (x, y) = pixel(mark.at);
            let around = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)));
            around.into_iter().any(changed)
        };
        let drawn = marks.iter().filter(|mark| is_drawn(mark)).count();
        let beside = beside(&marks);
        let smeared = beside.iter().filter(|at| changed(**at)).count();
        let beyond = beyond(&marks);
        let longer = beyond.iter().filter(|at| changed(**at)).count();
        let edge: Vec<Point> = self.edge().into_iter().filter(|at| is_on(was, *at)).collect();
        let moved = edge.iter().filter(|at| changed(**at)).count();
        drawn * WRONG >= marks.len() * (WRONG - 1)
            && smeared * WRONG <= beside.len()
            && longer * WRONG <= beyond.len()
            && moved * WRONG <= edge.len()
    }

    fn edge(&self) -> Vec<Point> {
        let Area { x, y, w, h } = self.canvas;
        let marks = self.piece.marks(1.0);
        let is_far = |at: &Point| {
            let near = |mark: &Mark| distance(mark.at, spot(*at)) < NEAR;
            !marks.iter().any(near)
        };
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

/// Two places beside each mark: one to the left of the way of the pen and one to its right.
fn beside(marks: &[Mark]) -> Vec<Point> {
    let step = |n: usize| {
        let ((x, y), (dx, dy)) = (marks[n].at, way(marks, n));
        let (dx, dy) = (dx * BESIDE, dy * BESIDE);
        [pixel((x - dy, y + dx)), pixel((x + dy, y - dx))]
    };
    (0..marks.len()).flat_map(step).collect()
}

/// Where the line would be if it began sooner or went on.
fn beyond(marks: &[Mark]) -> Vec<Point> {
    let last = marks.len() - 1;
    let away = |n: usize, by: f64| {
        let ((x, y), (dx, dy)) = (marks[n].at, way(marks, n));
        pixel((x + dx * by, y + dy * by))
    };
    BEYOND
        .into_iter()
        .flat_map(|by| [away(0, -by), away(last, by)])
        .collect()
}

/// Which way the pen goes there, one pixel long.
fn way(marks: &[Mark], n: usize) -> Spot {
    let (before, after) = (marks[n.saturating_sub(4)].at, marks[(n + 4).min(marks.len() - 1)].at);
    let (dx, dy) = (after.0 - before.0, after.1 - before.1);
    let length = dx.hypot(dy).max(1e-9);
    (dx / length, dy / length)
}

/// The mark where the piece ends. `None`: the line is not longer than that.
fn cut(marks: &[Mark]) -> Option<usize> {
    let mut length = 0.0;
    for (n, pair) in marks.windows(2).enumerate() {
        length += distance(pair[0].at, pair[1].at);
        // The marks are no whole pixels apart.
        if length + 1e-6 >= PIECE {
            return Some(n + 1);
        }
    }
    None
}

fn length(marks: &[Mark]) -> f64 {
    marks.windows(2).map(|pair| distance(pair[0].at, pair[1].at)).sum()
}

fn is_on(picture: &Picture, (x, y): Point) -> bool {
    let is_in = |at: i64, size: usize| usize::try_from(at).is_ok_and(|at| at < size);
    is_in(x, picture.width) && is_in(y, picture.height)
}

fn spot((x, y): Point) -> Spot {
    (x as f64, y as f64)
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

    fn trial(d: &str) -> Trial {
        let outline = Outline::read(d, Scale::Pixels(300, 200)).unwrap();
        Trial::of(&outline, CANVAS, &screen(&[])).unwrap()
    }

    #[test]
    fn it_is_the_beginning_of_the_first_long_line() {
        let trial = trial("M60 60L64 60M100 100L200 100");
        assert_eq!(trial.piece.to_string(), "M100 100L132 100");
        assert_eq!(trial.rest.unwrap().to_string(), "M132 100L200 100M60 60L64 60");
        assert_eq!(trial.canvas, CANVAS);
        // One that is short enough is drawn as it is.
        let trial = self::trial("M60 60L80 60M100 100L110 100");
        assert_eq!(trial.piece.to_string(), "M60 60L80 60");
        assert_eq!(trial.rest.unwrap().to_string(), "M100 100L110 100");
        let one = self::trial("M60 60L80 60");
        assert!(one.rest.is_none());
        // Another line is there already.
        let there = screen(&[([98, 99, 104, 3], [0; 3])]);
        let outline = Outline::read("M100 100L200 100L200 60M80 150L180 150", Scale::Pixels(300, 200)).unwrap();
        let trial = Trial::of(&outline, CANVAS, &there).unwrap();
        assert_eq!(trial.piece.to_string(), "M80 150L112 150");
        // The pointer goes far from it, and stays on the canvas.
        assert_eq!(one.aside(), (234, 164));
    }

    #[test]
    fn a_line_shows_where_it_was_drawn_and_nowhere_else() {
        let trial = trial("M100 100L200 100");
        let was = screen(&[]);
        let line = |width: i64| ([100, 100 - width / 2, 33, width], [0; 3]);
        assert!(trial.shows(&was, &screen(&[line(2)])));
        assert!(trial.shows(&was, &screen(&[line(9)])));
        // The pointer and a sign of the program changed as well.
        let pointer = ([230, 160, 12, 20], [0; 3]);
        assert!(trial.shows(&was, &screen(&[line(2), pointer])));
        assert!(!trial.shows(&was, &was), "nothing was drawn");
    }

    /// What a drag does that draws nothing.
    #[test]
    fn what_a_drag_moves_or_makes_is_no_line() {
        let trial = trial("M100 100L200 100");
        // A card or a window that went along: what was white is gray.
        let was = screen(&[]);
        let moved = |by: i64| {
            let area = [CANVAS.x + by, CANVAS.y, CANVAS.w - by, CANVAS.h];
            screen(&[([CANVAS.x, CANVAS.y, by, CANVAS.h], GRAY), (area, WHITE)])
        };
        assert!(!trial.shows(&was, &moved(32)));
        // An event of a calendar as wide as its day, and words that are chosen.
        for (top, high) in [(90, 40), (60, 90), (90, 20), (95, 11)] {
            let blue = ([60, top, 180, high], [40, 120, 240]);
            assert!(!trial.shows(&was, &screen(&[blue])), "{top} {high}");
        }
        // Another page.
        assert!(!trial.shows(&was, &screen(&[([0, 0, 300, 200], [30; 3])])));
        let mut other = screen(&[]);
        other.width = 200;
        other.height = 300;
        assert!(!trial.shows(&was, &other));
    }
}

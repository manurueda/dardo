//! Where a line can be drawn. A paint program draws nothing beside its canvas, and a stroke that begins there is lost, or
//! presses a tool. Nobody says where the canvas is, so it is seen: plain, and as good as a whole rectangle.

use std::sync::Arc;

use dardo_lines::outline::{Mark, pixel};
use dardo_lines::{Area, Point};
use dardo_picture::Picture;

use crate::{Color, color_of, looks_like, middle};

/// So many places of a line are looked at.
const PLACES: usize = 60;
/// What fewer than one in so many of them lie on does not count.
const SHARE: usize = 12;
/// So much of the rectangle around it is of one color. The frame of a window goes around it, and fills little of it.
const FULL: f64 = 0.5;
/// A row or column of it has this share of what the longest one has.
const EDGE: u32 = 10;
/// Across and down, in pixels.
const SMALLEST: i64 = 60;

/// One that a model is told of is no smaller, and there are only so many of them. The screen is looked
/// at in places so far apart.
const LARGE: i64 = 120;
const TOLD: usize = 3;
const APART: usize = 24;

#[derive(Debug, Clone)]
pub struct Canvas {
    /// Before anything was painted.
    picture: Arc<Picture>,
    /// The number of the plain area that each pixel is of. 0: nobody has looked yet.
    areas: Vec<u16>,
    /// The rectangle around each of them, if that may be a canvas.
    around: Vec<Option<Area>>,
}

impl Canvas {
    pub fn new(picture: Picture) -> Canvas {
        Canvas {
            areas: vec![0; picture.width * picture.height],
            around: vec![],
            picture: Arc::new(picture),
        }
    }

    pub fn picture(&self) -> &Picture {
        &self.picture
    }

    /// What of the screen a line through these can be drawn on. `None`: nobody can tell. A picture that was there before
    /// has several plain areas, and a line may go through all of them.
    pub fn under(&mut self, marks: &[Mark]) -> Option<Area> {
        let step = marks.len().div_ceil(PLACES).max(1);
        let places = marks.iter().step_by(step).map(|mark| pixel(mark.at));
        let areas: Vec<usize> = places.filter_map(|at| self.area_at(at)).collect();
        let counts = |number: &usize| areas.iter().filter(|area| *area == number).count() * SHARE >= areas.len();
        let canvas = areas
            .iter()
            .filter(|number| counts(number))
            .filter_map(|&number| self.around[number]);
        canvas.reduce(both)
    }

    fn area_at(&mut self, (x, y): Point) -> Option<usize> {
        let (width, height) = (self.picture.width, self.picture.height);
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        let first = (x < width && y < height).then_some(y * width + x)?;
        if self.areas[first] == 0 {
            let number = u16::try_from(self.around.len() + 1).ok()?;
            let color = color_of(&self.picture, first);
            let (mut size, mut next) = (0_u32, vec![first]);
            let (mut columns, mut rows) = (vec![0; width], vec![0; height]);
            self.areas[first] = number;
            while let Some(at) = next.pop() {
                let (x, y) = (at % width, at / width);
                size += 1;
                columns[x] += 1;
                rows[y] += 1;
                let sides = [
                    (x > 0).then(|| at - 1),
                    (x + 1 < width).then(|| at + 1),
                    (y > 0).then(|| at - width),
                    (y + 1 < height).then(|| at + width),
                ];
                for beside in sides.into_iter().flatten() {
                    if self.areas[beside] == 0 && looks_like(color_of(&self.picture, beside), color) {
                        self.areas[beside] = number;
                        next.push(beside);
                    }
                }
            }
            let ((x, w), (y, h)) = (within(&columns), within(&rows));
            let is_canvas = w >= SMALLEST && h >= SMALLEST && f64::from(size) >= FULL * (w * h) as f64;
            self.around.push(is_canvas.then_some(Area { x, y, w, h }));
        }
        Some(usize::from(self.areas[first]) - 1)
    }
}

/// The largest plain areas of a screen and their colors. What lies around the canvas of a program is
/// plain as well, and nobody can tell which of them it is.
pub fn plain_areas(picture: Picture) -> Vec<(Area, Color)> {
    let places = |size: usize| (APART / 2..size).step_by(APART);
    let (width, height) = (picture.width, picture.height);
    let mut canvas = Canvas::new(picture);
    // By its number, and the colors in it: near its edge a compressed picture has others.
    let mut seen: Vec<(usize, Vec<Color>)> = vec![];
    for (x, y) in places(height).flat_map(|y| places(width).map(move |x| (x, y))) {
        let Some(number) = canvas.area_at((x as i64, y as i64)) else {
            continue;
        };
        let color = color_of(&canvas.picture, y * width + x);
        match seen.iter_mut().find(|(it, _)| *it == number) {
            Some((_, colors)) => colors.push(color),
            None => seen.push((number, vec![color])),
        }
    }
    let is_large = |area: &Area| area.w >= LARGE && area.h >= LARGE;
    let area = |(number, colors): (usize, Vec<Color>)| {
        let area = canvas.around[number].filter(is_large)?;
        Some((area, middle(colors)?))
    };
    let mut areas: Vec<(Area, Color)> = seen.into_iter().filter_map(area).collect();
    areas.sort_by_key(|(area, _)| std::cmp::Reverse(area.w * area.h));
    areas.truncate(TOLD);
    areas
}

/// Where it begins and how long it is, by how much of it is in each row or column. A handle at its edge stands out from it,
/// and the brush goes down beside the edge.
fn within(counts: &[u32]) -> (i64, i64) {
    let most = counts.iter().max().copied().unwrap_or_default();
    let is_in = |count: &u32| *count > 0 && count * EDGE >= most;
    let first = counts.iter().position(is_in).unwrap_or_default() as i64;
    let last = counts.iter().rposition(is_in).unwrap_or_default() as i64;
    (first + 1, last - first - 1)
}

fn both(a: Area, b: Area) -> Area {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Area {
        x,
        y,
        w: (a.x + a.w).max(b.x + b.w) - x,
        h: (a.y + a.h).max(b.y + b.h) - y,
    }
}

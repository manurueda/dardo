//! Where a line can be drawn. A paint program draws nothing beside its canvas, and a stroke that begins there is lost, or
//! presses a tool. Nobody says where the canvas is, so it is seen: plain, and as good as a whole rectangle.

use std::sync::Arc;

use dardo_lines::outline::{Mark, pixel};
use dardo_lines::{Area, Point};
use dardo_picture::Picture;

use crate::{Color, VISIBLE, color_of, difference, middle};

/// So many places of a line are looked at.
const PLACES: usize = 60;
/// What fewer than one in so many of them lie on does not count.
const SHARE: usize = 12;
/// Where a canvas ends, the color changes by more than this. White paper lies on a very light gray in many programs, and
/// the two look alike at a glance.
const SAME: f64 = 12.0;
/// So much of the rectangle around it is of one color. The frame of a window goes around it, and fills little of it.
const FULL: f64 = 0.5;
/// And of one that nothing is on. What stands out from its edge is as little as this.
const BARE: f64 = 0.97;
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
    /// What is plain when one looks closely.
    close: Areas,
    /// And what is at a glance. Rough paper is only then.
    rough: Areas,
}

/// The plain areas of a screen.
#[derive(Debug, Clone)]
struct Areas {
    /// All that hangs together and differs from its first pixel by no more than this is one of them.
    alike: f64,
    /// The number of the one that each pixel is of. 0, or none at all: nobody has looked yet.
    of: Vec<u16>,
    /// The rectangle around each of them, if that may be a canvas.
    around: Vec<Option<Around>>,
}

#[derive(Debug, Clone, Copy)]
struct Around {
    area: Area,
    /// Nothing is on it.
    is_bare: bool,
}

impl Canvas {
    pub fn new(picture: Picture) -> Canvas {
        Canvas {
            picture: Arc::new(picture),
            close: Areas::new(SAME),
            rough: Areas::new(VISIBLE),
        }
    }

    pub fn picture(&self) -> &Picture {
        &self.picture
    }

    /// Something lay on these places. In this picture, which is as large, it does not.
    pub fn uncovers(&mut self, places: impl Iterator<Item = Point>, now: &Picture) {
        let picture = Arc::make_mut(&mut self.picture);
        for (x, y) in places {
            if (0..now.width as i64).contains(&x) && (0..now.height as i64).contains(&y) {
                let pixel = 3 * (y as usize * now.width + x as usize);
                picture.rgb[pixel..pixel + 3].copy_from_slice(&now.rgb[pixel..pixel + 3]);
            }
        }
    }

    /// What of the screen a line through these can be drawn on. `None`: nobody can tell. A picture that was there before
    /// has several plain areas, and a line may go through all of them.
    pub fn under(&mut self, marks: &[Mark]) -> Option<Area> {
        let close = self.close.under(&self.picture, marks);
        close.or_else(|| self.rough.under(&self.picture, marks))
    }

    /// The empty sheet that most of these are on. What lies around it is no canvas, however plain that is.
    pub fn sheet_under(&mut self, marks: &[Mark]) -> Option<Area> {
        let areas = self.close.of_marks(&self.picture, marks);
        let has_most = |number: &&usize| 2 * areas.iter().filter(|area| area == number).count() > areas.len();
        let sheet = self.close.around[*areas.iter().find(has_most)?]?;
        sheet.is_bare.then_some(sheet.area)
    }
}

impl Areas {
    fn new(alike: f64) -> Areas {
        Areas {
            alike,
            of: vec![],
            around: vec![],
        }
    }

    fn under(&mut self, picture: &Picture, marks: &[Mark]) -> Option<Area> {
        let areas = self.of_marks(picture, marks);
        let counts = |number: &&usize| areas.iter().filter(|area| area == number).count() * SHARE >= areas.len();
        let canvas = areas.iter().filter(counts);
        let canvas = canvas.filter_map(|&number| Some(self.around[number]?.area));
        canvas.reduce(both)
    }

    /// The numbers of what is under some of these.
    fn of_marks(&mut self, picture: &Picture, marks: &[Mark]) -> Vec<usize> {
        let step = marks.len().div_ceil(PLACES).max(1);
        let places = marks.iter().step_by(step).map(|mark| pixel(mark.at));
        places.filter_map(|at| self.at(picture, at)).collect()
    }

    fn at(&mut self, picture: &Picture, (x, y): Point) -> Option<usize> {
        let (width, height) = (picture.width, picture.height);
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        let first = (x < width && y < height).then_some(y * width + x)?;
        self.of.resize(width * height, 0);
        if self.of[first] == 0 {
            let number = u16::try_from(self.around.len() + 1).ok()?;
            let color = color_of(picture, first);
            let (mut size, mut next) = (0_u32, vec![first]);
            let (mut columns, mut rows) = (vec![0; width], vec![0; height]);
            self.of[first] = number;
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
                    if self.of[beside] == 0 && difference(color_of(picture, beside), color) <= self.alike {
                        self.of[beside] = number;
                        next.push(beside);
                    }
                }
            }
            let ((x, w), (y, h)) = (within(&columns), within(&rows));
            let is_full = |share: f64| f64::from(size) >= share * (w * h) as f64;
            let is_canvas = w >= SMALLEST && h >= SMALLEST && is_full(FULL);
            self.around.push(is_canvas.then_some(Around {
                area: Area { x, y, w, h },
                is_bare: is_full(BARE),
            }));
        }
        Some(usize::from(self.of[first]) - 1)
    }
}

/// The largest plain areas of a screen and their colors. What lies around the canvas of a program is
/// plain as well, and nobody can tell which of them it is.
pub fn plain_areas(picture: &Picture) -> Vec<(Area, Color)> {
    let mut found = [SAME, VISIBLE].into_iter().map(|alike| largest(picture, alike));
    found.find(|areas| !areas.is_empty()).unwrap_or_default()
}

fn largest(picture: &Picture, alike: f64) -> Vec<(Area, Color)> {
    let places = |size: usize| (APART / 2..size).step_by(APART);
    let mut plain = Areas::new(alike);
    // By its number, and the colors in it: near its edge a compressed picture has others.
    let mut seen: Vec<(usize, Vec<Color>)> = vec![];
    for (x, y) in places(picture.height).flat_map(|y| places(picture.width).map(move |x| (x, y))) {
        let Some(number) = plain.at(picture, (x as i64, y as i64)) else {
            continue;
        };
        let color = color_of(picture, y * picture.width + x);
        match seen.iter_mut().find(|(it, _)| *it == number) {
            Some((_, colors)) => colors.push(color),
            None => seen.push((number, vec![color])),
        }
    }
    let is_large = |area: &Area| area.w >= LARGE && area.h >= LARGE;
    let area = |(number, colors): (usize, Vec<Color>)| {
        let area = plain.around[number].map(|around| around.area).filter(is_large)?;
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

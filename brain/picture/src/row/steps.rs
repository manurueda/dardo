//! Letters by where they begin and end: that is the same in black on white and
//! in white on blue.

use crate::{Area, Gray};

/// In levels. A letter ends with a larger step, and the ground beside it has
/// none.
const STEP: u8 = 16;
/// All steps of a letter with a single stroke.
const A_LETTER: u64 = 500;
/// The share of the steps that are elsewhere where the same letters stand: a
/// list also goes on by half a pixel.
const ALIKE: f64 = 0.3;

/// The steps of a line of one or two pixels from top to bottom are not wider.
const A_SIDE: usize = 5;

/// So many pixels to the right and down.
pub(super) type By = (isize, isize);

/// How much is different on the two sides of each pixel.
pub(super) struct Steps {
    width: usize,
    height: usize,
    pub levels: Vec<u8>,
    /// All of them above a pixel and to the left of it, with a row and a column
    /// more than there are pixels.
    sums: Vec<u32>,
}

impl Steps {
    pub fn of(gray: &Gray) -> Steps {
        let (width, height) = (gray.width, gray.height);
        let mut levels = vec![0; gray.levels.len()];
        let mut sums = vec![0; (width + 1) * (height + 1)];
        for (line, ours) in gray.levels.chunks_exact(width).enumerate() {
            let steps = &mut levels[line * width..][..width];
            for (three, step) in ours.windows(3).zip(&mut steps[1..]) {
                let by = three[0].abs_diff(three[2]);
                *step = if by < STEP { 0 } else { by };
            }
            let mut sum = 0;
            for (x, step) in steps.iter().enumerate() {
                sum += u32::from(*step);
                let above = line * (width + 1) + x + 1;
                sums[above + width + 1] = sums[above] + sum;
            }
        }
        Steps {
            width,
            height,
            levels,
            sums,
        }
    }

    /// Something is written so far from there.
    pub fn has_letters(&self, area: Area, by: By) -> bool {
        self.moved(area, by).is_some_and(|there| self.sum(there) >= A_LETTER)
    }

    /// Nothing but the side of a field or of a column, that runs down through all of it.
    pub fn is_side(&self, area: Area) -> bool {
        let is_there = |column: &usize, line: &usize| self.levels[line * self.width + column] > 0;
        let is_in = |column: &usize| (area.top..area.bottom).any(|line| is_there(column, &line));
        let mut columns = (area.left..area.right).filter(is_in);
        let Some(first) = columns.next() else { return false };
        let last = columns.next_back().unwrap_or(first);
        let goes_on = |line: usize| (first..=last).any(|column| is_there(&column, &line));
        last - first < A_SIDE && (area.top..area.bottom).all(goes_on)
    }

    /// The same is written so far from there in the other one.
    pub fn is_like(&self, other: &Steps, area: Area, by: By) -> bool {
        self.unlike(other, area, by) <= ALIKE
    }

    /// The same stands so far from there, and not a pixel or two beside that.
    pub fn stands_again(&self, area: Area, by: By) -> bool {
        let all = self.sum(area);
        let there = self.moved(area, by).map_or(0, |there| self.sum(there));
        if there <= all / 2 || there >= 2 * all {
            return false;
        }
        let here = self.unlike(self, area, by);
        let beside = |near| if by.0 == 0 { (0, by.1 + near) } else { (by.0 + near, 0) };
        here <= ALIKE && (-2..=2).all(|near| here <= self.unlike(self, area, beside(near)))
    }

    /// 0: the same letters, of whatever color. 1: none of them, or none at all.
    fn unlike(&self, other: &Steps, area: Area, by: By) -> f64 {
        let Some(there) = other.moved(area, by) else { return 1.0 };
        let (ours, theirs) = (self.sum(area), other.sum(there));
        if ours.min(theirs) < A_LETTER {
            return 1.0;
        }
        let both = pixels(area, self.width).zip(pixels(there, other.width));
        let differ = |(a, b): (usize, usize)| {
            let (a, b) = (u64::from(self.levels[a]), u64::from(other.levels[b]));
            (a * theirs).abs_diff(b * ours)
        };
        both.map(differ).sum::<u64>() as f64 / (2 * ours * theirs) as f64
    }

    /// `None`: that is no longer in the picture.
    fn moved(&self, area: Area, (across, down): By) -> Option<Area> {
        let (left, top) = (
            area.left.checked_add_signed(across)?,
            area.top.checked_add_signed(down)?,
        );
        let (right, bottom) = (left + area.width(), top + area.height());
        (right <= self.width && bottom <= self.height).then_some(Area {
            left,
            top,
            right,
            bottom,
        })
    }

    fn sum(&self, area: Area) -> u64 {
        let to = |x: usize, y: usize| self.sums[y * (self.width + 1) + x];
        let Area {
            left,
            top,
            right,
            bottom,
        } = area;
        u64::from(to(right, bottom) + to(left, top) - to(right, top) - to(left, bottom))
    }
}

/// Each by its number, line by line.
pub(super) fn pixels(area: Area, width: usize) -> impl Iterator<Item = usize> {
    (area.top..area.bottom).flat_map(move |line| line * width + area.left..line * width + area.right)
}

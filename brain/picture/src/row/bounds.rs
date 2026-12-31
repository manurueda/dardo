//! Where the row of a place is: how far it goes up and down, and which columns
//! are in its pane. What a window, a film or an advert beside it shows is in
//! another one.

use std::ops::Range;

use super::steps::{By, Steps};
use super::{GOES_ON, up_and_down};
use crate::{Area, Gray};

/// Compared at once, in pixels: two or three letters, and a line of them.
const CELL: usize = 16;
const LINE: usize = 24;
/// Less of a line says nothing.
const PART_OF_A_LINE: usize = 8;
/// What stands around the place itself, in pixels: the button of the row.
const BUTTON: usize = 40;
/// What belongs to a button is hardly further up or down, in pixels.
const HIGH: usize = 160;
/// The side of a window, a film or an advert is higher than a row, in pixels.
const TALL: usize = 64;
/// Another ground begins there, in levels: two windows of nearly one color.
const GROUND: u8 = 5;
/// The same of a thin line between two rows.
const A_LINE: u8 = 3;
/// It is looked for so far to each side of the button, in pixels.
const BESIDE: usize = 96;

pub(super) struct Bounds {
    /// Where the same button stands once more, from the place.
    pub buttons: Vec<By>,
    /// The column of the place.
    x: usize,
    /// For each column of the picture, whether it is in the pane.
    pane: Vec<bool>,
    lines: Vec<Range<usize>>,
}

impl Bounds {
    /// The picture is large enough for a row.
    pub fn fit(gray: &Gray) -> bool {
        gray.width >= BUTTON && gray.height >= TALL
    }

    pub fn around(gray: &Gray, steps: &Steps, (x, y): (usize, usize)) -> Bounds {
        let mut pane = pane(gray, x, y);
        let button = {
            let is_in = |column: &usize| pane[*column];
            let left = (x.saturating_sub(BUTTON / 2)..x).rev().take_while(is_in).last();
            let right = (x + 1..gray.width.min(x + BUTTON / 2)).take_while(is_in).last();
            let top = y.saturating_sub(LINE / 2).min(gray.height - LINE);
            Area {
                left: left.unwrap_or(x),
                top,
                right: right.unwrap_or(x) + 1,
                bottom: top + LINE,
            }
        };
        let across = (BUTTON as isize..gray.width as isize).flat_map(|by| [(by, 0), (-by, 0)]);
        let elsewhere = up_and_down(GOES_ON.start..gray.height as isize).chain(across);
        let buttons: Vec<_> = elsewhere.filter(|by| steps.stands_again(button, *by)).collect();
        // Of cards side by side it is what is between the next two buttons.
        if let Some(next) = nearest(&buttons, |(across, _)| across) {
            let card = x.saturating_sub(next)..x + next;
            pane.iter_mut()
                .enumerate()
                .for_each(|(column, is_in)| *is_in &= card.contains(&column));
        }
        let next = nearest(&buttons, |(_, down)| down);
        // Low rows are compared one by one.
        let line = next.map_or(LINE, |next| next.min(LINE));
        let first = y.saturating_sub(line / 2).min(gray.height - line);
        let (top, bottom) = match next {
            // On a card its words stand over the button.
            Some(next) => {
                let more = (next - line) / line * line;
                (first.saturating_sub(more), first + line + more)
            }
            None if !buttons.is_empty() => (y.saturating_sub(HIGH), y + HIGH),
            // The others have none, but where the pointer is.
            None => {
                let [up, down] = [-1, 1].map(|on| reach(gray, &pane, (x, y), on));
                (
                    up.map_or(first, |by| y.saturating_sub(by)),
                    down.map_or(first + line, |by| y + by),
                )
            }
        };
        let lines = (first % line..gray.height).step_by(line);
        let lines = lines.map(|from| from.max(top)..(from + line).min(bottom).min(gray.height));
        let lines = lines.filter(|line| line.len() >= PART_OF_A_LINE).collect();
        Bounds {
            buttons,
            x,
            pane,
            lines,
        }
    }

    /// Two or three letters of the row each, without the button itself.
    pub fn cells(&self, steps: &Steps) -> Vec<Area> {
        let is_beside = |left: &usize| left.abs_diff(self.x.saturating_sub(CELL / 2)) > BUTTON / 2;
        let cells = |is_in: &dyn Fn(usize) -> bool| -> Vec<Area> {
            let across = (0..=self.pane.len() - CELL).step_by(CELL).filter(is_beside);
            let across = across.filter(|left| (*left..left + CELL).all(is_in));
            let cell = |left: usize, line: &Range<usize>| Area {
                left,
                top: line.start,
                right: left + CELL,
                bottom: line.end,
            };
            let all = across.flat_map(|left| self.lines.iter().map(move |line| cell(left, line)));
            all.filter(|cell| steps.has_letters(*cell, (0, 0)) && !steps.is_side(*cell))
                .collect()
        };
        let ours = cells(&|column| self.pane[column]);
        match ours.is_empty() && !self.buttons.is_empty() {
            // The buttons stand in a strip of their own color.
            true => cells(&|_| true),
            false => ours,
        }
    }
}

/// How far the nearest of them is that lie so, and not at the other side.
fn nearest(buttons: &[By], so: fn(By) -> isize) -> Option<usize> {
    let far = buttons.iter().map(|by| so(*by).unsigned_abs());
    far.filter(|by| *by > 0).min()
}

/// How far its row goes up from the place (`on` is -1) or down (1), in pixels:
/// to where a line or another ground runs along beside the button, or the
/// picture ends. `None`: that is far away.
fn reach(gray: &Gray, pane: &[bool], (x, y): (usize, usize), on: isize) -> Option<usize> {
    let is_in = |column: &usize| pane[*column];
    let left: Vec<_> = (0..x.saturating_sub(BUTTON / 2))
        .rev()
        .filter(is_in)
        .take(BESIDE)
        .collect();
    let right: Vec<_> = (x + BUTTON / 2..gray.width).filter(is_in).take(BESIDE).collect();
    let level = |line: usize, column: &usize| gray.levels[line * gray.width + column];
    // Each with the level that most of its pixels have beside the button.
    let ground = |side: Vec<usize>| {
        let mut many = [0; 256];
        for line in y.saturating_sub(LINE / 2)..(y + LINE / 2).min(gray.height) {
            side.iter()
                .for_each(|column| many[usize::from(level(line, column))] += 1);
        }
        let ground = (0..=u8::MAX).max_by_key(|level| many[usize::from(*level)]);
        (side, ground.unwrap_or_default())
    };
    let sides = [left, right].into_iter().filter(|side| side.len() >= BESIDE / 2);
    let sides: Vec<_> = sides.map(ground).collect();
    let ends = |by: &usize| {
        let line = y
            .checked_add_signed(on * *by as isize)
            .filter(|line| *line < gray.height);
        // Letters leave more of the ground free.
        line.is_none_or(|line| {
            let is_free = |ground: u8, column: &usize| level(line, column).abs_diff(ground) < A_LINE;
            let is_covered = |(side, ground): &(Vec<usize>, u8)| {
                5 * side.iter().filter(|column| is_free(*ground, column)).count() < side.len()
            };
            sides.iter().any(is_covered)
        })
    };
    (PART_OF_A_LINE / 2..HIGH).find(ends)
}

/// Which columns are in the pane of the place. Another one begins where the
/// ground is another over more than a row, and ends where it is the same again:
/// words can go on behind a photo. A thin line ends none, as between the
/// columns of a table.
fn pane(gray: &Gray, x: usize, y: usize) -> Vec<bool> {
    let mut is_in = vec![true; gray.width];
    // A window can end right above or below the place.
    let heights = [TALL / 6, TALL / 2, TALL - TALL / 6].map(|above| {
        let top = y.saturating_sub(above).min(gray.height - TALL);
        top..top + TALL
    });
    // So many tenths of the lines have another level there.
    let other = |a: usize, b: usize, lines: &Range<usize>| {
        let level = |x: usize, line: usize| gray.levels[line * gray.width + x];
        let is_other = |line: &usize| level(a, *line).abs_diff(level(b, *line)) >= GROUND;
        10 * lines.clone().filter(is_other).count() / TALL
    };
    // Pixels to each side of where it begins.
    let (near, far) = (3, 7);
    let mut walk = |columns: &mut dyn Iterator<Item = usize>, on: isize| {
        let mut beside: Option<(usize, Range<usize>)> = None;
        for column in columns {
            let next = |by: usize| column.wrapping_add_signed(on * by as isize);
            let before = |by: usize| column.wrapping_add_signed(-on * by as isize);
            let begins = |lines: &&Range<usize>| [near, far].iter().all(|by| other(before(*by), next(*by), lines) >= 9);
            beside = match beside {
                None => heights.iter().find(begins).map(|lines| (before(near), lines.clone())),
                Some((ground, lines)) if other(ground, column, &lines) < 1 => None,
                still => still,
            };
            is_in[column] = beside.is_none();
        }
    };
    walk(&mut (x.max(far)..gray.width - far), 1);
    walk(&mut (far..x.min(gray.width - far)).rev(), -1);
    is_in
}

//! Whether the row that somebody pointed at is still the one at that place. A
//! list goes on by itself, and the same button stands in each of its rows: only
//! what is written beside it tells one from the next.

mod bounds;
mod steps;
#[cfg(test)]
mod tests;

use std::ops::Range;

use self::bounds::Bounds;
use self::steps::{By, Steps, pixels};
use crate::{Area, Gray, VISIBLY};

/// How far a list goes on while a model answers, in pixels. No row is lower
/// than the first of them.
const GOES_ON: Range<isize> = 8..320;
/// Pixels that change without a reason. One digit in place of another is more.
const A_SPECK: usize = 2;
/// The cursor of a field is no wider, and higher than a letter, in pixels.
const CURSOR: (usize, usize) = (3, 8);
/// Cells of a clock or a mark. A name takes more.
const A_FEW: usize = 2;

/// Whether what was beside the button at this place is another by now: its list
/// went on. What a window, a film or an advert next to it shows does not count,
/// nor does that the row turns blue. `others`: more pictures from before, when
/// somebody pointed at the same place. What is another in one of them changes by
/// itself, and tells nothing. Of different screens, all is another.
pub fn is_another_row(before: &Gray, now: &Gray, at: (i64, i64), others: &[Gray]) -> bool {
    Row::between(before, now, at, others).is_none_or(|row| row.is_another())
}

struct Row {
    then: Steps,
    now: Steps,
    /// The column of the place, and its line.
    x: usize,
    y: usize,
    /// Where the same button stands once more, from here.
    buttons: Vec<By>,
    /// Two or three letters of it each: others stand there now, the same on
    /// another ground, or all is as it was.
    changed: Vec<Area>,
    turned: Vec<Area>,
    same: Vec<Area>,
    /// More of it changes by itself.
    is_restless: bool,
}

impl Row {
    fn between(before: &Gray, now: &Gray, at: (i64, i64), others: &[Gray]) -> Option<Row> {
        let is_as_large = |other: &&Gray| (other.width, other.height) == (before.width, before.height);
        if !is_as_large(&now) || !Bounds::fit(before) {
            return None;
        }
        let place = Area::within(at.0, at.1, 1, 1, before.width, before.height)?;
        let (then, steps) = (Steps::of(before), Steps::of(now));
        let bounds = Bounds::around(before, &then, (place.left, place.top));
        let mut words = bounds.cells(&then);
        // In place of a short name there can be a longer one.
        let mut come = bounds.cells(&steps);
        come.retain(|cell| (cell.top..cell.bottom).contains(&place.top) && !words.contains(cell));
        words.append(&mut come);
        words.retain(|cell| !is_cursor(before, now, *cell));
        let all = words.len();
        for other in others.iter().filter(is_as_large) {
            words.retain(|cell| differ(before, other, *cell).count() <= A_SPECK);
        }
        let is_restless = words.len() < all;
        let (changed, same): (Vec<_>, _) = words
            .into_iter()
            .partition(|cell| differ(before, now, *cell).count() > A_SPECK);
        let (turned, changed) = changed.into_iter().partition(|cell| {
            let is_ground = |n: &usize| then.levels[*n].max(steps.levels[*n]) == 0;
            let grounds = differ(before, now, *cell).filter(is_ground).count();
            2 * grounds > differ(before, now, *cell).count() && then.is_like(&steps, *cell, (0, 0))
        });
        Some(Row {
            then,
            now: steps,
            x: place.left,
            y: place.top,
            buttons: bounds.buttons,
            changed,
            turned,
            same,
            is_restless,
        })
    }

    /// Another row stands there now, or the same button with something else.
    fn is_another(&self) -> bool {
        if self.is_restless && !self.buttons.is_empty() && !self.is_known() {
            return true;
        }
        if self.changed.is_empty() && self.turned.is_empty() {
            return false;
        }
        let few = if self.buttons.is_empty() { A_FEW } else { 0 };
        let is_most = |is_there: &dyn Fn(&&Area) -> bool, few| {
            let count = |cells: &[Area]| cells.iter().filter(is_there).count();
            let changed = count(&self.changed);
            changed > few && changed > count(&self.same) + count(&self.turned)
        };
        // A page that stands still can be at the other side of the button, and the next
        // row of a list above it or below.
        let has_rows = !self.buttons.is_empty();
        let parts: [&dyn Fn(&&Area) -> bool; 5] = [
            &|cell| cell.left < self.x,
            &|cell| cell.left > self.x,
            &|cell| (cell.top..cell.bottom).contains(&self.y),
            &|cell| has_rows && cell.bottom <= self.y,
            &|cell| has_rows && cell.top > self.y,
        ];
        let went_on = |by| self.went(by) || self.may_have_gone(by);
        is_most(&|_| true, few)
            || parts.into_iter().any(|part| is_most(part, A_FEW))
            || match self.buttons.is_empty() {
                true => up_and_down(GOES_ON).any(went_on),
                // Then one of those is at the place now.
                false => self.buttons.iter().copied().any(went_on),
            }
    }

    /// A name of it, or as much, tells it from the other rows of its list.
    fn is_known(&self) -> bool {
        let is_its_own = |cell: &&Area| !self.buttons.iter().any(|by| self.then.is_like(&self.then, **cell, *by));
        let all = self.same.iter().chain(&self.changed).chain(&self.turned);
        all.filter(is_its_own).count() > A_FEW
    }

    /// Its list, so far.
    fn went(&self, by: By) -> bool {
        let went = self.stands_there(by);
        went >= A_FEW && 2 * went >= self.changed.len()
    }

    /// The rows of its list, so many pixels from one another, look the same but
    /// for a digit: there any change counts, in what each of them has.
    fn may_have_gone(&self, by: By) -> bool {
        // With no button to go by, that is where most is alike: letters that stand
        // between two pixels there look otherwise.
        let (few, share) = if self.buttons.is_empty() { (A_FEW, 3) } else { (1, 2) };
        let has_letters = |cell: &Area| self.then.has_letters(*cell, by);
        self.changed.iter().chain(&self.turned).any(has_letters) && {
            let alike = self.look_alike(by);
            alike >= few && share * alike >= self.same.len() + self.turned.len()
        }
    }

    /// How much of what did not change is also written so far from it.
    fn look_alike(&self, by: By) -> usize {
        let is_there = |cell: &&Area| self.then.is_like(&self.then, **cell, by);
        self.same.iter().chain(&self.turned).filter(is_there).count()
    }

    /// How much of what changed is written so far from it now and was not
    /// before, or is at the place now and was written so far from it.
    fn stands_there(&self, by: By) -> usize {
        let count = |from: &Steps, to: &Steps, by: By| {
            let went = |cell: &&Area| from.is_like(to, **cell, by) && !from.is_like(from, **cell, by);
            self.changed.iter().filter(went).count()
        };
        count(&self.then, &self.now, by).max(count(&self.now, &self.then, (-by.0, -by.1)))
    }
}

fn up_and_down(far: Range<isize>) -> impl Iterator<Item = By> {
    far.flat_map(|by| [(0, by), (0, -by)])
}

/// All that is another there is the cursor of a field. It comes and goes by itself.
fn is_cursor(before: &Gray, now: &Gray, cell: Area) -> bool {
    let (wide, high) = CURSOR;
    let columns = || differ(before, now, cell).map(|n| n % before.width);
    let (Some(first), Some(last)) = (columns().min(), columns().max()) else {
        return false;
    };
    // It can go on above the cell and below it.
    let is_there = |line: &usize| {
        let its = Area {
            left: first,
            top: *line,
            right: last + 1,
            bottom: line + 1,
        };
        differ(before, now, its).next().is_some()
    };
    let from = differ(before, now, cell).next().map_or(0, |n| n / before.width);
    let up = (0..from).rev().take_while(is_there).count();
    let down = (from..before.height).take_while(is_there).count();
    last - first < wide && up + down >= high
}

/// Which pixels of a cell can be seen to differ, each by its number.
fn differ(ours: &Gray, theirs: &Gray, cell: Area) -> impl Iterator<Item = usize> {
    let differs = |n: &usize| ours.levels[*n].abs_diff(theirs.levels[*n]) > VISIBLY;
    pixels(cell, ours.width).filter(differs)
}

//! What is at a place of a page of Chrome now. It says at once what it found the last time that
//! somebody asked, for as long as the place lies in that, and looks anew only then. So the
//! "Pay 40 €" of a dialog that had come over a "Next" was still "Next", and was pressed without a
//! question.

use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::backend::NoAnswer;

/// After so long it is asked whether it has looked, and each time so much later than before.
const ASKS_AFTER: Duration = Duration::from_millis(20);
const ASKS_WITHIN: Duration = Duration::from_millis(100);
/// A page that has not looked by then is busy. Many work in tasks of 100 to 250 ms, and look at one
/// place between two of them.
const LOOKS_WITHIN: Duration = Duration::from_millis(900);
/// So long it takes to look, where nothing shows whether it does.
const LOOKS: Duration = Duration::from_millis(60);
/// So many pixels from a button begins what is beside it.
const BESIDE: i32 = 3;

/// A page that says what it found the last time. Its places and areas are those of the screen.
pub trait Page {
    type Part;

    fn at(&mut self, place: [i32; 2]) -> Option<Self::Part>;

    fn area(&mut self, part: &Self::Part) -> Option<[i32; 4]>;

    fn is_same(&mut self, one: &Self::Part, other: &Self::Part) -> bool;

    /// It is something to press itself, or on one: a button, a link, a field.
    fn is_pressed(&mut self, part: &Self::Part) -> bool;

    /// Its program was seen to look anew, `now` or before. One that never was may say at once what
    /// is there.
    fn has_looked(&mut self, now: bool) -> bool;
}

/// What it finds there now. `said`: what it has just said of that place. `shown`: where the page is
/// on the screen.
///
/// It is asked about a place beside that one, too. Once it has looked there, it says of the first
/// place what is around both, and only what it says after that is new: before, it may also be a
/// guess. An error: it does not look, or nobody can tell whether it has.
///
/// What is around both is no answer, unless it is something to press itself: then a larger button has
/// come there. It waits twice as long for what may be in it as it took until the page had looked.
pub fn newest<P: Page>(page: &mut P, shown: [i32; 4], place: [i32; 2], said: &P::Part) -> Result<P::Part, NoAnswer> {
    let sides = beside(page, shown, place, said);
    if sides.is_empty() {
        sleep(LOOKS);
        return page.at(place).ok_or(NoAnswer);
    }
    let begun = Instant::now();
    let mut turns = sides.iter().cycle();
    // Once it has looked: since when a larger button counts.
    let mut counts_from: Option<Instant> = None;
    let mut pause = ASKS_AFTER;
    loop {
        sleep(pause);
        pause = (pause + ASKS_AFTER).min(ASKS_WITHIN);
        if let Some(now) = page.at(place) {
            let area = page.area(&now).unwrap_or_default();
            let is_around = sides.iter().any(|side| is_in(*side, area));
            match counts_from {
                Some(_) if !is_around => return Ok(now),
                Some(from) if Instant::now() >= from && page.is_pressed(&now) => return Ok(now),
                None if is_around => {
                    page.has_looked(true);
                    counts_from = Some(Instant::now() + LOOKS.max(begun.elapsed() * 2));
                    pause = ASKS_AFTER;
                }
                _ => {}
            }
        }
        if begun.elapsed() >= LOOKS_WITHIN {
            return match counts_from.is_some() || page.has_looked(false) {
                true => Err(NoAnswer),
                false => page.at(place).ok_or(NoAnswer),
            };
        }
        if let Some(side) = turns.next().filter(|_| counts_from.is_none()) {
            page.at(*side);
        }
    }
}

/// The places beside it where the page has something that is around both.
fn beside<P: Page>(page: &mut P, shown: [i32; 4], [x, y]: [i32; 2], said: &P::Part) -> Vec<[i32; 2]> {
    let Some([left, top, w, h]) = page.area(said) else {
        return vec![];
    };
    let sides = [
        [x, top - BESIDE],
        [x, top + h + BESIDE],
        [left - BESIDE, y],
        [left + w + BESIDE, y],
    ];
    let mut is_around_both = |side: &[i32; 2]| {
        let Some(around) = page.at(*side) else {
            return false;
        };
        let area = page.area(&around).unwrap_or_default();
        is_in([x, y], area) && is_in(*side, area) && !page.is_same(&around, said)
    };
    let shown = sides.into_iter().filter(|side| is_in(*side, shown));
    shown.filter(|side| is_around_both(side)).collect()
}

fn is_in([x, y]: [i32; 2], [left, top, w, h]: [i32; 4]) -> bool {
    (left..left.saturating_add(w)).contains(&x) && (top..top.saturating_add(h)).contains(&y)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    type Part = (&'static str, [i32; 4]);

    const SCREEN: [i32; 4] = [0, 0, 800, 600];
    const PLACE: [i32; 2] = [200, 130];
    const PAGE: Part = ("page", SCREEN);
    const NEXT: Part = ("Next", [100, 100, 200, 60]);
    const DIALOG: Part = ("dialog", [0, 0, 600, 400]);
    const PAY: Part = ("Pay 40 €", [100, 100, 200, 60]);
    const HELP: Part = ("Help", [700, 500, 50, 50]);

    /// What Chrome shows, the last one on top, what it found the last time, and what it guesses of
    /// any other place.
    struct Chrome {
        parts: Vec<Part>,
        found: Part,
        guess: Option<Part>,
        has_looked: bool,
        /// Where it still has to look, when it does next, and how long after the last time.
        asked: VecDeque<[i32; 2]>,
        looks_at: Instant,
        takes: Duration,
    }

    impl Chrome {
        fn new(parts: &[Part], found: Part) -> Chrome {
            Chrome {
                parts: parts.to_vec(),
                found,
                guess: None,
                has_looked: true,
                asked: VecDeque::new(),
                looks_at: Instant::now(),
                takes: Duration::from_millis(3),
            }
        }

        fn shows(&self, place: [i32; 2]) -> Option<Part> {
            self.parts.iter().rev().find(|(_, area)| is_in(place, *area)).copied()
        }

        fn newest(&mut self) -> Result<&'static str, NoAnswer> {
            let said = self.at(PLACE).unwrap();
            newest(self, SCREEN, PLACE, &said).map(|(name, _)| name)
        }
    }

    impl Page for Chrome {
        type Part = Part;

        fn at(&mut self, place: [i32; 2]) -> Option<Part> {
            let now = Instant::now();
            while !self.asked.is_empty() && self.looks_at <= now {
                let next = self.asked.pop_front().unwrap();
                self.found = self.shows(next).unwrap();
                self.looks_at += self.takes;
            }
            if self.asked.is_empty() {
                self.looks_at = self.looks_at.max(now + self.takes);
            }
            self.asked.push_back(place);
            if is_in(place, self.found.1) {
                return Some(self.found);
            }
            self.guess
                .filter(|(_, area)| is_in(place, *area))
                .or_else(|| self.shows(place))
        }

        fn area(&mut self, part: &Part) -> Option<[i32; 4]> {
            Some(part.1)
        }

        fn is_same(&mut self, one: &Part, other: &Part) -> bool {
            one == other
        }

        fn is_pressed(&mut self, part: &Part) -> bool {
            !["page", "dialog", "row"].contains(&part.0)
        }

        fn has_looked(&mut self, now: bool) -> bool {
            self.has_looked |= now;
            self.has_looked
        }
    }

    #[test]
    fn what_has_come_over_the_button_that_was_pressed_last_is_told() {
        let (row, pays) = (("row", SCREEN), ("Pay 40 €", SCREEN));
        for (parts, found, is_there) in [
            (&[PAGE, NEXT, DIALOG, PAY][..], NEXT, "Pay 40 €"),
            (&[PAGE, NEXT], NEXT, "Next"),
            // An empty place was pressed last, and all of it lies in the page.
            (&[PAGE, PAY], PAGE, "Pay 40 €"),
            // Nothing is free beside it.
            (&[row, pays], row, "Pay 40 €"),
        ] {
            let mut chrome = Chrome::new(parts, found);
            assert_eq!(chrome.at(PLACE), Some(found), "it says what it found the last time");
            assert_eq!(chrome.newest(), Ok(is_there), "{parts:?}");
        }
    }

    /// Some pages work in one task after another, and look at one place between two of them: then it
    /// says for a while that the dialog is there, and not yet what is in it.
    #[test]
    fn what_is_around_both_is_no_answer() {
        for takes in [30, 100] {
            let mut chrome = Chrome::new(&[PAGE, NEXT, DIALOG, PAY], NEXT);
            chrome.takes = Duration::from_millis(takes);
            assert_eq!(chrome.newest(), Ok("Pay 40 €"), "{takes} ms");
        }
        let mut chrome = Chrome::new(&[PAGE, NEXT, DIALOG, PAY], NEXT);
        chrome.takes = Duration::from_millis(400);
        assert_eq!(chrome.newest(), Err(NoAnswer));
        // The button has gone, and nothing has come in its place.
        let mut chrome = Chrome::new(&[PAGE, NEXT, DIALOG], NEXT);
        assert_eq!(chrome.newest(), Err(NoAnswer));
        assert_eq!(chrome.newest(), Ok("dialog"));
    }

    /// Its place and those beside the old one are all in it.
    #[test]
    fn a_larger_button_that_has_come_is_told_at_once() {
        let pay = ("Pay 40 €", [50, 80, 300, 100]);
        for takes in [3, 30] {
            let mut chrome = Chrome::new(&[PAGE, NEXT, DIALOG, pay], NEXT);
            chrome.takes = Duration::from_millis(takes);
            assert_eq!(chrome.newest(), Ok("Pay 40 €"), "{takes} ms");
        }
        // One may be in another.
        let card = ("The card", [0, 0, 600, 400]);
        for takes in [3, 30] {
            let mut chrome = Chrome::new(&[PAGE, NEXT, card, PAY], NEXT);
            chrome.takes = Duration::from_millis(takes);
            assert_eq!(chrome.newest(), Ok("Pay 40 €"), "{takes} ms, in a card");
        }
    }

    /// Its guess knows nothing of what lies over what.
    #[test]
    fn what_it_guesses_of_a_place_does_not_count() {
        let mut chrome = Chrome::new(&[PAGE, NEXT, DIALOG, PAY, HELP], HELP);
        chrome.guess = Some(NEXT);
        assert_eq!(chrome.at(PLACE), Some(NEXT));
        assert_eq!(chrome.newest(), Ok("Pay 40 €"));
    }

    #[test]
    fn a_page_that_is_busy_gives_no_answer_until_it_has_looked() {
        let mut chrome = Chrome::new(&[PAGE, NEXT, DIALOG, PAY], NEXT);
        chrome.looks_at = Instant::now() + LOOKS_WITHIN + LOOKS_WITHIN / 2;
        assert_eq!(chrome.newest(), Err(NoAnswer));
        sleep(LOOKS_WITHIN);
        assert_eq!(chrome.newest(), Ok("Pay 40 €"));
    }

    /// One whose answers are always new never shows that it looks.
    #[test]
    fn one_that_was_never_seen_to_look_is_believed() {
        let mut chrome = Chrome::new(&[PAGE, NEXT], NEXT);
        chrome.has_looked = false;
        chrome.looks_at = Instant::now() + LOOKS_WITHIN * 2;
        assert_eq!(chrome.newest(), Ok("Next"));
        assert!(!chrome.has_looked);
        sleep(LOOKS_WITHIN * 2);
        assert_eq!(chrome.newest(), Ok("Next"));
        assert!(chrome.has_looked, "it was seen now");
    }
}

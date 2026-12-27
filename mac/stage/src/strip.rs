//! The strip at the top of a display: what the agent is at in a long request, how
//! far it is with all of it, and for a moment what became of the step before. The
//! list of all steps hangs from it.

use std::borrow::Cow;
use std::time::{Duration, Instant};

use crate::life::Life;
use crate::list::{List, Part, Sign};

/// How long one sees what became of a step, before the next one takes its place.
/// What nobody did has a reason to be read.
const DONE: Duration = Duration::from_millis(700);
const SKIPPED: Duration = Duration::from_millis(1700);
const FAILED: Duration = Duration::from_millis(2100);

/// A long request as one sees it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Large<'a> {
    /// The bar.
    pub strip: Strip<'a>,
    /// All of its steps, also while nobody sees them: who does not see the screen hears them.
    pub list: List<'a>,
    /// In a few words, what all of it is about. Empty: nobody has said it.
    pub title: &'a str,
    /// They have to agree to all of it before any of it is done.
    pub is_asked_about: bool,
    /// How much of the list is out from under the bar, from 0 to 1.
    pub unfolded: f64,
    /// It stays out until they fold it.
    pub is_kept: bool,
    /// When it opens or folds by itself. While it moves: now.
    pub changes: Option<Instant>,
}

/// How it is as a whole, which its colour says from afar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Works,
    /// A step is done, or all of them are.
    Done,
    /// It waits for a yes, or for an answer.
    Waits,
    Failed,
    /// They have stopped it.
    Stopped,
}

/// As it is now.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Strip<'a> {
    pub says: Cow<'a, str>,
    /// In the ring before the words.
    pub sign: Sign,
    pub state: State,
    /// These are the words of a step that is done just now.
    pub is_crossed_off: bool,
    /// Since when it says that.
    pub since: Instant,
    /// Which step it is at, of how many.
    pub count: Option<String>,
    /// One for each step, in their order.
    pub pieces: Vec<Piece>,
    /// When it says something else by itself.
    pub changes: Option<Instant>,
    pub life: Life,
    /// Most of its steps are read from the right, and so is all of it, as the list is.
    pub is_from_right: bool,
}

/// Of all that says how far it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Piece {
    pub part: Part,
    /// How far it was before, and until when.
    pub was: Option<(Part, Instant)>,
}

/// The steps that ended last, which one sees for a moment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ending {
    /// Their places: more than one when they came right after each other.
    pub steps: Vec<usize>,
    pub since: Instant,
    pub last: Instant,
}

impl Ending {
    /// More have ended, and maybe this one is not over yet. `is_done`: one that is
    /// not has its own time.
    pub fn go_on(
        before: Option<Ending>,
        mut steps: Vec<usize>,
        is_done: impl Fn(usize) -> bool,
        now: Instant,
    ) -> Ending {
        let before = before.filter(|before| now < before.last + DONE);
        match before.filter(|before| before.steps.iter().chain(&steps).all(|step| is_done(*step))) {
            Some(mut before) => {
                before.steps.append(&mut steps);
                Ending { last: now, ..before }
            }
            None => Ending {
                steps,
                since: now,
                last: now,
            },
        }
    }

    /// `undone`: how the only one of them ended, when nobody did it.
    pub fn until(&self, undone: Option<Part>) -> Instant {
        self.last
            + match undone {
                Some(Part::Skipped) => SKIPPED,
                Some(Part::Failed) => FAILED,
                _ => DONE,
            }
    }
}

/// A reason stands alone there.
pub(crate) fn capital(why: &str) -> String {
    let mut letters = why.chars();
    let first = letters.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(letters).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn those_that_end_right_after_each_other_are_told_together() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let done = |_: usize| true;
        let first = Ending::go_on(None, vec![5], done, at(0));
        let second = Ending::go_on(Some(first.clone()), vec![6], done, at(400));
        assert_eq!(
            (second.steps.as_slice(), second.since, second.last),
            (&[5, 6][..], at(0), at(400))
        );
        let later = Ending::go_on(Some(second.clone()), vec![7], done, at(1100));
        assert_eq!(later.steps, [7], "the ones before are gone by then");
        let failed = Ending::go_on(Some(second), vec![7], |step| step != 7, at(500));
        assert_eq!((failed.steps, failed.since), (vec![7], at(500)), "one has to read why");
        assert_eq!(first.until(Some(Part::Skipped)), at(1700));
    }

    #[test]
    fn a_reason_begins_as_a_sentence() {
        assert_eq!(
            ["ya estaba apagado", "él ya lo hizo", ""].map(capital),
            ["Ya estaba apagado", "Él ya lo hizo", ""]
        );
    }
}

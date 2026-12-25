//! The strip at the top of a display: what the agent is at in a long request, how
//! far it is with all of it, and for a moment what became of the step before.

use std::borrow::Cow;
use std::time::{Duration, Instant};

use crate::life::{Life, ease_out, share};
use crate::list::{Part, Sign};

/// How long one sees what became of a step, before the next one takes its place.
/// What nobody did has a reason to be read.
const DONE: Duration = Duration::from_millis(700);
const SKIPPED: Duration = Duration::from_millis(1700);
const FAILED: Duration = Duration::from_millis(2100);
/// How long the whole list takes to come out from under it, and to go back.
const OPENS: Duration = Duration::from_millis(240);
const FOLDS: Duration = Duration::from_millis(220);

/// How it is as a whole, which its colour says from afar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Works,
    /// A step is done, or all of them are.
    Done,
    /// It waits for a yes.
    Waits,
    Failed,
    /// They have stopped it.
    Stopped,
}

/// As it is now.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Strip<'a> {
    pub says: Cow<'a, str>,
    /// Before the words. `None`: they are the title of the list that is open.
    pub sign: Option<Sign>,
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
}

/// Of the row that says how far all of it is.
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

/// How much of the whole list is out from under it, from 0 to 1, since it was
/// opened or folded.
pub(crate) fn unfolded(is_open: bool, since: Instant, now: Instant) -> f64 {
    match is_open {
        true => ease_out(share(since, OPENS, now)),
        false => 1.0 - ease_out(share(since, FOLDS, now)),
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

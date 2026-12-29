//! What a hand and the list have to say to each other.

use std::time::Duration;

use dardo_gate::Looked;
use dardo_kernel::Sentence;
use dardo_lines::LineId;
use dardo_undo::Taken;
use futures_util::future::{LocalBoxFuture, ready};

use crate::entry::{Hand, Hold, Id, What};
use crate::quest::{Finding, Quest};

/// The list, as a hand sees it.
pub trait Work {
    /// All that this hand may do now, in the order in which to do it. From then on
    /// it has them. Dropping the answer takes nothing.
    fn next(&self, hand: Hand) -> LocalBoxFuture<'_, Vec<Given>>;

    /// What becomes of one that the hand has, or of which it holds a line that
    /// `Waits`.
    fn news(&self, id: Id) -> LocalBoxFuture<'_, Turn>;

    /// A line of it goes to the app. It is under way until the list hears that it `did`.
    fn runs(&self, _: Id, _: LineId) {}

    /// A line of it has ended, whatever came of that.
    fn did(&self, id: Id, did: Did);

    /// The hand has it no longer.
    fn ends(&self, id: Id, how: Ended);

    /// Whether what cannot be taken back may go out for it.
    fn has_finished(&self, id: Id) -> bool;

    /// Words of theirs were lost since they asked for it, so what cannot be taken back goes
    /// out only with a yes.
    fn is_in_doubt(&self, _: Id) -> bool {
        false
    }

    /// They said yes to a line of it.
    fn is_sure(&self, _: Id) {}

    /// Whether they looked for a word while they said it. Then what goes out waits until [they stay
    /// silent](Work::stay_silent).
    fn looked_for_a_word(&self, _: Id) -> Looked {
        Looked::Never
    }

    /// How long ago they finished saying it. `None`: they never said it, but typed it.
    fn said_ago(&self, _: Id) -> Option<Duration> {
        None
    }

    /// Ends when they have been silent for this `time`. False: they talk again before that.
    fn stay_silent(&self, _time: Duration) -> LocalBoxFuture<'_, bool> {
        Box::pin(ready(true))
    }

    /// The number of the order that it belongs to. 0: nobody knows that entry.
    fn order(&self, id: Id) -> u32;

    /// The lines that ran for it until now, in their order. The last one may still be under way.
    fn ran(&self, _: Id) -> Vec<LineId> {
        vec![]
    }

    /// Whether that text is to go out: its sending is on the list, and still open.
    fn goes_out(&self, _: Id) -> bool {
        false
    }
}

/// What a hand is given to do.
#[derive(Debug, Clone, PartialEq)]
pub struct Given {
    pub id: Id,
    pub what: What,
    /// All that they said in this order, word for word. Only this counts as what
    /// they asked for: the words of the step are not theirs.
    pub said: Vec<Sentence>,
    /// The numbers of those that it comes from. One of an order before can be among them: then
    /// that stands in front of the others.
    pub from: Vec<u64>,
    /// They named it, so it comes to the front. What they did not name happens
    /// behind their windows.
    pub is_named: bool,
    pub found: Vec<(Quest, Finding)>,
    /// Of what it reads there they took these back, and never said so.
    pub not_wanted: Vec<What>,
    /// When there are any: put these back in this order, and do nothing else.
    pub undoes: Vec<LineId>,
}

/// What becomes of an entry that a hand has. After the first two an Operator
/// stops, says that it gives it back and asks for the next one. The writer goes on
/// with the text as it is now.
#[derive(Debug, Clone, PartialEq)]
pub enum Turn {
    /// It is this now.
    Changes(What),
    TakenBack,
    /// They have finished, so what waited for that may go out.
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Did {
    pub line: LineId,
    /// What it was done in, if anybody knows.
    pub on: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// With words for them that they have not seen yet, or none.
    Done(String),
    /// The same.
    Failed(String),
    /// They were asked this.
    Asks(String),
    /// It is written, and may go out only when they have finished.
    Wrote(String),
    /// The rest of it has to wait until they have finished. The hand may hold the
    /// line that goes out then: it hears more of it until the entry is given out
    /// again.
    Waits(Hold),
    /// It is not done, and somebody may take it again. When the writer says so, an
    /// Operator does it.
    GivesBack,
    Undone(Vec<Taken>),
}

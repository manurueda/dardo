//! What somebody wants done.

use std::rc::Rc;

use dardo_gate::AskedFor;
use dardo_protocol::Origin;
use dardo_protocol::brain::Point;

use crate::session::asked::{Cause, Open};
use crate::session::repeating::OneYes;
use crate::session::trace::Trace;

/// What somebody wants done.
pub struct Wanted {
    pub what: What,
    /// Where the user pointed when they said it.
    pub pointer: Option<Point>,
    /// What the user asked for, when the words of the task are not theirs.
    pub asked: Option<AskedFor>,
    /// They pressed a button under what did not work: all that is known of that request.
    pub cause: Option<Cause>,
    /// The order of theirs that it is for.
    pub trace: Trace,
    /// What the model has to know of how it came about.
    pub hint: Option<String>,
    /// What was done for it already and did not work, for the model.
    pub tried: Option<String>,
    /// It was done, and since then an app asks something: what the model hears of
    /// that, which goes on with it.
    pub asks: Option<String>,
    /// It goes on with a request of theirs, and this may be paid already. `None`: it is a new one.
    pub open: Option<Open>,
    /// Its words only say to go on with a list, and are for no button of that name.
    pub goes_on: bool,
    /// It is one turn of what goes on by itself.
    pub one_yes: Option<Rc<OneYes>>,
    /// Nobody asks for it now: its time has come, or it goes on behind something else.
    pub by_itself: bool,
}

pub enum What {
    New {
        title: String,
        origin: Origin,
    },
    /// A task of the list, once more.
    Again(u64),
}

impl Wanted {
    pub fn new(title: impl Into<String>, origin: Origin) -> Wanted {
        let title = title.into();
        Wanted::only(What::New { title, origin })
    }

    pub fn again(task: u64) -> Wanted {
        Wanted::only(What::Again(task))
    }

    fn only(what: What) -> Wanted {
        Wanted {
            what,
            pointer: None,
            asked: None,
            cause: None,
            hint: None,
            trace: Trace::default(),
            tried: None,
            asks: None,
            open: None,
            goes_on: false,
            one_yes: None,
            by_itself: false,
        }
    }
}

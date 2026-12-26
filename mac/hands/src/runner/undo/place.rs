//! How far down somebody is in what scrolls.

use dardo_system::{Handle, Point, Process};
use dardo_undo::{Look, Stays};

use super::{OnMac, One, Same, State};

#[derive(Clone)]
pub enum At {
    /// What its bar says, from 0 to 1.
    Bar(f64),
    /// In a page there is no bar. The element in the middle of what is seen of it, and
    /// how high on the screen that is.
    Middle { what: Same, y: f64 },
}

impl PartialEq for At {
    fn eq(&self, _other: &At) -> bool {
        false
    }
}

impl OnMac<'_> {
    /// What scrolls at that place of an app. `None`: nothing does, or nobody can say.
    pub(super) fn scrolls_at(&self, _app: Process, _at: Point) -> Option<One> {
        None
    }

    pub(super) fn place_in(&mut self, _what: &Handle) -> Look<State> {
        Look::Silent
    }

    /// The same can be seen of it again.
    pub(super) fn scrolls_back(&mut self, _app: Process, _what: &Handle, _at: &At) -> Result<(), Stays> {
        Err(Stays::Unseen)
    }
}

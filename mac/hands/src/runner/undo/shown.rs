//! What an app shows: its front window, and the tab that is on in it.

use dardo_system::Process;
use dardo_undo::{Look, Stays};

use super::{OnMac, Same, State};

#[derive(Clone)]
pub struct Showing {
    /// Of its front window, as the Mac counts them. With the tabs of macOS each tab
    /// has a window of its own, and only the one that is on is there: it has the same
    /// number when it is there again. `None`: nobody can tell which window it is.
    pub number: Option<u32>,
    pub window: Same,
    pub name: String,
    /// `None`: it names no tabs.
    pub tab: Option<TabOn>,
}

#[derive(Clone)]
pub struct TabOn {
    pub button: Same,
    pub name: String,
    /// So many are before it in its bar, which has `of` in all.
    pub nth: usize,
    pub of: usize,
}

impl PartialEq for Showing {
    fn eq(&self, _other: &Showing) -> bool {
        false
    }
}

impl OnMac<'_> {
    pub(super) fn shown_by(&mut self, _app: Process) -> Look<State> {
        Look::Silent
    }

    /// That app shows this again.
    pub(super) fn shows_again(&mut self, _app: Process, _before: &Showing) -> Result<(), Stays> {
        Err(Stays::Unseen)
    }
}

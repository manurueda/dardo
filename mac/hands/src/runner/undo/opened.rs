//! What came up with a line: an app, a window, a tab. It closes again.

use dardo_system::Process;
use dardo_undo::{Look, Stays};

use super::{OnMac, One, Same, State};

/// What there was before a line that may open something.
pub struct Had {
    /// The apps that ran.
    running: Vec<Process>,
    /// The numbers of all windows on this Mac, also of those that nobody sees. One that
    /// comes back has the number that it had.
    windows: Vec<u32>,
    /// Of each app that may open it, such as every browser: the number of its front
    /// window, and the tabs in that.
    fronts: Vec<(Process, u32, Vec<Same>)>,
}

impl OnMac<'_> {
    /// Before the line. `apps`: those that run and may be the one that opens it.
    pub(super) fn had(&mut self, _apps: &[Process]) -> Had {
        Had {
            running: vec![],
            windows: vec![],
            fronts: vec![],
        }
    }

    /// What has come up in that app since then: only one thing for a line. `known`: what
    /// came up for others.
    pub(super) fn came_up_in(&mut self, _app: Process, _had: &Had, _known: &[One]) -> Option<One> {
        None
    }

    pub(super) fn app_that_came(&self, _app: Process) -> Look<State> {
        Look::Silent
    }

    pub(super) fn window_that_came(&self, _app: Process, _number: u32, _window: &Same) -> Look<State> {
        Look::Silent
    }

    pub(super) fn tab_that_came(&self, _app: Process, _window: &Same, _tab: &Same) -> Look<State> {
        Look::Silent
    }

    /// The app ends, as when the user chooses Quit.
    pub(super) fn ends(&mut self, _app: Process) -> Result<(), Stays> {
        Err(Stays::Unseen)
    }

    pub(super) fn closes_the_window(&mut self, _app: Process, _number: u32, _window: &Same) -> Result<(), Stays> {
        Err(Stays::Unseen)
    }

    pub(super) fn closes_the_tab(&mut self, _app: Process, _window: &Same, _tab: &Same) -> Result<(), Stays> {
        Err(Stays::Unseen)
    }
}

//! Which app is in front, and which element of an app has its keys.

use dardo_system::{Handle, Process};
use dardo_undo::{Look, Stays};

use super::{OnMac, State};

impl OnMac<'_> {
    pub(super) fn app_in_front(&self) -> Look<State> {
        Look::Silent
    }

    /// That one is in front again.
    pub(super) fn brings(&mut self, _app: Process) -> Result<(), Stays> {
        Err(Stays::Unseen)
    }

    pub(super) fn has_the_keys(&self, _app: Process) -> Look<State> {
        Look::Silent
    }

    /// The keys of that app go to this element again.
    pub(super) fn gives_the_keys(&mut self, _app: Process, _element: &Handle) -> Result<(), Stays> {
        Err(Stays::Unseen)
    }
}

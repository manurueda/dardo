//! The page that a tab of a browser shows.

use dardo_system::Process;
use dardo_undo::{Look, Stays};

use super::{OnMac, Same, State};

/// Two are the same when they are of one page, however they are written.
#[derive(Clone)]
pub struct Address(pub String);

impl PartialEq for Address {
    fn eq(&self, _other: &Address) -> bool {
        false
    }
}

impl OnMac<'_> {
    pub(super) fn page_in(&mut self, _app: Process, _window: &Same, _tab: Option<&Same>) -> Look<State> {
        Look::Silent
    }

    /// That tab has the page at this address again.
    pub(super) fn goes_back(
        &mut self,
        _app: Process,
        _window: &Same,
        _tab: Option<&Same>,
        _address: &Address,
    ) -> Result<(), Stays> {
        Err(Stays::Unseen)
    }
}

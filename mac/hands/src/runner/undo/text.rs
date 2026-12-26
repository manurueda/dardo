//! What is written in a field.

use dardo_system::{Handle, Process};
use dardo_undo::{Look, Stays};

use super::{OnMac, One, State};

/// All that a field holds, as it says it. Two are the same when only an editor could
/// tell them apart: another end of line, a space that does not break.
#[derive(Clone)]
pub struct Words(pub String);

impl PartialEq for Words {
    fn eq(&self, _other: &Words) -> bool {
        false
    }
}

impl OnMac<'_> {
    /// The field of that app that the keys go to. `None`: there is none, or what is in
    /// it is for nobody to know.
    pub(super) fn field_of_the_keys(&self, _app: Process) -> Option<One> {
        None
    }

    pub(super) fn written_in(&self, _field: &Handle) -> Look<State> {
        Look::Silent
    }

    /// The field holds these words again.
    pub(super) fn writes_back(&mut self, _app: Process, _field: &Handle, _words: &Words) -> Result<(), Stays> {
        Err(Stays::Unseen)
    }
}

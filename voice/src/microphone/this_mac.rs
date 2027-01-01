//! Opens a microphone of this Mac.

use std::sync::Arc;

use tokio::sync::mpsc::UnboundedReceiver;

use super::{Heard, Lost, Microphone, PATIENCE, listen};
use crate::inputs::{CoreAudio, inputs};
use crate::mouth::Mouth;

impl Microphone {
    /// Whether there is one, or why nobody can hear. None is opened for it.
    pub fn is_there() -> Result<(), Lost> {
        (!inputs().is_empty()).then_some(()).ok_or(Lost::NoMicrophone)
    }

    /// `input`: the `id` of one of [`inputs`](crate::inputs). While that one
    /// is not there, it is the one that the Mac uses.
    ///
    /// Nothing waits for the device: what goes wrong is [`Heard::Lost`].
    /// Without the permission macOS gives silence. What `mouth` says meanwhile it never hears.
    pub fn open(input: Option<&str>, mouth: Arc<Mouth>) -> (Microphone, UnboundedReceiver<Heard>) {
        listen(CoreAudio, input, PATIENCE, mouth)
    }
}

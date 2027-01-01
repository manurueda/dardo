//! Opens a microphone of any other system.

use std::sync::Arc;

use tokio::sync::mpsc::UnboundedReceiver;

use super::{Heard, Lost, Microphone, PATIENCE, listen};
use crate::inputs::{self, Here};
use crate::mouth::Mouth;

impl Microphone {
    /// Whether there is one, or why nobody can hear. None is opened for it.
    pub fn is_there() -> Result<(), Lost> {
        inputs::is_there()
    }

    /// `input`: which one, by the name that the system has for it. While that one is not
    /// there, and for `None`, it is the one that the system uses.
    ///
    /// Nothing waits for the device: what goes wrong is [`Heard::Lost`]. What `mouth` says
    /// meanwhile it never hears.
    pub fn open(input: Option<&str>, mouth: Arc<Mouth>) -> (Microphone, UnboundedReceiver<Heard>) {
        listen(Here, input, PATIENCE, mouth)
    }
}

#[cfg(all(test, not(windows), not(feature = "pipewire")))]
mod tests {
    use super::*;

    #[test]
    fn without_a_way_to_hear_it_says_so() {
        let (_microphone, mut heard) = Microphone::open(None, Arc::default());
        assert!(matches!(heard.blocking_recv(), Some(Heard::Lost(Lost::Shut(why))) if why.contains("built without")));
        assert_eq!(heard.blocking_recv(), None);
        assert!(matches!(Microphone::is_there(), Err(Lost::Shut(_))));
    }
}

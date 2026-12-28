//! Where nobody can tell who else uses a microphone: as far as Dardo knows, nobody does.

use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::whom::Whom;

/// They are followed for as long as this lives.
pub struct Others {
    _told: UnboundedSender<Vec<Whom>>,
}

impl Others {
    /// Whom the user talks to: at once, and each time that they are others.
    pub fn watch() -> (Others, UnboundedReceiver<Vec<Whom>>) {
        let (told, them) = unbounded_channel();
        let _ = told.send(vec![]);
        (Others { _told: told }, them)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_told_at_once_and_no_end() {
        let (others, mut them) = Others::watch();
        assert_eq!(them.try_recv(), Ok(vec![]));
        assert!(them.try_recv().is_err() && !them.is_closed());
        drop(others);
        assert_eq!(them.blocking_recv(), None);
    }
}

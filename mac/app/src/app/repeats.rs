//! What goes on by itself for the user: the brain says it, and they change it in the menu bar.

use dardo_protocol::brain::{Repeat, RepeatChange, RepeatFound};
use dardo_stage::plain;

use super::App;
use crate::show::now;

impl App {
    pub(super) fn repeats(&mut self, mut all: Vec<Repeat>) {
        all.sort_by(|one, other| one.next.total_cmp(&other.next));
        self.view.repeats = all.into();
    }

    /// Nobody asked for it just now, so they hear it in Live too: the model of that knows nothing of it.
    pub(super) fn found(&mut self, found: &RepeatFound) {
        self.show.stage.say(&found.what, now());
        if self.view.settings.speaks {
            self.read_aloud(&plain(&found.what));
        }
    }

    pub(super) fn change_repeat(&self, change: &RepeatChange) {
        if let Some(open) = &self.open {
            open.session.change_repeat(change);
        }
    }
}

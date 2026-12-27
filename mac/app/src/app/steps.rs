//! All the steps of what it is doing, when they ask for them.

use super::App;
use crate::show::now;

impl App {
    /// They come out under their bar and stay until they are put away, or they go back. Whoever works goes on.
    pub(super) fn show_steps(&mut self, is_open: bool) {
        let stage = &mut self.show.stage;
        if stage.unfold(is_open, now()) || !is_open {
            return;
        }
        let none = self.tongue.texts().list.no_steps;
        stage.say(none, now());
        self.reads(none);
    }
}

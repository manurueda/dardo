//! Why a line waits until the user has finished talking, though it could go back: the reasons that only the app sees.

mod script;

use std::time::{Duration, Instant};

use self::script::is_script;
use super::Runner;
use super::send::LOOK;
use crate::brake::Ticket;
use crate::places::Place;
use crate::workspace::Opening;

/// Whoever has pressed nothing for so long is not typing any more.
pub(super) const QUIET: Duration = Duration::from_millis(1500);

#[allow(dead_code, reason = "no line begins yet while they talk")]
impl Runner {
    /// Whether they may be typing or dragging. If another window came to the front then, their next keys would land
    /// there: the rest of a password, in a chat. It waits until their hands are quiet, if that comes within [`QUIET`].
    pub(super) fn hands_are_busy(&self, ticket: &Ticket) -> bool {
        let asked = Instant::now();
        loop {
            // While a password field has the keys, macOS tells no tap of them.
            let is_heard = self.touched.is_heard() && !self.desk.types_in_secret();
            let last = self.touched.last();
            // After whatever they press or let go of from now on, they are not quiet in time.
            let go_on = self.touched.holds_a_button() || last.is_some_and(|last| last > asked);
            if !is_heard || go_on {
                return true;
            }
            let left = last.map_or(Duration::ZERO, |last| QUIET.saturating_sub(last.elapsed()));
            if !ticket.rest(left.min(LOOK)) {
                return true;
            }
            if left.is_zero() {
                return false;
            }
        }
    }

    /// Whether it does something as soon as it opens, which nobody can take back.
    pub(super) fn acts_by_itself(&self, opening: &Opening) -> bool {
        match opening {
            Opening::Place(Place::App(app)) => is_script(app),
            // What would run something by its path is refused before.
            Opening::Place(Place::Folder(_) | Place::File(_) | Place::Program(_)) => false,
            Opening::Place(Place::Page(_) | Place::Itself(_)) | Opening::Link { .. } => false,
        }
    }
}

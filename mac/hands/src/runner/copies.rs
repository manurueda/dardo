//! The keys that take a picture of the screen. The next line may paste it, or bring something else to the front: it waits
//! until the picture is taken.

use std::time::{Duration, Instant};

use dardo_lines::keys::{copies_the_screen, is_screenshot};
use dardo_protocol::{Mode, NotDone};

use super::Runner;
use super::send::LOOK;
use crate::brake::Ticket;
use crate::order::{Action, Done, Order, Refusal, Scope};

/// Large screens take macOS a while, and longer when the Mac has a lot to do.
const TAKES: Duration = Duration::from_secs(8);
/// The program that saves one is there after a fiftieth of a second. With the keys turned off none comes.
const BEGINS: Duration = Duration::from_millis(500);
/// And it is gone after a third of one.
const SAVES: Duration = Duration::from_secs(2);

/// Where that picture goes.
pub(super) enum Picture {
    /// Into the clipboard. What that was before the keys, by its number.
    Copied(isize),
    /// Into a file.
    Saved,
}

impl Runner {
    pub(super) fn picture_of(&self, order: &Order, scope: &Scope) -> Option<Picture> {
        let Order::Act(Action::Press(keys)) = order else {
            return None;
        };
        let acts = matches!(scope.mode, Mode::Drive | Mode::Background);
        (acts && is_screenshot(keys)).then(|| match copies_the_screen(keys) {
            true => Picture::Copied(self.workspace.clipboard()),
            false => Picture::Saved,
        })
    }

    pub(super) fn sees_it_taken(&self, picture: Picture, done: Done, ticket: &Ticket) -> Result<Done, Refusal> {
        let takes_one = || self.workspace.takes_a_picture();
        match picture {
            Picture::Copied(before) if !wait(TAKES, ticket, || self.workspace.clipboard() != before) => {
                Err(Refusal::new(NotDone::CopyFailed).since(done.at))
            }
            Picture::Copied(_) => Ok(done),
            Picture::Saved => {
                let _ = wait(BEGINS, ticket, takes_one) && wait(SAVES, ticket, || !takes_one());
                Ok(done)
            }
        }
    }
}

/// Whether that is so before the time is up. When they stop it all, nothing waits any more.
fn wait(most: Duration, ticket: &Ticket, is_so: impl Fn() -> bool) -> bool {
    let until = Instant::now() + most;
    while !is_so() {
        if Instant::now() >= until {
            return false;
        }
        if !ticket.rest(LOOK) {
            break;
        }
    }
    true
}

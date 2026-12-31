//! The keys that take a picture of the screen. The next line may paste it, or bring something else to the
//! front: it waits until the picture is taken. And what Dardo shows over the screen is not in it.

use std::any::Any;
use std::time::{Duration, Instant};

use dardo_lines::keys::{Key, copies_the_screen, is_screenshot, unside};
use dardo_protocol::{Mode, NotDone};

use super::Runner;
use super::send::LOOK;
use crate::brake::Ticket;
use crate::order::{Action, Done, Order, Refusal, Scope};

/// Large screens take macOS a while, and longer when the Mac has a lot to do.
const TAKES: Duration = Duration::from_secs(8);
/// The program that takes one is there after a fiftieth of a second. With the keys turned off none comes.
const BEGINS: Duration = Duration::from_millis(500);
/// And it is gone after a third of one.
const SAVES: Duration = Duration::from_secs(2);
/// A film of the screen lacks what Dardo shows for no longer than that. macOS takes the picture a tenth of a
/// second after the keys, or half of one when it is busy.
const ASIDE: Duration = Duration::from_secs(2);
/// Nor for longer than that after a click on something else than what takes the picture. That one takes it
/// within a third of a second.
const CHOSEN: Duration = Duration::from_secs(1);

/// While it is there, what Dardo shows is in no picture.
type Aside = Box<dyn Any>;

/// Where that picture goes.
pub(super) enum Picture {
    /// Into the clipboard. What that was before the keys, by its number.
    Copied(isize, Aside),
    /// Into a file. What took or filmed the screen before the keys.
    Saved(Vec<i32>, Aside),
    /// Nowhere yet: macOS asks what to take, and that can wait for the hand of a person. What took or filmed
    /// the screen before the keys, and whether it asks in a bar.
    Asked(Vec<i32>, bool),
    /// Wherever the keys before said: the line chooses what that program takes.
    Chosen(i32, Aside),
}

/// After the keys of a line macOS asks what of the screen to take.
#[derive(Clone, Copy)]
pub(super) struct Asks {
    /// It is gone as soon as it has the picture.
    pub(super) program: i32,
    /// Once that bar is gone, the same program films the screen.
    in_a_bar: bool,
}

impl Runner {
    pub(super) fn picture_of(&mut self, order: &Order, scope: &Scope) -> Option<Picture> {
        if !matches!(scope.mode, Mode::Drive | Mode::Background) {
            return None;
        }
        let aside = || self.workspace.steps_aside(&self.own);
        if let Order::Act(Action::Press(keys)) = order {
            let in_a_bar = asks_with("5", keys);
            if is_screenshot(keys) {
                return Some(match copies_the_screen(keys) {
                    true => Picture::Copied(self.workspace.clipboard(), aside()),
                    false => Picture::Saved(self.workspace.take_the_screen(), aside()),
                });
            }
            if in_a_bar || asks_with("4", keys) {
                return Some(Picture::Asked(self.workspace.take_the_screen(), in_a_bar));
            }
        }
        // No window shows who gets it: while macOS asks, it takes clicks before any window does.
        let can_choose = match order {
            Order::Use(_) => true,
            Order::Act(action) => matches!(
                action,
                Action::Click { .. } | Action::Drag { .. } | Action::Trace(_) | Action::ReleaseMouse | Action::Press(_)
            ),
            _ => false,
        };
        let Asks { program, in_a_bar } = self.asks.filter(|_| can_choose)?;
        if !self.workspace.take_the_screen().contains(&program) {
            self.asks = None;
            return None;
        }
        (!in_a_bar || self.workspace.has_the_bar()).then(|| Picture::Chosen(program, aside()))
    }

    pub(super) fn sees_it_taken(&mut self, picture: Picture, done: Done, ticket: &Ticket) -> Result<Done, Refusal> {
        let workspace = &self.workspace;
        let new = |before: &[i32]| {
            workspace
                .take_the_screen()
                .into_iter()
                .find(|program| !before.contains(program))
        };
        match picture {
            Picture::Copied(before, aside) => {
                let is_there = || workspace.clipboard() != before;
                let is_soon = wait(ASIDE, ticket, is_there);
                drop(aside);
                if !is_soon && !wait(TAKES - ASIDE, ticket, is_there) {
                    return Err(Refusal::new(NotDone::CopyFailed).since(done.at));
                }
            }
            Picture::Saved(before, _aside) => {
                let takes_one = || new(&before).is_some();
                let _ = wait(BEGINS, ticket, takes_one) && wait(SAVES, ticket, || !takes_one());
            }
            Picture::Asked(before, in_a_bar) => {
                let _ = wait(BEGINS, ticket, || new(&before).is_some());
                self.asks = new(&before).map(|program| Asks { program, in_a_bar });
            }
            Picture::Chosen(program, _aside) => {
                let _ = wait(CHOSEN, ticket, || !workspace.take_the_screen().contains(&program));
            }
        }
        Ok(done)
    }
}

/// With ⇧⌘4 and ⇧⌘5 macOS asks what of the screen to take: a part, a window or all of it.
fn asks_with(number: &str, keys: &[Key]) -> bool {
    ["cmd", "shift", number]
        .iter()
        .all(|key| keys.iter().any(|down| unside(down) == *key))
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

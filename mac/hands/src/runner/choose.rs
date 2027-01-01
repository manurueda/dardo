//! A command of a menu, which stays closed.

use std::process;
use std::time::Instant;

use dardo_lines::keys::{Closes, closes, combo};
use dardo_protocol::{Mode, NotDone};

use super::ending::Ending;
use super::shortcut::off_behind;
use super::tab::{NAMES, listed};
use super::{Runner, no_app, stays};
use crate::brake::Ticket;
use crate::menus::{NotThere, find};
use crate::order::{Done, Refusal, Scope};

impl Runner {
    /// `way`: `File > Export as PDF…`.
    pub(super) fn choose(&mut self, way: &str, scope: &Scope, ticket: &Ticket) -> Result<Done, Refusal> {
        let app = match (&scope.app, scope.mode) {
            (Some(only), _) => self.process_of(only),
            (None, Mode::Background) => self.app_behind(None, None),
            (None, _) => self.front(),
        };
        // The menu of Dardo itself is for the user.
        let app = app.filter(|app| app.pid != process::id() as i32).ok_or_else(no_app)?;
        let root = self.desk.elements(app.pid);
        let command = find(&root, way).map_err(there_is)?;
        if command.is_disabled {
            return Err(match scope.mode == Mode::Background && !self.is_front(app) {
                true => off_behind(),
                false => Refusal::new(NotDone::ElementDisabled),
            });
        }
        // It is done in the window with the keys.
        if scope.mode == Mode::Background {
            self.wait_for_ours(app.pid, ticket)?;
        }
        if self.is_kept(&command.title, command.keys.as_deref(), app.pid) {
            return Err(stays::refusal());
        }
        let done = Done::since(Instant::now());
        match () {
            () if scope.mode == Mode::DryRun => Ok(done),
            () if !ticket.holds() => Err(Refusal::new(NotDone::Interrupted)),
            () if command.choose() => {
                self.ending = is_quit(command.keys.as_deref()).then(|| Ending::of(app, Closes::App));
                Ok(done)
            }
            () => Err(Refusal::new(NotDone::StaleTarget)),
        }
    }
}

/// The command that ends the app, whatever its language calls it.
fn is_quit(keys: Option<&str>) -> bool {
    let keys = keys.and_then(|keys| combo(keys, false));
    keys.is_some_and(|keys| closes(&keys) == Some(Closes::App))
}

/// It says what a model can choose from.
fn there_is(NotThere { menu, titles }: NotThere) -> Refusal {
    match titles.is_empty() {
        true => Refusal::new(NotDone::NoCommand),
        false => Refusal::saying(
            NotDone::NoCommand,
            listed(menu.as_deref().unwrap_or("its menus"), &titles, NAMES),
        ),
    }
}

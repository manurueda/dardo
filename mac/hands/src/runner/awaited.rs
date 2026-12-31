//! What a line opens can come to the front late, or never. The line ends once it is there,
//! and what is typed next is for that one and for nobody else: often a terminal is there
//! still, with an agent in it that takes a text for an order.

use std::time::{Duration, Instant};

use dardo_lines::keys::{Key, unside};
use dardo_protocol::{Mode, NotDone};
use dardo_system::{App, Process};

use super::Runner;
use super::apps::presses_in_front;
use super::open::SHOWS_WITHIN;
use super::send::{FORWARD, is_so_within};
use crate::brake::Ticket;
use crate::echo::app_of;
use crate::order::{Action, Order, Refusal, Scope};
use crate::plan::To;

/// So long after a line asked for it, as on Windows and on Linux.
const COMES_WITHIN: Duration = Duration::from_secs(10);

/// What the last line opened, for the next ones.
pub(super) struct Awaited {
    pub name: String,
    /// `None`: it ended at once. What it opened in turn can still come.
    pub app: Option<Process>,
    pub asked: Instant,
    /// Its tab comes a moment after the browser.
    pub is_link: bool,
    /// Once the user has stopped the lines, the next ones go where they are.
    pub ticket: Ticket,
    pub before: Before,
}

/// How it was before the line.
pub(super) struct Before {
    /// Who was in front, and who had the keys: a panel over it can have them.
    there: [Option<i32>; 2],
    ran: Vec<i32>,
}

impl Runner {
    /// `running`: all apps now.
    pub(super) fn before_it_opens(&self, running: &[App]) -> Before {
        Before {
            there: [self.desk.front().map(|app| app.pid), app_of(&*self.desk, To::System)],
            ran: running.iter().map(|app| app.pid).collect(),
        }
    }

    /// Waits until the keys would go there, also when it shows no window. The last moment
    /// when they would not: a picture from before does not show it.
    pub(super) fn comes_late(&self, ticket: &Ticket) -> Option<Instant> {
        let awaited = self.awaited.as_ref()?;
        let left = COMES_WITHIN.saturating_sub(awaited.asked.elapsed());
        let mut not_yet = None;
        is_so_within(left, ticket, || {
            let now = Instant::now();
            // Nobody knows whether something comes of one that has ended.
            let is_over = awaited.app.is_none_or(|app| !self.is_running(app));
            let is_there = is_over || self.has_come(awaited);
            if !is_there {
                not_yet = Some(now);
            }
            is_there
        });
        not_yet
    }

    /// Before each line: what is for the app in front is for this one.
    pub(super) fn go_to_the_opened(&mut self, order: &Order, scope: &Scope, ticket: &Ticket) -> Result<(), Refusal> {
        let Some(awaited) = &self.awaited else { return Ok(()) };
        if goes_elsewhere(order) || !awaited.ticket.holds() {
            self.awaited = None;
            return Ok(());
        }
        if !is_for_the_front(order, scope) {
            return Ok(());
        }
        if is_so_within(FORWARD, ticket, || self.has_come(awaited)) {
            // Some browsers never tell which tab is the new one.
            let left = SHOWS_WITHIN.saturating_sub(awaited.asked.elapsed());
            is_so_within(left, ticket, || !awaited.is_link || self.came_up.is_known());
            self.awaited = None;
            return Ok(());
        }
        let why = format!(
            "{} is not in front, so nothing was typed or pressed. If that was for another app, click there first",
            awaited.name
        );
        self.let_go();
        Err(Refusal::saying(NotDone::OpenTimeout, why).unless_stopped(ticket))
    }

    /// The next keys would go there.
    fn has_come(&self, Awaited { app, before, .. }: &Awaited) -> bool {
        let Some(keys) = app_of(&*self.desk, To::System) else {
            return false;
        };
        match app.filter(|app| self.is_running(*app)) {
            // While it shows nothing yet, the front would go back to the one before.
            Some(app) if app.pid == keys => self.front() == Some(app) || !self.is_front(app),
            // macOS can be a second late to say who is in front.
            _ if before.there.contains(&Some(keys)) => false,
            // A panel over it can have the keys, or an app that came because of it.
            Some(app) => self.front() == Some(app) || !before.ran.contains(&keys),
            // Some only start another app and end, or hand over to one that runs.
            None => true,
        }
    }
}

/// A menu is one of the app in front, too.
fn is_for_the_front(order: &Order, scope: &Scope) -> bool {
    let is_whole = scope.mode == Mode::Drive && scope.app.is_none();
    presses_in_front(order, scope) || is_whole && matches!(order, Order::Choose(_))
}

/// The line itself says which app gets the next keys.
fn goes_elsewhere(order: &Order) -> bool {
    match order {
        Order::Open(_) | Order::Read(_) | Order::Tab(_) | Order::Use(_) => true,
        Order::Act(Action::Press(keys)) => is_for_another(keys),
        Order::Act(action) => matches!(
            action,
            Action::Click { .. } | Action::Drag { .. } | Action::Trace(_) | Action::HoldMouse(_)
        ),
        Order::HasRead | Order::Choose(_) | Order::Cancel { .. } | Order::Copy(_) => false,
    }
}

/// The keys of the whole Mac for the next app and for Spotlight.
fn is_for_another(keys: &[Key]) -> bool {
    let mut keys: Vec<&str> = keys
        .iter()
        .map(|key| unside(key))
        .filter(|key| *key != "shift")
        .collect();
    keys.sort_unstable();
    matches!(keys[..], ["cmd", "space" | "tab"])
}

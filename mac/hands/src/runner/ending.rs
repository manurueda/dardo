//! An app that is told to end has the front until it has, and for a moment after that macOS still
//! names it. What is typed next is for the one that comes then. Often that is a terminal, and there
//! a Return that comes with its text only begins a new line.

use std::time::{Duration, Instant};

use dardo_lines::keys::{Closes, closes};
use dardo_system::{Process, Unanswered};

use super::Runner;
use super::apps::presses_in_front;
use super::awaited::{goes_elsewhere, is_for_the_front};
use super::send::LOOK;
use crate::brake::Ticket;
use crate::echo::app_of;
use crate::order::{Action, Order, Scope};
use crate::plan::To;
use crate::tabs::shown_by;

/// So long an app may take to end.
const ENDS_WITHIN: Duration = Duration::from_millis(1500);
/// The same for one whose last window has closed: many go on without any.
const ENDS_WITH_IT_WITHIN: Duration = Duration::from_millis(300);
/// The same for one that has no window any more and answers nobody: whatever is typed there is
/// lost. Measured with Chrome: eleven seconds.
const HANGS_WITHIN: Duration = Duration::from_secs(15);

/// An app that is about to end, as far as anybody knows.
pub(super) struct Ending {
    app: Process,
    /// What the line was to close.
    what: Closes,
    since: Instant,
}

impl Ending {
    pub(super) fn of(app: Process, what: Closes) -> Ending {
        Ending {
            app,
            what,
            since: Instant::now(),
        }
    }
}

impl Runner {
    /// The app in front that this line closes, or a window of it.
    pub(super) fn closes_in_front(&self, order: &Order, scope: &Scope) -> Option<(Process, Closes)> {
        let Order::Act(Action::Press(keys)) = order else {
            return None;
        };
        let what = closes(keys).filter(|_| is_for_the_front(order, scope))?;
        Some((self.gets_keys(order, scope)?, what))
    }

    /// Its keys went out. While it shows a window it asks something there, or has others.
    pub(super) fn may_end(&self, app: Process, what: Closes) -> Option<Ending> {
        self.shows_none(app).then(|| Ending::of(app, what))
    }

    /// One that closes is still on the screen for a moment when the app has none any more.
    fn shows_none(&self, app: Process) -> bool {
        self.windows_of(app).is_empty() || shown_by(&self.desk.glance(app.pid)).is_none()
    }

    /// Before each line: what is for the app in front is for the next one while this one ends.
    pub(super) fn lets_it_end(&mut self, order: &Order, scope: &Scope, ticket: &Ticket) {
        if goes_elsewhere(order) {
            self.ending = None;
        }
        if !is_for_the_front(order, scope) {
            return;
        }
        let Some(ending) = self.ending.take() else {
            return;
        };
        // Its menu may be what the line names.
        if ending.what == Closes::Window && !presses_in_front(order, scope) {
            return;
        }
        while !self.is_settled(&ending) && ticket.rest(LOOK) {}
    }

    /// The next one is there, or it stays.
    fn is_settled(&self, Ending { app, what, since }: &Ending) -> bool {
        // The one and the other are late, each in its turn.
        let active = self.desk.active().map(|active| active.pid);
        let named = [active, app_of(&*self.desk, To::System)];
        let is_another = |named: Option<i32>| named.is_some_and(|pid| pid != app.pid);
        let within = match what {
            Closes::Window => ENDS_WITH_IT_WITHIN,
            Closes::App => ENDS_WITHIN,
        };
        let hangs = || {
            let its = self.desk.glance(app.pid).ask(&["AXRole"]).pop();
            matches!(its, Some(Err(Unanswered::NoReply))) && self.windows_of(*app).is_empty()
        };
        // macOS names it, and no key does anything there.
        let is_lost = || active == Some(app.pid) && (!self.is_running(*app) || hangs());
        let time = since.elapsed();
        named.into_iter().all(is_another)
            || *what == Closes::Window && !self.shows_none(*app)
            || time >= HANGS_WITHIN
            || time >= within && !is_lost()
    }
}

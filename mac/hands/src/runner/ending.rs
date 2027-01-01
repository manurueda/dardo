//! An app that is told to end has the front until it has, and for a moment after that macOS still
//! names it. What is typed next is for the one that comes then. Often that is a terminal, and there
//! a Return that comes with its text only begins a new line.

use std::time::{Duration, Instant};

use dardo_lines::keys::{Closes, closes};
use dardo_protocol::NotDone;
use dardo_system::{Process, Unanswered};

use super::Runner;
use super::apps::presses_in_front;
use super::awaited::{goes_elsewhere, is_for_the_front};
use super::send::{LOOK, is_so_within};
use crate::brake::Ticket;
use crate::echo::app_of;
use crate::order::{Action, Done, Order, Refusal, Scope};
use crate::plan::To;
use crate::tabs::shown_by;

/// So long an app may take to end.
const ENDS_WITHIN: Duration = Duration::from_millis(1500);
/// The same for one whose last window has closed: many go on without any.
const ENDS_WITH_IT_WITHIN: Duration = Duration::from_millis(300);
/// The same for one that has no window any more and answers nobody: whatever is typed there is
/// lost. Measured with Chrome: eleven seconds.
const HANGS_WITHIN: Duration = Duration::from_secs(15);

const HAS_ENDED: &str = "the app has ended with its last window, and these keys were not pressed in \
                         the one behind it. If they are for that one, write them again";

/// The same of one that goes on without a window, in the menu bar or hidden.
const IS_BEHIND: &str = "another app came to the front when that window closed, and these keys were not \
                         pressed there. If they are for that one, write them again";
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
    /// `Some`: the line was to quit it, and it has ended by itself.
    pub(super) fn lets_it_end(
        &mut self,
        order: &Order,
        scope: &Scope,
        ticket: &Ticket,
    ) -> Result<Option<Done>, Refusal> {
        if goes_elsewhere(order) {
            self.ending = None;
        }
        if !is_for_the_front(order, scope) {
            return Ok(None);
        }
        let Some(ending) = self.ending.take() else {
            return Ok(None);
        };
        let closes = match order {
            Order::Act(Action::Press(keys)) => closes(keys),
            _ => None,
        };
        match (ending.what, closes) {
            (Closes::Window, Some(closes)) => {
                let left = ENDS_WITH_IT_WITHIN.saturating_sub(ending.since.elapsed());
                let runs = || self.is_running(ending.app);
                is_so_within(left, ticket, || !runs() || !self.shows_none(ending.app));
                let why = match closes {
                    _ if runs() && self.front() == Some(ending.app) => return Ok(None),
                    _ if runs() => IS_BEHIND,
                    // Written later it can be for the next one, and that one is still there.
                    Closes::App if !left.is_zero() => return Ok(Some(Done::since(Instant::now()))),
                    _ => HAS_ENDED,
                };
                self.let_go();
                // Nothing was pressed, so whoever wrote it may go on.
                return Err(Refusal::saying(NotDone::StaleTarget, why).unless_stopped(ticket));
            }
            // Its menu may be what the line names.
            (Closes::Window, None) if !presses_in_front(order, scope) => {}
            // Some quit only when they are told twice.
            (Closes::App, Some(Closes::App)) => {}
            _ => while !self.is_settled(&ending) && ticket.rest(LOOK) {},
        }
        Ok(None)
    }

    /// The next one is there, or it stays.
    fn is_settled(&self, Ending { app, what, since }: &Ending) -> bool {
        let active = self.desk.active().map(|active| active.pid);
        let is_another = |named: Option<i32>| named.is_some_and(|pid| pid != app.pid);
        // The one and the other are late, each in its turn. Of an app that stands still macOS takes more than
        // a second to say that it has the keys, and nobody would hear a stop meanwhile.
        let is_next = || is_another(active) && is_another(app_of(&*self.desk, To::System));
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
        is_next()
            || *what == Closes::Window && !self.shows_none(*app)
            || time >= HANGS_WITHIN
            || time >= within && !is_lost()
    }
}

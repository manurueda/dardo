//! What the lines have done behind the windows of the user, for them to see: where that is, and how it comes before them.

use std::time::Instant;

use dardo_protocol::Mode;
use dardo_system::Process;
use dardo_undo::{Look, Stays};

use super::Runner;
use super::ours::is_us;
use super::theirs::WorksIn;
use super::undo::{OnMac, Showing};
use crate::brake::Ticket;
use crate::order::{Order, Scope};

/// Where the last line behind their windows has worked.
pub(super) struct Left {
    app: Process,
    /// `None`: no line has said which of its windows it is about.
    window: Option<WorksIn>,
}

/// The same, for them to see it later.
#[derive(Clone)]
pub struct ToSee {
    /// The name of its app.
    pub name: String,
    app: Process,
    /// `None`: the app does not say.
    showing: Option<Showing>,
}

impl Runner {
    /// This line has gone well. `went`: when the last one before it had gone to an app behind the others.
    pub(super) fn has_done(&mut self, order: &Order, scope: &Scope, went: Option<Instant>) {
        if scope.mode == Mode::Drive {
            // They have seen it.
            self.left = None;
        }
        if scope.mode != Mode::Background {
            return;
        }
        let app = match order {
            // Only the agent wants to see that page.
            Order::Read(_) => None,
            Order::Use(it) => self.desk.process(it.element.pid()),
            Order::Choose(_) => self.app_behind(scope.app.as_ref(), None),
            _ => self.app.filter(|there| there.went != went).map(|there| there.app),
        };
        if let Some(app) = app.filter(|app| !is_us(*app)) {
            let window = self.last_in(app.pid).cloned();
            self.left = Some(Left { app, window });
        }
    }

    /// The front window of that app is what the line has opened.
    pub(super) fn leaves_open(&mut self, app: Process) {
        self.left = Some(Left { app, window: None });
    }

    /// Where the lines have worked behind the windows of the user since somebody asked last. `None`: nowhere, or they
    /// have it before them.
    pub fn to_see(&mut self) -> Option<ToSee> {
        let Left { app, window } = self.left.take()?;
        let name = self.desk.running(app.pid).filter(|_| self.is_running(app))?.name;
        let now = match Showing::of(self, app) {
            Look::Is(now) => Some(now),
            Look::Gone | Look::Silent => None,
        };
        let showing = match window {
            Some(last) => self.left_in(app, &last, now.as_ref()).or_else(|| now.clone()),
            None => now.clone(),
        };
        let is_before_them = self.is_front(app) && showing == now;
        (!is_before_them).then_some(ToSee { name, app, showing })
    }

    /// What came of the line that worked in this window last. `now`: what its app shows. `None`: the window is gone.
    fn left_in(&self, app: Process, last: &WorksIn, now: Option<&Showing>) -> Option<Showing> {
        // The user has been there since, and may have put another tab on, or opened a window.
        if !self.is_alone(last) {
            return Showing::there(self, app, &last.window, last.tabs.on.as_ref());
        }
        let is_new = |now: &&Showing| now.number.is_some_and(|number| !last.before.contains(&number));
        let opened = now.filter(is_new).cloned();
        opened.or_else(|| Showing::there(self, app, &last.window, None))
    }

    /// They want to see it, whatever the lines go on with. The error is [`Stays::IsGone`] when it has been closed since.
    pub fn shows_them(&mut self, it: &ToSee, ticket: &Ticket) -> Result<(), Stays> {
        let mut mac = OnMac {
            runner: self,
            ticket,
            mode: Mode::Drive,
            only_looks: false,
        };
        // The window comes before the others of its app first, and they see no other one on the way.
        match it.showing.as_ref().map(|showing| mac.shows_again(it.app, showing)) {
            // The app did not say in time. They see that one at least.
            None | Some(Ok(()) | Err(Stays::DidNotWork)) => mac.brings(it.app),
            Some(stays) => stays,
        }
    }
}

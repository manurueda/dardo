//! Events on their way out, one after the other. A stop, or an app that leaves
//! the front, ends them between two.

use std::time::{Duration, Instant};

use dardo_protocol::NotDone;
use dardo_system::{Handle, Point, Process};

use super::Runner;
use crate::brake::Ticket;
use crate::echo;
use crate::order::{Action, Done, Refusal};
use crate::pace::Pace;
use crate::plan::{Event, Input, Route, To, plan};
use crate::unread::{Sent, chooses};

const NOT_IN_FRONT: &str = "the shared app is not in front; keys would reach another app";

const OTHER_WINDOW: &str =
    "another window of that app has its keys, so nothing was typed; the user has to click into this one";

const LEFT_FRONT: &str = "the shared app left the front while typing; stopped and released held keys";
const LEFT_WINDOW: &str =
    "the user went to another window or tab of that app while typing, so only a part of it is there";

const LEFT_THE_WINDOW: &str = "the window that it draws in ends there, or another one is over it";
/// How long the app may take to come forward after a click, or before one.
pub(super) const FORWARD: Duration = Duration::from_millis(500);

pub(super) const LOOK: Duration = Duration::from_millis(20);

impl Runner {
    pub(super) fn plan(&self, action: &Action) -> Vec<Event> {
        plan(action, &self.held, self.pointer())
    }

    /// Where the last event left it. The Mac takes a moment to say so.
    pub(super) fn pointer(&self) -> Point {
        self.held.pointer().unwrap_or_else(|| self.desk.pointer())
    }

    /// `front`: the app that has to be in front before anything is typed, and
    /// stay there.
    pub(super) fn send(
        &mut self,
        events: &[Event],
        route: Route,
        front: Option<Process>,
        ticket: &Ticket,
    ) -> Result<Done, Refusal> {
        if self.held.is_elsewhere(route) {
            return Err(Refusal::new(NotDone::TargetChanged));
        }
        let types = events.iter().any(|event| event.input.is_typed());
        if types && front.is_some_and(|app| !self.comes_forward(app, ticket)) {
            return Err(Refusal::saying(NotDone::TargetNotFront, NOT_IN_FRONT).unless_stopped(ticket));
        }
        let terminal = types.then(|| echo::terminal(&*self.desk, route.keys)).flatten();
        let events = match terminal {
            Some(terminal) => terminal.takes(events),
            None => self.lines_apart(events, route.keys, ticket),
        };
        let at = Instant::now();
        if let Some(terminal) = terminal {
            self.echo.begins(&events, &*self.desk, terminal);
        }
        let since = |refused: Refusal| refused.since(at);
        let mut unread = false;
        let mut looked = None;
        // A shortcut goes out as a whole, or not at all.
        let first_key = events.iter().position(|event| matches!(event.input, Input::KeyDown(_)));
        for (n, event) in events.iter().enumerate() {
            if let Some(terminal) = terminal {
                let heard = self.echo.wait(&event.input, &*self.desk, terminal, ticket);
                heard.map_err(since)?;
                if (first_key == Some(n) || chooses(event))
                    && let Some(sent) = Sent::by(&events[n..], &*self.desk, terminal.app, self.sent.as_ref())?
                {
                    self.sent = Some(sent);
                    unread = true;
                }
            }
            if event.input.is_typed() && self.went_to_theirs(route.keys, &mut looked) {
                return Err(since(Refusal::saying(NotDone::NotSeen, LEFT_WINDOW)));
            }
            self.send_one(event, route, front, ticket).map_err(since)?;
            self.echo.note(&event.input, terminal.is_some());
        }
        Ok(Done {
            unread,
            ..Done::since(at)
        })
    }

    fn send_one(
        &mut self,
        event: &Event,
        route: Route,
        front: Option<Process>,
        ticket: &Ticket,
    ) -> Result<(), Refusal> {
        let goes_on = match event.input {
            Input::Rest(time) => ticket.rest(time),
            Input::Taken => self.is_taken(ticket),
            _ => ticket.holds(),
        };
        if !goes_on {
            return Err(Refusal::new(NotDone::Interrupted));
        }
        if let Input::Same(at) = event.input
            && !self.is_in_one(at, route.mouse)
        {
            return Err(Refusal::saying(NotDone::TargetChanged, LEFT_THE_WINDOW));
        }
        if event.input.is_typed() && front.is_some_and(|app| !self.is_front(app)) {
            return Err(Refusal::saying(NotDone::TargetChanged, LEFT_FRONT));
        }
        let to = self.held.way(&event.input, route);
        self.poster.post(event, to)?;
        self.held.note(&event.input, to);
        if let Input::Down { .. } = event.input {
            (self.went_down, self.pace) = (self.held.pressed(), None);
        }
        Ok(())
    }

    /// Whether a press there reaches the window that the picture is painted in.
    fn is_in_one(&self, at: Point, to: To) -> bool {
        let reached = match to {
            To::System => self.desk.hit(at),
            To::Process(app) => self.desk.clicked_in(app, at).map(|window| window.id),
            To::Nowhere => return true,
        };
        reached.is_some() && reached == self.drawn_in
    }

    /// The app that the button went down in has seen where the pointer is, or that it went up. Whether to go on.
    fn is_taken(&mut self, ticket: &Ticket) -> bool {
        let Some((at, to)) = self.went_down else {
            return ticket.holds();
        };
        let desk = &*self.desk;
        // What takes a picture of the screen follows a drag, and answers nobody.
        let asks = self.asks.map(|asks| asks.program);
        let clicked = || {
            desk.clicked(at)
                .map(|window| window.pid)
                .filter(|app| asks != Some(*app))
        };
        let pace = self.pace.get_or_insert_with(|| Pace::of(to, clicked, self.heard));
        pace.wait(desk, ticket, &mut self.heard)
    }

    /// Keys for an app go to the window of it that has them, wherever the field
    /// is. They wait for that one, and go to no other.
    pub(super) fn is_in_reach(&self, field: &Handle, app: &Handle, ticket: &Ticket) -> Result<(), Refusal> {
        let window = field.element("AXWindow");
        let is_elsewhere = || {
            let has_keys = app.focused().and_then(|focused| focused.element("AXWindow"));
            // Not every app says.
            window
                .as_ref()
                .zip(has_keys)
                .is_some_and(|(window, other)| !window.is(&*other))
        };
        if is_so_within(FORWARD, ticket, || !is_elsewhere()) {
            return Ok(());
        }
        Err(Refusal::saying(NotDone::NotInBackground, OTHER_WINDOW).unless_stopped(ticket))
    }

    pub(super) fn is_front(&self, app: Process) -> bool {
        self.desk.active().is_some_and(|front| front.pid == app.pid) && self.is_running(app)
    }

    pub(super) fn comes_forward(&self, app: Process, ticket: &Ticket) -> bool {
        is_so_within(FORWARD, ticket, || self.is_front(app))
    }
}

/// Whether it becomes so in time. Nobody waits any more after a stop.
pub(super) fn is_so_within(time: Duration, ticket: &Ticket, mut is_so: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + time;
    while !is_so() {
        if Instant::now() >= until || !ticket.rest(LOOK) {
            return false;
        }
    }
    true
}

/// Clicks are where the user sees them. Keys are for the app only.
pub(super) fn only_keys(app: Process) -> Route {
    Route {
        mouse: To::System,
        keys: To::Process(app.pid),
    }
}

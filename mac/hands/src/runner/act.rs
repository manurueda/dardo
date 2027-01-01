//! A line that acts at a place, or where the caret is.

use std::time::Instant;

use dardo_lines::Button;
use dardo_lines::keys::{is_media, is_modifier, is_screenshot};
use dardo_protocol::{Mode, NotDone};
use dardo_system::{Facts, Handle, Process};

use super::files::is_in_one;
use super::letters::OPENS;
use super::ours::is_us;
use super::send::only_keys;
use super::{Runner, no_app};
use crate::aim::Look;
use crate::boxes::is_of_chrome;
use crate::brake::Ticket;
use crate::echo::terminal;
use crate::field::{self, Given, Selection};
use crate::order::{Action, Done, Refusal, Scope};
use crate::plan::{Route, To};
use crate::{aim, chords, find};

pub(super) const NOT_SHOWN: &str = "the field does not show this text";

/// No app would do anything with those keys: they are for the sound, the brightness or the music, or take a picture of
/// the screen.
pub(super) fn is_for_the_mac(action: &Action) -> bool {
    match action {
        Action::Press(keys) => {
            let is_media =
                keys.iter().any(|key| is_media(key)) && keys.iter().all(|key| is_media(key) || is_modifier(key));
            is_media || is_screenshot(keys)
        }
        Action::Hold(key) | Action::Release(key) => is_media(key),
        _ => false,
    }
}

impl Runner {
    pub(super) fn act(
        &mut self,
        action: &Action,
        scope: &Scope,
        selection: Option<Selection>,
        ticket: &Ticket,
    ) -> Result<Done, Refusal> {
        let app = scope.app.as_ref();
        let is_for_the_mac = is_for_the_mac(action);
        if scope.mode == Mode::Background && !is_for_the_mac {
            return self.act_behind(action, scope, selection, ticket);
        }
        let there = app.and_then(|app| self.process_of(app)).map(|app| app.pid);
        let fitted = match scope.mode {
            Mode::DryRun => None,
            _ => self.fitted(action, there, ticket)?,
        };
        let events = self.plan(fitted.as_ref().unwrap_or(action));
        chords::check(&events, &self.held, app.is_some())?;
        match app {
            _ if scope.mode == Mode::DryRun => self.send(&events, Route::all(To::Nowhere), None, ticket),
            None => {
                // Only a button has to know what is there.
                let places = if aim::goes_down(&events) {
                    aim::presses(&events)
                } else {
                    vec![]
                };
                let look = Look::at(&*self.desk, places);
                self.draws_in(action, &look)?;
                if !is_for_the_mac {
                    self.check_ours(action, scope, || self.acts_in_ours(action, &look))?;
                }
                self.bring_up(&events, &look, ticket)?;
                let done = self.send(&events, Route::all(To::System), None, ticket)?;
                self.stays_put(action, &look.windows, done)
            }
            Some(app) => {
                let process = self.process_of(app).ok_or_else(no_app)?;
                let look = Look::at(&*self.desk, aim::presses(&events));
                aim::check(&look, &app.name, process.pid)?;
                self.draws_in(action, &look)?;
                self.check_ours(action, scope, || is_us(process))?;
                self.bring_up(&events, &look, ticket)?;
                let done = self.send(&events, only_keys(process), Some(process), ticket)?;
                self.stays_put(action, &look.windows, done)
            }
        }
    }

    /// A picture is painted in one window, and nothing of it is there yet.
    fn draws_in(&mut self, action: &Action, look: &Look) -> Result<(), Refusal> {
        if let Action::Trace(_) = action {
            aim::are_in_one(look)?;
            self.drawn_in = look.hits.first().copied().flatten();
            // Nobody draws in a window of Dardo, and it is not asked what is in it.
            let window = look.clicked().next().flatten();
            if let Some(window) = window.filter(|window| !window.is_ours()) {
                return self.is_on_canvas(action, window.pid);
            }
        }
        Ok(())
    }

    /// The same for the app that is there: a scroll by its distance, and a
    /// shortcut by the keys that the user's keyboard has for it. `None`: as it
    /// is.
    fn fitted(&self, action: &Action, app: Option<i32>, ticket: &Ticket) -> Result<Option<Action>, Refusal> {
        match action {
            Action::Press(keys) => Ok(self.shortcut(keys, app).map(Action::Press)),
            _ => self.measured(action, app, ticket),
        }
    }

    /// In an app that stays where it is: the app does it when it is asked to,
    /// else it gets events that only it sees.
    fn act_behind(
        &mut self,
        action: &Action,
        scope: &Scope,
        selection: Option<Selection>,
        ticket: &Ticket,
    ) -> Result<Done, Refusal> {
        let app = scope.app.as_ref();
        // With one app only, the picture shows nothing else.
        if app.is_none()
            && let Some(answer) = self.answer_for(action)
        {
            return self.act_on(answer, action, ticket);
        }
        let process = self.app_behind(app, action.place()).ok_or_else(no_app)?;
        self.check_ours(action, scope, || is_us(process))?;
        self.went_to(process);
        if let Action::Type(text) = action {
            return self.type_behind(text, process, selection, ticket);
        }
        let root = self.desk.elements(process.pid);
        if let Some(place) = action.place() {
            self.works_at(&root, place)?;
        } else if matches!(action, Action::Press(_) | Action::Hold(_)) {
            self.wait_for_ours(process.pid, ticket)?;
        }
        let at = Instant::now();
        if self.held.is_empty() && self.ask(&root, action, ticket)? {
            return Ok(Done::since(at));
        }
        self.send_behind(action, process, ticket)
    }

    fn type_behind(
        &mut self,
        text: &str,
        process: Process,
        selection: Option<Selection>,
        ticket: &Ticket,
    ) -> Result<Done, Refusal> {
        let root = self.desk.elements(process.pid);
        let at = Instant::now();
        if let Some(selection) = selection {
            return match selection.replace(&root, None, text, ticket) {
                Ok(true) => Ok(Done::since(at)),
                // Over what is selected.
                Ok(false) => self.send_behind(&Action::Type(text.into()), process, ticket),
                Err(refused) => Err(refused.since(at)),
            };
        }
        self.brings_ours(&root, ticket);
        // With a key held, it is no text for a field.
        let field = self.held.is_empty().then(|| self.field_of(&root)).flatten();
        let secret = self.is_secret(field.as_ref().map(|(_, facts)| facts), process);
        if let Some((field, facts)) = field {
            let given = self.give(process, &field, &facts, text, Mode::Background, ticket);
            if given.map_err(|refused| refused.since(at))? {
                return Ok(Done {
                    secret,
                    ..Done::since(at)
                });
            }
            self.is_in_reach(&field, &root, ticket)?;
        }
        self.wait_for_ours(process.pid, ticket)?;
        let done = self.send_behind(&Action::Type(text.into()), process, ticket)?;
        Ok(Done { secret, ..done })
    }

    /// Into a field of this app, without a key. `false`: keys may try. The screen of a terminal says yes to a text that is
    /// set in it, and does nothing. One that tells late would even show itself without the text for the next half second,
    /// for being asked right before it.
    pub(super) fn give(
        &self,
        app: Process,
        field: &Handle,
        facts: &Facts,
        text: &str,
        mode: Mode,
        ticket: &Ticket,
    ) -> Result<bool, Refusal> {
        let is_screen = facts.role == "AXTextArea" && terminal(&*self.desk, To::Process(app.pid)).is_some();
        if is_screen {
            return Ok(false);
        }
        match field::give(field, facts, text, ticket) {
            // Letters would come on top of it.
            Given::Unseen if mode == Mode::Background && is_of_chrome(field) => {
                Err(Refusal::saying(NotDone::NotSeen, NOT_SHOWN).unless_stopped(ticket))
            }
            given => Ok(given == Given::IsThere),
        }
    }

    /// Whether what is typed there may be a password, or is for nobody else to see.
    pub(super) fn is_secret(&self, field: Option<&Facts>, app: Process) -> bool {
        match field {
            Some(facts) if facts.hides().is_some() => true,
            Some(facts) if facts.takes_text() => false,
            // Nobody knows, unless macOS does.
            _ => !self.is_front(app),
        }
    }

    pub(super) fn send_behind(&mut self, action: &Action, process: Process, ticket: &Ticket) -> Result<Done, Refusal> {
        if let Some(done) = self.in_a_panel(action, process, ticket)? {
            return Ok(done);
        }
        if let Action::Type(text) = action
            && let Some(done) = self.type_by_letter(text, process, ticket)?
        {
            return Ok(done);
        }
        if let Action::Press(keys) = action {
            self.check_delete(keys, process)?;
        }
        if !matches!(action, Action::Press(keys) if keys.ends_with(&["return"])) {
            self.begun = None;
        }
        let fitted = self.fitted(action, Some(process.pid), ticket)?;
        let events = self.plan(fitted.as_ref().unwrap_or(action));
        chords::check(&events, &self.held, true)?;
        self.stays_behind(&events, process.pid)?;
        let only_page = self.only_for_a_page(fitted.as_ref().unwrap_or(action), process)?;
        let Action::Trace(_) = action else {
            let done = self.send(&events, Route::all(To::Process(process.pid)), None, ticket)?;
            return Ok(Done { only_page, ..done });
        };
        let clicked = action.place().and_then(|at| self.desk.clicked_in(process.pid, at));
        self.drawn_in = clicked.map(|window| window.id);
        self.is_on_canvas(action, process.pid)?;
        let windows = self.desk.windows();
        let done = self.send(&events, Route::all(To::Process(process.pid)), None, ticket)?;
        self.stays_put(action, &windows, done)
    }

    /// Through accessibility. Whether the app did it: when not, nothing
    /// happened yet. It can take a while to say what is there, so nothing is
    /// done before the ticket is looked at once more.
    fn ask(&mut self, app: &Handle, action: &Action, ticket: &Ticket) -> Result<bool, Refusal> {
        Ok(match action {
            Action::Click {
                at,
                button: Button::Left,
                count: 1,
            } => match app.under(*at).and_then(find::target_of) {
                Some(find::Target::Field(field)) => {
                    let facts = field.facts();
                    facts.is_some_and(|facts| self.enter(&field, &facts, app, ticket))
                }
                Some(find::Target::Control(control)) => ticket.holds() && control.perform("AXPress"),
                None => false,
            },
            Action::Press(keys) if field::is_select_all(keys) => match field::open_field(app) {
                Some(field) => {
                    self.selection = Some(Selection::all(field, ticket)?);
                    true
                }
                None => false,
            },
            Action::Press(keys) => {
                let means = match keys[..] {
                    ["return"] => "AXConfirm",
                    ["escape"] => "AXCancel",
                    _ => return Ok(false),
                };
                // Chrome offers to cancel whatever stands in a menu, and does nothing then.
                let is_true = |element: &Handle| element.can(means) && !is_in_one(element) && !is_of_chrome(element);
                app.focused()
                    .is_some_and(|element| is_true(&element) && ticket.holds() && element.perform(means))
            }
            _ => false,
        })
    }

    pub(super) fn focus(&mut self, field: &Handle, ticket: &Ticket) -> bool {
        // For who drives, the app comes to the front.
        if !self.works_in.is_empty()
            && let Some((window, _)) = self.window_of(field.pid(), field.clone())
        {
            self.makes_main(&window, ticket);
        }
        let is_set = ticket.holds() && field.focus();
        if is_set {
            self.field = Some(field.clone());
        }
        // Its page says so a moment later, and the next line goes where the page says that the keys are.
        if is_set && is_of_chrome(field) {
            let _ = (0..OPENS).any(|_| field::tells(field, ticket, || self.is_with(field, field.pid())));
        }
        is_set
    }

    /// The one with the caret, unless that is where the user writes, else the one that the last click was on.
    pub(super) fn field_of(&self, app: &Handle) -> Option<(Handle, Facts)> {
        let focused = app.focused().filter(|_| !self.are_theirs(app));
        let fields = [focused, self.field.clone()].into_iter().flatten();
        let its_own = fields.filter(|field| field.pid() == app.pid());
        let mut known = its_own.filter_map(|field| field.facts().map(|facts| (field, facts)));
        known.find(|(_, facts)| facts.takes_text())
    }
}

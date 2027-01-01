//! Going to a tab or a window by its name, whichever app has it, and to a tab of
//! the terminal by its number.

use std::time::Instant;

use dardo_lines::apps::{has_tabs, is_terminal};
use dardo_lines::called::{Fit, fit, plain};
use dardo_lines::{Nth, Tab as Wanted, quote};
use dardo_protocol::{Mode, NotDone};
use dardo_system::{App, Attribute, Handle, Process};

use super::early::{is_called_a_chat, is_chat};
use super::open::SHOWS_WITHIN;
use super::send::LOOK;
use super::theirs::{THEIR_PAGE, said};
use super::undo::One;
use super::{Runner, no_app};
use crate::brake::Ticket;
use crate::open_now::{Goal, Open, apps_by_use, ask_again, goals, names, what_is_open};
use crate::order::{Done, Refusal, Scope};
use crate::tabs::{SAYS_ALL_WITHIN, Tab, tabs_in};

const NOT_THERE: &str = "it did not come to the front; look where it is and press it there";
const IN_THE_DOCK: &str = "that window would come out of the Dock before the one that the user is in, so nothing was \
                           done";

/// The most names a model gets to choose from.
pub(super) const NAMES: usize = 40;

/// The most letters of each.
const LETTERS: usize = 60;

/// What a tab or a window takes from the user when a line goes there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Takes {
    /// It comes to the front.
    Front,
    /// The keys of its app, which stays where it is.
    Keys,
    Nothing,
}

impl Runner {
    pub(super) fn tab(&mut self, wanted: &Wanted, scope: &Scope, ticket: &Ticket) -> Result<Done, Refusal> {
        let mut apps = self.apps_in(scope)?;
        if let Wanted::OfTheTerminal(_) = wanted {
            apps.retain(|app| app.bundle.as_deref().is_some_and(is_terminal));
            apps.truncate(1);
        }
        let is_it = |open: &str| matches!(wanted, Wanted::Named(name) if fit(name, open) == Some(Fit::BEST));
        let mut open = what_is_open(&*self.desk, apps, is_it);
        // An app that was busy can have it.
        if ticket.holds() && the_one(wanted, &open).is_err() {
            ask_again(&*self.desk, &mut open, SAYS_ALL_WITHIN, ticket);
        }
        if !ticket.holds() {
            return Err(Refusal::new(NotDone::Interrupted));
        }
        let (app, goal) = the_one(wanted, &open)?;
        if scope.mode == Mode::DryRun {
            return Ok(Done::since(Instant::now()));
        }
        if let Some(tab) = goal.tab {
            // Whoever names it may want to see it.
            self.came_up.is_theirs(&tab.button);
        }
        match scope.mode {
            Mode::Drive => self.go_to(app, &goal, Takes::Front, ticket),
            _ => self.go_behind(app, &goal, ticket),
        }
    }

    /// The user goes on in the window that they are in, also when that is one of the same app.
    fn go_behind(&mut self, app: &App, goal: &Goal, ticket: &Ticket) -> Result<Done, Refusal> {
        let since = self.begins(Some(app.pid));
        let is_beside = self.is_beside(app.pid, goal);
        let refused = |why| Err(Refusal::saying(NotDone::NotInBackground, why));
        if goal.tab.is_some_and(|tab| tab.is_on != Some(true)) && self.is_at_work_in(goal.window, &since) {
            return refused(THEIR_PAGE);
        }
        if is_beside && goal.is_in_the_dock() {
            return refused(IN_THE_DOCK);
        }
        let takes = if is_beside { Takes::Nothing } else { Takes::Keys };
        let done = self.go_to(app, goal, takes, ticket)?;
        // With the tabs of macOS that is another window than before.
        let main = if is_beside {
            None
        } else {
            main_of(&self.desk.glance(app.pid))
        };
        self.works_in_tab(main.unwrap_or_else(|| goal.window.clone()), since);
        Ok(done)
    }

    /// Whether its app is in front with another window. One that is busy may be.
    fn is_beside(&self, app: i32, goal: &Goal) -> bool {
        let root = self.desk.glance(app);
        let is_it = |main: Option<Handle>| {
            main.or_else(|| root.element("AXFocusedWindow"))
                .is_none_or(|main| main.is(&**goal.window))
        };
        self.is_in_front(app) && !said(&root, "AXMainWindow").is_ok_and(is_it)
    }

    /// Those that a line may act in, as they were used last.
    pub(super) fn apps_in(&self, scope: &Scope) -> Result<Vec<App>, Refusal> {
        let only = scope.app.as_ref();
        let only = only.map(|app| self.process_of(app).ok_or_else(no_app)).transpose()?;
        Ok(apps_by_use(&*self.desk, only.map(|app| app.pid)))
    }

    pub(super) fn go_to(&mut self, app: &App, goal: &Goal, takes: Takes, ticket: &Ticket) -> Result<Done, Refusal> {
        let asked = Instant::now();
        let mut done = Done::since(asked);
        let process = self.desk.process(app.pid).ok_or_else(no_app)?;
        self.keep(One::Shown(process), ticket)?;
        self.may_come_up(|_| is_chat(app) || is_called_a_chat(goal.name), ticket)?;
        let in_front = takes == Takes::Front;
        let is_behind = takes == Takes::Keys && !self.is_in_front(app.pid) && !goal.is_in_the_dock();
        let is_main = is_behind && self.makes_main(goal.window, ticket);
        let is_taken = goal.show(takes, is_main);
        if is_taken && in_front && !self.is_front(process) && ticket.holds() {
            self.call_forward(app).map_err(|refused| refused.since(asked))?;
        }
        let is_there = is_taken && self.comes_up(goal, process, takes, ticket, &mut done.at);
        if !ticket.holds() || !is_there {
            let refused = Refusal::saying(NotDone::TabFailed, NOT_THERE).unless_stopped(ticket);
            return Err(refused.since(asked));
        }
        done.stayed_behind = !in_front && !self.is_front(process);
        match in_front {
            true => done.opened = Some(app.name.clone()),
            // It stays behind, so nothing else says where the next keys go.
            false => self.went_to(process),
        }
        Ok(done)
    }

    /// Whether it shows in time. `not_yet` is then the last moment when it did
    /// not, so that no older picture is taken for it.
    fn comes_up(&self, goal: &Goal, app: Process, takes: Takes, ticket: &Ticket, not_yet: &mut Instant) -> bool {
        let (elements, until) = (self.desk.glance(app.pid), Instant::now() + SHOWS_WITHIN);
        loop {
            let now = Instant::now();
            if (takes != Takes::Front || self.is_front(app)) && goal.is_shown(&elements, takes, until) {
                return true;
            }
            if now >= until || !ticket.rest(LOOK) {
                return false;
            }
            *not_yet = now;
        }
    }
}

impl Goal<'_> {
    fn is_in_the_dock(&self) -> bool {
        matches!(self.window.get("AXMinimized"), Some(Attribute::Flag(true)))
    }

    /// Whether the app took it. The window comes first: when each tab is a
    /// window of its own, that one is of the tab that was on, and would bring it
    /// back. `is_main`: it is before the others of its app. Once more would bring
    /// it over what the user reads beside it.
    fn show(&self, takes: Takes, is_main: bool) -> bool {
        if takes != Takes::Nothing {
            if self.is_in_the_dock() {
                self.window.set("AXMinimized", Attribute::Flag(false));
            }
            if !is_main {
                self.window.set("AXMain", Attribute::Flag(true));
            }
        }
        if takes == Takes::Front {
            self.window.perform("AXRaise");
        }
        let tab = self.tab.filter(|tab| tab.is_on != Some(true));
        tab.is_none_or(|tab| tab.button.perform("AXPress"))
    }

    /// The main window of its app is that one, or has that tab on. Beside the one of the user it is no main window.
    fn is_shown(&self, app: &Handle, takes: Takes, until: Instant) -> bool {
        let main = match takes {
            Takes::Nothing => Some(self.window.clone()),
            _ => main_of(app),
        };
        let Some(main) = main else { return false };
        let Some(tab) = self.tab else {
            return main.is(&**self.window);
        };
        // The bar can be another now, as that of another window.
        let is_it = |place: usize, now: &Tab| match self.place {
            Some(wanted) => place == wanted,
            None => now.button.is(&*tab.button) || plain(&now.name) == plain(&tab.name),
        };
        let mut tabs = tabs_in(&main, until).into_iter().enumerate();
        tabs.any(|(place, now)| now.is_on != Some(false) && is_it(place, &now))
    }
}

/// The window that an app shows before its others. The keys can still be in one of them.
pub(super) fn main_of(app: &Handle) -> Option<Handle> {
    app.element("AXMainWindow").or_else(|| app.element("AXFocusedWindow"))
}

/// The tab or the window that is wanted, of these.
fn the_one<'a>(wanted: &Wanted, open: &'a [Open]) -> Result<(&'a App, Goal<'a>), Refusal> {
    match wanted {
        Wanted::Named(name) => meant(name, open).ok_or_else(|| there_is(open)),
        Wanted::OfTheTerminal(nth) => at_place(*nth, open.first()),
    }
}

/// Of those that fit equally well it is the one that was used last.
fn meant<'a>(wanted: &str, open: &'a [Open]) -> Option<(&'a App, Goal<'a>)> {
    let goals = open
        .iter()
        .flat_map(|Open { app, windows, .. }| goals(app, windows).map(move |goal| (app, goal)));
    let fitting = goals.filter_map(|(app, goal)| Some((fit(wanted, goal.name)?, app, goal)));
    let (_, app, goal) = fitting.min_by_key(|(fit, ..)| *fit)?;
    Some((app, goal))
}

/// The tab at that place of the front window. A window without a bar has one.
fn at_place(nth: Nth, terminal: Option<&Open>) -> Result<(&App, Goal<'_>), Refusal> {
    let none = |why: String| Refusal::saying(NotDone::NoTab, &why);
    let front = terminal.and_then(|Open { app, windows, .. }| Some((app, windows.first()?)));
    let (app, front) = front.ok_or_else(|| none("no terminal has a window".into()))?;
    let counted = match nth {
        Nth::At(nth) => usize::from(nth),
        Nth::Last => front.tabs.len(),
    };
    let place = counted.saturating_sub(1);
    let tab = front.tabs.get(place);
    if tab.is_none() && (place > 0 || !front.tabs.is_empty()) {
        return Err(none(match front.tabs.len() {
            0 => format!("{} does not tell its tabs; press cmd+{nth} there may do it", app.name),
            all => has_tabs(&app.name, all),
        }));
    }
    let goal = Goal {
        window: &front.window,
        name: &front.name,
        tab,
        place: tab.map(|_| place),
    };
    Ok((app, goal))
}

/// Nobody has the name. It says what a model can choose from: of every app some.
fn there_is(open: &[Open]) -> Refusal {
    let named = open
        .iter()
        .map(|Open { app, windows, .. }| (&*app.name, names(windows)));
    let named: Vec<_> = named.filter(|(_, names)| !names.is_empty()).take(NAMES).collect();
    let told = |most: usize| named.iter().map(|(_, names)| names.len().min(most)).sum::<usize>();
    let most = (1..=NAMES).rev().find(|most| told(*most) <= NAMES).unwrap_or(1);
    let apps = named.iter().map(|(app, names)| listed(app, names, most));
    match apps.collect::<Vec<_>>().join("; ") {
        none if none.is_empty() => Refusal::new(NotDone::NoTab),
        names => Refusal::saying(NotDone::NoTab, names),
    }
}

/// `Mail: "Inbox", "Sent" and 3 more`. `of`: where they are.
pub(super) fn listed(of: &str, names: &[impl AsRef<str>], most: usize) -> String {
    let quoted = names.iter().take(most).map(|name| quote(&shortened(name.as_ref())));
    let more = match names.len().saturating_sub(most) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    format!("{of}: {}{more}", quoted.collect::<Vec<_>>().join(", "))
}

fn shortened(name: &str) -> String {
    match name.char_indices().nth(LETTERS) {
        None => name.into(),
        Some(_) => name.chars().take(LETTERS - 1).chain(['…']).collect(),
    }
}

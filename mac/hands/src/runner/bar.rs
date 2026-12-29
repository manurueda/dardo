//! Which tab of a browser is on. All its pages have one window, so that alone does not say whose page has the keys.

use std::time::{Duration, Instant};

use dardo_system::Handle;

use super::Runner;
use crate::tabs::{is_on, tabs_in};

/// For a browser to say which tabs a window has. What it did not say by then is asked again.
const TELLS_WITHIN: Duration = Duration::from_millis(400);

/// The tabs of a window, by their buttons. None at all: that is no browser, or it hides its bar.
#[derive(Clone, Default)]
pub(super) struct Tabs {
    pub on: Option<Handle>,
    pub all: Vec<Handle>,
    /// A link has opened, and its tab is not there yet.
    pub is_coming: bool,
}

/// What became of the tab that was on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Turned {
    /// It is on.
    Not,
    /// One is on that was not there.
    ToNew,
    /// It has closed, and one is on that was there.
    Closed,
    /// It is there, and another one is on that was there, too.
    ToOlder,
}

/// A window that somebody has looked at, and what it had.
pub(super) struct Seen {
    window: Handle,
    tabs: Tabs,
    /// Of a browser without a bar, which has another title once another tab is on. `None`: it is no browser.
    title: Option<String>,
}

impl Runner {
    /// To look for them takes some fifty questions. While the one that was on still is, it is a single one.
    pub(super) fn tabs_of(&self, window: &Handle) -> Tabs {
        let mut seen = self.seen.borrow_mut();
        let known = seen.iter().position(|seen| seen.window.is(&**window));
        if let Some(known) = known {
            if seen[known].is_so_still() {
                return seen[known].tabs.clone();
            }
            seen.swap_remove(known);
        }
        let until = Instant::now() + TELLS_WITHIN;
        let is_browser = self.is_browser(window.pid());
        let all = if is_browser { tabs_in(window, until) } else { vec![] };
        let on = all
            .iter()
            .find(|tab| tab.is_on == Some(true))
            .map(|tab| tab.button.clone());
        let tabs = Tabs {
            on,
            all: all.into_iter().map(|tab| tab.button).collect(),
            is_coming: false,
        };
        let title = is_browser.then(|| window.text("AXTitle").unwrap_or_default());
        if Instant::now() < until {
            seen.push(Seen {
                window: window.clone(),
                tabs: tabs.clone(),
                title,
            });
        }
        tabs
    }

    pub(in crate::runner) fn is_browser(&self, app: i32) -> bool {
        let path = self.desk.running(app).and_then(|app| app.path);
        path.is_some_and(|path| self.workspace.is_browser(&path))
    }
}

impl Seen {
    fn is_so_still(&self) -> bool {
        match (&self.tabs.on, &self.title) {
            (Some(on), _) => is_on(on) == Some(true),
            (None, Some(title)) => self.window.text("AXTitle").unwrap_or_default() == *title,
            (None, None) => true,
        }
    }
}

impl Tabs {
    pub(super) fn has(&self, button: &Handle) -> bool {
        self.all.iter().any(|tab| tab.is(&**button))
    }

    pub(super) fn is_on(&self, button: &Handle) -> bool {
        self.on.as_ref().is_some_and(|on| on.is(&**button))
    }

    pub(super) fn turned(&self, before: &Tabs) -> Turned {
        match (&before.on, &self.on) {
            (None, None) => Turned::Not,
            (Some(was), Some(on)) if was.is(&**on) => Turned::Not,
            (_, Some(on)) if !before.has(on) => Turned::ToNew,
            (Some(was), _) if !self.has(was) => Turned::Closed,
            _ => Turned::ToOlder,
        }
    }
}

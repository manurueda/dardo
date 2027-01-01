//! What a line opens can come to the front late, or never. The line ends once it is there,
//! and what is typed next is for that one and for nobody else: often a terminal is there
//! still, with an agent in it that takes a text for an order.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use dardo_lines::keys::{Key, unside};
use dardo_lines::links::file_in;
use dardo_protocol::{Mode, NotDone};
use dardo_system::{App, Process, Window};

use super::Runner;
use super::apps::presses_in_front;
use super::open::SHOWS_WITHIN;
use super::send::{FORWARD, is_so_within};
use crate::brake::Ticket;
use crate::echo::app_of;
use crate::order::{Action, Order, Refusal, Scope};
use crate::places::is_same;
use crate::plan::To;
use crate::tabs::shown_by;
use crate::web::address_in;

/// So long after a line asked for it, as on Windows and on Linux.
const COMES_WITHIN: Duration = Duration::from_secs(10);
/// For a browser to say which page it shows.
const TELLS_WITHIN: Duration = Duration::from_millis(200);
const FINDER: &str = "com.apple.finder";
/// Between an app that has ended and the next one in front, macOS can name this one.
const LOGIN_WINDOW: &str = "com.apple.loginwindow";

/// What the last line opened, for the next ones.
pub(super) struct Awaited {
    pub name: String,
    /// `None`: it ended at once. What it opened in turn can still come.
    pub app: Option<Process>,
    pub asked: Instant,
    pub brings: Brings,
    /// Once the user has stopped the lines, the next ones go where they are.
    pub ticket: Ticket,
    pub before: Before,
}

/// What is there a moment after its app. Until then the keys go to what it showed before.
pub(super) enum Brings {
    /// It is the app itself, or a page of its settings.
    Nothing,
    Tab,
    File(PathBuf),
    /// The same in a browser: its window is there, and empty, before the page is.
    Page(PathBuf),
}

/// How it was before the line.
pub(super) struct Before {
    /// Who was in front, and who had the keys: a panel over it can have them.
    there: [Option<i32>; 2],
    /// Whose window was the first.
    first: Option<i32>,
    /// The numbers of all ordinary windows.
    windows: Vec<u32>,
    ran: Vec<i32>,
}

/// Where the next keys would go.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Goes {
    There,
    /// Into a question of macOS: whether the app may use the microphone, for one.
    ToMacos,
    Elsewhere,
}

impl Runner {
    /// `running`: all apps now. Right after one has ended macOS can still name it, or nobody: then
    /// the one before is the app of the first window.
    pub(super) fn before_it_opens(&self, running: &[App]) -> Before {
        let front = self.desk.front().map(|app| app.pid);
        let windows = self.desk.windows().into_iter();
        let windows: Vec<Window> = windows.filter(Window::is_ordinary).collect();
        let first = windows.first().map(|window| window.pid);
        Before {
            there: [
                front.filter(|app| self.desk.runs(*app)).or(first),
                app_of(&*self.desk, To::System),
            ],
            first,
            windows: windows.iter().map(|window| window.id).collect(),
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
            // Nobody knows whether something comes of one that has ended, and nothing does
            // before the user has answered macOS.
            let is_over = awaited.app.is_none_or(|app| !self.is_running(app));
            let is_there = is_over || self.goes(awaited) != Goes::Elsewhere;
            if !is_there {
                not_yet = Some(now);
            }
            is_there
        });
        not_yet
    }

    /// The app that a line opened runs, and is not there. `false`, too: nobody knows.
    pub(super) fn is_missing(&self) -> bool {
        let runs = |awaited: &&Awaited| awaited.app.is_some_and(|app| self.is_running(app));
        let awaited = self.awaited.as_ref().filter(runs);
        awaited.is_some_and(|awaited| self.goes(awaited) == Goes::Elsewhere)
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
        let mut goes = Goes::Elsewhere;
        let is_there = is_so_within(FORWARD, ticket, || {
            goes = self.goes(awaited);
            goes == Goes::There
        });
        if is_there {
            // Some never tell which tab is the new one, or which file they show.
            let has_started = |app: Process| !awaited.before.ran.contains(&app.pid);
            let within = match awaited.brings {
                Brings::Page(_) if awaited.app.is_some_and(has_started) => COMES_WITHIN,
                _ => SHOWS_WITHIN,
            };
            let left = within.saturating_sub(awaited.asked.elapsed());
            is_so_within(left, ticket, || self.has_brought(awaited));
            self.awaited = None;
            return Ok(());
        }
        let why = match goes {
            Goes::ToMacos => "macOS asks the user something first, so nothing was typed or pressed".into(),
            _ => format!(
                "{} is not in front, so nothing was typed or pressed. If that was for another app, click there first",
                awaited.name
            ),
        };
        self.let_go();
        Err(Refusal::saying(NotDone::OpenTimeout, why).unless_stopped(ticket))
    }

    fn has_brought(
        &self,
        Awaited {
            app, brings, before, ..
        }: &Awaited,
    ) -> bool {
        match (brings, app) {
            (Brings::Tab, _) => self.came_up.is_known(),
            (Brings::File(path), Some(app)) => {
                self.has_new_window(app.pid, &before.windows) || self.shows_file(app.pid, path)
            }
            (Brings::Page(path), Some(app)) => self.shows_file(app.pid, path),
            _ => true,
        }
    }

    /// Its front one was not there before.
    fn has_new_window(&self, app: i32, before: &[u32]) -> bool {
        let windows = self.desk.windows();
        let mut its = windows
            .iter()
            .filter(|window| window.pid == app && window.is_ordinary());
        its.next().is_some_and(|window| !before.contains(&window.id))
    }

    /// The window with the keys says so: a browser of its page, most others of their document.
    fn shows_file(&self, app: i32, path: &Path) -> bool {
        let shown = || {
            let window = shown_by(&self.desk.glance(app))?;
            file_in(&address_in(&window, Instant::now() + TELLS_WITHIN)?)
        };
        shown().is_some_and(|shown| is_same(Path::new(&shown), path))
    }

    fn goes(&self, Awaited { app, before, .. }: &Awaited) -> Goes {
        // For a moment macOS still names an app that has ended, and the keys go to the next one.
        let named = app_of(&*self.desk, To::System);
        let Some(named) = named.filter(|named| self.desk.runs(*named)) else {
            return Goes::Elsewhere;
        };
        // What a helper has that nobody sees, `take_back_the_front` gives to the app that they see.
        let keys = match (self.desk.front(), self.desk.active()) {
            (Some(seen), Some(active)) if seen != active => seen.pid,
            _ => named,
        };
        let was_there = before.there.contains(&Some(keys)) || keys != named && before.first == Some(keys);
        let is_there = match app.filter(|app| self.is_running(*app)) {
            _ if self.is_macos_asking(named) => return Goes::ToMacos,
            // While it shows nothing yet, the front would go back to the one before.
            Some(app) if app.pid == keys => self.front() == Some(app) || !self.is_front(app),
            Some(app) if self.is_part_of(app.pid, keys) => true,
            // macOS can be a second late to say who is in front.
            _ if was_there => false,
            // A panel over it can have the keys, or an app that came because of it.
            Some(app) => self.front() == Some(app) || !before.ran.contains(&keys),
            // Some only start another app and end, or hand over to one that runs. When one
            // breaks, macOS can show the Finder.
            None => {
                let is = |app, bundle| {
                    let its = self.desk.running(app).and_then(|app| app.bundle);
                    its.as_deref() == Some(bundle)
                };
                !is(named, LOGIN_WINDOW) && !is(keys, FINDER)
            }
        };
        if is_there { Goes::There } else { Goes::Elsewhere }
    }

    /// The windows of some apps are of another program in their folder, as those of Steam.
    /// One with a place in the Dock is an app by itself, as the Simulator in Xcode.
    fn is_part_of(&self, app: i32, keys: i32) -> bool {
        let part = self.desk.running(keys).filter(|part| !part.in_dock);
        let paths = part
            .and_then(|part| part.path)
            .zip(self.desk.running(app).and_then(|app| app.path));
        paths.is_some_and(|(part, app)| part.starts_with(app))
    }

    /// In a window of the program that has the keys.
    fn is_macos_asking(&self, keys: i32) -> bool {
        let windows = self.desk.windows();
        let mut its = windows.iter().filter(|window| window.pid == keys);
        its.any(Window::is_a_question_of_macos)
    }
}

/// A menu is one of the app in front, too.
pub(super) fn is_for_the_front(order: &Order, scope: &Scope) -> bool {
    let is_whole = scope.mode == Mode::Drive && scope.app.is_none();
    presses_in_front(order, scope) || is_whole && matches!(order, Order::Choose(_))
}

/// The line itself says which app gets the next keys.
pub(super) fn goes_elsewhere(order: &Order) -> bool {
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

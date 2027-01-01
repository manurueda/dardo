//! What the apps have open: their windows and the tabs in them, by their names.

use std::iter;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use dardo_system::{App, Desk, Handle};

use crate::brake::Ticket;
use crate::tabs::{AppWindow, Tab, all_windows_of, windows_of};
use crate::web::browser_windows_of;

/// How long an app may take to tell its windows and tabs.
const TELLS_WITHIN: Duration = Duration::from_millis(400);

/// How much later its last answer may come.
const LAST_ANSWER: Duration = Duration::from_millis(200);

/// How soon a stop is heard while somebody is waited for.
const LOOK: Duration = Duration::from_millis(20);

/// What an app has open.
pub struct Open {
    pub app: App,
    pub windows: Vec<AppWindow>,
    /// It has said all of it in time. An app that is busy for a moment says nothing, or half.
    is_all: bool,
}

/// A tab, or a window by itself.
pub struct Goal<'a> {
    pub window: &'a Handle,
    pub name: &'a str,
    pub tab: Option<&'a Tab>,
    /// Where it is in its bar, when that was all they said.
    pub place: Option<usize>,
}

/// Of all windows and tabs, each once, as they were used last. `only`: of this
/// app and of no other.
pub fn names_open_now(desk: &dyn Desk, only: Option<i32>) -> Vec<String> {
    let open = what_is_open(desk, apps_by_use(desk, only), |_| false);
    let names = names(open.iter().flat_map(|open| &open.windows));
    names.into_iter().map(str::to_owned).collect()
}

/// The app in front, then the others as they were used last: that is how their
/// windows lie. Those that have none on the screens come at the end.
pub fn apps_by_use(desk: &dyn Desk, only: Option<i32>) -> Vec<App> {
    let mut apps = desk.apps();
    if let Some(only) = only {
        apps.retain(|app| app.pid == only);
        return apps;
    }
    let ordinary = desk.windows().into_iter().filter(|window| window.layer == 0);
    let front = desk.front().map(|app| app.pid);
    let used: Vec<i32> = front.into_iter().chain(ordinary.map(|window| window.pid)).collect();
    let place = |app: &App| used.iter().position(|pid| *pid == app.pid);
    let own = std::process::id() as i32;
    apps.retain(|app| app.pid != own && (app.in_dock || place(app).is_some()));
    apps.sort_by_key(|app| place(app).unwrap_or(usize::MAX));
    apps
}

/// Nobody waits for the others when an app has a name that is `enough`.
pub fn what_is_open(desk: &dyn Desk, apps: Vec<App>, enough: impl Fn(&str) -> bool) -> Vec<Open> {
    let is_enough = |app: &App, windows: &[AppWindow]| goals(app, windows).any(|goal| enough(goal.name));
    all_at_once(desk, apps, windows_of, is_enough)
}

/// Those once more that have not said all, each for as long as `within`: a browser that loads a page
/// answers nobody for a moment, and its tabs are there all the same. Nobody waits after a stop.
pub fn ask_again(desk: &dyn Desk, open: &mut [Open], within: Duration, ticket: &Ticket) {
    let windows = desk.windows();
    let has_one = |pid| windows.iter().any(|window| window.pid == pid && window.layer == 0);
    let is_busy = |open: &&mut Open| !open.is_all || open.windows.is_empty() && has_one(open.app.pid);
    let until = Instant::now() + within;
    let asked = open.iter_mut().filter(is_busy).map(|open| {
        let (app, (told, heard)) = (desk.elements(open.app.pid), channel());
        // Nobody listens any more when it takes too long.
        thread::spawn(move || told.send(windows_of(&app, until)));
        (open, heard)
    });
    let left = || match ticket.holds() {
        true => (until + LAST_ANSWER).saturating_duration_since(Instant::now()),
        false => Duration::ZERO,
    };
    // All of them are asked before one is waited for.
    for (open, heard) in asked.collect::<Vec<_>>() {
        let told = loop {
            let left = left();
            match heard.recv_timeout(left.min(LOOK)) {
                Err(RecvTimeoutError::Timeout) if !left.is_zero() => {}
                told => break told.unwrap_or_default(),
            }
        };
        if !told.is_empty() {
            open.windows = told;
        }
    }
}

/// All that everybody has open, for a question that can wait for `within`, and
/// the names of those that did not say it by then. With many agents at work a
/// terminal with ten tabs takes longer for them than a glance. Each is asked
/// again until it has said all.
pub fn all_that_is_open(desk: &dyn Desk, within: Duration) -> (Vec<Open>, Vec<String>) {
    let until = Instant::now() + within;
    let apps = apps_by_use(desk, None);
    let asks = |app: &App| {
        let (app, (told, heard)) = (desk.elements(app.pid), channel());
        let mut again = iter::repeat(()).take_while(move |()| Instant::now() < until);
        // Nobody listens any more when it takes too long.
        thread::spawn(move || told.send(again.find_map(|()| all_windows_of(&app, until))));
        heard
    };
    let asked: Vec<_> = apps.iter().map(asks).collect();
    let left = || (until + LAST_ANSWER).saturating_duration_since(Instant::now());
    let mut silent = vec![];
    let open = iter::zip(apps, asked).map(|(app, heard)| {
        let windows = heard.recv_timeout(left()).ok().flatten();
        let is_all = windows.is_some();
        silent.extend((!is_all).then(|| app.name.clone()));
        let windows = windows.unwrap_or_default();
        Open { app, windows, is_all }
    });
    let open = open.collect();
    (open, silent)
}

/// The same of browsers, with the page that each window shows. `enough`: by the
/// address of such a page.
pub fn what_browsers_show(desk: &dyn Desk, browsers: Vec<App>, enough: impl Fn(&str) -> bool) -> Vec<Open> {
    let shows = |window: &AppWindow| window.page.as_deref().is_some_and(&enough);
    all_at_once(desk, browsers, browser_windows_of, |_, windows| {
        windows.iter().any(shows)
    })
}

/// All apps are asked at once. Nobody waits for the others when one has
/// `enough`, and none before it has, and an app that hangs has nothing.
fn all_at_once(
    desk: &dyn Desk,
    apps: Vec<App>,
    windows_of: fn(&Handle, Instant) -> Vec<AppWindow>,
    enough: impl Fn(&App, &[AppWindow]) -> bool,
) -> Vec<Open> {
    let until = Instant::now() + TELLS_WITHIN;
    let (told, heard) = channel();
    for (i, app) in apps.iter().enumerate() {
        let (app, told) = (desk.glance(app.pid), told.clone());
        // Nobody listens any more when it takes too long.
        thread::spawn(move || {
            let windows = windows_of(&app, until);
            told.send((i, (windows, Instant::now() < until)))
        });
    }
    drop(told);
    let mut known: Vec<Option<(Vec<AppWindow>, bool)>> = apps.iter().map(|_| None).collect();
    let left = || (until + LAST_ANSWER).saturating_duration_since(Instant::now());
    while let Ok((i, said)) = heard.recv_timeout(left()) {
        known[i] = Some(said);
        let mut first = iter::zip(&apps, &known).map_while(|(app, said)| Some((app, &said.as_ref()?.0)));
        if first.any(|(app, windows)| enough(app, windows)) {
            break;
        }
    }
    let known = known.into_iter().map(Option::unwrap_or_default);
    iter::zip(apps, known)
        .map(|(app, (windows, is_all))| Open { app, windows, is_all })
        .collect()
}

/// As they were used last, as far as can be known: of a window the tab that is
/// on. The windows come after the tabs, since most are called as one in them,
/// and then the front one as that of its app: few have its name.
pub fn goals<'a>(app: &'a App, windows: &'a [AppWindow]) -> impl Iterator<Item = Goal<'a>> {
    let tabs = windows.iter().flat_map(|AppWindow { window, tabs, .. }| {
        let (on, off): (Vec<&Tab>, Vec<&Tab>) = tabs.iter().partition(|tab| tab.is_on == Some(true));
        let tabs = on.into_iter().chain(off);
        tabs.map(move |tab| Goal {
            window,
            name: &tab.name,
            tab: Some(tab),
            place: None,
        })
    });
    let by_itself = |AppWindow { window, .. }: &'a AppWindow, name: &'a str| Goal {
        window,
        name,
        tab: None,
        place: None,
    };
    let own = windows.iter().map(move |window| by_itself(window, &window.name));
    let of_the_app = windows.first().map(|window| by_itself(window, &app.name));
    tabs.chain(own).chain(of_the_app)
}

/// Each once: of a window its tabs, or its own when it has none.
pub fn names<'a>(windows: impl IntoIterator<Item = &'a AppWindow>) -> Vec<&'a str> {
    let mut names = Vec::new();
    for window in windows {
        let own = window.tabs.is_empty().then_some(&*window.name);
        for name in window.tabs.iter().map(|tab| &*tab.name).chain(own) {
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use std::slice;

    use dardo_system::testing::{FakeDesk, FakeElement};
    use dardo_system::{Attribute, Rect};

    use super::*;
    use crate::brake::Brake;

    const CHAT: i32 = 600;

    /// What is known of Chat once it was asked again, which has a window by the name of Ana. `known`:
    /// what it had told before.
    fn after(is_all: bool, known: &[&str], is_on_screen: bool) -> Vec<String> {
        let desk = FakeDesk::new();
        desk.open_app(CHAT, "Chat", "org.example.chat");
        if is_on_screen {
            desk.open_window(1, CHAT, Rect::new(0.0, 0.0, 300.0, 200.0));
        }
        let window = FakeElement::new("AXWindow").titled("Ana");
        let app = FakeElement::new("AXApplication")
            .of(CHAT)
            .around(slice::from_ref(&window));
        desk.describe(CHAT, app.with("AXWindows", Attribute::Elements(vec![window.clone()])));
        let told = |name: &&str| AppWindow {
            window: window.clone(),
            name: name.to_string(),
            tabs: vec![],
            page: None,
        };
        let mut open = [Open {
            app: (&desk as &dyn Desk).running(CHAT).unwrap(),
            windows: known.iter().map(told).collect(),
            is_all,
        }];
        ask_again(&desk, &mut open, Duration::from_secs(60), &Brake::default().ticket());
        names(&open[0].windows).into_iter().map(str::to_owned).collect()
    }

    #[test]
    fn who_was_busy_is_asked_again_and_nobody_else() {
        assert_eq!(after(false, &[], false), ["Ana"], "it said nothing in time");
        assert_eq!(after(false, &["Bob"], true), ["Ana"], "it said half");
        assert_eq!(after(true, &[], true), ["Ana"], "a window of it is on the screen");
        assert!(after(true, &[], false).is_empty(), "it has none");
        assert_eq!(after(true, &["Bob"], true), ["Bob"], "it has said all");
    }

    #[test]
    fn nobody_waits_for_an_app_that_hangs_once_they_have_stopped_it() {
        let (desk, brake) = (FakeDesk::new(), Brake::default());
        desk.open_app(CHAT, "Chat", "org.example.chat");
        let (ticket, start) = (brake.ticket(), Instant::now());
        let hangs = FakeElement::new("AXApplication").of(CHAT).meanwhile(move || {
            brake.pull();
            thread::sleep(Duration::from_secs(60));
        });
        desk.describe(CHAT, hangs);
        let mut open = [Open {
            app: (&desk as &dyn Desk).running(CHAT).unwrap(),
            windows: vec![],
            is_all: false,
        }];
        ask_again(&desk, &mut open, Duration::from_secs(60), &ticket);
        assert!(start.elapsed() < Duration::from_secs(30), "{:?}", start.elapsed());
    }
}

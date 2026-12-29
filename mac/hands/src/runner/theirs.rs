//! Keys for an app go to its window that has them. While Dardo works behind the windows, that can be one where the user
//! writes. So the window of the last line is remembered, and of a browser its tab, too, and no key goes to another one
//! that only the user can have gone to.

use std::process;

use dardo_protocol::NotDone;
use dardo_system::{Answer, Attribute, Handle, Point, Process, Unanswered, Window};

use super::Runner;
use super::bar::{Tabs, Turned};
use super::behind::{LOWEST, told_of};
use super::send::{FORWARD, is_so_within};
use super::tab::main_of;
use crate::brake::Ticket;
use crate::find::is_near;
use crate::order::Refusal;
use crate::plan::To;
use crate::view::DEEP;

const THEIRS: &str = "another window of that app has its keys, so nothing was done; press or type into what is in this \
                      one by its name, or the user has to click into it";
const THEIR_TAB: &str = "another tab of that window is on, so nothing was done; go to yours with tab and its name, or \
                         press or type into what is in this one by its name";
const OVER_IT: &str = "another window of that app is at that place now, so nothing was done; press or type into what \
                       you mean by its name, or go to its window with tab and its name";
const BUSY: &str = "that app does not answer, and another of its windows may have its keys, so nothing was done; try it \
                    again in a moment";
pub(super) const THEIR_PAGE: &str = "the user is at work in that window, and another tab would take its page from them, so \
                          nothing was done";

/// How the Mac was when a line began.
pub(super) struct Since {
    /// How often the user had touched it.
    touches: u32,
    /// The numbers of the windows on the screens.
    windows: Vec<u32>,
    /// The one with the keys in the app of the line: the user is there, or was.
    keys: Vec<Handle>,
    /// For a link: the main windows of the browsers that may open it.
    tabs: Vec<(Handle, Tabs)>,
}

/// The window that the lines work in.
#[derive(Clone)]
pub(super) struct WorksIn {
    pub(super) window: Handle,
    /// Its number on the screens, if somebody knows it.
    number: Option<u32>,
    pub(super) tabs: Tabs,
    /// How often the user had touched the Mac by then.
    touches: u32,
    /// How often they had come to its app. `None`: they were in it.
    visits: Option<u32>,
    /// The windows on the screens when the line began.
    pub(super) before: Vec<u32>,
    /// The line named something in it. If not, it had the keys, and some went there.
    is_named: bool,
    /// Those that had the keys while a line worked in another one: there the user writes.
    theirs: Vec<Handle>,
    /// The tabs that lines have named something in.
    named: Vec<Handle>,
}

impl Runner {
    /// `app`: that of the line. `None`: nobody knows it yet, and it can be the one in front.
    pub(super) fn begins(&self, app: Option<i32>) -> Since {
        let touches = self.moves();
        let app = app.or_else(|| self.desk.front().map(|front| front.pid));
        let keys = app.and_then(|app| self.window_with_keys(&self.desk.glance(app)).ok()?);
        Since {
            touches,
            keys: keys.map(|(window, _)| window).into_iter().collect(),
            windows: self.numbers(),
            tabs: vec![],
        }
    }

    /// One of these is about to open a link. Behind the windows its tab can come up after the line.
    pub(super) fn looks_at_tabs(&self, since: &mut Since, apps: &[Process]) {
        let browsers = apps.iter().filter(|app| self.is_browser(app.pid));
        let windows = browsers.filter_map(|app| main_of(&self.desk.glance(app.pid)));
        since.tabs = windows.map(|window| (window.clone(), self.tabs_of(&window))).collect();
    }

    /// The line is about this element of an app, and the next ones go on in its window.
    pub(super) fn works_in(&mut self, app: i32, element: Handle) -> Result<(), Refusal> {
        let there = self.window_of(app, element.clone());
        self.names(there, Some(element), self.begins(Some(app)))
    }

    /// The same for what an app has at a place. Whoever chose it saw something else there if the user has brought another
    /// window over it since, or has put on another tab.
    pub(super) fn works_at(&mut self, app: &Handle, place: Point) -> Result<(), Refusal> {
        let its_window = || Some(told_of(app, &self.desk.window_of(app.pid(), place)?)?.0);
        let element = app.at(place);
        let there = element.clone().and_then(|there| self.window_of(app.pid(), there));
        // Not every app says what is there.
        let there = there.or_else(|| self.window_of(app.pid(), its_window()?));
        let window = there.as_ref().map(|(window, _)| window.clone());
        if let Some(window) = &window {
            let is_ours = self.is_as_it_was(window, element.as_ref());
            is_ours.map_err(|why| Refusal::saying(NotDone::NotInBackground, why))?;
        }
        self.names(there, element.or(window), self.begins(Some(app.pid())))
    }

    /// The same for a line that has gone to a tab, or to a window by its name.
    pub(super) fn works_in_tab(&mut self, window: Handle, since: Since) {
        // It is on already, so nobody loses a page.
        let _ = self.names(Some((window.clone(), None)), Some(window), since);
    }

    /// The lines have a window in that app, and it has shown no new one since. The one that comes before its others can
    /// be that of the user.
    pub(super) fn goes_on_there(&self, app: i32, since: &Since) -> bool {
        let is_new = |one: Window| one.pid == app && one.is_ordinary() && !since.windows.contains(&one.id);
        self.last_in(app).is_some() && !self.desk.windows().into_iter().any(is_new)
    }

    /// The same for a line that has opened something. With the tabs of macOS that is another window than before. But the
    /// user can have gone from the one where it opened to an older one meanwhile.
    pub(super) fn works_in_front(&mut self, app: i32, mut since: Since) {
        let Some(main) = main_of(&self.desk.glance(app)) else {
            return;
        };
        let number = self.window_of(app, main.clone()).and_then(|(_, number)| number);
        let is_new = number.is_some_and(|number| !since.windows.contains(&number));
        let was_there = since.keys.iter().find(|keys| keys.pid() == app && !keys.is(&*main));
        let there = match was_there.cloned() {
            Some(before) if !is_new && since.touches != self.moves() => {
                since.keys.push(main);
                (before, None)
            }
            _ => (main, number),
        };
        let _ = self.names(Some(there), None, since);
    }

    /// A press on a panel or in a menu leaves all as it was. `about`: what the line names in there. `None`: it has only
    /// opened something.
    fn names(
        &mut self,
        there: Option<(Handle, Option<u32>)>,
        about: Option<Handle>,
        since: Since,
    ) -> Result<(), Refusal> {
        let Some((window, number)) = there else { return Ok(()) };
        let mut tabs = self.tabs_of(&window);
        let is_as_before = |(known, had): &(Handle, Tabs)| known.is(&*window) && tabs.turned(had) == Turned::Not;
        tabs.is_coming = since.tabs.iter().any(is_as_before);
        // The button of a tab puts that one on.
        if let Some(button) = about.clone().filter(|about| tabs.has(about) && !tabs.is_on(about)) {
            if self.is_at_work_in(&window, &since) {
                return Err(Refusal::saying(NotDone::NotInBackground, THEIR_PAGE));
            }
            tabs.on = Some(button);
        }
        let visits = self.visits(window.pid());
        let mut theirs = since.keys;
        // The last keys went there, and this line presses a button of what the app asks.
        if let Some(last) = self.last_in(window.pid())
            && !last.is_named
            && self.is_alone(last)
        {
            theirs.retain(|keys| !keys.is(&*last.window));
        }
        self.goes_on_in(WorksIn {
            named: about.and(tabs.on.clone()).into_iter().collect(),
            window,
            number,
            tabs,
            touches: since.touches,
            visits,
            before: since.windows,
            is_named: true,
            theirs,
        });
        Ok(())
    }

    /// The user is in that window, and has done something since the last line. With the first one it is what they have
    /// asked for.
    pub(super) fn is_at_work_in(&self, window: &Handle, since: &Since) -> bool {
        self.works_in.last().is_some_and(|last| last.touches != since.touches)
            && self.is_in_front(window.pid())
            && since.keys.iter().any(|keys| keys.is(&**window))
    }

    /// Whether what is at a place now is the window of the last line, with its page. Once the user has been in that app,
    /// anything else there can be theirs. The button of a tab is in no page. The error: why not.
    fn is_as_it_was(&self, window: &Handle, element: Option<&Handle>) -> Result<(), &'static str> {
        let Some(last) = self.last_in(window.pid()) else {
            return Ok(());
        };
        if self.is_alone(last) {
            return Ok(());
        }
        if !last.window.is(&**window) {
            return Err(OVER_IT);
        }
        let tabs = self.tabs_of(window);
        let is_its_page = tabs.turned(&last.tabs) == Turned::Not || element.is_some_and(|element| tabs.has(element));
        is_its_page.then_some(()).ok_or(THEIR_TAB)
    }

    /// Those of the user that were known before stay so, but for the one that the lines are in now.
    fn goes_on_in(&mut self, mut now: WorksIn) {
        let app = now.window.pid();
        if let Some(at) = self.works_in.iter().position(|last| last.window.pid() == app) {
            let last = self.works_in.remove(at);
            join(&mut now.theirs, last.theirs);
            join(&mut now.named, last.named);
        }
        now.theirs.retain(|one| !one.is(&*now.window));
        self.works_in.push(now);
    }

    /// Before keys go out. They wait for the window of the last line, and go to none of the user.
    pub(super) fn wait_for_ours(&mut self, app: i32, ticket: &Ticket) -> Result<(), Refusal> {
        let root = self.desk.elements(app);
        self.brings_ours(&root, ticket);
        let mut why = THEIRS;
        let is_ours = || self.may_get_keys(&root).map_err(|refused| why = refused).is_ok();
        if is_so_within(FORWARD, ticket, is_ours) {
            return Ok(());
        }
        Err(Refusal::saying(NotDone::NotInBackground, why).unless_stopped(ticket))
    }

    /// Behind the others an app keeps its keys where the user has left them. There the window that a line named gets
    /// them.
    pub(super) fn brings_ours(&self, app: &Handle, ticket: &Ticket) {
        let Some(last) = self.last_in(app.pid()).filter(|last| last.is_named) else {
            return;
        };
        let now = self.with_the_keys(app);
        // One that is busy is asked no more.
        if now.is_ok() && self.led_to(app.pid(), &now).is_err() {
            self.makes_main(&last.window, ticket);
        }
    }

    /// As by a click of a hand, but the app stays behind. In front that would take the keys from the user. Whether its app
    /// says that it is the main one then.
    pub(super) fn makes_main(&self, window: &Handle, ticket: &Ticket) -> bool {
        if self.is_in_front(window.pid()) {
            return false;
        }
        let app = self.desk.elements(window.pid());
        let is_main = || main_of(&app).map(|main| main.is(&**window));
        let was_main = is_main();
        // Nobody knows how it is with one that names none.
        if was_main != Some(false) {
            return was_main.is_some();
        }
        let before = self.desk.windows();
        // The app can have taken its time to answer, and they can have come by now.
        if self.is_in_front(window.pid()) || !ticket.holds() {
            return false;
        }
        let is_so = || is_main() == Some(true);
        let is_taken = window.set("AXMain", Attribute::Flag(true)) && is_so_within(FORWARD, ticket, is_so);
        if is_taken {
            self.goes_back_under(&before, window, ticket);
        }
        is_taken
    }

    /// An app brings its main window over those of other apps as well. What the user reads beside the app in front goes
    /// over it again.
    fn goes_back_under(&self, before: &[Window], window: &Handle, ticket: &Ticket) {
        let Some(area) = window.facts().and_then(|facts| facts.area) else {
            return;
        };
        // Others of its app can lie in the same place, as when they all fill the screen. The front one counts.
        let is_there = |one: &Window| one.pid == window.pid() && is_near(one.area, area);
        let Some(at) = before.iter().position(is_there) else {
            return;
        };
        let front = self.desk.front().map(|front| front.pid);
        let stay = [Some(window.pid()), Some(process::id() as i32), front];
        let is_covered = |over: &&Window| {
            let is_of_another = !stay.contains(&Some(over.pid));
            is_of_another && over.is_ordinary() && over.area.common(area).is_some()
        };
        let covered: Vec<_> = before[..at].iter().filter(is_covered).collect();
        // Its app says that it is the main one before it has come up. What is raised by then would lie under it.
        let has_come_up = || {
            let now = self.desk.windows();
            let mut under = now.iter().skip_while(|one| !is_there(one));
            under.any(|one| covered.iter().any(|over| over.id == one.id))
        };
        // Whoever comes to that app meanwhile wants to see it.
        if covered.is_empty() || !is_so_within(FORWARD, ticket, has_come_up) || self.is_in_front(window.pid()) {
            return;
        }
        // The one on top last.
        for over in covered.into_iter().rev() {
            if let Some((it, _)) = told_of(&self.desk.glance(over.pid), over) {
                it.perform("AXRaise");
            }
        }
    }

    /// In the middle of a text: whether the user has gone to another window of the app. `looked`: how often they had
    /// touched the Mac when somebody last looked. Who touches nothing goes nowhere.
    pub(super) fn went_to_theirs(&mut self, keys: To, looked: &mut Option<u32>) -> bool {
        let To::Process(app) = keys else { return false };
        let Some(last) = self.last_in(app) else { return false };
        let now = self.moves();
        let has_touched = looked.replace(now).unwrap_or(last.touches) != now;
        has_touched && !self.is_alone(last) && self.may_get_keys(&self.desk.elements(app)).is_err()
    }

    /// Whether the keys of an app can be in a window that only the user has gone to.
    pub(super) fn are_theirs(&self, app: &Handle) -> bool {
        self.last_in(app.pid()).is_some() && self.led_to(app.pid(), &self.with_the_keys(app)).is_err()
    }

    /// The window that gets them is the one of the lines from now on. The error: why they would not be for it.
    fn may_get_keys(&mut self, app: &Handle) -> Result<(), &'static str> {
        let now = self.with_the_keys(app);
        self.led_to(app.pid(), &now)?;
        if let Ok(Some(now)) = now {
            self.goes_on_in(now);
        }
        Ok(())
    }

    /// Whether the keys are in the window of the last line, with its tab, or the lines have led there. Once the user has
    /// been in that app, it can be their doing. The error: why not.
    fn led_to(&self, app: i32, now: &Answer<WorksIn>) -> Result<(), &'static str> {
        let Some(last) = self.last_in(app) else {
            return Ok(());
        };
        let is_alone = self.is_alone(last);
        let now = match now {
            Ok(Some(now)) => now,
            // It has none, or one of its panels has them.
            Ok(None) => return Ok(()),
            // They are where the last ones went.
            Err(_) if is_alone && !last.is_named => return Ok(()),
            Err(_) => return Err(BUSY),
        };
        let is_now = |one: &Handle| now.window.is(&**one);
        if is_now(&last.window) {
            let was_named = |tab: &Handle| last.named.iter().any(|named| named.is(&**tab));
            let is_its_tab = match now.tabs.turned(&last.tabs) {
                Turned::Not => !last.tabs.is_coming,
                Turned::ToNew => is_alone,
                // The browser goes back to another one then, and that can be the one where the user writes.
                Turned::Closed => is_alone && now.tabs.on.as_ref().is_some_and(was_named),
                Turned::ToOlder => is_alone && !last.is_named,
            };
            return is_its_tab.then_some(()).ok_or(THEIR_TAB);
        }
        let has_moved = || {
            let is_new = now.number.is_some_and(|number| !last.before.contains(&number));
            is_new || last.number.is_some_and(|number| !now.before.contains(&number))
        };
        // A line that names something moves the keys only when it opens a window or closes its own. Else they are where
        // the user has them.
        // Once the window of the lines has closed, the keys go back to where the user was writing before.
        let is_ours = is_alone && (!last.is_named || has_moved()) && !last.theirs.iter().any(is_now);
        is_ours.then_some(()).ok_or(THEIRS)
    }

    /// The last line in that app, also when others went elsewhere since.
    pub(super) fn last_in(&self, app: i32) -> Option<&WorksIn> {
        self.works_in.iter().find(|last| last.window.pid() == app)
    }

    /// The user has done nothing in that app since the last line: they have touched nothing at all, or were in another
    /// one all the time.
    pub(super) fn is_alone(&self, last: &WorksIn) -> bool {
        let is_away = || last.visits.is_some() && last.visits == self.visits(last.window.pid());
        last.touches == self.moves() || is_away()
    }

    /// How often the user has come to that app. `None`: they are in it. Whoever comes meanwhile is there.
    fn visits(&self, app: i32) -> Option<u32> {
        let visits = self.desk.visits(app);
        (!self.is_in_front(app)).then_some(visits)
    }

    /// The window of an app that has its keys, and the number of that. The error: the app does not say.
    fn window_with_keys(&self, app: &Handle) -> Answer<(Handle, Option<u32>)> {
        // One that is made with Electron says it only while it is in front.
        let there = match said(app, "AXFocusedUIElement")?.or_else(|| app.focused()) {
            None => said(app, "AXFocusedWindow")?,
            there => there,
        };
        Ok(there.and_then(|there| self.window_of(app.pid(), there)))
    }

    fn with_the_keys(&self, app: &Handle) -> Answer<WorksIn> {
        let (touches, visits) = (self.moves(), self.visits(app.pid()));
        let there = self.window_with_keys(app)?;
        Ok(there.map(|(window, number)| WorksIn {
            tabs: self.tabs_of(&window),
            window,
            number,
            touches,
            visits,
            before: self.numbers(),
            is_named: false,
            theirs: vec![],
            named: vec![],
        }))
    }

    /// The window that an element is in, and its number. `None`: the app does not say, or it is a panel with tools or
    /// colours, where the keys do not stay.
    pub(super) fn window_of(&self, app: i32, element: Handle) -> Option<(Handle, Option<u32>)> {
        // The element can be a window itself. A sheet and a popover hang on theirs.
        let there = element.element("AXWindow").unwrap_or(element);
        let (window, facts) = there
            .outwards()
            .take(DEEP)
            .find(|(_, facts)| facts.role == "AXWindow")?;
        let is_it = |seen: &&Window| facts.area.is_some_and(|area| is_near(seen.area, area));
        let windows = self.desk.windows();
        let its_own: Vec<_> = windows.iter().filter(is_it).filter(|seen| seen.pid == app).collect();
        let to_work_in = its_own.iter().find(|seen| seen.is_ordinary() && seen.area.h >= LOWEST);
        let is_panel = facts.subrole.ends_with("FloatingWindow") || !its_own.is_empty() && to_work_in.is_none();
        // One to pick a file in is drawn by another process.
        let seen = to_work_in.copied().or_else(|| windows.iter().find(is_it));
        (!is_panel).then(|| (window, seen.map(|seen| seen.id)))
    }

    /// Those of the windows on the screens.
    fn numbers(&self) -> Vec<u32> {
        self.desk.windows().iter().map(|window| window.id).collect()
    }

    /// How often the user did something that can take them to another window.
    fn moves(&self) -> u32 {
        self.desk.touches().wrapping_add(self.desk.swipes())
    }

    pub(super) fn is_in_front(&self, app: i32) -> bool {
        self.desk.front().is_some_and(|front| front.pid == app)
    }
}

/// The error: the app does not say.
pub(super) fn said(app: &Handle, name: &str) -> Answer<Handle> {
    match app.ask(&[name]).remove(0) {
        Err(Unanswered::Failed) => Ok(None),
        told => Ok(told?.and_then(Attribute::element)),
    }
}

/// Each of them once.
fn join(all: &mut Vec<Handle>, more: Vec<Handle>) {
    for one in more {
        if !all.iter().any(|known| known.is(&*one)) {
            all.push(one);
        }
    }
}

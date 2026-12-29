//! Keys for an app go to its window that has them. While Dardo works behind the windows, that can be one where the user
//! writes. So the window of the last line is remembered, and no key goes to another one that only the user can have
//! gone to.

use dardo_protocol::NotDone;
use dardo_system::{Handle, Point, Window};

use super::Runner;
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

/// How the Mac was when a line began.
pub(super) struct Since {
    /// How often the user had touched it.
    touches: u32,
    /// The numbers of the windows on the screens.
    windows: Vec<u32>,
    /// The one with the keys, of the app in front: the user is there.
    keys: Option<Handle>,
}

/// The window that the lines work in.
pub(super) struct WorksIn {
    window: Handle,
    /// Its number on the screens, if somebody knows it.
    number: Option<u32>,
    /// How often the user had touched the Mac by then.
    touches: u32,
    /// The windows there were when a line named something in this one. `None`: it had the keys, and some went there.
    named: Option<Vec<u32>>,
    /// Those that had the keys while a line worked in another one: there the user writes.
    theirs: Vec<Handle>,
}

impl Runner {
    pub(super) fn begins(&self) -> Since {
        let touches = self.moves();
        let front = self.desk.front().map(|app| self.desk.glance(app.pid));
        let keys = front.and_then(|app| self.with_the_keys(&app));
        Since {
            touches,
            keys: keys.map(|now| now.window),
            windows: self.desk.windows().iter().map(|window| window.id).collect(),
        }
    }

    /// The line is about this element of an app, and the next ones go on in its window.
    pub(super) fn works_in(&mut self, app: i32, element: Handle) {
        self.names(self.window_of(app, element), self.begins());
    }

    /// The same for what an app has at a place.
    pub(super) fn works_at(&mut self, app: &Handle, place: Point) {
        let its_window = || Some(told_of(app, &self.desk.window_of(app.pid(), place)?)?.0);
        let there = app.at(place).and_then(|there| self.window_of(app.pid(), there));
        // Not every app says what is there.
        let there = there.or_else(|| self.window_of(app.pid(), its_window()?));
        self.names(there, self.begins());
    }

    /// The same for a line that has brought a window or a tab before the others. With the tabs of macOS that is another
    /// window than before.
    pub(super) fn works_in_front(&mut self, app: i32, since: Since) {
        let main = main_of(&self.desk.glance(app));
        self.names(main.map(|main| (main, None)), since);
    }

    /// A press on a panel or in a menu leaves all as it was.
    fn names(&mut self, there: Option<(Handle, Option<u32>)>, since: Since) {
        let Some((window, number)) = there else { return };
        let mut theirs = Vec::from_iter(since.keys);
        // The last keys went there, and this line presses a button of what the app asks.
        if let Some(last) = &self.works_in
            && last.named.is_none()
            && last.touches == since.touches
        {
            theirs.retain(|keys| !keys.is(&*last.window));
        }
        self.goes_on_in(WorksIn {
            window,
            number,
            touches: since.touches,
            named: Some(since.windows),
            theirs,
        });
    }

    /// Those of the user that were known before stay so, but for the one that the lines are in now.
    fn goes_on_in(&mut self, mut now: WorksIn) {
        for known in self.works_in.take().into_iter().flat_map(|last| last.theirs) {
            if !now.theirs.iter().any(|one| one.is(&*known)) {
                now.theirs.push(known);
            }
        }
        now.theirs.retain(|one| !one.is(&*now.window));
        self.works_in = Some(now);
    }

    /// Before keys go out. They wait for the window of the last line, and go to none of the user.
    pub(super) fn wait_for_ours(&mut self, app: i32, ticket: &Ticket) -> Result<(), Refusal> {
        let root = self.desk.elements(app);
        match is_so_within(FORWARD, ticket, || self.may_get_keys(&root)) {
            true => Ok(()),
            false => Err(Refusal::saying(NotDone::NotInBackground, THEIRS).unless_stopped(ticket)),
        }
    }

    /// In the middle of a text: whether the user has gone to another window of the app. `looked`: how often they had
    /// touched the Mac when somebody last looked. Who touches nothing goes nowhere.
    pub(super) fn went_to_theirs(&mut self, keys: To, looked: &mut Option<u32>) -> bool {
        let (To::Process(app), Some(last)) = (keys, &self.works_in) else {
            return false;
        };
        let now = self.moves();
        let has_touched = looked.replace(now).unwrap_or(last.touches) != now;
        has_touched && self.is_in_front(app) && !self.may_get_keys(&self.desk.elements(app))
    }

    /// Whether the keys of an app are in a window that only the user can have gone to.
    pub(super) fn are_theirs(&self, app: &Handle) -> bool {
        let may_be = self.works_in.is_some() && self.is_in_front(app.pid());
        may_be && self.with_the_keys(app).is_some_and(|now| !self.led_to(app.pid(), &now))
    }

    /// The window that gets them is the one of the lines from now on. In an app that is not in front any one gets them:
    /// there the user does not write.
    fn may_get_keys(&mut self, app: &Handle) -> bool {
        // Not every app says.
        let Some(now) = self.with_the_keys(app) else {
            return true;
        };
        let is_ours = self.led_to(app.pid(), &now);
        if is_ours {
            self.goes_on_in(now);
        }
        is_ours || !self.is_in_front(app.pid())
    }

    /// Whether that is the window of the last line, or the lines have led there. Once the user has touched something, it
    /// can be their doing.
    fn led_to(&self, app: i32, now: &WorksIn) -> bool {
        let Some(last) = self.works_in.as_ref().filter(|last| last.window.pid() == app) else {
            return true;
        };
        let is_now = |one: &Handle| now.window.is(&**one);
        // A line that names something moves the keys only when it opens a window or closes its own. Else they are where
        // the user has them.
        let has_moved = |before: &Vec<u32>| {
            let is_open = |number: u32| self.desk.windows().iter().any(|window| window.id == number);
            let is_new = now.number.is_some_and(|number| !before.contains(&number));
            is_new || last.number.is_some_and(|number| !is_open(number))
        };
        // Once the window of the lines has closed, the keys go back to where the user was writing before.
        let is_theirs = last.touches != self.moves() || last.theirs.iter().any(is_now);
        is_now(&last.window) || !is_theirs && last.named.as_ref().is_none_or(has_moved)
    }

    fn with_the_keys(&self, app: &Handle) -> Option<WorksIn> {
        let touches = self.moves();
        let there = app.focused().or_else(|| app.element("AXFocusedWindow"))?;
        let (window, number) = self.window_of(app.pid(), there)?;
        Some(WorksIn {
            window,
            number,
            touches,
            named: None,
            theirs: vec![],
        })
    }

    /// The window that an element is in, and its number. `None`: the app does not say, or it is a panel with tools or
    /// colours, where the keys do not stay.
    fn window_of(&self, app: i32, element: Handle) -> Option<(Handle, Option<u32>)> {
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

    /// How often the user did something that can take them to another window.
    fn moves(&self) -> u32 {
        self.desk.touches().wrapping_add(self.desk.swipes())
    }

    pub(super) fn is_in_front(&self, app: i32) -> bool {
        self.desk.front().is_some_and(|front| front.pid == app)
    }
}

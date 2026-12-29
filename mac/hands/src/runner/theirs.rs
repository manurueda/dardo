//! Keys for an app go to its window that has them. While Dardo works behind the windows, that can be one where the user
//! writes. So the window of the last line is remembered, and no key goes to another one that only the user can have
//! gone to.

use std::process;

use dardo_protocol::NotDone;
use dardo_system::{Attribute, Handle, Point, Window};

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
    /// Those with the keys, of the app in front and of the one of the line: the user is there, or was.
    keys: Vec<Handle>,
}

/// The window that the lines work in.
pub(super) struct WorksIn {
    window: Handle,
    /// Its number on the screens, if somebody knows it.
    number: Option<u32>,
    /// How often the user had touched the Mac by then.
    touches: u32,
    /// The windows on the screens when the line began.
    before: Vec<u32>,
    /// The line named something in it. If not, it had the keys, and some went there.
    is_named: bool,
    /// Those that had the keys while a line worked in another one: there the user writes.
    theirs: Vec<Handle>,
}

impl Runner {
    /// `app`: that of the line, if somebody knows it by now.
    pub(super) fn begins(&self, app: Option<i32>) -> Since {
        let touches = self.moves();
        let front = self.desk.front().map(|front| front.pid);
        let apps = front.into_iter().chain(app.filter(|app| Some(*app) != front));
        let keys = apps.filter_map(|app| self.with_the_keys(&self.desk.glance(app)));
        Since {
            touches,
            keys: keys.map(|now| now.window).collect(),
            windows: self.numbers(),
        }
    }

    /// The line is about this element of an app, and the next ones go on in its window.
    pub(super) fn works_in(&mut self, app: i32, element: Handle) {
        self.names(self.window_of(app, element), self.begins(Some(app)));
    }

    /// The same for what an app has at a place.
    pub(super) fn works_at(&mut self, app: &Handle, place: Point) {
        let its_window = || Some(told_of(app, &self.desk.window_of(app.pid(), place)?)?.0);
        let there = app.at(place).and_then(|there| self.window_of(app.pid(), there));
        // Not every app says what is there.
        let there = there.or_else(|| self.window_of(app.pid(), its_window()?));
        self.names(there, self.begins(Some(app.pid())));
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
        let mut theirs = since.keys;
        // The last keys went there, and this line presses a button of what the app asks.
        if let Some(last) = &self.works_in
            && !last.is_named
            && (last.touches == since.touches || !self.is_in_front(last.window.pid()))
        {
            theirs.retain(|keys| !keys.is(&*last.window));
        }
        self.goes_on_in(WorksIn {
            window,
            number,
            touches: since.touches,
            before: since.windows,
            is_named: true,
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
        self.brings_ours(&root, ticket);
        match is_so_within(FORWARD, ticket, || self.may_get_keys(&root)) {
            true => Ok(()),
            false => Err(Refusal::saying(NotDone::NotInBackground, THEIRS).unless_stopped(ticket)),
        }
    }

    /// Behind the others an app keeps its keys where the user has left them. There the window that a line named gets
    /// them.
    pub(super) fn brings_ours(&self, app: &Handle, ticket: &Ticket) {
        if let Some(last) = self.works_in.as_ref().filter(|last| last.is_named)
            && self.are_theirs(app)
        {
            self.makes_main(&last.window, ticket);
        }
    }

    /// As by a click of a hand, but the app stays behind. In front that would take the keys from the user.
    pub(super) fn makes_main(&self, window: &Handle, ticket: &Ticket) {
        let app = self.desk.elements(window.pid());
        let is_main = || main_of(&app).is_none_or(|main| main.is(&**window));
        if self.is_in_front(window.pid()) || is_main() || !ticket.holds() {
            return;
        }
        let before = self.desk.windows();
        if window.set("AXMain", Attribute::Flag(true)) && is_so_within(FORWARD, ticket, is_main) {
            self.goes_back_under(&before, window);
        }
    }

    /// An app brings its main window over those of other apps as well. What the user reads beside the app in front goes
    /// over it again.
    fn goes_back_under(&self, before: &[Window], window: &Handle) {
        let Some((_, Some(number))) = self.window_of(window.pid(), window.clone()) else {
            return;
        };
        let Some(at) = before.iter().position(|one| one.id == number) else {
            return;
        };
        let front = self.desk.front().map(|front| front.pid);
        let stay = [Some(window.pid()), Some(process::id() as i32), front];
        let is_covered = |over: &&Window| {
            let is_of_another = !stay.contains(&Some(over.pid));
            is_of_another && over.is_ordinary() && over.area.common(before[at].area).is_some()
        };
        // The one on top last.
        for over in before[..at].iter().filter(is_covered).rev() {
            if let Some((it, _)) = told_of(&self.desk.glance(over.pid), over) {
                it.perform("AXRaise");
            }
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
        has_touched && !self.may_get_keys(&self.desk.elements(app))
    }

    /// Whether the keys of an app are in a window that only the user can have gone to.
    pub(super) fn are_theirs(&self, app: &Handle) -> bool {
        let is_it = |now: WorksIn| !self.led_to(app.pid(), &now);
        self.works_in.is_some() && self.with_the_keys(app).is_some_and(is_it)
    }

    /// The window that gets them is the one of the lines from now on.
    fn may_get_keys(&mut self, app: &Handle) -> bool {
        // Not every app says.
        let Some(now) = self.with_the_keys(app) else {
            return true;
        };
        let is_ours = self.led_to(app.pid(), &now);
        if is_ours {
            self.goes_on_in(now);
        }
        is_ours
    }

    /// Whether that is the window of the last line, or the lines have led there. Once the user has touched something, it
    /// can be their doing.
    fn led_to(&self, app: i32, now: &WorksIn) -> bool {
        let Some(last) = self.works_in.as_ref().filter(|last| last.window.pid() == app) else {
            return true;
        };
        let is_now = |one: &Handle| now.window.is(&**one);
        let is_untouched = last.touches == self.moves();
        let has_moved = || {
            let is_new = now.number.is_some_and(|number| !last.before.contains(&number));
            is_new || last.number.is_some_and(|number| !now.before.contains(&number))
        };
        // A line that names something moves the keys only when it opens a window or closes its own. Else they are where
        // the user has them. Behind the others nobody but Dardo opens or closes one, whatever they touch.
        let is_ours = || match self.is_in_front(app) {
            true => is_untouched && (!last.is_named || has_moved()),
            false => is_untouched && !last.is_named || has_moved(),
        };
        // Once the window of the lines has closed, the keys go back to where the user was writing before.
        is_now(&last.window) || !last.theirs.iter().any(is_now) && is_ours()
    }

    fn with_the_keys(&self, app: &Handle) -> Option<WorksIn> {
        let touches = self.moves();
        let there = app.focused().or_else(|| app.element("AXFocusedWindow"))?;
        let (window, number) = self.window_of(app.pid(), there)?;
        Some(WorksIn {
            window,
            number,
            touches,
            before: self.numbers(),
            is_named: false,
            theirs: vec![],
        })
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

//! What is on the Mac's desk now: its screens, the pointer, the windows and
//! the apps they belong to.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process;
use std::time::Duration;

use dardo_lines::apps::asks_for_macos;

use crate::element::{Answer, Handle};
use crate::place::{Display, Point, Rect};
use crate::process::Process;

/// `kCGMainMenuWindowLevel` and `kCGStatusWindowLevel`.
pub const MENU_BAR: i64 = 24;
const ICON: i64 = 25;
/// `kCGPopUpMenuWindowLevel`, of a menu that is open.
pub const MENU: i64 = 101;
/// Where the box under the icon of Dardo is: over the windows of all apps.
pub const MENU_BOX: i64 = 3;
pub(crate) const WINDOW_SERVER: &str = "Window Server";
/// The lowest layer of what Dardo shows over the whole screen: what was drawn,
/// an answer, the companion.
pub const OVERLAY: i64 = 997;

/// Of the windows of Dardo on that layer: it shows them over the screen for the user, or
/// AppKit does so by itself. The others are like those of any app, a menu or an icon.
pub(crate) fn is_over_the_screen(layer: i64) -> bool {
    ![0, MENU_BOX, ICON, MENU].contains(&layer)
}

/// Everything here is as it is at that moment, from any thread.
pub trait Desk: Send + Sync {
    /// The main one first.
    fn displays(&self) -> Vec<Display>;
    fn pointer(&self) -> Point;
    /// The windows on the screens on every layer, the front one first: also
    /// the Dock, menus and banners.
    fn windows(&self) -> Vec<Window>;
    /// The numbers of all windows, also of those on no screen: in the Dock, on another
    /// desktop, behind another tab. One that comes back has the number that it had.
    fn numbers(&self) -> Vec<u32> {
        self.windows().into_iter().map(|window| window.id).collect()
    }
    /// The number of the window that a click at that place reaches. It goes
    /// through some, such as one that only draws over the whole screen.
    fn hit(&self, at: Point) -> Option<u32>;
    /// Whose part of the menu bar is at that place. Its icons can share one
    /// window, and only accessibility tells them apart.
    fn in_menu_bar(&self, at: Point) -> Option<i32>;
    fn apps(&self) -> Vec<App>;
    /// The app that macOS has in front. For the one that the user sees there, ask
    /// for `front`.
    fn active(&self) -> Option<App>;
    /// The app that gets what is typed: often another than the one in front,
    /// since a panel can open over that. On some Macs the system never says.
    fn typing(&self) -> Answer<i32>;
    /// What is typed is for nobody else to read, as in a password field.
    fn types_in_secret(&self) -> bool;
    /// How often the user pressed a key or a button of the mouse, or turned
    /// its wheel, since the Mac started, in any app. It needs no permission.
    fn touches(&self) -> u32;
    /// How far the user has swiped to another desktop or a full screen since then, as macOS counts it. No key and no
    /// button goes with that, so `touches` does not know.
    fn swipes(&self) -> u32 {
        0
    }
    /// How often that app has come to the front since somebody first asked. Whoever left it again has been there.
    fn visits(&self, _pid: i32) -> u32 {
        0
    }

    fn process(&self, pid: i32) -> Option<Process>;

    /// Something runs under that id, also as another user: of that `process` says nothing.
    fn runs(&self, pid: i32) -> bool {
        self.process(pid).is_some()
    }
    /// The root of an app's elements.
    fn elements(&self, pid: i32) -> Handle;

    /// How long that app may take for each answer about one of them.
    fn patience(&self) -> Duration {
        Duration::from_secs(1)
    }
    /// It was asked about a page of its own for the first time a moment ago, or is
    /// now. Firefox gets the names on its pages ready only then.
    fn is_getting_ready(&self, _pid: i32) -> bool {
        false
    }

    /// The same of an app that is only one of many to ask: when it hangs,
    /// nobody waits for it.
    fn glance(&self, pid: i32) -> Handle {
        self.elements(pid)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub id: u32,
    pub pid: i32,
    /// The name of its app; "Window Server" for the menu bar.
    pub owner: String,
    /// 0 is that of ordinary windows; what floats over them is higher.
    pub layer: i64,
    pub area: Rect,
    pub alpha: f64,
}

impl Window {
    /// The menu bar of a screen, which belongs to no app.
    pub fn is_menu_bar(&self) -> bool {
        (self.layer, &*self.owner) == (MENU_BAR, WINDOW_SERVER)
    }

    /// One of the icons on its right side, where macOS gives each a window.
    pub fn is_icon(&self) -> bool {
        self.layer == ICON
    }

    /// Dardo shows it over the screen, for the user: the companion, what the
    /// agent drew, a question. No window to work in.
    pub fn is_overlay(&self) -> bool {
        self.pid == process::id() as i32 && self.layer >= OVERLAY
    }

    /// One of Dardo's own to work in like in those of any app: its settings, the
    /// box under its icon, a menu in one of them.
    pub fn is_ours(&self) -> bool {
        self.pid == process::id() as i32 && self.layer < OVERLAY
    }

    /// What AppKit shows there by itself, such as what it says under a pointer that rests: that can be
    /// all of what is cut and for the user alone. No layer is promised for it, so it is each one that
    /// neither a window of Dardo has nor a menu.
    pub fn is_our_tip(&self) -> bool {
        self.is_ours() && is_over_the_screen(self.layer)
    }

    /// The box under the icon of Dardo. It closes as soon as it has lost the
    /// keys.
    pub fn is_our_box(&self) -> bool {
        self.is_ours() && self.layer == MENU_BOX
    }

    /// macOS waits there for an answer of the user.
    pub fn is_a_question_of_macos(&self) -> bool {
        asks_for_macos(&self.owner) && self.is_visible()
    }

    /// Many apps keep others of a single point.
    pub fn is_visible(&self) -> bool {
        self.alpha > 0.0 && self.area.w > 1.0 && self.area.h > 1.0
    }

    /// One that somebody sees and can work in.
    pub fn is_ordinary(&self) -> bool {
        self.layer == 0 && self.is_visible()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct App {
    pub pid: i32,
    pub name: String,
    /// Such as "com.apple.Safari".
    pub bundle: Option<String>,
    pub path: Option<PathBuf>,
    /// The name of its program file.
    pub program: Option<String>,
    /// It has a place in the Dock.
    pub in_dock: bool,
}

impl dyn Desk + '_ {
    /// The app in front, as the user sees it. A helper that has no place in the Dock
    /// and no window, such as that of a mouse, can take the front from it, and nobody
    /// sees that: then it is the app of the first window.
    pub fn front(&self) -> Option<App> {
        let active = self.active()?;
        if active.in_dock {
            return Some(active);
        }
        let windows = self.windows();
        let is_to_see = |window: &Window| {
            window.pid == active.pid && window.is_visible() && !window.is_overlay() && !window.is_icon()
        };
        if windows.iter().any(is_to_see) {
            return Some(active);
        }
        let apps = self.apps();
        let its_app = |window: &Window| apps.iter().find(|app| app.in_dock && app.pid == window.pid).cloned();
        let mut ordinary = windows.iter().filter(|window| window.is_ordinary());
        ordinary.find_map(its_app).or(Some(active))
    }

    pub fn display_at(&self, point: Point) -> Option<Display> {
        self.displays().into_iter().find(|display| display.area.contains(point))
    }

    /// The first window of the app in front. `None`: nobody sees one of it.
    pub fn window_in_front(&self) -> Option<Window> {
        let front = self.front()?;
        let mut windows = self.windows().into_iter();
        windows.find(|window| window.pid == front.pid && window.is_ordinary())
    }

    /// An app has the whole display to itself, as a film has. Not even the menu
    /// bar is there.
    pub fn is_full_screen(&self, display: &Display) -> bool {
        let area = display.area;
        let windows = self.windows();
        let fills = |window: &Window| {
            let its = window.area;
            window.is_ordinary() && (its.x, its.w, its.bottom()) == (area.x, area.w, area.bottom())
        };
        let is_bar = |window: &Window| window.is_menu_bar() && window.area.common(area).is_some();
        windows.iter().any(fills) && !windows.iter().any(is_bar)
    }

    /// By bundle id, by name or by program, in any case.
    pub fn app(&self, wanted: &str) -> Option<App> {
        let wanted = wanted.to_lowercase();
        let is = |name: Option<&str>| name.is_some_and(|name| name.to_lowercase() == wanted);
        let apps = self.apps();
        let by = |matches: &dyn Fn(&App) -> bool| apps.iter().find(|app| matches(app)).cloned();
        by(&|app| is(app.bundle.as_deref()))
            .or_else(|| by(&|app| is(Some(&app.name))))
            .or_else(|| by(&|app| is(app.program.as_deref())))
            // iTerm2 lies in "iTerm.app", and who looks for an app on the disk knows it by that.
            .or_else(|| by(&|app| is(app.path.as_deref().and_then(Path::file_stem).and_then(OsStr::to_str))))
    }

    /// The one with that process id.
    pub fn running(&self, pid: i32) -> Option<App> {
        self.apps().into_iter().find(|app| app.pid == pid)
    }

    /// What a click at that place reaches.
    pub fn clicked(&self, at: Point) -> Option<Window> {
        let hit = self.hit(at)?;
        self.windows().into_iter().find(|window| window.id == hit)
    }

    /// The window of that app which takes a click there, or would if no other app covered it.
    pub fn clicked_in(&self, app: i32, at: Point) -> Option<Window> {
        let (hit, windows) = (self.hit(at), self.windows());
        // Clicks go through the ones that lie over it.
        let first = windows.iter().position(|window| Some(window.id) == hit).unwrap_or(0);
        let mut below = windows.into_iter().skip(first);
        below.find(|window| window.pid == app && window.area.contains(at))
    }

    /// The front one of that app at a place, whatever covers it.
    pub fn window_of(&self, app: i32, at: Point) -> Option<Window> {
        let mut windows = self.windows().into_iter();
        windows.find(|window| window.pid == app && window.area.contains(at))
    }

    /// The app that takes a click at a place. What Dardo shows over the
    /// screen is for the user: then it is the app of the ordinary window there.
    pub fn app_at(&self, point: Point) -> Option<i32> {
        let ordinary = || {
            let is_there = |window: &Window| window.layer == 0 && window.area.contains(point);
            self.windows().into_iter().find(is_there)
        };
        let clicked = self.clicked(point).filter(|window| !window.is_overlay());
        let window = clicked.or_else(ordinary)?;
        match window.is_menu_bar() || window.is_icon() {
            true => self.in_menu_bar(point),
            false => Some(window.pid),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::Attribute;
    use crate::testing::{FakeDesk, FakeElement};

    #[test]
    fn an_app_is_found_by_what_people_call_it() {
        let desk = FakeDesk::new();
        desk.open_app(10, "Notes", "com.apple.Notes");
        desk.open_app(11, "com.apple.notes", "org.example.impostor");
        desk.open_app(12, "Code", "com.microsoft.VSCode");
        desk.lies_at(12, Path::new("/Applications/Visual Studio Code.app"));
        let desk: &dyn Desk = &desk;
        let pid = |name| desk.app(name).map(|app| app.pid);
        assert_eq!(pid("notes"), Some(10));
        assert_eq!(pid("com.apple.Notes"), Some(10), "a bundle id comes before a name");
        assert_eq!(pid("VISUAL STUDIO CODE"), Some(12), "its file is called so");
        assert_eq!(pid("Code"), Some(12));
        assert_eq!(pid("Safari"), None);
        assert_eq!(desk.running(11).map(|app| app.name).as_deref(), Some("com.apple.notes"));
        assert_eq!(desk.running(13), None);
    }

    #[test]
    fn the_window_in_front_is_the_first_one_of_the_app_in_front() {
        const NOTES: i32 = 10;
        const PLAYER: i32 = 11;
        let desk = FakeDesk::new();
        let display = |id, x| Display {
            id,
            area: Rect::new(x, 0.0, 500.0, 400.0),
            scale: 1.0,
        };
        desk.have_displays(&[display(1, 0.0), display(2, 500.0)]);
        desk.open_app(PLAYER, "Player", "org.example.player");
        desk.open_app(NOTES, "Notes", "org.example.notes");
        let there = || {
            let desk = &desk as &dyn Desk;
            let window = desk.window_in_front()?;
            Some((
                window.id,
                desk.display_at(window.area.center()).map(|display| display.id),
            ))
        };
        assert_eq!(there(), None, "it has no window yet");
        desk.open_window(1, NOTES, Rect::new(100.0, 0.0, 300.0, 200.0));
        assert_eq!(there(), Some((1, Some(1))));
        desk.open_window(2, NOTES, Rect::new(400.0, 0.0, 300.0, 200.0));
        assert_eq!(
            there(),
            Some((2, Some(2))),
            "it hangs over the edge, and its middle is there"
        );
        desk.open_window(3, PLAYER, Rect::new(0.0, 0.0, 300.0, 200.0));
        assert_eq!(there(), Some((2, Some(2))), "that is no window of the app in front");
        desk.bring_forward(PLAYER);
        assert_eq!(there(), Some((3, Some(1))));
        desk.open_window(4, PLAYER, Rect::new(900.0, 0.0, 300.0, 200.0));
        assert_eq!(there(), Some((4, None)), "nobody sees the middle of it");
    }

    #[test]
    fn a_helper_that_nobody_sees_is_not_in_front() {
        const NOTES: i32 = 10;
        const PLAYER: i32 = 11;
        const HELPER: i32 = 12;
        let area = Rect::new(0.0, 0.0, 500.0, 500.0);
        let desk = FakeDesk::new();
        for (pid, name) in [(PLAYER, "Player"), (NOTES, "Notes"), (HELPER, "Mouse")] {
            desk.open_app(pid, name, "org.example.app");
        }
        let front = || (&desk as &dyn Desk).front().map(|app| app.pid);
        assert_eq!(front(), Some(HELPER), "an app of the Dock, which has no window yet");
        desk.leave_the_dock(HELPER);
        assert_eq!(front(), Some(HELPER), "nothing else is there");
        desk.open_window(1, PLAYER, area);
        desk.open_window(2, NOTES, area);
        assert_eq!(front(), Some(NOTES), "its window is the first");
        let own = process::id() as i32;
        let point = Rect::new(0.0, 0.0, 1.0, 1.0);
        for (layer, area, in_front) in [
            (ICON, area, NOTES),
            (0, point, NOTES),
            (0, area, HELPER),
            (101, area, HELPER),
        ] {
            desk.show(Window {
                id: 3,
                pid: HELPER,
                owner: "Mouse".into(),
                layer,
                area,
                alpha: 1.0,
            });
            assert_eq!(front(), Some(in_front), "a window of {area:?} on layer {layer}");
            desk.close_window(3);
        }
        // The settings of Dardo have closed, and what it shows over the screen is there still.
        desk.open_app(own, "Dardo", "org.example.dardo");
        desk.leave_the_dock(own);
        desk.show(Window {
            id: 4,
            pid: own,
            owner: "Dardo".into(),
            layer: OVERLAY,
            area,
            alpha: 1.0,
        });
        assert_eq!(front(), Some(NOTES));
        assert_eq!(desk.active().map(|app| app.pid), Some(own));
    }

    #[test]
    fn macos_asks_in_a_window_of_its_own() {
        let area = Rect::new(500.0, 200.0, 260.0, 300.0);
        let asks = |owner: &str, area| {
            let window = Window {
                id: 1,
                pid: 10,
                owner: owner.into(),
                layer: 1000,
                area,
                alpha: 1.0,
            };
            window.is_a_question_of_macos()
        };
        assert!(asks("UserNotificationCenter", area) && asks("SecurityAgent", area));
        assert!(!asks("Notes", area) && !asks("", area));
        let point = Rect::new(0.0, 0.0, 1.0, 1.0);
        assert!(!asks("UserNotificationCenter", point), "nobody sees it");
    }

    #[test]
    fn a_click_for_an_app_is_for_its_own_window_there() {
        let (desk, all) = (FakeDesk::new(), Rect::new(0.0, 0.0, 500.0, 500.0));
        desk.open_window(1, 10, Rect::new(100.0, 100.0, 100.0, 100.0));
        let clicked = |at| (&desk as &dyn Desk).clicked_in(10, at).map(|window| window.id);
        let here = Point::new(150.0, 150.0);
        desk.open_window(2, 11, all);
        assert_eq!((clicked(here), clicked(Point::new(50.0, 50.0))), (Some(1), None));
        desk.open_window(3, 10, all);
        assert_eq!(clicked(here), Some(3));
        desk.let_through(3);
        assert_eq!(clicked(here), Some(1));
    }

    #[test]
    fn the_app_at_a_place_has_the_front_window_there() {
        let desk = FakeDesk::new();
        desk.open_window(1, 10, Rect::new(0.0, 0.0, 500.0, 500.0));
        desk.open_window(2, 11, Rect::new(100.0, 100.0, 100.0, 100.0));
        let desk: &dyn Desk = &desk;
        let here = Point::new(150.0, 150.0);
        assert_eq!(desk.app_at(here), Some(11));
        assert_eq!(desk.window_of(10, here).map(|window| window.id), Some(1));
        assert_eq!(desk.app_at(Point::new(900.0, 900.0)), None);
        assert_eq!(desk.display_at(here).unwrap().id, 1);
        assert_eq!(desk.display_at(Point::new(-1.0, 0.0)), None);
    }

    #[test]
    fn a_desk_that_knows_of_no_others_counts_the_windows_on_its_screens() {
        let desk = FakeDesk::new();
        let area = Rect::new(0.0, 0.0, 500.0, 500.0);
        desk.open_window(1, 10, area);
        desk.float_window(2, 20, area);
        assert_eq!(desk.numbers(), [2, 1]);
    }

    /// As macOS lists them. The menu bar of a display goes with the first app
    /// that has it to itself.
    #[test]
    fn an_app_can_have_a_display_to_itself() {
        let desk = FakeDesk::new();
        let left = Rect::new(-1920.0, 0.0, 1920.0, 1080.0);
        let second = Display {
            id: 2,
            area: left,
            scale: 1.0,
        };
        let main = desk.displays()[0];
        desk.add_display(second);
        let on = |display: &Display| (&desk as &dyn Desk).is_full_screen(display);
        let bar = |of: Rect| Rect { h: 30.0, ..of };
        desk.show_menu_bar(1, bar(main.area));
        desk.show_menu_bar(2, bar(left));
        let under_the_bar = |of: Rect| Rect::new(of.x, of.y + 30.0, of.w, of.h - 30.0);
        desk.open_window(3, 10, under_the_bar(left));
        assert!(!on(&main) && !on(&second), "that window is only as large as it can be");
        desk.close_window(2);
        assert!(on(&second) && !on(&main));
        desk.close_window(3);
        desk.open_window(4, 10, Rect::new(-1800.0, 100.0, 900.0, 600.0));
        assert!(!on(&second), "the menu bar only hides");
    }

    #[test]
    fn what_floats_over_the_windows_takes_the_clicks_that_do_not_go_through_it() {
        let desk = FakeDesk::new();
        let area = Rect::new(0.0, 0.0, 500.0, 500.0);
        desk.open_window(1, 10, area);
        desk.float_window(2, 20, area);
        let here = Point::new(150.0, 150.0);
        let app_at = || (&desk as &dyn Desk).app_at(here);
        assert_eq!(app_at(), Some(20), "a panel");
        desk.let_through(2);
        assert_eq!(app_at(), Some(10), "it only draws over the screen");
    }

    #[test]
    fn a_window_of_dardo_takes_its_clicks_and_what_it_shows_over_the_screen_does_not() {
        // As AppKit makes one, on macOS 27.
        const TIP: i64 = 103;
        let us = process::id() as i32;
        let desk = FakeDesk::new();
        let area = Rect::new(0.0, 0.0, 500.0, 500.0);
        let of = |pid, layer| Window {
            id: 2,
            pid,
            owner: String::new(),
            layer,
            area,
            alpha: 1.0,
        };
        desk.open_window(1, 10, area);
        let clicked = |window: Window| {
            desk.close_window(2);
            desk.show(window);
            (&desk as &dyn Desk).app_at(Point::new(150.0, 150.0))
        };
        for layer in [0, MENU_BOX, MENU, TIP, OVERLAY - 1] {
            assert_eq!(clicked(of(us, layer)), Some(us), "layer {layer}");
            assert!(of(us, layer).is_ours() && !of(20, layer).is_ours());
            assert_eq!(of(us, layer).is_our_box(), layer == MENU_BOX);
            assert_eq!(of(us, layer).is_our_tip(), layer >= TIP);
            assert!(!of(20, layer).is_our_box() && !of(20, layer).is_our_tip());
        }
        // Another macOS may have it on another layer.
        assert!(of(us, MENU - 1).is_our_tip());
        for layer in [OVERLAY, OVERLAY + 4] {
            assert_eq!(clicked(of(us, layer)), Some(10), "layer {layer}");
            assert_eq!(clicked(of(20, layer)), Some(20), "the one of another app");
            assert!(!of(us, layer).is_ours());
        }
    }

    #[test]
    fn the_icons_in_the_menu_bar_share_its_window_and_each_belongs_to_an_app() {
        const FRONT: i32 = 10;
        const CLOCK: i32 = 20;
        let desk = FakeDesk::new();
        desk.show_menu_bar(1, Rect::new(0.0, 0.0, 1440.0, 24.0));
        let bar = |name, x| {
            let item = FakeElement::new("AXMenuBarItem").placed(Rect::new(x, 0.0, 40.0, 24.0));
            let bar = FakeElement::new("AXMenuBar").around(&[item]);
            FakeElement::new("AXApplication").with(name, Attribute::Element(bar))
        };
        desk.describe(FRONT, bar("AXMenuBar", 50.0).of(FRONT));
        desk.describe(CLOCK, bar("AXExtrasMenuBar", 1400.0).of(CLOCK));
        let app_at = |x| (&desk as &dyn Desk).app_at(Point::new(x, 12.0));
        assert_eq!(app_at(1410.0), Some(CLOCK));
        assert_eq!(app_at(60.0), Some(FRONT));
        assert_eq!(app_at(700.0), None, "nothing is there");
    }
}

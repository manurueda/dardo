//! What the windows know and do. All that the app says comes in here, and all
//! that the user does.

mod arrow;
mod asked;
mod finding;
mod keys;
mod time;

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use dardo_app::{Shortcut, View, Wish};
use dardo_language::texts;
use dardo_system::{Point, spawn_on_main};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSMenu, NSWindow};
use objc2_foundation::{NSRect, NSTimer};
use tokio::sync::mpsc::UnboundedSender;

use crate::clock::Clock;
use crate::draw::Act;
use crate::host::Host;
use crate::own::{Own, Todo};
use crate::pages::first_steps;
use crate::pages::how::{behind, how};
use crate::pages::limits::beside_the_icon;
use crate::pages::repeats::beside_the_dart;
use crate::place::{Display, counted, middle};
use crate::shell::{Icon, menu};
use crate::shortcuts::Key;
use crate::shown::{Shown, Window};
use crate::windows::Windows;

pub use asked::Asked;

/// AppKit calls back while it shows something: nothing is borrowed then.
pub struct App {
    me: Weak<App>,
    mtm: MainThreadMarker,
    host: Rc<dyn Host>,
    view: RefCell<View>,
    own: RefCell<Own>,
    /// `None`: the user has quit.
    wishes: RefCell<Option<UnboundedSender<Wish>>>,
    /// The shortcuts that are ours now.
    ours: RefCell<Vec<(Key, Shortcut)>>,
    /// They hold the one to talk.
    talks: Cell<bool>,
    /// What the user saw a moment ago.
    seen: RefCell<Vec<Shown>>,
    /// There while the user sees what macOS allows.
    each_second: RefCell<Option<Retained<NSTimer>>>,
    /// There while something goes on by itself, and how many seconds are between two looks at the clock.
    time: RefCell<Option<(f64, Retained<NSTimer>)>>,
    /// The middle of its ring, where the app thinks that it is.
    ring: Cell<Option<Point>>,
    /// There while the app wants to know where the icon is.
    looks_for_icon: RefCell<Option<Retained<NSTimer>>>,
    /// What it was told of that. `None`: nothing yet.
    icon_is_at: Cell<Option<Option<Point>>>,
    act: Act,
    icon: Option<Icon>,
    windows: Windows,
}

impl App {
    pub fn new(host: Rc<dyn Host>, wishes: UnboundedSender<Wish>, mtm: MainThreadMarker) -> Rc<App> {
        let app = Rc::new_cyclic(|me: &Weak<App>| {
            let app = me.clone();
            let act: Act = Rc::new(move |what| {
                if let Some(app) = app.upgrade() {
                    app.act(what);
                }
            });
            let app = me.clone();
            let moved = Rc::new(move || {
                if let Some(app) = app.upgrade() {
                    app.moved();
                }
            });
            let mut own = Own::default();
            own.keyboard.dictates = host.dictates();
            App {
                me: me.clone(),
                mtm,
                view: RefCell::default(),
                own: RefCell::new(own),
                wishes: RefCell::new(Some(wishes)),
                ours: RefCell::default(),
                talks: Cell::new(false),
                seen: RefCell::default(),
                each_second: RefCell::default(),
                time: RefCell::default(),
                ring: Cell::default(),
                looks_for_icon: RefCell::default(),
                icon_is_at: Cell::default(),
                icon: host.status_item().and_then(|item| Icon::new(item, &act, mtm)),
                windows: Windows::new(act.clone(), moved, mtm),
                act,
                host,
            }
        });
        // The first layout takes AppKit its time: now, and not when the user
        // waits for the box.
        if let Some(display) = app.host.displays().first() {
            app.draw(Shown::Box, true);
            app.windows.menu_box.place(None, *display);
        }
        app
    }

    /// The app says how things are now.
    pub fn hear(&self, view: View) {
        self.own.borrow_mut().hear(&view);
        let nothing_goes_on = view.repeats.is_empty();
        self.view.replace(view);
        if nothing_goes_on && self.shown().contains(&Shown::Repeats) {
            self.windows.under_the_menu_bar(Shown::Repeats).close();
        }
        self.keep_time();
        self.follow_icon();
        self.follow(true);
    }

    /// The user did something with a control.
    fn act(&self, what: Box<dyn FnOnce(&mut Own)>) {
        what(&mut self.own.borrow_mut());
        self.follow(false);
    }

    /// A window has closed.
    fn moved(&self) {
        self.follow(true);
        let app = self.me.clone();
        // In a moment: another one of ours may open in its place, or they went to
        // another app and macOS has yet to say so.
        spawn_on_main(self.mtm, async move {
            if let Some(app) = app.upgrade().filter(|app| app.shown().is_empty()) {
                app.host.leave();
            }
        });
    }

    /// Does what comes of it, and shows how things are then.
    fn follow(&self, is_news: bool) {
        // A menu shows the line that leads elsewhere as the one they chose.
        let mut leads_away = false;
        loop {
            self.look();
            self.grab();
            let todo = std::mem::take(&mut self.own.borrow_mut().todo);
            if todo.is_empty() {
                break;
            }
            leads_away |= todo.iter().any(|one| matches!(one, Todo::Browse(_)));
            todo.into_iter().for_each(|one| self.does(one));
        }
        self.show(is_news || leads_away);
    }

    fn does(&self, todo: Todo) {
        match todo {
            Todo::Wish(wish) => self.wish(wish),
            Todo::Toggle => self.clicked(),
            Todo::Open(window) => {
                self.open(window, true);
            }
            Todo::Copy(text) => self.host.copy(&text),
            Todo::Browse(page) => {
                let is_open = self.host.browse(&page);
                self.own.borrow_mut().unopened = (!is_open).then_some(page);
            }
            Todo::OpenAtLogin(on) => self.later(self.host.open_at_login(on), |own, login| own.login = login),
            Todo::Fetch(voice) => self.later(self.host.fetch(voice), Own::fetched),
            Todo::Close(window) => self.windows.frame(window).close(),
            Todo::Icon => self.tell_icon(),
            Todo::Restart => {
                self.host.come_back();
                self.host.quit();
            }
            Todo::Quit => self.host.quit(),
        }
    }

    fn wish(&self, wish: Wish) {
        if let Some(wishes) = &*self.wishes.borrow() {
            // An app that is gone has nothing to do any more.
            let _ = wishes.send(wish);
        }
    }

    /// The user quits: nobody wishes for anything any more, and the app puts
    /// everything back.
    pub fn end(&self) {
        self.wishes.take();
    }

    /// Of the program, for the keys of its menus.
    pub fn menu(&self) -> Retained<NSMenu> {
        let texts = texts(self.view.borrow().shown_in);
        menu::main(&self.act, &texts.menu, self.mtm)
    }

    /// The app was opened while it runs.
    pub fn open_again(&self) {
        let is_new = first_steps::is_needed(&self.view.borrow());
        self.open(if is_new { Window::FirstSteps } else { Window::Settings }, true);
        self.follow(true);
    }

    /// What opens from the menu bar.
    fn toggle(&self, shown: Shown) {
        let its = self.windows.under_the_menu_bar(shown);
        if its.is_open() {
            its.close();
        } else {
            self.open_under_the_menu_bar(shown);
        }
    }

    /// On the icon, or on what stands beside it.
    pub fn clicked(&self) {
        let beside = self.icon.as_ref().and_then(|icon| icon.beside(&self.host.displays()));
        let shown = match beside {
            Some((beside, _)) if is_over(self.host.pointer().x, beside) => Shown::Repeats,
            _ => Shown::Box,
        };
        if !self.windows.under_the_menu_bar(shown).has_just_closed() {
            self.toggle(shown);
        }
    }

    fn open_box(&self) -> Option<&NSWindow> {
        self.open_under_the_menu_bar(Shown::Box)
    }

    /// `None`: there is no display.
    fn open_under_the_menu_bar(&self, shown: Shown) -> Option<&NSWindow> {
        let displays = self.host.displays();
        let under_the_pointer = Display::at(self.host.pointer(), &displays)?;
        let icon = self.icon.as_ref().and_then(|icon| match shown {
            Shown::Repeats => icon.ring(&displays),
            Shown::Box | Shown::Window(_) => icon.place(&displays),
        });
        let (under, display) = match icon {
            Some((icon, display)) => (Some(icon), display),
            None => (None, *under_the_pointer),
        };
        self.takes_its_place();
        // It has all it shows, and its size, before anybody sees it.
        self.draw(shown, true);
        let window = self.windows.under_the_menu_bar(shown).open(under, display);
        self.keep_private();
        self.host.front(window);
        self.follow(true);
        Some(window)
    }

    fn open(&self, window: Window, in_front: bool) -> &NSWindow {
        let frame = self.windows.turn_to(window);
        if let Some(open) = self.windows.open_box().filter(|_| in_front) {
            open.close();
        }
        frame.opens();
        self.show(true);
        match in_front {
            true => self.host.front(&frame.window),
            false => self.host.behind(&frame.window),
        }
        &frame.window
    }

    pub fn shown(&self) -> Vec<Shown> {
        self.windows.shown()
    }

    /// Only what is open: nobody sees the rest.
    fn show(&self, is_news: bool) {
        self.windows.show_to_others(self.view.borrow().settings.in_screenshots);
        for shown in self.shown() {
            self.draw(shown, is_news);
        }
        self.keep_private();
        self.show_icon();
    }

    /// No picture for a model has it, wherever it is by now.
    fn keep_private(&self) {
        let places = self.windows.private().into_iter();
        let places = places.filter_map(|area| counted(area, &self.host.displays()));
        self.host.keep_private(places.collect());
    }

    fn show_icon(&self) {
        if let Some(icon) = &self.icon {
            let view = self.view.borrow();
            let used = beside_the_icon(&view, || self.clock());
            let beside = beside_the_dart(&view, || self.clock());
            icon.show(view.status(), &how(&view), behind(&view), used.as_ref(), beside);
            self.find_ring(icon, !view.repeats.is_empty());
        }
    }

    /// What begins goes there. macOS may have no place for it until a moment after it has come, and can move it, so the
    /// app hears of each other place that it has.
    fn find_ring(&self, icon: &Icon, is_there: bool) {
        let place = || {
            let displays = self.host.displays();
            let (ring, _) = icon.ring(&displays)?;
            middle(ring, &displays)
        };
        let ring = is_there.then(place).flatten();
        if self.ring.replace(ring) != ring {
            self.wish(Wish::Ring(ring));
        }
    }

    fn clock(&self) -> Clock {
        Clock {
            language: self.view.borrow().shown_in,
            ..self.host.clock()
        }
    }

    fn draw(&self, shown: Shown, is_news: bool) {
        self.own.borrow_mut().clock = self.clock();
        let content = shown.content(&self.view.borrow(), &self.own.borrow());
        self.windows.show(content, is_news);
    }
}

fn is_over(x: f64, area: NSRect) -> bool {
    (area.min().x..area.max().x).contains(&x)
}

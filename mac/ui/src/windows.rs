//! All the windows. Each is made the first time it opens, and is there until
//! the app ends.

use std::cell::{Cell, OnceCell};

use dardo_stage::brand::NAME;
use dardo_system::show_to_others;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSWindow};
use objc2_foundation::NSRect;

use crate::draw::{Act, private_in, turn};
use crate::shell::{Frame, ManyPages, MenuBox, Moved, OnePage};
use crate::shown::{Content, Pages, Shown, Window};

/// To the middle of the dart, and of a ring, in the first row of a box. And what is free under its last row.
const DART: [f64; 2] = [45.0, 13.0];
const RING: [f64; 2] = [47.0, 18.0];
/// How wide the first steps are.
const FIRST_STEPS: f64 = 548.0;

pub struct Windows {
    act: Act,
    moved: Moved,
    mtm: MainThreadMarker,
    pub menu_box: MenuBox,
    /// What goes on by itself.
    repeats: OnceCell<MenuBox>,
    first_steps: OnceCell<OnePage>,
    /// The window with the list, and the page of it that they looked at last.
    pages: OnceCell<ManyPages>,
    at: Cell<Window>,
    /// Of the settings the last one.
    settings: Cell<Window>,
}

impl Windows {
    pub fn new(act: Act, moved: Moved, mtm: MainThreadMarker) -> Windows {
        Windows {
            menu_box: MenuBox::new(DART, &act, moved.clone(), mtm),
            repeats: OnceCell::new(),
            first_steps: OnceCell::new(),
            pages: OnceCell::new(),
            at: Cell::new(Window::General),
            settings: Cell::new(Window::General),
            act,
            moved,
            mtm,
        }
    }

    /// One that nobody has opened is not made for this.
    pub fn shown(&self) -> Vec<Shown> {
        let pages = self.pages.get().map(|pages| &pages.frame);
        let first_steps = self.first_steps.get().map(|one| &one.frame);
        let is_open = |frame: Option<&Frame>| frame.is_some_and(Frame::is_open);
        let all = [
            self.menu_box.is_open().then_some(Shown::Box),
            self.repeats
                .get()
                .is_some_and(MenuBox::is_open)
                .then_some(Shown::Repeats),
            is_open(pages).then(|| Shown::Window(self.at.get())),
            is_open(first_steps).then_some(Shown::Window(Window::FirstSteps)),
        ];
        all.into_iter().flatten().collect()
    }

    pub fn show(&self, Content { pages, is_from_right }: Content, is_news: bool) {
        let window: &NSWindow = match &pages {
            Pages::Box(_) => self.menu_box.window(),
            Pages::Repeats(_) => self.repeats().window(),
            Pages::FirstSteps(_) => &self.first_steps().frame.window,
            Pages::Looked(_) => &self.pages().frame.window,
        };
        let all = window.contentView().expect("each is made with its content");
        // First, for what finds its place meanwhile, and once more for what is new.
        turn(&all, is_from_right);
        match pages {
            Pages::Box(page) => self.menu_box.show(page, is_news),
            Pages::Repeats(page) => self.repeats().show(page, is_news),
            Pages::FirstSteps(page) => self.first_steps().show(page, is_news),
            Pages::Looked(looked) => self.pages().show(*looked, is_news),
        }
        turn(&all, is_from_right);
    }

    /// Whether anybody else has them in a picture of the screen: all that are
    /// made, before the next one of them opens.
    pub fn show_to_others(&self, on: bool) {
        let pages = self.pages.get().map(|pages| &pages.frame);
        let first_steps = self.first_steps.get().map(|one| &one.frame);
        let frames = [pages, first_steps].into_iter().flatten();
        let boxes = [Some(&self.menu_box), self.repeats.get()].into_iter().flatten();
        let all = frames.map(|frame| &*frame.window).chain(boxes.map(MenuBox::window));
        all.for_each(|window| show_to_others(window, on));
    }

    /// Where on the screen those that are open have something for the user alone.
    pub fn private(&self) -> Vec<NSRect> {
        let window = |shown| match shown {
            Shown::Window(window) => &*self.frame(window).window,
            Shown::Box | Shown::Repeats => self.under_the_menu_bar(shown).window(),
        };
        self.shown()
            .into_iter()
            .flat_map(|shown| private_in(window(shown)))
            .collect()
    }

    /// What opens from the menu bar.
    pub fn under_the_menu_bar(&self, shown: Shown) -> &MenuBox {
        match shown {
            Shown::Repeats => self.repeats(),
            Shown::Box | Shown::Window(_) => &self.menu_box,
        }
    }

    /// The one of those that is open.
    pub fn open_box(&self) -> Option<&MenuBox> {
        let all = [Some(&self.menu_box), self.repeats.get()];
        all.into_iter().flatten().find(|one| one.is_open())
    }

    /// The first window, if it is open and this is for no other one.
    pub fn first_steps_for(&self, event: &NSEvent) -> Option<&OnePage> {
        let first = self.first_steps.get().filter(|one| one.frame.is_open())?;
        let window = event.window(self.mtm);
        window
            .is_none_or(|window| window == first.frame.window)
            .then_some(first)
    }

    /// They look at this one from now on, from its beginning.
    pub fn turn_to(&self, window: Window) -> &Frame {
        if window != Window::FirstSteps {
            let page = match window {
                Window::Settings => self.settings.get(),
                page => page,
            };
            self.at.set(page);
            if page.is_of_the_settings() {
                self.settings.set(page);
            }
            self.pages().begins();
        }
        self.frame(window)
    }

    pub fn frame(&self, window: Window) -> &Frame {
        match window {
            Window::FirstSteps => &self.first_steps().frame,
            _ => &self.pages().frame,
        }
    }

    fn repeats(&self) -> &MenuBox {
        let make = || MenuBox::new(RING, &self.act, self.moved.clone(), self.mtm);
        self.repeats.get_or_init(make)
    }

    fn first_steps(&self) -> &OnePage {
        let make = || OnePage::new(NAME, FIRST_STEPS, &self.act, self.moved.clone(), self.mtm);
        self.first_steps.get_or_init(make)
    }

    fn pages(&self) -> &ManyPages {
        let make = || ManyPages::new(&self.act, self.moved.clone(), self.mtm);
        self.pages.get_or_init(make)
    }
}

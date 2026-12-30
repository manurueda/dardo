//! The window with the list of its pages where one begins to read, and the one that they
//! look at.

use std::cell::{Cell, OnceCell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSEvent, NSEventModifierFlags, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::one_page::FLOOR;
use super::{Frame, LongPage, Moved, press};
use crate::draw::{Act, Arrow, Aside, Before, Carded, Floor, Free, LIGHT, Plated, Sheet, Tiled, arrow, seen};
use crate::own::{ESC, Todo};
use crate::page::Do;
use crate::shown::{Body, Looked, Window};

/// It opens like this. Where a display has less room macOS makes it lower, and never less than the second: under the Dock
/// nobody gets to what is at its end.
const SIZE: NSSize = NSSize::new(940.0, 620.0);
const LEAST: NSSize = NSSize::new(940.0, 476.0);
/// From both sides to the middle of the button that closes it, on the plate of the list.
const BUTTON: f64 = 32.5;
/// The list, with what is free around its plate.
const LIST: f64 = 220.0;
const AROUND: f64 = 12.0;
/// The page is next to that plate: what is free around it is its own.
const PAGE: f64 = LIST - AROUND;
/// The name of the page, with room for the light of what stands beside it, the middle of
/// its line, and then the page.
const NAME: f64 = 24.0;
const MIDDLE: f64 = 46.0;
const TOP: f64 = 72.0;
const HEAD: Floor = Floor {
    width: SIZE.width - PAGE,
    top: 8.0,
    bottom: 8.0,
    edge: AROUND,
    // It begins over the words of a row that has a sign.
    pad: 44.0,
    ..FLOOR
};
const BODY: Floor = Floor {
    bottom: AROUND,
    pad: FLOOR.pad,
    between: AROUND,
    ..HEAD
};
/// Where a page of which all lies on something begins and ends.
const FREE: Free = Free {
    edge: BODY.edge,
    top: BODY.top,
    bottom: BODY.bottom,
};

/// On one plate, which has the room of all the others.
const PLATE: Floor = Floor {
    width: BODY.width - 2.0 * AROUND,
    top: 18.0,
    bottom: 30.0,
    edge: 0.0,
    pad: 16.0,
    ..BODY
};

/// Under the list: its words are under the names in that.
const FOOT: Floor = Floor {
    width: LIST - 2.0 * AROUND,
    top: 4.0,
    bottom: 4.0,
    edge: 0.0,
    pad: 14.0,
    ..FLOOR
};
/// From there to the lower edge of the window.
const UNDER: f64 = 14.0;

struct Parts {
    aside: Aside,
    foot: Sheet,
    before: Before,
    head: Sheet,
    /// Each at the number of its page, and there since they looked at that.
    bodies: [OnceCell<Sheet>; Window::LISTED],
    plates: [OnceCell<Plated>; Window::LISTED],
    tiles: [OnceCell<Tiled>; Window::LISTED],
    cards: OnceCell<Carded>,
    long: OnceCell<LongPage>,
    /// Which of them is there now.
    body: RefCell<Option<Retained<NSView>>>,
}

struct Ivars {
    act: Act,
    at: Cell<Window>,
    /// They have just opened a page, and see its beginning.
    begins: Cell<bool>,
    /// What Esc does while there is something to leave but the window.
    leave: RefCell<Option<Do<()>>>,
    parts: Parts,
}

define_class!(
    /// All that is in the window. It hears the keys that nothing in it knows.
    // SAFETY: it leaves to the originals the keys that it does not know either.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    struct Whole;

    impl Whole {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(keyDown:))]
        fn key_goes_down(&self, event: &NSEvent) {
            let writes = event.charactersIgnoringModifiers().map(|writes| writes.to_string());
            let is_known = match (arrow(event), writes.as_deref()) {
                _ if event.keyCode() == ESC => self.leave(),
                (Some(arrow), _) => self.step(arrow),
                (_, Some("\r" | " ")) => self.window().is_some_and(|window| press(&window)),
                _ => false,
            };
            if !is_known {
                // SAFETY: with what it was called with.
                unsafe { msg_send![super(self), keyDown: event] }
            }
        }

        /// Esc, where one writes.
        #[unsafe(method(cancelOperation:))]
        fn cancels(&self, _: Option<&AnyObject>) {
            self.leave();
        }

        #[unsafe(method(performKeyEquivalent:))]
        fn knows(&self, event: &NSEvent) -> bool {
            let held = event.modifierFlags() & NSEventModifierFlags::DeviceIndependentFlagsMask;
            let key = event.charactersIgnoringModifiers().map(|key| key.to_string());
            let looks_for = held == NSEventModifierFlags::Command && key.as_deref() == Some("f");
            // SAFETY: with what it was called with.
            (looks_for && self.look_for()) || unsafe { msg_send![super(self), performKeyEquivalent: event] }
        }
    }
);

impl Whole {
    fn new(act: &Act, mtm: MainThreadMarker) -> Retained<Whole> {
        let parts = Parts {
            aside: Aside::new(LIST, act, mtm),
            foot: Sheet::new(FOOT, act, mtm),
            before: Before::new(act, mtm),
            head: Sheet::new(HEAD, act, mtm),
            bodies: Default::default(),
            plates: Default::default(),
            tiles: Default::default(),
            cards: OnceCell::new(),
            long: OnceCell::new(),
            body: RefCell::default(),
        };
        let whole = Whole::alloc(mtm).set_ivars(Ivars {
            act: act.clone(),
            at: Cell::new(Window::General),
            begins: Cell::new(false),
            leave: RefCell::default(),
            parts,
        });
        // SAFETY: `init` of an NSView.
        let whole: Retained<Whole> = unsafe { msg_send![super(whole), init] };
        whole.setFrameSize(SIZE);
        let Parts {
            aside,
            foot,
            head,
            before,
            ..
        } = &whole.ivars().parts;
        let high = NSAutoresizingMaskOptions::ViewHeightSizable;
        // It is flipped: this is what is over a view.
        let low = NSAutoresizingMaskOptions::ViewMinYMargin;
        let stays = NSAutoresizingMaskOptions::ViewNotSizable;
        for (view, follows) in [(aside.view(), high), (foot.view(), low), (head.view(), stays)] {
            view.setAutoresizingMask(follows);
            whole.addSubview(view);
        }
        // Over the name, which goes back too.
        before.views().into_iter().for_each(|view| whole.addSubview(view));
        whole
    }

    /// So far from where one begins to read, and from the top.
    fn place(&self, view: &NSView, [from, top]: [f64; 2], width: f64, height: f64) {
        let there = NSRect::new(NSPoint::new(from, top), NSSize::new(width, height));
        view.setFrame(seen(self, SIZE.width, there));
    }

    fn show(&self, looked: Looked, is_news: bool) {
        let Ivars {
            act, at, begins, parts, ..
        } = self.ivars();
        let mtm = self.mtm();
        if let (Body::Tiles(tiles), Some(tiled)) = (&looked.body, parts.tiles[looked.window as usize].get()) {
            tiled.prepare(tiles);
        }
        at.set(looked.window);
        self.ivars().leave.replace(looked.leave);
        let all = self.bounds().size.height;
        self.place(parts.aside.view(), [0.0, 0.0], LIST, all);
        parts.foot.show(looked.foot, is_news);
        // Its words can have a second line.
        let high = parts.foot.height();
        self.place(parts.foot.view(), [AROUND, all - UNDER - high], FOOT.width, high);
        parts.head.show(looked.head, is_news);
        self.place(parts.head.view(), [PAGE, NAME], HEAD.width, TOP - NAME);
        parts.before.show(looked.back, begins.get());
        let name = [PAGE + HEAD.edge + HEAD.pad, MIDDLE];
        let places = parts.before.places(looked.title, name);
        for (view, NSRect { origin, size }) in parts.before.views().into_iter().zip(places) {
            self.place(view, [origin.x, origin.y], size.width, size.height);
        }
        let begins = begins.take();
        match looked.body {
            Body::Page(page) => {
                // The cards on that page have a light around them, and what scrolls is cut at its edge.
                let over = match looked.window {
                    Window::Voice => LIGHT - BODY.top,
                    _ => 0.0,
                };
                let top = BODY.top + over;
                let make = || Sheet::new(Floor { top, ..BODY }, act, mtm);
                let sheet = parts.bodies[looked.window as usize].get_or_init(make);
                let is_new = self.put_at(TOP - over, sheet.view());
                sheet.show(page, is_news);
                if begins || is_new {
                    sheet.begin();
                }
            }
            Body::Plate(plate) => {
                let make = || Plated::new(FREE, PLATE, act, mtm);
                let plated = parts.plates[looked.window as usize].get_or_init(make);
                let is_new = self.put(plated.view());
                plated.show(plate, is_news, begins || is_new);
            }
            Body::Tiles(tiles) => {
                let tiled = parts.tiles[looked.window as usize].get_or_init(|| Tiled::new(FREE, act, mtm));
                let is_new = self.put(tiled.view());
                tiled.show(tiles, is_news, begins || is_new);
                if begins {
                    tiled.begin();
                }
            }
            Body::Cards(cards) => {
                let free = Free {
                    edge: BODY.edge,
                    top: BODY.top,
                    bottom: BODY.bottom,
                };
                let carded = parts.cards.get_or_init(|| Carded::new(free, act, mtm));
                self.put(carded.view());
                carded.show(cards, is_news);
                if begins {
                    carded.begin();
                }
            }
            Body::Long { name, rows, under } => {
                let place = [BODY.edge, BODY.top, BODY.width - 2.0 * BODY.edge];
                let long = parts.long.get_or_init(|| LongPage::new(place, act, mtm));
                self.put(long.view());
                long.show(name, rows, under, is_news);
            }
        }
        // Last: what had the keyboard may be gone.
        let (name, groups) = looked.list;
        parts.aside.show(name, &groups);
    }

    /// In the place of what was there. Whether that was something else.
    fn put(&self, view: &NSView) -> bool {
        self.put_at(TOP, view)
    }

    fn put_at(&self, top: f64, view: &NSView) -> bool {
        let height = self.bounds().size.height - top;
        self.place(view, [PAGE, top], BODY.width, height);
        // SAFETY: nobody takes it away meanwhile.
        if unsafe { view.superview() }.is_some() {
            return false;
        }
        if let Some(before) = self.ivars().parts.body.replace(Some(view.retain())) {
            before.removeFromSuperview();
        }
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
        self.addSubview(view);
        true
    }

    /// Whoever has the keyboard in the list goes from page to page, on tiles from one to the
    /// next, and in a long page from row to row.
    fn step(&self, arrow: Arrow) -> bool {
        let Ivars { at, parts, .. } = self.ivars();
        let is_there = |view: &NSView| view.window().is_some();
        let tiles = parts.tiles.get(at.get() as usize).and_then(OnceCell::get);
        let tiles = tiles.filter(|tiles| is_there(tiles.view()));
        let cards = parts.cards.get().filter(|cards| is_there(cards.view()));
        match arrow {
            Arrow::Down(by) if parts.aside.has_the_keyboard() => {
                parts.aside.step(by.into());
                true
            }
            arrow if tiles.is_some_and(|tiles| tiles.step(arrow)) => true,
            arrow if cards.is_some_and(|cards| cards.step(arrow)) => true,
            Arrow::Down(by) => parts.long.get().is_some_and(|long| long.step(by.into())),
            Arrow::Across(_) => false,
        }
    }

    /// Whether there is a field for that.
    fn look_for(&self) -> bool {
        let field = self.ivars().parts.head.field();
        let window = self.window();
        field.is_some_and(|field| window.is_some_and(|window| window.makeFirstResponder(Some(&field))))
    }

    /// First what they look for or have open, and then the window.
    fn leave(&self) -> bool {
        let Ivars { act, at, leave, .. } = self.ivars();
        let (at, leave) = (at.get(), leave.borrow().clone());
        act(Box::new(move |own| match leave {
            Some(leave) => leave.run((), own),
            None => own.todo.push(Todo::Close(at)),
        }));
        true
    }
}

pub struct ManyPages {
    pub frame: Frame,
    whole: Retained<Whole>,
}

impl ManyPages {
    pub fn new(act: &Act, moved: Moved, mtm: MainThreadMarker) -> ManyPages {
        let whole = Whole::new(act, mtm);
        let frame = Frame::new("", &whole, moved, mtm);
        frame.grows_from(LEAST);
        frame.put_the_button(BUTTON);
        ManyPages { frame, whole }
    }

    pub fn show(&self, looked: Looked, is_news: bool) {
        self.frame.name(looked.title);
        self.whole.show(looked, is_news);
    }

    /// They have just opened a page, and it comes next.
    pub fn begins(&self) {
        self.whole.ivars().begins.set(true);
    }
}

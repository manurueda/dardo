//! The box: a panel of glass that opens under the dart in the menu bar, or
//! under the middle of the menu bar when nobody can see the dart. What goes on
//! by itself has one too, under its ring.

use std::cell::Cell;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSPanel, NSWindow, NSWindowAnimationBehavior, NSWindowCollectionBehavior,
    NSWindowLevel, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use dardo_stage::brand::NAME;
use dardo_system::MENU_BOX;

use super::frame::{Watcher, asks_nothing};
use super::{Moved, one_page, press};
use crate::draw::{Act, Floor, Sheet, is_from_right, pane};
use crate::page::Page;
use crate::place::Display;

/// As that of the settings, without a bar for its title.
const FLOOR: Floor = Floor {
    width: 380.0,
    top: 18.0,
    ..one_page::FLOOR
};
/// Its corners go around those of the plates in it.
const ROUND: f64 = 26.0;
/// As long as a click takes.
const CLICK: Duration = Duration::from_millis(500);

define_class!(
    // SAFETY: nothing else of what NSPanel does is changed.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    struct Panel;

    impl Panel {
        /// One without a title bar would not, and nobody could write in it.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_have_the_keyboard(&self) -> bool {
            true
        }
    }
);

pub struct MenuBox {
    sheet: Sheet,
    panel: Retained<Panel>,
    watcher: Retained<Watcher>,
    /// From its left edge to the middle of what its first row begins with: it opens under the same in the menu bar.
    from_left: f64,
    /// Where it opened last.
    display: Cell<Option<Display>>,
}

impl MenuBox {
    /// `under`: free under its last row.
    pub fn new([from_left, under]: [f64; 2], act: &Act, moved: Moved, mtm: MainThreadMarker) -> MenuBox {
        let floor = Floor { bottom: under, ..FLOOR };
        let sheet = Sheet::new(floor, act, mtm);
        let panel = panel(mtm);
        panel.setContentView(Some(&pane(ROUND, sheet.view(), mtm)));
        // It is gone as soon as the user is elsewhere.
        let watcher = Watcher::new(true, moved, mtm);
        panel.setDelegate(Some(ProtocolObject::from_ref(&*watcher)));
        MenuBox {
            sheet,
            panel,
            watcher,
            from_left,
            display: Cell::new(None),
        }
    }

    pub fn is_open(&self) -> bool {
        self.watcher.is_open()
    }

    pub fn window(&self) -> &NSWindow {
        &self.panel
    }

    /// The click that closed it could open it again.
    pub fn has_just_closed(&self) -> bool {
        self.watcher.closed().is_some_and(|then| then.elapsed() < CLICK)
    }

    /// It has its page already, and somebody puts it to the front now.
    /// `under`: the icon, if one can see it.
    pub fn open(&self, under: Option<NSRect>, display: Display) -> &NSWindow {
        self.watcher.opens();
        self.place(under, display);
        &self.panel
    }

    /// Where it opens. Nobody sees it yet, and none of its rows is lit.
    pub fn place(&self, under: Option<NSRect>, display: Display) {
        self.display.set(Some(display));
        let from_left = match is_from_right(self.sheet.view()) {
            true => FLOOR.width - self.from_left,
            false => self.from_left,
        };
        self.be_at(display.under_the_menu_bar(under, self.size(display), from_left));
        self.panel.makeFirstResponder(None);
    }

    pub fn show(&self, page: Page, is_news: bool) {
        self.sheet.show(page, is_news);
        self.fit();
    }

    /// It grows downwards.
    fn fit(&self) {
        let Some(display) = self.display.get().filter(|_| self.is_open()) else {
            return;
        };
        let size = self.size(display);
        let now = self.panel.frame();
        let corner = NSPoint::new(now.min().x, now.max().y - size.height);
        self.be_at(display.inside(NSRect::new(corner, size)));
    }

    fn be_at(&self, frame: NSRect) {
        if frame != self.panel.frame() {
            self.panel.setFrame_display(frame, true);
            // Its shadow has the shape of what is drawn.
            self.panel.invalidateShadow();
        }
    }

    fn size(&self, display: Display) -> NSSize {
        NSSize::new(FLOOR.width, self.sheet.height().min(display.tallest()))
    }

    pub fn close(&self) {
        self.panel.close();
        self.watcher.closes();
    }

    /// With an arrow: the next row is lit, or the one before.
    pub fn step(&self, by: isize) {
        self.sheet.step(by);
    }

    /// Return is for the row that is lit, or else for the blue key under the
    /// pointer. `false`: neither is.
    pub fn press(&self) -> bool {
        press(&self.panel) || self.sheet.press_what_invites()
    }

    /// The same for the space bar. Whatever has the keyboard hears that one by
    /// itself.
    pub fn press_with_space(&self) -> bool {
        let writer = self.panel.firstResponder();
        let is_free = writer.is_none_or(|writer| writer.downcast::<NSWindow>().is_ok());
        is_free && self.sheet.press_what_invites()
    }
}

/// Over the other windows of every space.
fn panel(mtm: MainThreadMarker) -> Retained<Panel> {
    // SAFETY: the initializer of an NSPanel. `Retained` releases it, and not
    // the one who closes it.
    let panel: Retained<Panel> = unsafe {
        let panel: Retained<Panel> = msg_send![
            Panel::alloc(mtm),
            initWithContentRect: NSRect::new(NSPoint::ZERO, NSSize::new(FLOOR.width, FLOOR.width)),
            styleMask: NSWindowStyleMask::Borderless,
            backing: NSBackingStoreType::Buffered,
            defer: true,
        ];
        panel.setReleasedWhenClosed(false);
        panel
    };
    panel.setTitle(&NSString::from_str(NAME));
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(true);
    panel.setAnimationBehavior(NSWindowAnimationBehavior::UtilityWindow);
    panel.setLevel(MENU_BOX as NSWindowLevel);
    panel.setHidesOnDeactivate(false);
    asks_nothing(&panel);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::MoveToActiveSpace | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    panel
}

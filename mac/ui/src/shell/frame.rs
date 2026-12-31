//! A window that is there until the app ends, and only closes meanwhile.

use std::cell::{Cell, OnceCell};
use std::time::Instant;

use dardo_stage::Text;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityStandardWindowSubrole, NSBackingStoreType, NSColor, NSSecureTextField, NSTextView,
    NSToolbar, NSView, NSWindow, NSWindowButton, NSWindowDelegate, NSWindowStyleMask, NSWindowTitleVisibility,
    NSWindowToolbarStyle,
};
use objc2_foundation::{NSNotification, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};

use super::Moved;
use crate::draw::{editor, is_from_right, pane};

/// Its corners, as those of the card that says what is new.
const ROUND: f64 = 28.0;

pub struct Ivars {
    is_open: Cell<bool>,
    closed: Cell<Option<Instant>>,
    /// It is gone as soon as the user is elsewhere.
    is_fleeting: bool,
    /// How far in the middle of the button is that closes it, from the side where one begins
    /// to read and from the top. `None`: where macOS has it.
    button: Cell<Option<f64>>,
    moved: Moved,
    editor: OnceCell<Retained<NSTextView>>,
}

define_class!(
    /// Knows whether a window is open, and who writes in it.
    // SAFETY: NSObject asks nothing of its subclasses.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct Watcher;

    unsafe impl NSObjectProtocol for Watcher {}

    unsafe impl NSWindowDelegate for Watcher {
        #[unsafe(method(windowWillClose:))]
        fn window_closes(&self, _: &NSNotification) {
            self.closes();
        }

        /// macOS puts its button back each time.
        #[unsafe(method(windowDidResize:))]
        fn has_another_size(&self, news: &NSNotification) {
            let window = news.object().and_then(|window| window.downcast::<NSWindow>().ok());
            if let Some(window) = window {
                self.place_the_button(&window);
                // It has the shape of what is in the window.
                window.invalidateShadow();
            }
        }

        #[unsafe(method(windowDidResignKey:))]
        fn is_left(&self, news: &NSNotification) {
            let window = news.object().and_then(|window| window.downcast::<NSWindow>().ok());
            if let (true, Some(window)) = (self.ivars().is_fleeting, window) {
                window.close();
                self.closes();
            }
        }

        #[unsafe(method_id(windowWillReturnFieldEditor:toObject:))]
        fn writes(&self, _: &NSWindow, field: Option<&AnyObject>) -> Option<Retained<AnyObject>> {
            // One for a key is written in what macOS has for that, which shows it to nobody.
            let is_secret = field.is_some_and(|field| field.downcast_ref::<NSSecureTextField>().is_some());
            (!is_secret).then(|| {
                let editor = self.ivars().editor.get_or_init(|| editor(self.mtm())).clone();
                editor.into_super().into_super().into_super().into_super().into()
            })
        }
    }
);

impl Watcher {
    pub fn new(is_fleeting: bool, moved: Moved, mtm: MainThreadMarker) -> Retained<Watcher> {
        let watcher = Watcher::alloc(mtm).set_ivars(Ivars {
            is_open: Cell::new(false),
            closed: Cell::new(None),
            is_fleeting,
            button: Cell::new(None),
            moved,
            editor: OnceCell::new(),
        });
        // SAFETY: `init` of an NSObject.
        unsafe { msg_send![super(watcher), init] }
    }

    pub fn is_open(&self) -> bool {
        self.ivars().is_open.get()
    }

    pub fn opens(&self) {
        self.ivars().is_open.set(true);
    }

    /// AppKit says it only of a window that was on the screen.
    pub fn closes(&self) {
        if self.ivars().is_open.replace(false) {
            self.ivars().closed.set(Some(Instant::now()));
            // The box opens many times a day. In a window they delete what it says.
            if !self.ivars().is_fleeting {
                Text::forget();
            }
            (self.ivars().moved)();
        }
    }

    /// The last time. `None`: it never was open.
    pub fn closed(&self) -> Option<Instant> {
        self.ivars().closed.get()
    }

    fn place_the_button(&self, window: &NSWindow) {
        let Some(middle) = self.ivars().button.get() else {
            return;
        };
        let Some(button) = window.standardWindowButton(NSWindowButton::CloseButton) else {
            return;
        };
        // SAFETY: nobody takes it away while this looks at it.
        let Some(bar) = (unsafe { button.superview() }) else {
            return;
        };
        // Before macOS 26 the bar of a window, empty as it is, takes every click on what lies under it: on the arrow back, on
        // "Search" and on "New".
        if AnyClass::get(c"NSGlassEffectView").is_none() {
            for view in bar
                .subviews()
                .iter()
                .filter(|view| view.class().name() == c"NSToolbarView")
            {
                view.setHidden(true);
            }
        }
        let NSSize { width, height } = window.frame().size;
        let left = match window.contentView().is_some_and(|all| is_from_right(&all)) {
            true => width - middle,
            false => middle,
        };
        let there = NSPoint::new(left, height - middle);
        let (there, size) = (bar.convertPoint_fromView(there, None), button.frame().size);
        button.setFrameOrigin(NSPoint::new(there.x - size.width / 2.0, there.y - size.height / 2.0));
    }
}

/// Around who has the keyboard: a page dissolves towards its edges.
const CLEAR: f64 = 42.0;

define_class!(
    /// Tab leads to what lies further down, too, and the page goes there with it.
    // SAFETY: it calls the originals of the methods that it changes.
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    struct Followed;

    impl Followed {
        #[unsafe(method(selectNextKeyView:))]
        fn goes_on(&self, sender: Option<&AnyObject>) {
            if let Some(page) = self.has_nobody() {
                return self.selectKeyViewFollowingView(&page);
            }
            // SAFETY: with what it was called with.
            let () = unsafe { msg_send![super(self), selectNextKeyView: sender] };
            self.follow();
        }

        #[unsafe(method(selectPreviousKeyView:))]
        fn goes_back(&self, sender: Option<&AnyObject>) {
            if let Some(page) = self.has_nobody() {
                return self.selectKeyViewPrecedingView(&page);
            }
            // SAFETY: with what it was called with.
            let () = unsafe { msg_send![super(self), selectPreviousKeyView: sender] };
            self.follow();
        }

        #[unsafe(method(selectKeyViewFollowingView:))]
        fn goes_on_from(&self, view: &NSView) {
            // SAFETY: with what it was called with.
            let () = unsafe { msg_send![super(self), selectKeyViewFollowingView: view] };
            self.follow();
        }

        #[unsafe(method(selectKeyViewPrecedingView:))]
        fn goes_back_from(&self, view: &NSView) {
            // SAFETY: with what it was called with.
            let () = unsafe { msg_send![super(self), selectKeyViewPrecedingView: view] };
            self.follow();
        }
    }
);

impl Followed {
    /// Who has the keyboard.
    fn writer(&self) -> Option<Retained<NSView>> {
        self.firstResponder()?.downcast().ok()
    }

    /// Whoever had it is gone with their page: this is where Tab begins then.
    fn has_nobody(&self) -> Option<Retained<NSView>> {
        match self.writer() {
            Some(_) => None,
            None => self.contentView(),
        }
    }

    fn follow(&self) {
        if let Some(view) = self.writer() {
            let NSRect { mut origin, mut size } = view.bounds();
            origin.y -= CLEAR;
            size.height += 2.0 * CLEAR;
            view.scrollRectToVisible(NSRect::new(origin, size));
        }
    }
}

/// AppKit takes a window that cannot be made small for a dialog, and whoever
/// hears what is in it would hear each of its buttons as an answer.
pub fn asks_nothing(window: &NSWindow) {
    // SAFETY: a constant of AppKit.
    window.setAccessibilitySubrole(Some(unsafe { NSAccessibilityStandardWindowSubrole }));
}

pub struct Frame {
    pub window: Retained<NSWindow>,
    watcher: Retained<Watcher>,
}

impl Frame {
    /// In the middle of the screen, as large as what is in it.
    pub fn new(title: &str, content: &NSView, moved: Moved, mtm: MainThreadMarker) -> Frame {
        // SAFETY: an ordinary window, which `Retained` releases, and not the
        // one who closes it.
        let window = unsafe {
            let window: Retained<Followed> = msg_send![
                super(Followed::alloc(mtm).set_ivars(())),
                initWithContentRect: NSRect::new(NSPoint::ZERO, content.frame().size),
                styleMask: NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::FullSizeContentView,
                backing: NSBackingStoreType::Buffered,
                defer: true,
            ];
            window.setReleasedWhenClosed(false);
            window.into_super()
        };
        // Its page says what it is about.
        window.setTitle(&NSString::from_str(title));
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setTitlebarAppearsTransparent(true);
        // With a bar there, be it empty, its button is as far from the corner
        // as in the windows of the system, and that is as round.
        window.setToolbar(Some(&NSToolbar::new(mtm)));
        window.setToolbarStyle(NSWindowToolbarStyle::Unified);
        for useless in [NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton] {
            if let Some(button) = window.standardWindowButton(useless) {
                button.setHidden(true);
            }
        }
        window.setMovableByWindowBackground(true);
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setContentView(Some(&pane(ROUND, content, mtm)));
        asks_nothing(&window);
        // Pages come and go in it, and Tab goes where they are now.
        window.setAutorecalculatesKeyViewLoop(true);
        window.center();
        let watcher = Watcher::new(false, moved, mtm);
        window.setDelegate(Some(ProtocolObject::from_ref(&*watcher)));
        Frame { window, watcher }
    }

    /// What is in it now. One hears it, and sees it where macOS lists the windows.
    pub fn name(&self, title: &str) {
        if self.window.title().to_string() != title {
            self.window.setTitle(&NSString::from_str(title));
        }
        // A title puts it back, and another language can have it at the other side.
        self.watcher.place_the_button(&self.window);
    }

    /// The middle of the button that closes it is so far from where one begins to read, and
    /// from the top.
    pub fn put_the_button(&self, middle: f64) {
        self.watcher.ivars().button.set(Some(middle));
        self.watcher.place_the_button(&self.window);
    }

    /// They can make it higher than this, and no wider: every row has its width.
    pub fn grows_from(&self, size: NSSize) {
        let window = &self.window;
        window.setStyleMask(window.styleMask() | NSWindowStyleMask::Resizable);
        window.setContentMinSize(size);
        window.setContentMaxSize(NSSize::new(size.width, f64::MAX));
    }

    pub fn is_open(&self) -> bool {
        self.watcher.is_open()
    }

    /// Somebody puts it to the front now.
    pub fn opens(&self) {
        self.watcher.opens();
    }

    pub fn close(&self) {
        self.window.close();
        self.watcher.closes();
    }
}

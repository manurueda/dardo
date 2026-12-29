//! The window that the user works in meanwhile. It covers the screen, has the keys, and says all that comes to it.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::parent_id;
use std::process::{Command, Stdio, exit};
use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use block2::RcBlock;
use dardo_system::testing::{Closing, later};
use dardo_system::{Desk, Mac};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSEvent, NSEventMask, NSEventType, NSScreen,
    NSTextField, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, ns_string};

pub const ARGUMENT: &str = "--theirs";
/// What it says once it is in front and has the keys.
const HAS_THEM: &str = "in front with the keys";

pub struct Theirs {
    program: Closing,
    says: Receiver<String>,
}

impl Theirs {
    pub fn open() -> Theirs {
        let itself = std::env::current_exe().unwrap();
        let mut program = Command::new(itself)
            .arg(ARGUMENT)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = BufReader::new(program.stdout.take().unwrap());
        let (tell, says) = channel();
        thread::spawn(move || out.lines().map_while(Result::ok).all(|line| tell.send(line).is_ok()));
        Theirs {
            program: Closing(program),
            says,
        }
    }

    pub fn pid(&self) -> i32 {
        self.program.0.id() as i32
    }

    /// Whether it came to the front, and that in so long.
    pub fn is_there(&self, within: Duration) -> bool {
        self.says.recv_timeout(within).is_ok_and(|line| line == HAS_THEM)
    }

    /// What came to it since the last time.
    pub fn told(&self) -> Vec<String> {
        self.says.try_iter().collect()
    }
}

fn say(line: &str) {
    println!("{line}");
    let _ = std::io::stdout().flush();
}

pub fn show() {
    let main = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    app.finishLaunching();
    let screen = NSScreen::mainScreen(main).unwrap().visibleFrame();
    // SAFETY: an ordinary window, released once by `Retained`.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(main),
            screen,
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            false,
        );
        window.setReleasedWhenClosed(false);
        window
    };
    // With its bar it would reach over the edge.
    window.setFrame_display(screen, true);
    window.setTitle(ns_string!("Nora writes here while Dardo works behind"));
    let field = NSTextField::textFieldWithString(ns_string!(""), main);
    field.setFrame(NSRect::new(NSPoint::new(60.0, 60.0), NSSize::new(400.0, 24.0)));
    window.contentView().unwrap().addSubview(&field);
    let told = RcBlock::new(|event: NonNull<NSEvent>| {
        // SAFETY: the event is there for as long as this call.
        let it = unsafe { event.as_ref() };
        match it.r#type() {
            NSEventType::KeyDown => say(&format!("a key: {:?}", it.characters().map(|text| text.to_string()))),
            NSEventType::LeftMouseDown | NSEventType::RightMouseDown => say("a click"),
            NSEventType::ScrollWheel => say("a scroll"),
            _ => {}
        }
        event.as_ptr()
    });
    // SAFETY: the block gives back the event it was given.
    let _monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::Any, &told) };
    window.makeKeyAndOrderFront(None);
    window.orderFrontRegardless();
    window.makeFirstResponder(Some(&field));
    #[expect(
        deprecated,
        reason = "the new one asks the app in front, which knows nothing of this"
    )]
    app.activateIgnoringOtherApps(true);
    follows(main, window, None);
    app.run();
}

/// Says when it gets or loses the front and the keys.
fn follows(main: MainThreadMarker, window: Retained<NSWindow>, before: Option<bool>) {
    later(main, Duration::from_millis(20), move || {
        // It would stay over everything of theirs.
        if parent_id() == 1 {
            exit(0);
        }
        let app = NSApplication::sharedApplication(main);
        let now = app.isActive() && window.isKeyWindow();
        match before {
            None if !now => return follows(main, window, None),
            Some(before) if before == now => {}
            _ if now => say(HAS_THEM),
            _ => {
                let front = Mac.active().map(|app| app.name).unwrap_or_default();
                say(&format!("it has the front and the keys no more, but {front:?}"));
            }
        }
        follows(main, window, Some(now));
    });
}

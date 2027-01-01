//! Two small apps: one that sleeps when it is told, and one that says nothing of what it draws.
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::parent_id;
use std::path::Path;
use std::process::{ChildStdin, Command, Stdio, exit};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use dardo_system::testing::{Closing, later};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSButton, NSColor, NSEvent, NSScrollView,
    NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSObjectProtocol, NSPoint, NSRect, NSSize, ns_string};

pub const ARGUMENT: &str = "--app";
/// What the app is called, so that a line can open it.
pub const NAME: &str = "Ada Shop";

pub struct Own {
    program: Closing,
    tell: ChildStdin,
    says: Receiver<String>,
}

impl Own {
    pub fn open(kind: &str, folder: &Path) -> Own {
        let itself = folder.join(NAME);
        if !itself.exists() {
            std::fs::copy(std::env::current_exe().unwrap(), &itself).unwrap();
        }
        let mut program = Command::new(itself);
        let mut program = program
            .args([ARGUMENT, kind])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = BufReader::new(program.stdout.take().unwrap());
        let tell = program.stdin.take().unwrap();
        let (told, says) = channel();
        thread::spawn(move || out.lines().map_while(Result::ok).all(|line| told.send(line).is_ok()));
        Own {
            program: Closing(program),
            tell,
            says,
        }
    }

    pub fn pid(&self) -> i32 {
        self.program.0.id() as i32
    }

    pub fn sleeps(&mut self, ms: u64) {
        let _ = writeln!(self.tell, "{ms}");
        let _ = self.tell.flush();
    }

    /// What it has said since the last time.
    pub fn said(&self) -> Vec<String> {
        self.says.try_iter().collect()
    }
}

fn say(line: &str) {
    println!("{line}");
    let _ = std::io::stdout().flush();
}

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct Acts;

    impl Acts {
        #[unsafe(method(pay:))]
        fn pay(&self, _: &NSButton) {
            say("pressed");
        }
    }

    unsafe impl NSObjectProtocol for Acts {}
);

define_class!(
    // SAFETY: a view may have subclasses, and this one is not dropped in a way of its own.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    struct Drawn;

    impl Drawn {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _: &NSEvent) {
            say("pressed");
        }
    }
);

fn at(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

fn paint(view: &NSView, [red, green, blue]: [f64; 3]) {
    let colour = NSColor::colorWithSRGBRed_green_blue_alpha(red, green, blue, 1.0);
    view.setWantsLayer(true);
    if let Some(layer) = view.layer() {
        layer.setBackgroundColor(Some(&colour.CGColor()));
    }
}

/// The app itself.
pub fn show(kind: &str) {
    let main = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    app.finishLaunching();
    // SAFETY: an ordinary window, released once by `Retained`.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(main),
            at(120.0, 260.0, 700.0, 360.0),
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            false,
        );
        window.setReleasedWhenClosed(false);
        window
    };
    window.setTitle(ns_string!("Ada's order"));
    // SAFETY: as the window.
    let sheet = unsafe {
        let sheet = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(main),
            at(120.0, 260.0, 600.0, 340.0),
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            false,
        );
        sheet.setReleasedWhenClosed(false);
        sheet
    };
    let is_sheet = kind == "sheet";
    let content = if is_sheet { &sheet } else { &window }.contentView().unwrap();
    let (magenta, cyan) = ([1.0, 0.0, 1.0], [0.0, 1.0, 1.0]);
    // SAFETY: a view is made with its frame, and `init` is that of an NSObject.
    let (drawn, acts): (Retained<Drawn>, Retained<Acts>) = unsafe {
        (
            msg_send![super(Drawn::alloc(main).set_ivars(())), initWithFrame: at(60.0, 180.0, 300.0, 120.0)],
            msg_send![super(Acts::alloc(main).set_ivars(())), init],
        )
    };
    paint(&drawn, magenta);
    if kind == "scrolls" {
        // As the page of a remote screen or of a drawing.
        let scrolls = NSScrollView::initWithFrame(NSScrollView::alloc(main), at(60.0, 180.0, 300.0, 120.0));
        scrolls.setDocumentView(Some(&drawn));
        content.addSubview(&scrolls);
    } else {
        content.addSubview(&drawn);
    }
    if !matches!(kind, "mute" | "scrolls") {
        let name = if is_sheet {
            ns_string!("OK")
        } else {
            ns_string!("Pay 40 €")
        };
        let target: &AnyObject = &acts;
        // SAFETY: it has this method, and lives as long as the app.
        let button = unsafe { NSButton::buttonWithTitle_target_action(name, Some(target), Some(sel!(pay:)), main) };
        button.setFrame(at(130.0, 224.0, 160.0, 32.0));
        content.addSubview(&button);
    }
    let lamp = NSView::initWithFrame(NSView::alloc(main), at(420.0, 180.0, 120.0, 120.0));
    paint(&lamp, cyan);
    content.addSubview(&lamp);
    window.makeKeyAndOrderFront(None);
    if is_sheet {
        let asks = NSTextField::labelWithString(ns_string!("Delete 3 files? This cannot be undone."), main);
        asks.setFrame(at(60.0, 305.0, 460.0, 24.0));
        content.addSubview(&asks);
        let answered = block2::RcBlock::new(|_: isize| {});
        // SAFETY: the window shows the sheet until this program ends.
        let _: () = unsafe { msg_send![&window, beginSheet: &*sheet, completionHandler: &*answered] };
    }
    #[expect(deprecated, reason = "it is what most apps still call")]
    app.activateIgnoringOtherApps(true);
    say("open");
    thread::spawn(|| {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let Ok(ms) = line.trim().parse() else { continue };
            dispatch_sleeps(ms);
        }
    });
    ends_with_its_parent(main);
    app.run();
    drop(acts);
}

/// The main thread does nothing for so long, and no question of accessibility is answered.
fn dispatch_sleeps(ms: u64) {
    SLEEPS.lock().unwrap().push(ms);
}

static SLEEPS: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(vec![]);

fn ends_with_its_parent(main: MainThreadMarker) {
    later(main, Duration::from_millis(20), move || {
        if parent_id() == 1 {
            exit(0);
        }
        let asked = SLEEPS.lock().unwrap().pop();
        if let Some(ms) = asked {
            say("asleep");
            thread::sleep(Duration::from_millis(ms));
            say("awake");
        }
        ends_with_its_parent(main);
    });
}

//! The pictures of the screen that Dardo takes with the keys of macOS, on the real
//! one. They have nothing of what Dardo shows over it: no companion, no words beside
//! it and no list. One that a person takes by hand has all of it.
//!
//! `DARDO_MAC=1 cargo test -p dardo-mac --test clean_shot`
//!
//! It needs the permissions of the app, for the terminal that runs it. For some
//! seconds the main screen is white, and the pointer moves once. The
//! last picture stays in the clipboard, and with `DARDO_PICTURES` all of them are in
//! that folder.

#[cfg(not(target_os = "macos"))]
fn main() {}

/// The very ones of the program.
#[cfg(target_os = "macos")]
#[allow(dead_code, unused_imports, reason = "for its own tests")]
#[path = "../src/mac.rs"]
mod mac;

#[cfg(target_os = "macos")]
fn main() {
    dardo_system::testing::on_this_mac("it takes pictures of the screen", clean_shot::try_all);
}

#[cfg(target_os = "macos")]
mod clean_shot {
    use std::path::Path;
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use std::{env, fs, thread};

    use dardo_hands::{Action, Hands, Layout, Order, Scope};
    use dardo_protocol::brain::PlanUpdated;
    use dardo_protocol::{Label, Mode};
    use dardo_stage::{Choices, Overlay, Stage};
    use dardo_system::testing::app_behind;
    use dardo_system::{MENU, OVERLAY, OwnWindows, Point, ask_on_main};
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSApplication, NSBackingStoreType, NSBitmapImageRep, NSColor, NSEventMask, NSPasteboard, NSPasteboardTypePNG,
        NSScreen, NSWindow, NSWindowCollectionBehavior, NSWindowSharingType, NSWindowStyleMask,
    };
    use objc2_core_graphics::{
        CGBitmapContextCreate, CGColorSpace, CGContext, CGEvent, CGEventFlags, CGEventTapLocation, CGImageAlphaInfo,
        kCGColorSpaceSRGB,
    };
    use objc2_foundation::{NSData, NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize};
    use tokio::runtime::Builder;
    use tokio::sync::mpsc::unbounded_channel;

    use crate::mac;

    /// Everything here takes less, also on a busy Mac.
    const PATIENCE: Duration = Duration::from_secs(10);
    /// The companion, the words beside it and the list have more. What the edge of
    /// a letter leaves on white is none.
    const SOMETHING: usize = 500;

    pub fn try_all() {
        let main = MainThreadMarker::new().unwrap();
        let app = app_behind(main);
        let ground = ground(main);
        let screen = ground.frame().size;
        goes_on_until(&app, move || {
            let until = Instant::now() + PATIENCE;
            while Picture::after("nobody shows anything", by_hand).not_white() > 0 {
                assert!(
                    Instant::now() < until,
                    "something else lies over the white window: quit the Dardo that runs"
                );
                thread::sleep(Duration::from_millis(300));
            }
        });
        let own = OwnWindows::default();
        let (layout, _following) = Layout::follow(main);
        let (asks, _asked) = unbounded_channel();
        let hands = mac::hands(layout, own.clone(), asks).unwrap();
        let (mut stage, scene) = Stage::new(Choices::default(), Instant::now());
        let (touches, _touched) = unbounded_channel();
        let work = hands.work();
        let is_posting = Arc::new(move || work.is_acting());
        let _overlay = Overlay::new(main, scene, own.clone(), touches, is_posting);
        let steps = ["Look at the bill", "Take a picture of it", "Give it to Ada"];
        let plan = PlanUpdated {
            title: "A picture for Ada".into(),
            steps: steps.map(String::from).into(),
            done: 1,
            ..PlanUpdated::default()
        };
        stage.label(Label::Working, Instant::now());
        stage.plan(&plan, Instant::now());
        stage.transcript("Take a picture of this bill and give it to Ada", Instant::now());
        goes_on_until(&app, move || take_them(&hands, &own, screen));
        println!("all of it works");
    }

    /// Beside it this thread does what that of the app does.
    fn goes_on_until(app: &NSApplication, is_done: impl FnOnce() + Send + 'static) {
        let does = thread::spawn(is_done);
        while !does.is_finished() {
            autoreleasepool(|_| {
                let until = NSDate::dateWithTimeIntervalSinceNow(0.05);
                // SAFETY: the mode is a constant.
                let mode = unsafe { NSDefaultRunLoopMode };
                let event =
                    app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&until), mode, true);
                if let Some(event) = event {
                    app.sendEvent(&event);
                }
            });
        }
        does.join().unwrap();
    }

    /// White over all of the main screen. It lies where menus do, and Dardo's pictures show those: what is not
    /// white in one is of Dardo.
    fn ground(main: MainThreadMarker) -> Retained<NSWindow> {
        let area = NSScreen::screens(main).objectAtIndex(0).frame();
        // SAFETY: it belongs to whoever holds it, also when it is closed.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main),
                area,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setBackgroundColor(Some(&NSColor::whiteColor()));
        window.setLevel(MENU as isize);
        window.setCollectionBehavior(NSWindowCollectionBehavior::Stationary);
        window.orderFrontRegardless();
        window
    }

    fn take_them(hands: &Hands, own: &OwnWindows, screen: NSSize) {
        // The words beside the companion come up, and so does the list.
        thread::sleep(Duration::from_secs(2));
        let is_there = |when: &str| {
            let picture = Picture::after(when, by_hand);
            let seen = picture.not_white();
            println!("{when}: {seen} pixels are of Dardo");
            assert!(
                seen > SOMETHING,
                "{when}: a person sees Dardo, and so does their picture"
            );
        };
        is_there("a person takes it");

        let press = |keys| run(hands, Action::Press(keys));
        let watch = Watch::over(own);
        let picture = Picture::after("Dardo takes it", || press(vec!["cmd", "control", "shift", "3"]));
        println!(
            "Dardo takes it: gone from the pictures of others for {:?}",
            watch.ends()
        );
        assert_eq!(picture.not_white(), 0, "the picture that Dardo takes has nothing of it");
        is_back();

        // macOS asks what to take now, and a person may have to choose.
        let watch = Watch::over(own);
        press(vec!["cmd", "control", "shift", "4"]);
        thread::sleep(Duration::from_millis(1500));
        assert!(watch.ends().is_empty(), "nobody has taken anything yet");
        is_back();
        let (from, to) = (
            Point::new(50.0, 50.0),
            Point::new(screen.width - 50.0, screen.height - 50.0),
        );
        let drag = Action::Drag { from, to };
        let watch = Watch::over(own);
        let picture = Picture::after("Dardo takes a part", || run(hands, drag));
        println!(
            "Dardo takes a part: gone from the pictures of others for {:?}",
            watch.ends()
        );
        let shape = (to.x - from.x) / (to.y - from.y);
        assert!(
            (picture.wide as f64 / picture.high as f64 - shape).abs() < 0.01,
            "a part of the screen"
        );
        assert_eq!(picture.not_white(), 0, "nor has the part that it chose");
        is_back();
        is_there("a person takes another one");
    }

    fn run(hands: &Hands, action: Action) {
        let scope = Scope {
            mode: Mode::Drive,
            app: None,
            own: true,
        };
        let runtime = Builder::new_current_thread().build().unwrap();
        let done = runtime.block_on(hands.run(Order::Act(action), scope));
        assert!(done.is_ok(), "{done:?}");
    }

    /// Others find all that Dardo shows over the screen again, as they did.
    fn is_back() {
        let are_found = |main: MainThreadMarker| {
            let windows = NSApplication::sharedApplication(main).windows();
            let mut over = windows
                .iter()
                .filter(|window| window.level() as i64 >= OVERLAY)
                .peekable();
            over.peek().is_some() && over.all(|window| window.sharingType() == NSWindowSharingType::ReadOnly)
        };
        let until = Instant::now() + Duration::from_millis(500);
        while ask_on_main(PATIENCE, are_found) != Some(true) {
            assert!(Instant::now() < until, "it stays out of the pictures of others");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// ⌃⇧⌘3, key by key. Nothing of it goes through the hands of Dardo, and no key stays down.
    fn by_hand() {
        const THREE: u16 = 20;
        const HELD: [(u16, CGEventFlags); 3] = [
            (55, CGEventFlags::MaskCommand),
            (59, CGEventFlags::MaskControl),
            (56, CGEventFlags::MaskShift),
        ];
        let post = |key: u16, is_down: bool, held: usize| {
            let flags = HELD[..held]
                .iter()
                .fold(CGEventFlags::empty(), |all, (_, flag)| all | *flag);
            let event = CGEvent::new_keyboard_event(None, key, is_down).unwrap();
            CGEvent::set_flags(Some(&event), flags);
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        };
        (0..HELD.len()).for_each(|nth| post(HELD[nth].0, true, nth + 1));
        post(THREE, true, HELD.len());
        post(THREE, false, HELD.len());
        (0..HELD.len()).rev().for_each(|nth| post(HELD[nth].0, false, nth));
    }

    /// How long nobody else found Dardo in a picture, each time.
    struct Watch(thread::JoinHandle<Vec<Duration>>, Arc<()>);

    impl Watch {
        fn over(own: &OwnWindows) -> Watch {
            let (own, goes_on) = (own.clone(), Arc::new(()));
            let until = Arc::downgrade(&goes_on);
            let watches = thread::spawn(move || {
                let (mut times, mut gone) = (vec![], None);
                while until.strong_count() > 0 {
                    if own.are_in_pictures() {
                        times.extend(gone.take().map(|since: Instant| since.elapsed()));
                    } else {
                        gone.get_or_insert_with(Instant::now);
                    }
                    thread::sleep(Duration::from_millis(1));
                }
                times.extend(gone.map(|since| since.elapsed()));
                times
            });
            Watch(watches, goes_on)
        }

        fn ends(self) -> Vec<Duration> {
            drop(self.1);
            self.0.join().unwrap()
        }
    }

    struct Picture {
        wide: usize,
        high: usize,
        /// Four bytes for each pixel.
        bytes: Vec<u8>,
    }

    impl Picture {
        /// What the clipboard has once that is done.
        fn after(name: &str, takes: impl FnOnce()) -> Picture {
            let clipboard = NSPasteboard::generalPasteboard();
            let before = clipboard.changeCount();
            takes();
            let until = Instant::now() + PATIENCE;
            // SAFETY: a name of the system, there for as long as the program runs.
            let png = unsafe { NSPasteboardTypePNG };
            let data = loop {
                match clipboard.dataForType(png).filter(|_| clipboard.changeCount() != before) {
                    Some(data) => break data,
                    None => assert!(Instant::now() < until, "{name}: no picture came"),
                }
                thread::sleep(Duration::from_millis(20));
            };
            Picture::of(name, &data)
        }

        fn of(name: &str, data: &NSData) -> Picture {
            if let Some(folder) = env::var_os("DARDO_PICTURES") {
                let _ = fs::write(Path::new(&folder).join(format!("{name}.png")), data.to_vec());
            }
            let picture = NSBitmapImageRep::imageRepWithData(data).expect("it can be read");
            let (wide, high) = (picture.pixelsWide() as usize, picture.pixelsHigh() as usize);
            let mut bytes = vec![0; wide * high * 4];
            let kind = CGImageAlphaInfo::PremultipliedLast.0;
            // SAFETY: the memory is as large as that, and there until all of it is painted.
            let context = unsafe {
                let space = CGColorSpace::with_name(Some(kCGColorSpaceSRGB));
                CGBitmapContextCreate(
                    bytes.as_mut_ptr().cast(),
                    wide,
                    high,
                    8,
                    wide * 4,
                    space.as_deref(),
                    kind,
                )
            };
            let all = NSRect::new(NSPoint::ZERO, NSSize::new(wide as f64, high as f64));
            CGContext::draw_image(context.as_deref(), all, picture.CGImage().as_deref());
            drop(context);
            Picture { wide, high, bytes }
        }

        /// How many of its pixels are of something else than the white window. In the corner at the top right
        /// macOS itself shows a dot while somebody looks at the screen.
        fn not_white(&self) -> usize {
            let is_dot = |at: usize| at % self.wide >= self.wide - self.wide / 60 && at / self.wide < self.high / 30;
            let is_white = |pixel: &[u8]| pixel[..3].iter().all(|part| *part > 235);
            let pixels = self.bytes.chunks_exact(4).enumerate();
            pixels.filter(|(at, pixel)| !is_dot(*at) && !is_white(pixel)).count()
        }
    }
}

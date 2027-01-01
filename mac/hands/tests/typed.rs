//! A key does in another app what the line says that it did. The app is a small one of this
//! program: it reads each key as a calculator does, has a field to write in, and two commands in
//! its menu, one of them for the window that has the user's keys. The same app once more takes the
//! front from it. It says how long a text takes.
//!
//! `DARDO_MAC=1 cargo test -p dardo-hands --test typed`
//!
//! It needs the permissions of the app, for the terminal that runs it.
#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    if let Some(left) = std::env::args().skip_while(|arg| arg != pad::ARGUMENT).nth(1) {
        pad::show(left.parse().expect("how far from the left"));
    } else {
        dardo_system::testing::on_this_mac("it takes the keys and the front for some seconds", ours::try_all);
    }
}

#[cfg(target_os = "macos")]
mod ours {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, channel};
    use std::thread;
    use std::time::{Duration, Instant};

    use dardo_hands::testing::real_runner;
    use dardo_hands::{Action, Brake, Layout, Order, Runner, Scope, Target};
    use dardo_lines::Button;
    use dardo_protocol::Mode;
    use dardo_system::testing::Closing;
    use dardo_system::{Attribute, Desk, Handle, Mac, Point, Rect};
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::{NSDate, NSRunLoop};

    /// For its window to show, or to hear of a key.
    const PATIENCE: Duration = Duration::from_secs(3);
    /// So long a menu still says what was so in front.
    const BEHIND: Duration = Duration::from_millis(1500);
    /// What is typed, and what is read of it. In many apps one letter runs something, so all of a text
    /// with one in it comes with a single key, and the pad takes the first.
    const TEXTS: [(&str, &str); 2] = [("12 + 30 =", "12 + 30 ="), ("see you at 4", "s")];

    pub fn try_all() {
        let main = MainThreadMarker::new().unwrap();
        // AppKit says nothing of the windows to a program that is no app.
        NSApplication::sharedApplication(main);
        let (layout, _following) = Layout::follow(main);
        // It hears which app is in front only while its main thread listens.
        let trying = thread::spawn(move || try_in(layout));
        while !trying.is_finished() {
            NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
        }
        if let Err(why) = trying.join() {
            std::panic::resume_unwind(why);
        }
        println!("all of it works");
    }

    fn try_in(layout: Layout) {
        let desk: Arc<dyn Desk> = Arc::new(Mac);
        let (front, pointer) = (desk.front().expect("some app"), desk.pointer());
        let mut world = World::open(desk.clone(), layout);
        let mut wrong = vec![];
        world.click(world.pad());
        wrong.extend(world.reads("in front", Mode::Drive));
        wrong.extend(world.runs("in front", Mode::Drive, ["cmd", "s"], Ok("saved")));
        world.writes();
        world.click(world.pad());
        world.click(middle_of(&world.window(&world.other.0)));
        let other = world.other.0.0.id() as i32;
        let is_other = |world: &World| world.desk.front().is_some_and(|app| app.pid == other);
        world.until("the other one is in front", is_other);
        world.act(Action::Move(pointer), Mode::Drive).unwrap();
        thread::sleep(BEHIND);
        wrong.extend(world.reads("behind", Mode::Background));
        wrong.extend(world.runs("behind", Mode::Background, ["cmd", "n"], Ok("new")));
        wrong.extend(world.runs("behind", Mode::Background, ["cmd", "s"], Err("not_in_background")));
        desk.elements(front.pid).set("AXFrontmost", Attribute::Flag(true));
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    struct World {
        desk: Arc<dyn Desk>,
        program: Closing,
        says: Receiver<String>,
        /// The one that takes the front.
        other: (Closing, Receiver<String>),
        runner: Runner,
        brake: Brake,
    }

    impl World {
        fn open(desk: Arc<dyn Desk>, layout: Layout) -> World {
            let ((program, says), other) = (app("60"), app("460"));
            World {
                runner: real_runner(desk.clone(), layout),
                brake: Brake::default(),
                desk,
                program,
                says,
                other,
            }
        }

        /// All that it says until it has been silent for a moment.
        fn rest(&self) -> Vec<String> {
            let quiet = Duration::from_millis(500);
            std::iter::from_fn(|| self.says.recv_timeout(quiet).ok()).collect()
        }

        fn window(&self, of: &Closing) -> Handle {
            let windows = self.desk.elements(of.0.id() as i32).windows();
            windows.into_iter().next().expect("its window")
        }

        fn field(&self) -> Handle {
            let inside = self.window(&self.program).children().into_iter();
            let mut inside = inside.flat_map(|element| element.children().into_iter().chain([element]));
            let is_it = |element: &Handle| element.text("AXRole").as_deref() == Some("AXTextField");
            inside.find(is_it).expect("its field")
        }

        fn pad(&self) -> Point {
            middle_of(&self.window(&self.program))
        }

        fn act(&mut self, action: Action, mode: Mode) -> Result<(), String> {
            let pid = self.program.0.id() as i32;
            let app = (mode == Mode::Background).then(|| Target {
                name: "Pad".into(),
                shared: self.desk.process(pid),
            });
            let scope = Scope { mode, app, own: false };
            let order = Order::Act(action);
            let done = self.runner.run(&order, &scope, &self.brake.ticket());
            done.map(drop).map_err(|refused| refused.error.into_owned())
        }

        fn click(&mut self, at: Point) {
            let (button, count) = (Button::Left, 1);
            self.act(Action::Click { at, button, count }, Mode::Drive).unwrap();
            thread::sleep(Duration::from_millis(300));
        }

        /// As a calculator.
        fn reads(&mut self, place: &str, mode: Mode) -> Option<String> {
            TEXTS.into_iter().find_map(|(text, wanted)| {
                let start = Instant::now();
                let said = self.act(Action::Type(text.into()), mode);
                let took = start.elapsed();
                let read = self.rest().concat();
                println!("{place} it read {read:?} of {text:?}, {took:.1?}, and the line said {said:?}");
                (said.is_err() || read != wanted).then(|| format!("{place}: {read:?} of {text:?}"))
            })
        }

        fn runs(
            &mut self,
            place: &str,
            mode: Mode,
            keys: [&'static str; 2],
            wanted: Result<&str, &str>,
        ) -> Option<String> {
            let start = Instant::now();
            let said = self.act(Action::Press(keys.to_vec()), mode);
            let took = start.elapsed();
            let came = self.rest();
            println!("{place} {keys:?}: {came:?}, {took:.1?}, and the line said {said:?}");
            let is_right = match (wanted, &said) {
                (Ok(wanted), Ok(())) => came == [wanted],
                (Err(wanted), Err(why)) => came.is_empty() && why.starts_with(wanted),
                _ => false,
            };
            (!is_right).then(|| format!("{place}: {keys:?} did {came:?} and said {said:?}"))
        }

        /// A long text into its field.
        fn writes(&mut self) {
            let text = "The boat leaves at noon, and Ada brings the tickets. ".repeat(12);
            let field = self.field();
            let mut times = vec![];
            for _ in 0..8 {
                field.set("AXValue", Attribute::Text(String::new()));
                self.click(area_of(&field).center());
                let start = Instant::now();
                self.act(Action::Type(text.clone()), Mode::Drive).unwrap();
                let said = start.elapsed();
                self.until("the text is in the field", |_| field.value().as_deref() == Some(&*text));
                times.push((start.elapsed(), said));
            }
            times.sort();
            let (whole, said) = times[times.len() / 2];
            println!(
                "{} letters into a field: said after {said:.1?}, there after {whole:.1?}",
                text.len()
            );
        }

        fn until(&self, what: &str, is_so: impl Fn(&World) -> bool) {
            let start = Instant::now();
            while !is_so(self) {
                assert!(start.elapsed() < PATIENCE, "{what}");
                thread::sleep(Duration::from_millis(2));
            }
        }
    }

    /// This program as an app, so far from the left, once it is there.
    fn app(left: &str) -> (Closing, Receiver<String>) {
        let mut program = Command::new(std::env::current_exe().unwrap());
        let program = program.args([crate::pad::ARGUMENT, left]).stdout(Stdio::piped());
        let mut program = Closing(program.spawn().unwrap());
        let lines = BufReader::new(program.0.stdout.take().unwrap()).lines();
        let (told, says) = channel();
        thread::spawn(move || lines.map_while(Result::ok).try_for_each(|line| told.send(line)));
        assert_eq!(says.recv_timeout(PATIENCE).as_deref(), Ok("there"));
        (program, says)
    }

    /// Below its field.
    fn middle_of(window: &Handle) -> Point {
        let Rect { x, y, w, h } = area_of(window);
        Point::new(x + w * 0.5, y + h * 0.75)
    }

    fn area_of(element: &Handle) -> Rect {
        let facts = element.facts().expect("it is there");
        facts.area.expect("it shows")
    }
}

/// A window with a field over a pad that reads the keys.
#[cfg(target_os = "macos")]
mod pad {
    use std::io::Write;
    use std::time::Duration;

    use dardo_system::testing::{app_behind, later};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Sel};
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSEvent, NSMenu, NSMenuItem, NSTextField,
        NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};

    pub const ARGUMENT: &str = "--pad";

    /// So long after its start it can have a place in the Dock and stay behind.
    const STARTED: Duration = Duration::from_millis(800);

    define_class!(
        // SAFETY: a view may have subclasses, and this one is not dropped in a way of its own.
        #[unsafe(super(NSView))]
        #[thread_kind = MainThreadOnly]
        struct Pad;

        impl Pad {
            #[unsafe(method(acceptsFirstResponder))]
            fn accepts_first_responder(&self) -> bool {
                true
            }

            /// Of more than one letter it takes the first.
            #[unsafe(method(keyDown:))]
            fn key_down(&self, event: &NSEvent) {
                let typed = event.characters().map(|typed| typed.to_string());
                say(&typed.unwrap_or_default().chars().take(1).collect::<String>());
            }

            #[unsafe(method(savePad:))]
            fn save(&self, _sender: Option<&AnyObject>) {
                say("saved");
            }

            #[unsafe(method(newPad:))]
            fn begin(&self, _sender: Option<&AnyObject>) {
                say("new");
            }
        }
    );

    /// `left`: how far its window is from there.
    pub fn show(left: f64) {
        let main = MainThreadMarker::new().unwrap();
        let app = app_behind(main);
        let pad = Pad::alloc(main).set_ivars(());
        // SAFETY: a view is made with its frame.
        let pad: Retained<Pad> = unsafe { msg_send![super(pad), initWithFrame: NSRect::ZERO] };
        // SAFETY: every view takes these. It says what it is, as the Calculator does, and no text.
        unsafe {
            let _: () = msg_send![&pad, setAccessibilityElement: true];
            let _: () = msg_send![&pad, setAccessibilityRole: ns_string!("AXGroup")];
        }
        let _window = window(&pad, left, main);
        app.setMainMenu(Some(&menus(&pad, main)));
        later(main, STARTED, move || {
            NSApplication::sharedApplication(main).setActivationPolicy(NSApplicationActivationPolicy::Regular);
            later(main, STARTED, || say("there"));
        });
        app.run();
    }

    fn window(pad: &Pad, left: f64, main: MainThreadMarker) -> Retained<NSWindow> {
        // SAFETY: an ordinary window, released once by `Retained`.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main),
                NSRect::new(NSPoint::new(left, 120.0), NSSize::new(360.0, 220.0)),
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(ns_string!("Pad"));
        let field = NSTextField::textFieldWithString(ns_string!(""), main);
        field.setFrame(NSRect::new(NSPoint::new(20.0, 170.0), NSSize::new(320.0, 24.0)));
        pad.addSubview(&field);
        window.setContentView(Some(pad));
        window.makeFirstResponder(Some(pad));
        window.orderFrontRegardless();
        window
    }

    /// "Save…" is for whoever has the keys, as in most apps, and "New" for the pad.
    fn menus(pad: &Pad, main: MainThreadMarker) -> Retained<NSMenu> {
        let item = |title: &str, action: Option<Sel>, key: &str| {
            // SAFETY: the pad has both actions.
            unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(main),
                    &NSString::from_str(title),
                    action,
                    &NSString::from_str(key),
                )
            }
        };
        let (save, new) = (
            item("Save…", Some(sel!(savePad:)), "s"),
            item("New", Some(sel!(newPad:)), "n"),
        );
        // SAFETY: the pad lives as long as the app.
        unsafe { new.setTarget(Some(pad)) };
        let bar = NSMenu::new(main);
        for (title, items) in [("Pad", vec![]), ("File", vec![save, new])] {
            let menu = NSMenu::initWithTitle(NSMenu::alloc(main), &NSString::from_str(title));
            items.iter().for_each(|item| menu.addItem(item));
            let top = item(title, None, "");
            top.setSubmenu(Some(&menu));
            bar.addItem(&top);
        }
        bar
    }

    fn say(line: &str) {
        println!("{line}");
        let _ = std::io::stdout().flush();
    }
}

//! What is typed after an `open` reaches what was opened, or nobody: with four small apps
//! of its own, of which one only starts another one, and one never shows. It says how
//! long each line takes. For some seconds it has the front and the keys.
//!
//! `DARDO_MAC=1 cargo test -p dardo-hands --test late`
//!
//! It needs the permissions of the app, for the terminal that runs it.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    match small::kind() {
        Some(kind) => small::run(&kind),
        None => dardo_system::testing::on_this_mac("it takes the front and the keys for some seconds", ours::try_all),
    }
}

#[cfg(target_os = "macos")]
mod ours {
    use std::fs;
    use std::path::Path;
    use std::process::Command;
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};

    use dardo_hands::testing::real_runner;
    use dardo_hands::{Action, Brake, Done, Layout, Order, Refusal, Runner, Scope};
    use dardo_protocol::Mode;
    use dardo_system::{Attribute, Desk, Mac};
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSRunningApplication};
    use objc2_foundation::{NSDate, NSRunLoop, NSString};

    use super::small::{FRONT, HIDES, KINDS, SECOND, STARTS, bundle};

    /// For a text to be in a field.
    const PATIENCE: Duration = Duration::from_secs(3);

    pub fn try_all() {
        let main = MainThreadMarker::new().unwrap();
        let home = tempfile::tempdir().unwrap();
        for kind in KINDS {
            make(&home.path().join("Applications"), kind);
        }
        // SAFETY: no other thread runs yet. Apps are found by their names in there.
        unsafe { std::env::set_var("HOME", home.path()) };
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

    /// An app that is this program.
    fn make(apps: &Path, kind: &str) {
        let inside = apps.join(format!("{kind}.app/Contents"));
        fs::create_dir_all(inside.join("MacOS")).unwrap();
        fs::copy(std::env::current_exe().unwrap(), inside.join("MacOS").join(kind)).unwrap();
        let keys = [
            ("CFBundleIdentifier", bundle(kind)),
            ("CFBundleName", kind.into()),
            ("CFBundleExecutable", kind.into()),
            ("CFBundlePackageType", "APPL".into()),
        ];
        let keys = keys.map(|(key, value)| format!("<key>{key}</key><string>{value}</string>"));
        let list = format!(
            "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>{}</dict></plist>",
            keys.concat()
        );
        fs::write(inside.join("Info.plist"), list).unwrap();
        let mut signs = Command::new("/usr/bin/codesign");
        let signed = signs.args(["--force", "--sign", "-"]).arg(inside.parent().unwrap());
        assert!(signed.status().unwrap().success());
    }

    fn try_in(layout: Layout) {
        let desk: Arc<dyn Desk> = Arc::new(Mac);
        let before = desk.front().expect("some app");
        let mut world = World {
            runner: real_runner(desk.clone(), layout),
            brake: Brake::default(),
            desk: desk.clone(),
            wrong: vec![],
        };
        world.opens(FRONT);
        world.writes("a", FRONT);
        // The other one takes longer than this one is there.
        world.opens(STARTS);
        world.writes_nowhere("c");
        world.opens(SECOND);
        world.writes("d", SECOND);
        // Those that are there cost nobody any time.
        for _ in 0..3 {
            world.opens(FRONT);
            world.writes("e", FRONT);
            world.opens(SECOND);
            world.writes("f", SECOND);
        }
        world.opens(FRONT);
        world.opens(HIDES);
        world.writes_nowhere("g");
        desk.elements(before.pid).set("AXFrontmost", Attribute::Flag(true));
        assert!(world.wrong.is_empty(), "{:#?}", world.wrong);
    }

    struct World {
        desk: Arc<dyn Desk>,
        runner: Runner,
        brake: Brake,
        wrong: Vec<String>,
    }

    /// They quit, whatever happens.
    impl Drop for World {
        fn drop(&mut self) {
            for kind in KINDS {
                let bundle = NSString::from_str(&bundle(kind));
                for app in NSRunningApplication::runningApplicationsWithBundleIdentifier(&bundle) {
                    app.forceTerminate();
                }
            }
        }
    }

    impl World {
        fn runs(&mut self, order: &Order, what: &str) -> Result<Done, Refusal> {
            let scope = Scope {
                mode: Mode::Drive,
                app: None,
                own: false,
            };
            let start = Instant::now();
            let done = self.runner.run(order, &scope, &self.brake.ticket());
            let how = done.as_ref().map_or_else(|why| &*why.error, |_| "done");
            println!("{:>8.2?}  {what}: {how}", start.elapsed());
            done
        }

        fn opens(&mut self, kind: &str) {
            let done = self.runs(&Order::Open(kind.into()), &format!("open {kind}"));
            assert!(done.is_ok(), "{done:?}");
        }

        fn types(&mut self, text: &str) -> Result<Done, Refusal> {
            let order = Order::Act(Action::Type(text.into()));
            self.runs(&order, &format!("type {text}"))
        }

        fn writes(&mut self, text: &str, kind: &str) {
            let done = self.types(text);
            assert!(done.is_ok(), "{done:?}");
            let since = Instant::now();
            while !self.text_of(kind).contains(text) && since.elapsed() < PATIENCE {
                thread::sleep(Duration::from_millis(10));
            }
            let is_there = self.text_of(kind).contains(text);
            self.is_so(is_there, &format!("{kind} did not get {text}"));
        }

        fn writes_nowhere(&mut self, text: &str) {
            let done = self.types(text);
            thread::sleep(PATIENCE / 6);
            let got = self.text_of(FRONT).contains(text);
            self.is_so(!got, &format!("{FRONT} got {text}, which was for another app"));
            let is_refused = done.is_err_and(|why| why.error.contains("is not in front"));
            self.is_so(is_refused, &format!("nobody heard that {text} was typed nowhere"));
        }

        fn is_so(&mut self, is_so: bool, else_wrong: &str) {
            if !is_so {
                self.wrong.push(else_wrong.into());
            }
        }

        fn pid(&self, kind: &str) -> Option<i32> {
            self.desk.app(kind).map(|app| app.pid)
        }

        /// What its field holds.
        fn text_of(&self, kind: &str) -> String {
            let windows = self.pid(kind).map(|app| self.desk.elements(app).windows());
            let mut fields = windows
                .into_iter()
                .flatten()
                .flat_map(|window| window.children())
                .filter(|element| element.text("AXRole").as_deref() == Some("AXTextField"));
            fields.next().and_then(|field| field.value()).unwrap_or_default()
        }
    }
}

/// The small apps: a window with a field in it, for two of them.
#[cfg(target_os = "macos")]
mod small {
    use std::path::PathBuf;
    use std::process::Command;
    use std::thread;
    use std::time::Duration;

    use dardo_system::testing::later;
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSTextField, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};

    pub const FRONT: &str = "Ada Front";
    pub const STARTS: &str = "Ada Starts";
    pub const SECOND: &str = "Ada Second";
    pub const HIDES: &str = "Ada Hides";
    pub const KINDS: [&str; 4] = [FRONT, STARTS, SECOND, HIDES];

    /// Until the second one is there. The first one ends sooner.
    const STARTS_FOR: Duration = Duration::from_secs(3);

    pub fn bundle(kind: &str) -> String {
        format!("org.example.{}", kind.to_lowercase().replace(' ', "-"))
    }

    /// `None`: it is the test itself.
    pub fn kind() -> Option<String> {
        let name = program().file_name()?.to_str()?.to_owned();
        KINDS.contains(&name.as_str()).then_some(name)
    }

    fn program() -> PathBuf {
        std::env::current_exe().unwrap_or_default()
    }

    pub fn run(kind: &str) {
        if kind == SECOND {
            thread::sleep(STARTS_FOR);
        }
        let main = MainThreadMarker::new().unwrap();
        let app = NSApplication::sharedApplication(main);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        let _window = (![STARTS, HIDES].contains(&kind)).then(|| window(kind, main));
        if kind == STARTS {
            let apps = program().ancestors().nth(4).unwrap().join(format!("{SECOND}.app"));
            thread::spawn(move || Command::new("/usr/bin/open").arg(apps).status());
            later(main, STARTS_FOR / 6, || std::process::exit(0));
        }
        if kind == HIDES {
            later(main, Duration::ZERO, move || {
                NSApplication::sharedApplication(main).hide(None);
            });
        }
        app.run();
    }

    fn window(kind: &str, main: MainThreadMarker) -> Retained<NSWindow> {
        // SAFETY: an ordinary window, released once by `Retained`.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main),
                NSRect::new(NSPoint::new(200.0, 200.0), NSSize::new(320.0, 120.0)),
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(&NSString::from_str(kind));
        let field = NSTextField::textFieldWithString(ns_string!(""), main);
        field.setFrame(NSRect::new(NSPoint::new(20.0, 40.0), NSSize::new(280.0, 24.0)));
        window.contentView().unwrap().addSubview(&field);
        window.makeKeyAndOrderFront(None);
        window.makeFirstResponder(Some(&field));
        window
    }
}

//! Pages of System Settings, opened by their names on this Mac, behind
//! everything else. It changes nothing in them and closes them again.
//!
//! `DARDO_MAC=1 cargo test -p dardo-hands --test settings`
//!
//! It needs the permissions of the app, for the terminal that runs it.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    dardo_system::testing::on_this_mac("it opens System Settings for a moment", settings::try_all);
}

#[cfg(target_os = "macos")]
mod settings {
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};

    use dardo_hands::testing::real_runner;
    use dardo_hands::{Brake, Layout, Order, Scope};
    use dardo_protocol::Mode;
    use dardo_system::{Desk, Mac, Process};
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::ns_string;

    const SETTINGS: &str = "com.apple.systempreferences";

    /// Quit again, whatever happens.
    struct Settings;

    impl Drop for Settings {
        fn drop(&mut self) {
            quit();
        }
    }

    fn quit() {
        // The list of the desk changes only while the main thread waits for
        // events, and here it never does.
        let running = NSRunningApplication::runningApplicationsWithBundleIdentifier(ns_string!(SETTINGS));
        for app in running {
            let settings = Process::of(app.processIdentifier());
            app.terminate();
            // They hear of it only while whoever asks is still there. A Mac with a lot to do needs its time for it, and
            // with an error over their window they do not quit at all.
            let start = Instant::now();
            let mut is_forced = false;
            while settings.is_some_and(Process::is_running) {
                if start.elapsed() > Duration::from_secs(60) {
                    println!("System Settings are still open");
                    break;
                }
                if !is_forced && start.elapsed() > Duration::from_secs(8) {
                    is_forced = app.forceTerminate();
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    }

    /// What they call their windows for a second, each name once in a row: a page may turn back.
    fn titles(desk: &dyn Desk) -> Vec<String> {
        let mut all = vec![];
        for _ in 0..100 {
            for settings in &NSRunningApplication::runningApplicationsWithBundleIdentifier(ns_string!(SETTINGS)) {
                let windows = desk.elements(settings.processIdentifier()).windows();
                all.extend(windows.iter().filter_map(|window| window.text("AXTitle")));
            }
            all.dedup();
            thread::sleep(Duration::from_millis(10));
        }
        all
    }

    pub fn try_all() {
        let desk: Arc<dyn Desk> = Arc::new(Mac);
        assert_eq!(desk.app(SETTINGS), None, "somebody uses them");
        let settings = Settings;
        let (layout, _following) = Layout::follow(MainThreadMarker::new().unwrap());
        let mut runner = real_runner(desk.clone(), layout);
        let in_front = desk.front();
        let scope = Scope {
            mode: Mode::Background,
            app: None,
            own: false,
        };
        let mut open = |page: &str, title: &str| {
            let start = Instant::now();
            let order = Order::Open(page.into());
            let done = runner.run(&order, &scope, &Brake::default().ticket());
            // It goes on as soon as the page is there. If the window never says so, it goes on after a second or five.
            let mut seen = done
                .as_ref()
                .is_ok_and(|done| done.at.elapsed() < Duration::from_millis(900));
            println!("{:>8.2?}  {page}", start.elapsed());
            if !seen {
                let names = titles(&*desk);
                println!("          not seen: {done:?}, and then {names:?}");
                // Where macOS took long to answer, the page was there before the first look.
                seen = done.is_ok() && names.last().is_some_and(|name| name == title);
            }
            match done {
                Ok(_) if seen => Ok(()),
                Ok(_) => Err("it went on without it".into()),
                Err(refused) => Err(refused.error),
            }
        };
        // The first one starts the app. The names in between are those of the
        // sidebar, of a page inside of another one, and in another language, and
        // then those inside of the one for privacy. Beside each, the title of its window on a Mac in English.
        let pages = [
            ("Bluetooth settings", "Bluetooth"),
            ("Battery", "Battery"),
            ("About settings", "About"),
            ("Ajustes de Pantallas", "Displays"),
            ("Screen Recording settings", "Screen & System Audio Recording"),
            ("Ajustes de Cámara", "Camera"),
            ("Full Disk Access settings", "Full Disk Access"),
            ("Input Monitoring settings", "Input Monitoring"),
            ("Privacy > Accessibility settings", "Accessibility"),
            ("Ajustes de Localización", "Location Services"),
            ("Ajustes de Privacidad y seguridad > Accesibilidad", "Accessibility"),
        ];
        // Each page is a program of its own. A Mac with a lot to do may need longer for one than the app waits, and on
        // those of GitHub one crashes now and then: the settings say so over their window, and no link does anything
        // until somebody has read that. Then they begin anew.
        for (page, title) in pages {
            let is_there = (0..3).any(|_| {
                let is_there = open(page, title).is_ok();
                if !is_there {
                    quit();
                }
                is_there
            });
            assert!(is_there, "the window does not say that it shows {page}");
        }
        // This one crashes there nearly each time, some days before its name is there. Then it has to say that it is not.
        let last = open("Login Items settings", "Login Items & Extensions").err();
        assert!(last.as_ref().is_none_or(|why| why == "open_not_found"), "{last:?}");
        assert_eq!(desk.front(), in_front, "they stayed behind");
        drop(settings);
        println!("all of it works");
    }
}

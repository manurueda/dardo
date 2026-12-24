//! What a line opens, on a desktop that is none.

use super::super::opening::{SHOWS_WITHIN, STARTS_WITHIN};
use super::*;
use crate::fakes::{FAKE_TERMINAL, FakeDesk};
use crate::places::Place;

impl World {
    fn desk<T>(&self, change: impl FnOnce(&mut FakeDesk) -> T) -> T {
        change(&mut self.fakes.desk.borrow_mut())
    }

    /// What the brain is told of the line, once so much time went by.
    fn after(&mut self, time: Duration) -> Vec<Value> {
        let until = self.client.link.now() + time;
        while self.client.link.now() < until {
            self.client.pump(Duration::from_secs(1)).unwrap();
        }
        self.client.pump(Duration::ZERO).unwrap();
        let told = self.brain.told("computer.command.results");
        told.iter()
            .flat_map(|news| news["results"].as_array().unwrap().clone())
            .collect()
    }

    fn started(&self) -> Vec<String> {
        let name = |place: &Place| match place {
            Place::App(app) | Place::Page(app) => app.start.clone(),
            Place::Link(link) => link.clone(),
            Place::Folder(path) => path.to_string_lossy().into_owned(),
        };
        self.desk(|desk| desk.started.iter().map(name).collect())
    }
}

/// Where what starts takes its time.
fn drive() -> World {
    let world = world(Mode::Drive, None).at_work();
    world.desk(|desk| desk.comes_up = false);
    world
}

#[test]
fn an_app_is_open_once_it_is_in_front() {
    let mut world = drive();
    // The keys would go to whatever is in front until then.
    assert_eq!(world.does(&["open \"mail\"", "press a"]), [""; 0]);
    assert_eq!(world.started(), ["mail"]);
    assert!(world.after(Duration::from_secs(3)).is_empty() && world.posted().is_empty());
    world.desk(|desk| {
        desk.shows(7, "mail-client", "Inbox");
        desk.windows.as_mut().unwrap().front = Some(7);
    });
    let done = world.after(LOOK_AGAIN);
    assert_eq!((&done[0]["ok"], &done[1]["ok"]), (&json!(true), &json!(true)));
    assert_eq!(done[0]["observed"], json!({"opened_app": "Mail"}));
    assert_eq!(done[1].get("observed"), None);
    assert!(!world.posted().is_empty());
    assert_eq!(world.client.words(), ["open \"mail\"", "press a"]);
}

#[test]
fn one_that_runs_already_is_only_brought_to_the_front() {
    for (program, title) in [("notes", "Groceries"), ("editor", "Groceries - Notes"), ("x", "Notes")] {
        let mut world = drive();
        world.desk(|desk| desk.shows(7, program, title));
        world.desk(|desk| desk.shows(8, "browser", "Notes and more"));
        assert_eq!(world.does(&["open \"Notes\""]), [""; 0]);
        assert_eq!(world.after(Duration::ZERO)[0]["ok"], true, "{program}");
        assert!(world.started().is_empty());
        assert_eq!(world.desk(|desk| desk.brought.clone()), [7]);
    }
}

/// Then no picture changes, and the brain does not wait for that.
#[test]
fn the_brain_hears_that_it_was_open_already() {
    let mut world = drive();
    world.desk(|desk| {
        desk.shows(7, "notes", "Groceries");
        desk.windows.as_mut().unwrap().front = Some(7);
    });
    world.does(&["open \"Notes\""]);
    let done = world.after(Duration::ZERO);
    assert_eq!(done[0]["observed"], json!({"opened_app": "Notes", "was_open": true}));
}

/// Before it begins with that, while a model reads the rest of a request.
#[test]
fn the_brain_learns_which_app_a_name_would_open() {
    let mut world = drive();
    for (name, title) in [("notes", Some("Notes")), ("Sound settings", None), ("Chrome", None)] {
        world.brain.say("ax.query", json!({"query_id": name, "opens": name}));
        world.client.pump(Duration::ZERO).unwrap();
        let told = world.brain.told("ax.result");
        assert_eq!(told[0]["query_id"], name);
        let found = told[0]["elements"].as_array().unwrap();
        let titles: Vec<&str> = found.iter().map(|app| app["title"].as_str().unwrap()).collect();
        assert_eq!(titles, Vec::from_iter(title));
    }
    assert!(world.started().is_empty());
}

/// Systems do so with what a program in the background starts.
#[test]
fn a_window_that_comes_up_behind_the_others_is_brought_to_the_front_once() {
    let mut world = drive();
    world.does(&["open \"Notes\""]);
    world.desk(|desk| {
        desk.stuck.push(7);
        desk.shows(7, "splash", "");
    });
    assert!(world.after(Duration::from_secs(2)).is_empty());
    assert_eq!(world.desk(|desk| desk.brought.clone()), [7]);
    world.desk(|desk| desk.windows.as_mut().unwrap().front = Some(7));
    assert_eq!(world.after(LOOK_AGAIN)[0]["ok"], true);
}

#[test]
fn an_app_that_does_not_come_up_did_not_open() {
    let mut world = drive();
    world.does(&["open \"Notes\""]);
    assert!(world.after(STARTS_WITHIN - Duration::from_millis(200)).is_empty());
    assert_eq!(world.after(Duration::from_millis(300))[0]["error"], "open_timeout");
    assert_eq!(
        world.client.words(),
        ["“open 'Notes'” did not run: it takes too long to open"]
    );
}

#[test]
fn what_the_system_says_against_it_is_passed_on() {
    let mut world = drive();
    world.desk(|desk| desk.refuses = Some("access is denied".into()));
    assert_eq!(world.does(&["open \"Notes\""]), ["open_failed: access is denied"]);

    let mut world = drive();
    world.does(&["open \"Notes\""]);
    world.desk(|desk| desk.trouble = Some("it ended with 127".into()));
    assert_eq!(world.after(LOOK_AGAIN)[0]["error"], "open_failed: it ended with 127");
}

/// The browser can have been in front already, with the same page.
#[test]
fn a_link_a_folder_and_a_page_of_the_settings_are_open_when_the_system_took_them() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().to_string_lossy().into_owned();
    for (name, start) in [
        ("https://example.com", "https://example.com"),
        (&*path, &*path),
        ("Sound settings", "sound"),
    ] {
        let mut world = drive();
        assert_eq!(world.does(&[&format!("open {}", dardo_lines::quote(name))]), [""; 0]);
        assert_eq!(world.started(), [start]);
        assert!(world.after(Duration::from_secs(1)).is_empty(), "{name}");
        let done = world.after(SHOWS_WITHIN);
        assert_eq!(
            (&done[0]["ok"], done[0].get("observed")),
            (&json!(true), None),
            "{name}"
        );
    }
    // The settings say by their window what they are called.
    let mut world = drive();
    world.does(&["open \"Sound settings\""]);
    world.desk(|desk| {
        desk.shows(7, "control", "Ajustes");
        desk.windows.as_mut().unwrap().front = Some(7);
    });
    assert_eq!(world.after(LOOK_AGAIN)[0]["observed"], json!({"opened_app": "Ajustes"}));
    // Another title in the same window tells it sooner.
    let mut world = drive();
    world.does(&["open \"https://example.com\""]);
    world.desk(|desk| desk.shows(FAKE_TERMINAL, "terminal", "Example"));
    assert_eq!(world.after(LOOK_AGAIN)[0]["ok"], true);
}

/// As on Wayland.
#[test]
fn where_the_system_tells_no_windows_the_picture_does() {
    let silent = || {
        let world = drive();
        world.desk(|desk| desk.windows = None);
        world
    };
    let mut world = silent();
    world.does(&["open \"Notes\""]);
    assert!(world.after(Duration::from_secs(2)).is_empty());
    world.fakes.screen.borrow_mut().rgb.fill(9);
    assert_eq!(world.after(Duration::from_secs(1))[0]["ok"], true);

    let mut world = silent();
    world.does(&["open \"Notes\""]);
    assert_eq!(world.after(STARTS_WITHIN)[0]["error"], "open_timeout");
}

#[test]
fn a_name_that_is_not_there_comes_with_the_nearest() {
    let mut world = drive();
    let near = "open_not_found: but this computer has \"Google Chrome\"";
    assert_eq!(world.does(&["open \"Chrome\""]), [near]);
    assert_eq!(world.does(&["open \"Photos\""]), ["open_not_found"]);
    assert!(world.started().is_empty());
}

#[test]
fn a_dry_run_finds_it_and_opens_nothing() {
    let mut world = world(Mode::DryRun, None).at_work();
    assert_eq!(
        world.does(&["open \"Notes\"", "open \"Photos\""]),
        ["ok", "open_not_found"]
    );
    assert!(world.started().is_empty());
}

#[test]
fn only_the_app_it_is_about_may_be_opened() {
    for mode in [Mode::Background, Mode::Drive] {
        let mut world = world(mode, Some("notes")).at_work();
        for other in ["Mail", "Photos", "Chrome", "https://example.com", "Sound settings"] {
            let line = format!("open \"{other}\"");
            assert_eq!(world.does(&[&line]), ["off_target_app"], "{other}");
        }
        assert!(world.started().is_empty());
        // In the background it stays there.
        world.desk(|desk| desk.shows(7, "notes", "Groceries"));
        world.does(&["open \"Notes\""]);
        let brought = world.desk(|desk| desk.brought.clone());
        assert_eq!(brought, if mode == Mode::Drive { vec![7] } else { vec![] });
    }
    // By the name of its program, which no list of apps has.
    let mut world = world(Mode::Drive, Some("notepad")).at_work();
    assert_eq!(world.does(&["open \"Notepad.exe\""]), ["ok"]);
}

#[test]
fn escape_twice_stops_what_opens() {
    let mut world = drive();
    world.does(&["open \"Notes\"", "press a"]);
    world.escape_twice();
    let done = world.after(Duration::ZERO);
    let why = "bad_command: interrupted by the user";
    assert_eq!((&done[0]["error"], &done[1]["error"]), (&json!(why), &json!(why)));
    world.desk(|desk| desk.windows.as_mut().unwrap().front = None);
    assert!(world.after(STARTS_WITHIN).is_empty());
}

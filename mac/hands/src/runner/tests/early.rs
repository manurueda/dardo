//! What is asked before a line that begins while the user still talks.

use std::fs;
use std::sync::mpsc::{RecvTimeoutError, channel};

use super::*;
use crate::runner::early::QUIET;
use crate::touched::{Did, Listening};

impl World {
    /// Somebody hears the user, who did this so long ago and nothing since. The answer: when that was.
    fn heard(&self, did: Did, ago: Duration) -> (Listening, Instant) {
        let at = Instant::now().checked_sub(ago).unwrap();
        self.runner.touched.note(did, at);
        (self.runner.touched.listening(), at)
    }

    fn is_busy(&self) -> bool {
        self.runner.hands_are_busy(&self.brake.ticket())
    }
}

#[test]
fn hands_that_are_quiet_are_not_busy_and_nobody_waits() {
    let (world, start) = (world(), Instant::now());
    let _listening = world.runner.touched.listening();
    assert!(!world.is_busy(), "they have pressed nothing at all");
    let _heard = world.heard(Did::Key, QUIET);
    assert!(!world.is_busy());
    assert!(start.elapsed() < QUIET);
}

#[test]
fn after_a_key_it_waits_until_they_are_quiet_and_no_longer() {
    let world = world();
    let (_listening, pressed) = world.heard(Did::Key, QUIET - 5 * LOOK);
    assert!(!world.is_busy());
    let quiet = pressed.elapsed();
    assert!(quiet >= QUIET && quiet < 2 * QUIET, "{quiet:?}");
}

/// The next key makes it sure: from then on it takes them longer to be quiet than anybody waits.
#[test]
fn whoever_types_on_and_on_is_busy_within_the_time_that_it_waits() {
    let world = world();
    let _heard = world.heard(Did::Key, Duration::ZERO);
    let (goes_on, stops) = channel::<()>();
    let touched = world.runner.touched.clone();
    let typing = thread::spawn(move || {
        while stops.recv_timeout(LOOK) == Err(RecvTimeoutError::Timeout) {
            touched.note(Did::Key, Instant::now());
        }
    });
    let start = Instant::now();
    assert!(world.is_busy());
    assert!(start.elapsed() <= QUIET);
    drop(goes_on);
    typing.join().unwrap();
}

#[test]
fn whoever_holds_a_button_is_busy_for_as_long_as_it_is_down() {
    let (world, start) = (world(), Instant::now());
    let _pressed = world.heard(Did::Press(Button::Left), 2 * QUIET);
    assert!(world.is_busy());
    let _let_go = world.heard(Did::LetGo(Button::Left), QUIET);
    assert!(!world.is_busy());
    assert!(start.elapsed() < QUIET, "nobody waits for it to go up");
}

#[test]
fn when_nobody_can_hear_their_hands_they_may_be_busy() {
    let (world, start) = (world(), Instant::now());
    assert!(world.is_busy(), "no tap is open");
    let _heard = world.heard(Did::Key, QUIET);
    assert!(!world.is_busy());
    world.desk.type_in_secret(true);
    assert!(world.is_busy(), "no tap hears what goes into a password field");
    assert!(start.elapsed() < QUIET);
}

#[test]
fn a_stop_ends_the_wait_for_their_hands() {
    let world = world();
    let (ticket, start) = (world.brake.ticket(), Instant::now());
    let _heard = world.heard(Did::Key, Duration::ZERO);
    let brake = world.brake.clone();
    let stopping = thread::spawn(move || {
        thread::sleep(2 * LOOK);
        brake.pull();
    });
    assert!(world.runner.hands_are_busy(&ticket));
    stopping.join().unwrap();
    let _quiet = world.heard(Did::Key, QUIET);
    assert!(world.runner.hands_are_busy(&ticket), "that line is over");
    assert!(start.elapsed() < QUIET);
}

#[test]
fn only_an_app_that_is_a_script_acts_by_itself() {
    let folder = tempfile::tempdir().unwrap();
    let app = |name: &str, program: &str| {
        let app = folder.path().join(name);
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(app.join("Contents/MacOS").join(program), "").unwrap();
        app
    };
    let (script, notes) = (app("Tidy up.app", "applet"), app("Notes.app", "Notes"));
    let world = world();
    let acts = |opening: &Opening| world.runner.acts_by_itself(opening);
    assert!(acts(&Opening::Place(Place::App(script.clone()))));
    for other in [
        Opening::Place(Place::App(notes)),
        // Whatever it looks like inside: these run nothing.
        Opening::Place(Place::Folder(script.clone())),
        Opening::Place(Place::File(script.clone())),
        Opening::Place(Place::Program(script.clone())),
        Opening::Place(Place::Page(page("Sound", "Sound"))),
        Opening::Place(Place::Itself(Part::Settings)),
        Opening::Link {
            url: "https://example.com".into(),
            with: Some(script),
        },
    ] {
        assert!(!acts(&other), "{other:?}");
    }
}

//! The window that it works in, after a question that the brain has the answer to by
//! itself: they said it.

use super::super::coming_back::{COMES_BACK, SHOWN};
use super::asking::{answers, brought, line, over_the_terminal, theirs};
use super::*;
use crate::fakes::FAKE_TERMINAL;

const STALE: &str = NotDone::StaleTarget.as_str();

/// It works in window 7 and asks about a click there. The terminal comes forward.
fn asked() -> World {
    let mut world = over_the_terminal(Mode::Drive);
    asks(&mut world, "c");
    assert_eq!(brought(&world), [FAKE_TERMINAL]);
    world
}

fn asks(world: &mut World, name: &str) {
    let question = json!({"confirm_id": name, "cmd_id": "0", "summary": "Send it?", "countdown_s": 60});
    world.brain.say("confirm.request", question);
    world.client.pump(Duration::ZERO).unwrap();
}

/// The brain has heard a yes, and sends the line in the same moment.
fn they_say_yes(world: &mut World) {
    world.brain.label(Label::Working);
    world.brain.ask_for(&["click 100 60"], 1);
    world.client.pump(Duration::ZERO).unwrap();
}

/// A window that takes its time.
fn is_slow(world: &World) {
    world.fakes.desk.borrow_mut().stuck.push(7);
}

fn is_in_front(world: &World, window: u64) {
    world.fakes.desk.borrow_mut().windows.as_mut().unwrap().front = Some(window);
}

/// The terminal would get the click.
#[test]
fn a_line_that_they_say_yes_to_waits_until_its_window_is_in_front_and_shown() {
    let mut world = asked();
    is_slow(&world);
    they_say_yes(&mut world);
    assert_eq!((line(&world), brought(&world)), (None, vec![7]));
    world.wait(COMES_BACK / 4);
    // Something else comes before it once more.
    for (window, time) in [(7, Duration::ZERO), (FAKE_TERMINAL, SHOWN), (7, Duration::ZERO)] {
        is_in_front(&world, window);
        world.wait(time);
    }
    assert!(world.posted().is_empty(), "it is not on the screen yet");
    assert!(world.brain.heard().is_empty(), "nor does the brain see the terminal");
    world.wait(SHOWN);
    assert_eq!(
        kinds(&world.brain.heard()),
        ["picture", ev::FRAME_META, "computer.command.results"]
    );
    assert_eq!(world.posted()[0], PlannedEvent::MouseMove { x: 100.5, y: 60.5 });
    // From here on both use the mouse again.
    world.user_does(UserEventKind::MouseDown, 5.0);
    world.client.pump(Duration::ZERO).unwrap();
    assert_eq!(kinds(&world.brain.heard()), ["computer.input.nack"]);
}

#[test]
fn a_click_of_theirs_meanwhile_does_not_stop_it() {
    let mut world = asked();
    is_slow(&world);
    they_say_yes(&mut world);
    world.user_does(UserEventKind::MouseDown, 5.0);
    is_in_front(&world, 7);
    world.wait(SHOWN);
    assert_eq!(world.results(), ["ok"]);
}

/// Nobody knows what is in front by then, and the line was written for something else.
#[test]
fn what_was_written_for_a_window_that_does_not_come_back_does_not_run() {
    let mut world = asked();
    is_slow(&world);
    they_say_yes(&mut world);
    world.wait(COMES_BACK);
    let heard = world.brain.heard();
    assert_eq!(kinds(&heard)[..2], ["picture", ev::FRAME_META], "it sees why");
    assert_eq!(outcomes(&[heard[2].1.clone()]), [STALE]);
    assert!(world.posted().is_empty());
    // One that is still on its way does not either, and what it writes about the new picture does.
    assert_eq!(world.does(&["press return"]), [STALE]);
    world.brain.ask_for(&["click 100 60"], 2);
    world.client.pump(Duration::ZERO).unwrap();
    assert_eq!(world.results(), ["ok"]);
}

/// The brain gets no picture as long as the question stands, so it cannot know.
#[test]
fn what_they_say_yes_to_is_what_they_were_asked_about() {
    let button = |title| {
        let mut button = node("button", title, [80, 40, 60, 40]);
        button.owner = None;
        vec![button]
    };
    let after = |changes: [usize; 2], before, now| {
        let mut world = over_the_terminal(Mode::Drive);
        *world.fakes.tree.borrow_mut() = before;
        let query = json!({"query_id": "q", "at": {"x": 100, "y": 60, "frame_seq": 1}});
        world.brain.say("ax.query", query);
        world.client.pump(Duration::ZERO).unwrap();
        asks(&mut world, "c");
        *world.fakes.tree.borrow_mut() = now;
        let [x, y] = changes;
        world.fakes.screen.borrow_mut().rgb[(y * 1280 + x) * 3] = 9;
        they_say_yes(&mut world);
        world.wait(SHOWN);
        world.results()
    };
    assert_eq!(after([300, 300], vec![], vec![]), ["ok"], "a clock somewhere else");
    assert_eq!(after([92, 52], vec![], vec![]), [STALE]);
    assert_eq!(after([92, 52], button("Send"), button("Delete")), [STALE]);
    // Else nobody could say yes to anything next to a video.
    assert_eq!(after([92, 52], button("Send"), button("Send")), ["ok"]);
}

/// Of a payment it asks what is there right before it pays.
#[test]
fn what_is_at_a_place_is_told_once_the_terminal_is_gone_from_there() {
    let mut world = asked();
    is_slow(&world);
    world.is_at(Label::Working);
    for (name, asks) in [
        ("at", json!({"x": 100, "y": 60, "frame_seq": 1})),
        ("focus", json!(true)),
    ] {
        world.brain.say("ax.query", json!({"query_id": name, name: asks}));
        world.client.pump(Duration::ZERO).unwrap();
    }
    let told = |world: &mut World| {
        let told = world.brain.told("ax.result");
        Vec::from_iter(told.iter().map(|told| told["query_id"].as_str().unwrap().to_owned()))
    };
    assert_eq!(
        told(&mut world),
        ["focus"],
        "it asks for that until the window has the keys again"
    );
    is_in_front(&world, 7);
    world.client.pump(Duration::ZERO).unwrap();
    assert_eq!(told(&mut world), ["at"]);
}

/// They said something else to it, or yes to the one before: the terminal is in front
/// already when the question comes.
#[test]
fn a_question_that_follows_one_knows_what_lies_behind_the_terminal() {
    for (name, comes_forward) in [("c", vec![]), ("d", vec![FAKE_TERMINAL])] {
        let mut world = asked();
        asks(&mut world, name);
        assert_eq!(brought(&world), comes_forward, "{name}");
        world.client.answer("yes").unwrap();
        assert_eq!(brought(&world), [7], "{name}");
        world.wait(SHOWN);
        assert_eq!(answers(&mut world), [true]);
    }
    // The window was still on its way.
    let mut world = asked();
    is_slow(&world);
    world.is_at(Label::Working);
    asks(&mut world, "d");
    assert_eq!(brought(&world), [7, FAKE_TERMINAL]);
    world.wait(COMES_BACK * 2);
    assert!(line(&world).is_some() && world.brain.heard().is_empty());
    they_say_yes(&mut world);
    assert_eq!(brought(&world), [7]);
    assert!(world.posted().is_empty());
}

/// They thought better of it, and their no is still on its way.
#[test]
fn what_they_typed_after_a_spoken_yes_counts() {
    let mut world = asked();
    is_slow(&world);
    world.client.answer("no").unwrap();
    they_say_yes(&mut world);
    is_in_front(&world, 7);
    world.wait(SHOWN);
    assert_eq!(world.results(), ["bad_command: stopped by the user"]);
    assert!(world.posted().is_empty());
    // To type yes as well changes nothing.
    let mut world = asked();
    is_slow(&world);
    world.client.answer("yes").unwrap();
    they_say_yes(&mut world);
    is_in_front(&world, 7);
    world.wait(SHOWN);
    assert_eq!(world.results(), ["ok"]);
}

/// They tick it, go back to the terminal and say that it is done.
#[test]
fn whoever_has_done_it_themselves_can_be_in_the_terminal_again() {
    let mut world = over_the_terminal(Mode::Drive);
    world.brain.say("confirm.request", theirs());
    world.client.pump(Duration::ZERO).unwrap();
    is_in_front(&world, FAKE_TERMINAL);
    is_slow(&world);
    they_say_yes(&mut world);
    assert_eq!(brought(&world), [7]);
    assert!(world.posted().is_empty());
    is_in_front(&world, 7);
    world.wait(SHOWN);
    assert!(!world.posted().is_empty());
}

/// Nobody can bring a window there, and the terminal did not come forward.
#[test]
fn on_wayland_a_spoken_yes_waits_for_nothing_but_a_new_picture() {
    let mut world = world(Mode::Drive, None).at_work();
    world.fakes.desk.borrow_mut().windows = None;
    asks(&mut world, "c");
    they_say_yes(&mut world);
    world.client.pump(Duration::ZERO).unwrap();
    assert_eq!(
        kinds(&world.brain.heard()),
        ["picture", ev::FRAME_META, "computer.command.results"]
    );
}

//! What waits for the user, on the clock of the test.

use super::super::asking::{ANNOUNCED, COMES_BACK, GO_BACK};
use super::*;
use crate::fakes::FAKE_TERMINAL;

/// One that waits for a yes, or one that is only announced.
fn asks(world: &mut World, by_itself: bool) {
    let what = if by_itself { "Send it" } else { "Send it?" };
    let question = json!({"confirm_id": "c", "summary": what, "countdown_s": 4, "by_itself": by_itself});
    world.brain.say("confirm.request", question);
    world.client.pump(Duration::ZERO).unwrap();
}

fn asked(mode: Mode, by_itself: bool) -> World {
    let mut world = world(mode, (mode == Mode::Background).then_some("Notes")).at_work();
    asks(&mut world, by_itself);
    world
}

/// The answers that the brain has got.
fn answers(world: &mut World) -> Vec<bool> {
    let replies = world.brain.told("confirm.reply");
    replies.iter().map(|reply| reply["approved"] == true).collect()
}

/// Lets so much time go by, a look every now and then as the program does.
fn wait(world: &mut World, time: Duration) {
    let until = world.client.link.now() + time;
    while world.client.link.now() < until {
        world.client.pump(Duration::from_millis(500)).unwrap();
    }
    world.client.pump(Duration::ZERO).unwrap();
}

fn line(world: &World) -> Option<String> {
    world.client.standing().map(|stands| stands.line)
}

#[test]
fn a_yes_and_a_no_are_typed_in_two_languages() {
    for (typed, approved) in [
        ("yes", true),
        ("y", true),
        ("OK, go on", true),
        ("Sí", true),
        ("s", true),
        ("si", true),
        ("vale", true),
        ("no", false),
        ("N", false),
        ("don't send it", false),
        ("espera", false),
    ] {
        for mode in [Mode::Background, Mode::Drive] {
            let mut world = asked(mode, false);
            assert_eq!(line(&world).unwrap(), "Send it? yes or no:");
            world.client.answer(typed).unwrap();
            assert_eq!(answers(&mut world), [approved], "{typed}");
            assert_eq!(line(&world), None);
            // It was the answer, and nothing answers twice.
            world.client.answer("yes").unwrap();
            assert!(answers(&mut world).is_empty());
        }
    }
}

#[test]
fn what_is_neither_is_asked_for_again() {
    let mut world = asked(Mode::Drive, false);
    for typed in ["", "what does it say?", "thanks"] {
        world.client.answer(typed).unwrap();
        assert!(answers(&mut world).is_empty(), "{typed}");
        assert_eq!(world.client.words(), ["Type yes or no."], "{typed}");
    }
    assert!(line(&world).is_some());
}

#[test]
fn nobody_who_says_nothing_has_said_yes() {
    let mut world = asked(Mode::Drive, false);
    wait(&mut world, Duration::from_secs(3));
    assert!(answers(&mut world).is_empty());
    wait(&mut world, Duration::from_secs(2));
    assert_eq!(answers(&mut world), [false]);
}

#[test]
fn what_is_only_announced_counts_down_and_goes_on() {
    let mut world = asked(Mode::Drive, true);
    let stands = |left: u64| format!("Send it in {left} s. Type no to stop it.");
    for left in (1..=ANNOUNCED.as_secs()).rev() {
        assert_eq!(line(&world), Some(stands(left)));
        assert!(answers(&mut world).is_empty());
        wait(&mut world, Duration::from_secs(1));
    }
    assert_eq!(answers(&mut world), [true]);
    assert_eq!(line(&world), None);
}

/// The brain stops it at whatever is no yes, and the agent reads what they want
/// instead.
#[test]
fn what_is_announced_stops_at_any_other_word() {
    let mut world = asked(Mode::Drive, true);
    world.client.answer("to Ana, not to Bob").unwrap();
    let heard = world.brain.heard();
    assert_eq!(kinds(&heard), ["input.text.append"]);
    assert_eq!(heard[0].1, json!({"text": "to Ana, not to Bob"}));
    assert_eq!(line(&world), None);
    wait(&mut world, ANNOUNCED);
    assert!(answers(&mut world).is_empty());
}

/// The terminal would read it as their answer.
#[test]
fn a_line_that_types_waits_until_the_question_is_over() {
    for (by_itself, typed) in [(false, "no"), (false, "yes"), (true, "yes")] {
        let mut world = asked(Mode::Drive, by_itself);
        assert_eq!(world.does(&["type \"yes\"", "press return"]), [""; 0]);
        wait(&mut world, Duration::from_secs(1));
        assert!(world.posted().is_empty() && world.results().is_empty());
        world.client.answer(typed).unwrap();
        world.client.pump(Duration::ZERO).unwrap();
        assert_eq!(world.results(), ["ok"; 2]);
        assert!(!world.posted().is_empty());
    }
}

#[test]
fn whoever_types_an_answer_does_not_take_over() {
    let mut world = world(Mode::Drive, None).at_work();
    assert_eq!(world.does(&["move 10 72", "hold mouse"]), ["ok"; 2]);
    asks(&mut world, false);
    let types = |world: &World| {
        world.user_does(UserEventKind::KeyDown { escape: false }, 5.0);
        world.user_does(UserEventKind::MouseDown, 5.1);
    };
    types(&world);
    world.client.pump(Duration::ZERO).unwrap();
    // The Return of their answer is seen only with the answer.
    types(&world);
    world.client.answer("yes").unwrap();
    world.client.pump(Duration::ZERO).unwrap();
    let heard = world.brain.heard();
    assert_eq!(kinds(&heard), ["confirm.reply"]);
    // From here on they do again.
    types(&world);
    world.client.pump(Duration::ZERO).unwrap();
    assert!(kinds(&world.brain.heard()).contains(&"computer.input.nack"));
}

#[test]
fn escape_twice_stops_what_waits_for_them() {
    for by_itself in [false, true] {
        let mut world = asked(Mode::Drive, by_itself);
        world.escape_twice();
        world.client.pump(Duration::ZERO).unwrap();
        let heard = world.brain.heard();
        assert_eq!(
            (kinds(&heard), &heard[0].1["scope"]),
            (vec!["computer.input.nack"], &json!("escape"))
        );
        assert_eq!(line(&world), None);
        // One that was on its way asks nobody any more.
        asks(&mut world, by_itself);
        assert_eq!(line(&world), None);
        wait(&mut world, ANNOUNCED);
        assert!(answers(&mut world).is_empty());
    }
}

#[test]
fn it_is_gone_when_the_brain_goes_on_without_an_answer() {
    for label in [Label::Working, Label::Listening] {
        let mut world = asked(Mode::Drive, false);
        world.brain.label(Label::Asking);
        world.client.pump(Duration::ZERO).unwrap();
        assert!(line(&world).is_some());
        world.brain.label(label);
        world.client.pump(Duration::ZERO).unwrap();
        assert_eq!(line(&world), None);
    }
}

#[test]
fn they_are_asked_in_the_language_that_they_write() {
    let mut world = world(Mode::Drive, None).at_work();
    world.client.ask("Envíaselo a Ana").unwrap();
    world.brain.heard();
    for (by_itself, stands) in [
        (false, "Send it? sí o no:"),
        (true, "Send it en 5 s. Escribe no para pararlo."),
    ] {
        asks(&mut world, by_itself);
        assert_eq!(line(&world).unwrap(), stands);
    }
    asks(&mut world, false);
    world.client.answer("¿qué?").unwrap();
    assert_eq!(world.client.words(), ["Escribe sí o no."]);
}

#[test]
fn where_nobody_is_the_answer_is_no() {
    let mut world = world(Mode::Background, Some("Notes")).at_work();
    world.client.terms.answers = false;
    asks(&mut world, false);
    assert_eq!(answers(&mut world), [false]);
    assert_eq!(line(&world), None);
    let words = world.client.words().concat();
    assert_eq!(
        words,
        "not done without your yes, and nobody is here to give it: Send it?"
    );
}

/// It works in the window of an app, over the terminal that they typed in.
fn over_the_terminal(mode: Mode) -> World {
    let world = world(mode, (mode == Mode::Background).then_some("Notes")).at_work();
    let mut desk = world.fakes.desk.borrow_mut();
    desk.shows(7, "app", "");
    desk.windows.as_mut().unwrap().front = Some(7);
    drop(desk);
    world
}

fn brought(world: &World) -> Vec<u64> {
    std::mem::take(&mut world.fakes.desk.borrow_mut().brought)
}

/// Nobody reads a question that stands behind a window, and the click that they
/// say yes to would hit the terminal.
#[test]
fn the_terminal_comes_forward_for_a_question_and_the_app_for_what_follows() {
    for typed in ["yes", "no"] {
        let mut world = over_the_terminal(Mode::Drive);
        asks(&mut world, false);
        assert_eq!(brought(&world), [FAKE_TERMINAL]);
        world.client.answer(typed).unwrap();
        assert_eq!(brought(&world), [7]);
        world.client.pump(Duration::ZERO).unwrap();
        assert_eq!(answers(&mut world), [typed == "yes"]);
    }
    // They say what they want instead, or nothing.
    let mut world = over_the_terminal(Mode::Drive);
    asks(&mut world, true);
    world.client.answer("to Ana").unwrap();
    assert_eq!(brought(&world), [FAKE_TERMINAL, 7]);
    let mut world = over_the_terminal(Mode::Drive);
    asks(&mut world, true);
    wait(&mut world, ANNOUNCED + Duration::from_millis(500));
    assert_eq!(
        (brought(&world), answers(&mut world)),
        (vec![FAKE_TERMINAL, 7], vec![true])
    );
    // In the background nothing depends on what is in front.
    let mut world = over_the_terminal(Mode::Background);
    asks(&mut world, false);
    world.client.answer("yes").unwrap();
    assert!(brought(&world).is_empty());
    assert_eq!(answers(&mut world), [true]);
}

#[test]
fn nothing_is_done_when_the_app_does_not_come_back() {
    let mut world = over_the_terminal(Mode::Drive);
    asks(&mut world, false);
    world.fakes.desk.borrow_mut().stuck.push(7);
    world.client.answer("yes").unwrap();
    world.client.pump(Duration::ZERO).unwrap();
    assert!(answers(&mut world).is_empty());
    // It is answered, and nobody reads the question again.
    assert_eq!(line(&world), None);
    wait(&mut world, COMES_BACK);
    assert_eq!(answers(&mut world), [false]);
    let words = world.client.words().concat();
    assert_eq!(
        words,
        "not done: the window that it works in did not come back to the front"
    );
}

/// As on Wayland.
#[test]
fn where_no_program_brings_a_window_they_have_time_to_go_back() {
    let silent = |by_itself| {
        let mut world = world(Mode::Drive, None).at_work();
        world.fakes.desk.borrow_mut().windows = None;
        asks(&mut world, by_itself);
        world
    };
    for by_itself in [false, true] {
        let mut world = silent(by_itself);
        world.client.answer("yes").unwrap();
        assert_eq!(
            line(&world).unwrap(),
            "Click the window that it works in. It goes on in 3 s."
        );
        // What they type by then goes nowhere.
        world.client.answer("no").unwrap();
        wait(&mut world, Duration::from_secs(2));
        assert!(answers(&mut world).is_empty());
        wait(&mut world, GO_BACK - Duration::from_secs(2));
        assert_eq!(answers(&mut world), [true]);
    }
    // Whoever said nothing is not in the terminal.
    let mut world = silent(true);
    wait(&mut world, ANNOUNCED);
    assert_eq!(answers(&mut world), [true]);
    let mut world = silent(false);
    world.client.answer("no").unwrap();
    assert_eq!(answers(&mut world), [false]);
}

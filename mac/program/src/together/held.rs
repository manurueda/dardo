//! They hold the keys to talk. What is said around them is for nobody, and a word of theirs does all that it does when it
//! listens all the time.

use dardo_app::Settings;
use dardo_hands::{Takeover, Twice};
use dardo_protocol::brain::End;
use dardo_stage::Touch;

use super::theirs::waits_for_them;
use super::world::{NOTE, World, lines};

const BUTTON: &str = "Delete account";
const NEXT: &str = "Pasa al siguiente campo.";

pub(super) fn holds(ask_first: bool) -> Settings {
    let mut settings = Settings {
        ask_first,
        ..Settings::default()
    };
    settings.hold_to_talk(true);
    settings
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_does_what_they_say_while_they_hold_them_and_nothing_that_is_said_around_them() {
    let writes = lines(0.6, 0.1, ["click 40 20", "DONE It is there."]);
    let world = World::new(holds(false), "New note", [writes]).await;
    world.says("Baja el volumen.").await;
    world.pass(10.0).await;
    assert!(world.did().is_empty() && world.orders().is_empty(), "nobody heard it");
    assert!(world.sound.opened.borrow().is_empty(), "nor could anybody");

    world.holds_and_says(NOTE).await;
    assert_eq!(world.does().await, ["click"]);
    world.ends(1).await;
    assert_eq!(world.orders(), [(NOTE.into(), End::Done)]);
    assert!(!world.sound.is_open());
}

/// They held it to think about a shortcut, and talked to somebody meanwhile.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_it_heard_before_a_shortcut_is_no_order() {
    let writes = lines(0.6, 0.1, ["click 40 20", "DONE It is there."]);
    let world = World::new(holds(false), "New note", [writes]).await;
    world.mac.touch(Takeover::Held(Twice::Down));
    world.says(NEXT).await;
    world.mac.touch(Takeover::Held(Twice::Lost));
    world.pass(10.0).await;
    assert!(world.did().is_empty() && world.orders().is_empty());
    world.holds_and_says(NOTE).await;
    assert_eq!(world.does().await, ["click"]);
    world.ends(1).await;
    assert_eq!(world.orders(), [(NOTE.into(), End::Done)]);
}

/// Nobody spoke, and they let go again. There is nothing to read about that.
#[tokio::test(flavor = "local", start_paused = true)]
async fn who_thinks_about_a_shortcut_and_leaves_it_at_that_reads_nothing() {
    let world = World::new(holds(false), "New note", []).await;
    world.mac.touch(Takeover::Held(Twice::Down));
    world.pass(1.0).await;
    assert!(world.sound.is_open());
    world.mac.touch(Takeover::Held(Twice::Up));
    world.pass(1.0).await;
    let seen = world.scene.borrow().read(super::now());
    assert_eq!((&*seen.pill, seen.bubble, seen.notice), ("Hold to talk", None, None));
    assert!(world.orders().is_empty() && !world.sound.is_open());
}
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_shortcut_stops_nothing_that_it_does() {
    let writes = lines(0.6, 1.0, ["click 40 20", "press escape", "DONE It is there."]);
    let world = World::new(holds(false), "New note", [writes]).await;
    world.holds_and_says(NOTE).await;
    world.pass(1.2).await;
    world.mac.touch(Takeover::Held(Twice::Down));
    world.says(NEXT).await;
    world.mac.touch(Takeover::Held(Twice::Lost));
    world.ends(1).await;
    assert_eq!(world.did(), ["click", "escape"]);
    world.pass(10.0).await;
    assert!(world.did().is_empty(), "nobody meant that for it");
    assert_eq!(world.orders(), [(NOTE.into(), End::Done)]);
}

/// At no moment does it look as if nobody had heard them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn its_light_runs_from_the_moment_that_they_let_go_until_it_is_done() {
    // One takes a model, and the other none.
    for (words, does, turns) in [
        (NOTE, &["click"][..], 1),
        ("Siguiente pestaña.", &["control", "tab"], 0),
    ] {
        let writes = lines(0.6, 0.1, ["click 40 20", "DONE It is there."]);
        let world = World::new(holds(false), "New note", [writes]).await;
        world.reads_notes().await;
        world.holds_and_says(words).await;
        let pill = || world.scene.borrow().read(super::now()).pill;
        let mut seen = vec![];
        while world.orders().is_empty() {
            world.pass(0.001).await;
            seen.push(pill());
        }
        // The hands have a clock of their own, so whether one sees them work is chance.
        seen.retain(|pill| pill != "Working");
        seen.dedup();
        assert_eq!(seen, ["Thinking", "Done"], "{words}");
        assert_eq!(world.did(), does);
        assert_eq!(world.model.turns(), turns, "{words}");
        world.pass(5.0).await;
        assert_eq!(pill(), "Hold to talk");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_word_stops_whatever_it_does() {
    for (what, button, ask_first) in [
        ("it works", "New note", false),
        ("it counts down", BUTTON, false),
        ("it asks", BUTTON, true),
    ] {
        let replies = [
            lines(0.6, 1.5, ["click 40 20", "press escape", "DONE It is there."]),
            lines(0.6, 0.1, ["press tab", "DONE Again."]),
        ];
        let world = World::new(holds(ask_first), button, replies).await;
        world.holds_and_says(NOTE).await;
        world.pass(1.2).await;
        world.did();
        world.holds_and_says("Para.").await;
        world.pass(0.5).await;
        let seen = world.scene.borrow().read(super::now());
        assert_eq!((seen.asks, seen.notice), (None, None), "{what}");
        assert_eq!(world.orders(), [(NOTE.into(), End::ByVoice)], "{what}");
        world.pass(10.0).await;
        assert!(world.did().is_empty(), "{what}");
        world.holds_and_says(NEXT).await;
        assert_eq!(world.does().await, ["tab"], "{what}: they can say what to do instead");
    }
}

/// To a question, and to what goes by itself if they say nothing.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_yes_lets_it_happen_and_a_no_does_not() {
    for (ask_first, word, does) in [
        (true, "Sí.", &["click"][..]),
        (true, "No.", &[]),
        (false, "Sí.", &["click"]),
        (false, "Cancela.", &[]),
    ] {
        let replies = [
            lines(0.6, 0.0, ["click 40 20", "DONE It is gone."]),
            lines(0.6, 0.0, ["DONE Nothing was done."]),
        ];
        let world = World::new(holds(ask_first), BUTTON, replies).await;
        world.holds_and_says("Pulsa ese botón de ahí.").await;
        match ask_first {
            true => world.is_asked().await,
            false => world.is_told().await,
        }
        world.holds_and_says(word).await;
        world.ends(1).await;
        assert_eq!(world.did(), does, "{word} It asks: {ask_first}");
        world.pass(10.0).await;
        assert!(world.did().is_empty(), "{word} It asks: {ask_first}");
    }
}

/// What they do about the box that only they can tick.
#[derive(Debug)]
enum How {
    Ticks,
    Says(&'static str),
    Presses(Touch),
}

/// "Ya está" is for nobody while the keys are up, and the card has a button for each of its two words.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_only_they_can_do_waits_for_the_box_a_button_or_a_word_with_the_keys_held() {
    for (how, does, turns) in [
        (How::Ticks, &["tab"][..], 1),
        (How::Says("Ya está."), &["tab"], 1),
        (How::Presses(Touch::Yes), &["tab"], 1),
        (How::Says("Déjalo."), &[], 2),
        (How::Presses(Touch::No), &[], 2),
    ] {
        let says_so = lines(0.6, 0.0, ["DONE Falta la casilla."]);
        let world = waits_for_them(holds(false), [says_so]).await;
        world.says("Ya está.").await;
        world.pass(10.0).await;
        let asks = world.scene.borrow().read(super::now()).asks;
        assert_eq!(asks.as_deref(), Some("Marca la casilla"), "nobody heard that");
        assert!(world.did().is_empty(), "nobody heard that");

        match &how {
            How::Ticks => world.shows_the_box(true),
            How::Says(words) => world.holds_and_says(words).await,
            How::Presses(touch) => world.touches.send(touch.clone()).unwrap(),
        }
        world.ends(1).await;
        world.sees(|read| read.asks.is_none() && read.drawings == 0).await;
        assert_eq!(world.did(), does, "{how:?}");
        world.pass(10.0).await;
        assert!(world.did().is_empty(), "{how:?}");
        assert_eq!(world.model.turns(), turns, "{how:?}");
    }
}

//! What goes on by itself: they see it, hear what came of it, and change it.

use dardo_hands::{Opening, Place};
use dardo_protocol::brain::{RepeatChange, RepeatTo};

use super::*;

/// So many of them, as the brain keeps them.
fn all(count: usize) -> Value {
    let one = |id: &str, what: &str, next: f64, app: Option<&str>| {
        let mut one = json!({"id": id, "what": what, "kind": "tells", "every": 600, "state": "waits"});
        (one["next"], one["app"]) = (json!(next), json!(app));
        one
    };
    let all = [
        one("r_1", "Get up", 900.0, None),
        one("r_2", "Drink", 300.0, None),
        one("r_3", "See whether Ada has written", 1200.0, Some("Messages")),
        one("r_4", "Read to Theo", 1500.0, None),
    ];
    json!({"all": all[..count]})
}

fn found(what: &str) -> Value {
    json!({"id": "r_3", "what": what, "app": "Messages"})
}

/// These words, about that app.
fn about(words: &str, app: &str) -> Option<(String, Option<String>)> {
    Some((words.into(), Some(app.into())))
}

impl World {
    fn goes_on(&self) -> Vec<String> {
        self.view().repeats.iter().map(|one| one.what.clone()).collect()
    }
}

#[tokio::test(flavor = "local")]
async fn they_see_the_next_one_first_and_what_they_change_is_for_the_brain() {
    let world = World::ready().await;
    world.say("repeats.now", all(2)).await;
    assert_eq!(world.goes_on(), ["Drink", "Get up"]);
    let change = RepeatChange {
        id: "r_1".into(),
        to: RepeatTo::Every(300),
    };
    world.wish(Wish::Repeat(change.clone())).await;
    assert!(matches!(&world.brain().heard()[..], [ClientEvent::RepeatChange(heard)] if *heard == change));
    world.say("repeats.now", json!({"all": []})).await;
    assert!(world.goes_on().is_empty());
}

/// Nobody knows when a thing ends that they wait for, so the others come first. Once it is over, and somebody looks at it or
/// does what follows, it is the one to see.
#[tokio::test(flavor = "local")]
async fn one_that_waits_comes_last_until_its_turn() {
    let world = World::ready().await;
    for (state, order) in [("waits", ["Drink", "Film"]), ("busy", ["Film", "Drink"])] {
        let film = json!({
            "id": "r_9", "what": "Film", "kind": "watches", "every": 600, "next": 100.0, "state": state, "thing": "film",
        });
        world.say("repeats.now", json!({"all": [film, all(2)["all"][1]]})).await;
        assert_eq!(world.goes_on(), order);
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn they_see_what_they_ask_for_begin_and_not_what_goes_on_from_before() {
    let world = World::ready().await;
    world.say("repeats.now", all(2)).await;
    assert_eq!(world.scene().begins, None, "it went on yesterday");
    world.say("repeats.now", all(3)).await;
    let ada = about("Every 10 min: See whether Ada has written", "Messages");
    assert_eq!(world.scene().begins, ada);
    sleep(Duration::from_secs(3)).await;
    world.say("repeats.now", all(3)).await;
    assert_eq!(world.scene().begins, None, "it goes on");

    world.another_session().await;
    world.say("repeats.now", all(4)).await;
    assert_eq!(world.scene().begins, None, "it went on before that session");
    world.say("repeats.now", all(2)).await;
    world.say("repeats.now", all(3)).await;
    assert_eq!(world.scene().begins, ada, "they stopped it, and ask for it once more");
}

/// They have signed out, or taken back what they agreed to.
#[tokio::test(flavor = "local")]
async fn while_there_can_be_no_session_nothing_says_that_it_comes_in_a_minute() {
    let world = World::ready().await;
    world.say("repeats.now", all(2)).await;
    world.change(|settings| settings.agreed = None).await;
    settle().await;
    assert!(world.goes_on().is_empty(), "{:?}", world.goes_on());
}

#[tokio::test(flavor = "local")]
async fn what_begins_goes_to_its_ring_in_the_menu_bar() {
    let world = World::ready().await;
    let ring = Point::new(900.0, 12.0);
    world.say("repeats.now", all(0)).await;
    world.say("repeats.now", all(1)).await;
    assert_eq!(world.scene().goes_on_at, None, "it is not there yet");
    world.wish(Wish::Ring(Some(ring))).await;
    assert_eq!(world.scene().goes_on_at, Some(ring));
}

#[tokio::test(flavor = "local")]
async fn they_see_what_it_found_in_its_app_or_read_why_not() {
    let world = World::ready().await;
    let messages = Place::App("/System/Applications/Messages.app".into());
    world.mac.workspace.knows("messages", messages.clone());
    world.mac.workspace.opens_in(EDITOR, "Messages");
    world.say("repeat.found", found("Ada has written")).await;
    world.touch(Touch::See("Messages".into())).await;
    let opens = async {
        loop {
            if let Some(opened) = world.mac.workspace.opened().pop() {
                return opened;
            }
            sleep(Duration::from_millis(1)).await;
        }
    };
    let opened = timeout(Duration::from_secs(8), opens).await.expect("it opens");
    assert_eq!(opened, (Opening::Place(messages), true), "in front of all");
    settle().await;
    assert_eq!(world.scene().bubble, None);

    world.touch(Touch::See("Calendar".into())).await;
    let mut scene = world.running().scene.clone();
    let says = scene.wait_for(|scene| scene.read(now()).bubble.is_some());
    let says = timeout(Duration::from_secs(8), says).await.expect("it says something");
    let read = says.unwrap().read(now());
    assert_eq!(
        (&*read.pill, read.bubble.as_deref()),
        (
            "That did not work",
            Some("“Calendar” did not run: no app, folder or file by that name")
        )
    );
}

#[tokio::test(flavor = "local")]
async fn what_it_found_is_shown_and_said_in_live_too() {
    let world = World::ready().await;
    world.change(|settings| settings.speaks = true).await;
    world.say("repeat.found", found("Ada has written")).await;
    let read = world.scene();
    assert_eq!((read.found, read.bubble), (about("Ada has written", "Messages"), None));
    assert_eq!(*world.sound.read.borrow(), ["Ada has written"]);
    world.wish(Wish::Live(true)).await;
    world.say("repeat.found", found("Get up")).await;
    assert_eq!(*world.sound.read.borrow(), ["Ada has written", "Get up"]);
}

/// "It stays there until you close it." Esc closes a menu or leaves a cell of a table in any other app, and it may be the
/// next key after it has come down.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_it_found_stays_when_they_press_esc_for_something_else() {
    let world = World::ready().await;
    world.say("repeat.found", found("Ada has written")).await;
    world.mac.touch(Takeover::Escape);
    sleep(Duration::from_secs(1)).await;
    settle().await;
    assert_eq!(world.scene().found, about("Ada has written", "Messages"));
}

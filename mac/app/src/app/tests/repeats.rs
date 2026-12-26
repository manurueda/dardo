//! What goes on by itself: they see it, hear what came of it, and change it.

use dardo_protocol::brain::{RepeatChange, RepeatTo};

use super::*;

/// Two of them, as the brain keeps them.
fn both() -> Value {
    let one = |id: &str, what: &str, next: f64| json!({"id": id, "what": what, "kind": "tells", "every": 600, "next": next, "state": "waits"});
    json!({"all": [one("r_1", "Get up", 900.0), one("r_2", "Drink", 300.0)]})
}

impl World {
    fn goes_on(&self) -> Vec<String> {
        self.view().repeats.iter().map(|one| one.what.clone()).collect()
    }
}

#[tokio::test(flavor = "local")]
async fn they_see_the_next_one_first_and_what_they_change_is_for_the_brain() {
    let world = World::ready().await;
    world.say("repeats.now", both()).await;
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

#[tokio::test(flavor = "local")]
async fn what_it_found_is_shown_and_said_in_live_too() {
    let world = World::ready().await;
    world.change(|settings| settings.speaks = true).await;
    let found = |what: &str| json!({"id": "r_1", "what": what, "app": "Messages"});
    world.say("repeat.found", found("Ada has written")).await;
    assert_eq!(world.scene().bubble.as_deref(), Some("Ada has written"));
    assert_eq!(*world.sound.read.borrow(), ["Ada has written"]);
    world.wish(Wish::Live(true)).await;
    world.say("repeat.found", found("Get up")).await;
    assert_eq!(*world.sound.read.borrow(), ["Ada has written", "Get up"]);
}

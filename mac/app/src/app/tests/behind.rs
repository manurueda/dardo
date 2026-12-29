//! What was done behind their windows, and the button that brings it before them.

use dardo_hands::{Order, Place, Scope};
use dardo_system::Desk;

use super::orders::over;
use super::*;
use crate::ports::Mac;

const NOTES: i32 = 50;

/// They have the editor before them, and Notes is behind it.
async fn with_notes() -> World {
    let world = World::ready().await;
    let (desk, area) = (&world.mac.desk, Rect::new(0.0, 0.0, 400.0, 200.0));
    for (window, pid, name) in [(1, EDITOR, "Editor"), (2, NOTES, "Notes")] {
        desk.open_app(pid, name, &format!("org.example.{name}"));
        desk.open_window(window, pid, area);
    }
    desk.bring_forward(EDITOR);
    let place = Place::App("/Applications/Notes.app".into());
    world.mac.workspace.knows("notes", place);
    world.mac.workspace.opens_in(NOTES, "Notes");
    world
}

fn there(words: &str) -> Option<(String, Option<String>)> {
    Some((words.into(), Some("Notes".into())))
}

impl World {
    /// A line does.
    async fn works_in_notes(&self) {
        let behind = Scope {
            mode: Mode::Background,
            app: None,
            own: false,
        };
        let opens = Order::Open("Notes".into());
        self.mac.hands().run(opens, behind).await.unwrap();
    }

    async fn says(&self, text: &str) {
        self.say("say", json!({"text": text})).await;
    }

    /// What they asked for is over. `how`: what is else than with most.
    async fn comes_to_its_end(&self, how: &Value) {
        let mut order = over(20.0, "write that down", "done");
        order["did"] = json!([{"line": "open \"Notes\"", "how": "ok", "after_ms": 400}]);
        for (key, value) in how.as_object().unwrap() {
            order[key] = value.clone();
        }
        self.say("order.ended", order).await;
    }
}

#[tokio::test(flavor = "local")]
async fn what_was_done_behind_their_windows_comes_before_them_with_a_button() {
    let world = with_notes().await;
    world.works_in_notes().await;
    world.says("Note **created**.").await;
    world.comes_to_its_end(&json!({})).await;
    let read = world.scene();
    assert_eq!((read.found, read.bubble), (there("Note created"), None));
    let desk = world.mac.desk.clone();
    world.mac.workspace.then(move || desk.bring_forward(NOTES));
    world.touch(Touch::SeeDone).await;
    let front = world.mac.desk.active().map(|app| app.pid);
    assert_eq!((front, &*world.scene().pill), (Some(NOTES), ""));
}

#[tokio::test(flavor = "local")]
async fn what_has_been_closed_since_is_said_to_be_gone() {
    let world = with_notes().await;
    world.works_in_notes().await;
    world.comes_to_its_end(&json!({})).await;
    assert_eq!(world.scene().found, there("Done"), "nobody said anything");
    world.mac.desk.quit(NOTES);
    world.touch(Touch::SeeDone).await;
    let read = world.scene();
    let says = (&*read.pill, read.bubble);
    assert_eq!(says, ("That has been closed since", None));
}

#[tokio::test(flavor = "local")]
async fn its_words_are_the_last_ones_for_that_order() {
    let world = with_notes().await;
    world.says("It is ten.").await;
    let began = json!({"at": 20.0, "said": "write that down"});
    world.say("order.began", began.clone()).await;
    world.works_in_notes().await;
    // They have said more meanwhile, and all of it is one order.
    world.comes_to_its_end(&json!({"ended": "went on"})).await;
    assert_eq!(world.scene().found, None);
    world.say("order.began", began).await;
    for text in ["Note", "Note created."] {
        let says = json!({"role": "agent", "text": text, "final": true});
        world.say("live.transcript", says).await;
    }
    world.comes_to_its_end(&json!({})).await;
    assert_eq!(world.scene().found, there("Note created"));
}

/// Nor is that taken for the place of what they ask for next.
#[tokio::test(flavor = "local")]
async fn what_did_not_come_to_its_end_or_is_not_for_them_has_no_button() {
    for how in [
        json!({"ended": "failed"}),
        json!({"ended": "asked"}),
        json!({"ended": "stopped by hand"}),
        json!({"who": "Claude Code"}),
    ] {
        let world = with_notes().await;
        world.works_in_notes().await;
        world.comes_to_its_end(&how).await;
        assert_eq!(world.scene().found, None, "{how}");
        world.comes_to_its_end(&json!({})).await;
        assert_eq!(world.scene().found, None, "it has worked nowhere, after {how}");
    }
}

#[tokio::test(flavor = "local")]
async fn what_they_have_before_them_needs_no_button() {
    let world = with_notes().await;
    world.works_in_notes().await;
    world.mac.desk.bring_forward(NOTES);
    world.says("Note created.").await;
    world.comes_to_its_end(&json!({})).await;
    let read = world.scene();
    let says = (read.found, read.bubble.as_deref());
    assert_eq!(says, (None, Some("Note created.")));
}

//! Dardo works in an app that a window of the user covers, and they go on in theirs.

use std::slice;
use std::sync::Arc;
use std::time::Duration;

use dardo_app::Settings;
use dardo_app::testing::LEFT;
use dardo_eyes::Sight;
use dardo_hands::Place;
use dardo_kernel::testing::Reply;
use dardo_protocol::Mode;
use dardo_system::testing::FakeElement;
use dardo_system::{Attribute, Desk as _, Rect};
use futures_util::future::join;
use tokio::time::Instant;

use super::world::{NOTE, World, lines};
use super::{CHAT, EDITOR, SCREEN};

const ALONE: &str = "of \"Chat\" alone";

/// The editor lies over all of the chat, which has a button where the editor has one. The one of the chat.
async fn over_a_chat<const N: usize>(settings: Settings, replies: [Reply; N]) -> (World, Arc<FakeElement>) {
    let world = World::new(settings, "New note", replies).await;
    let element = |role| FakeElement::new(role).of(CHAT);
    let button = element("AXButton")
        .titled("New chat")
        .placed(Rect::new(40.0, 30.0, 80.0, 20.0))
        .doing(&["AXPress"]);
    let window = element("AXWindow").placed(SCREEN).around(slice::from_ref(&button));
    let chat = element("AXApplication").with("AXWindows", Attribute::Elements(vec![window]));
    let (desk, workspace) = (&world.mac.desk, &world.mac.workspace);
    desk.open_app(CHAT, "Chat", "org.example.chat");
    desk.describe(CHAT, chat);
    desk.close_window(1);
    desk.open_window(2, CHAT, SCREEN);
    desk.open_window(1, EDITOR, SCREEN);
    desk.bring_forward(EDITOR);
    workspace.knows("chat", Place::App("/Applications/Chat.app".into()));
    workspace.opens_in(CHAT, "Chat");
    (world, button)
}

impl World {
    /// Their pointer, their keys and the window that they see.
    fn is_as_they_had_it(&self) -> bool {
        let front = self.mac.desk.active().map(|app| app.pid);
        self.did().is_empty() && front == Some(EDITOR)
    }
}

/// The place in the first reply is one of the screen, where the editor is by then. The model writes it before it has seen the
/// chat.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_say_is_done_behind_the_window_that_they_see() {
    let settings = Settings {
        mode: Mode::Background,
        ..Settings::default()
    };
    let replies = [
        lines(0.6, 0.1, ["open \"Chat\"", "click 40 20", "DONE It is there."]),
        lines(0.6, 0.1, ["click 40 20", "DONE It is there."]),
        lines(0.6, 0.1, ["DONE You write a note."]),
    ];
    let (world, button) = over_a_chat(settings, replies).await;
    world.says(NOTE).await;
    world.ends(1).await;
    assert_eq!(button.done(), ["AXPress"]);
    assert!(world.is_as_they_had_it());
    let (before, after) = (world.model.prompt(0), world.model.prompt(1));
    assert!(
        before.contains("[Dardo note] Background is on") && !before.contains(ALONE),
        "{before}"
    );
    assert!(after.contains(ALONE), "{after}");
    assert_eq!(world.mac.looks_at(), Some(Sight::App(CHAT.to_string())));

    // The next thing is about what they see themselves.
    world.says("¿Qué estoy haciendo ahora mismo?").await;
    world.ends(2).await;
    assert_eq!(world.mac.looks_at(), Some(Sight::Screen(Some(LEFT))));
    let asked = world.model.prompt(world.model.turns() - 1);
    assert!(!asked.contains(ALONE), "{asked}");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_type_is_done_behind_the_window_that_they_see() {
    let settings = Settings {
        model: Some("vllm:editor".into()),
        mode: Mode::Background,
        live: false,
        ..Settings::default()
    };
    let replies = ["open \"Chat\"\n", "click 40 20\ndone \"It is there.\"\n"].map(Reply::from);
    let (world, button) = over_a_chat(settings, replies).await;
    world.types("I want to write something");
    world.ends(1).await;
    assert_eq!(button.done(), ["AXPress"]);
    assert!(world.is_as_they_had_it());
    assert!(world.model.prompt(1).contains(ALONE), "{}", world.model.prompt(1));
    world
        .comes(|| world.mac.looks_at() == Some(Sight::Screen(Some(LEFT))))
        .await;
}

/// The chat closes its window once the message is sent, and no picture shows that. Who hears that nothing changed sends
/// it again.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_closes_its_window_once_it_is_sent_goes_out_once() {
    let settings = Settings {
        mode: Mode::Background,
        ..Settings::default()
    };
    let sends = || lines(0.6, 0.1, ["click 40 20", "DONE It is sent."]);
    let replies = [lines(0.6, 0.1, ["open \"Chat\""]), sends(), sends()];
    let (world, button) = over_a_chat(settings, replies).await;
    let closes = async {
        world.comes(|| !button.done().is_empty()).await;
        world.mac.desk.close_window(2);
    };
    join(world.says(NOTE), closes).await;
    world.ends(1).await;
    assert_eq!((button.done().len(), world.model.turns()), (1, 2));
    assert!(world.is_as_they_had_it());
    world
        .comes(|| world.mac.looks_at() == Some(Sight::Screen(Some(LEFT))))
        .await;
}

/// What it opens comes up on another desktop. All that the model gets is a picture of their own window, and a click in that
/// would press what is theirs.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_opens_out_of_their_sight_is_told_at_once_and_nothing_of_theirs_is_pressed() {
    const TOLD: &str = "\"Chat\", where you work, shows no window on this desktop";
    let replies = |live| match live {
        true => ["open \"Chat\"", "click 40 20", "DONE I cannot see it."].map(|line| lines(0.6, 0.1, [line])),
        false => ["open \"Chat\"\n", "click 40 20\n", "done \"I cannot see it.\"\n"].map(Reply::from),
    };
    for live in [true, false] {
        let settings = Settings {
            model: Some("vllm:editor".into()).filter(|_| !live),
            mode: Mode::Background,
            live,
            ..Settings::default()
        };
        let (world, _) = over_a_chat(settings, replies(live)).await;
        world.mac.desk.close_window(2);
        world.types("I want to write something");
        world.comes(|| world.model.turns() == 1).await;
        let start = Instant::now();
        world.comes(|| world.model.turns() == 2).await;
        let waited = start.elapsed();
        assert!(waited < Duration::from_secs(5), "{waited:?}, live: {live}");
        world.ends(1).await;
        assert!(world.model.prompt(1).contains(TOLD), "{}", world.model.prompt(1));
        let refused = world.model.prompt(2);
        assert!(refused.contains("stale_target") && refused.contains(TOLD), "{refused}");
        assert!(world.is_as_they_had_it());
    }
}

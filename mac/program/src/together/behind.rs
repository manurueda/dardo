//! Dardo works in an app that a window of the user covers, and they go on in theirs.

use std::future::pending;
use std::slice;
use std::sync::Arc;
use std::time::Duration;

use dardo_app::Settings;
use dardo_app::testing::{LEFT, RIGHT};
use dardo_eyes::Sight;
use dardo_hands::{Input, Place, Takeover, To};
use dardo_kernel::Job;
use dardo_kernel::testing::Reply;
use dardo_protocol::Mode;
use dardo_protocol::brain::End;
use dardo_stage::Touch;
use dardo_system::testing::FakeElement;
use dardo_system::{Attribute, Desk as _, Rect};
use futures_util::future::join;
use tokio::time::Instant;

use super::world::{NOTE, World, lines};
use super::{BESIDE, CHAT, EDITOR, SCREEN};

const ALONE: &str = "of \"Chat\" alone";

/// The editor lies over all of the chat, which has a button where the editor has one. The one of the chat.
async fn over_a_chat(settings: Settings, replies: impl IntoIterator<Item = Reply>) -> (World, Arc<FakeElement>) {
    let (world, [_, its]) = with_buttons(["New note", "New chat"], SCREEN, settings, replies).await;
    (world, its)
}

/// The same with these names on them. First the button of the editor, and then the one of the chat. `theirs`: where the
/// editor lies, with their pointer on it. On the other display it covers nothing.
pub(super) async fn with_buttons(
    names: [&str; 2],
    theirs: Rect,
    settings: Settings,
    replies: impl IntoIterator<Item = Reply>,
) -> (World, [Arc<FakeElement>; 2]) {
    let world = World::new(settings, names[0], replies).await;
    let (desk, workspace) = (&world.mac.desk, &world.mac.workspace);
    desk.open_app(CHAT, "Chat", "org.example.chat");
    let buttons = [(EDITOR, names[0], theirs), (CHAT, names[1], SCREEN)].map(|(pid, name, area)| {
        let element = |role| FakeElement::new(role).of(pid);
        let button = element("AXButton")
            .titled(name)
            .placed(Rect::new(area.x + 40.0, 30.0, 80.0, 20.0))
            .doing(&["AXPress"]);
        let window = element("AXWindow").placed(area).around(slice::from_ref(&button));
        let app = element("AXApplication").with("AXWindows", Attribute::Elements(vec![window]));
        desk.describe(pid, app);
        button
    });
    desk.close_window(1);
    desk.open_window(2, CHAT, SCREEN);
    desk.open_window(1, EDITOR, theirs);
    desk.bring_forward(EDITOR);
    desk.point(theirs.center());
    workspace.knows("chat", Place::App("/Applications/Chat.app".into()));
    workspace.opens_in(CHAT, "Chat");
    (world, buttons)
}

impl World {
    /// They look at this display.
    async fn shows(&self, display: u32) {
        self.comes(|| self.mac.looks_at() == Some(Sight::Screen(Some(display))))
            .await;
    }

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
    // They say nothing more, and nobody looks into the chat for nothing.
    world.shows(LEFT).await;

    // The next thing is about what they see themselves.
    world.says("¿Qué estoy haciendo ahora mismo?").await;
    world.ends(2).await;
    let asked = world.model.prompt(world.model.turns() - 1);
    assert!(!asked.contains(ALONE), "{asked}");
}

/// It works behind their windows, and hears them only while they hold the keys, if at all.
fn unheard(holds: bool) -> Settings {
    Settings {
        mode: Mode::Background,
        live: false,
        holds_to_talk: holds,
        ..Settings::default()
    }
}

impl World {
    /// They write it, or say it while they hold the keys.
    async fn asks(&self, holds: bool, words: &str) {
        match holds {
            true => self.holds_and_says(words).await,
            false => self.types(words),
        }
    }
}

/// Also by a model that holds no conversation and goes step by step.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_type_is_done_behind_the_window_that_they_see() {
    for (steps, holds) in [(true, false), (false, false), (false, true)] {
        let settings = Settings {
            model: steps.then(|| "vllm:editor".into()),
            ..unheard(holds)
        };
        let replies = match steps {
            true => ["open \"Chat\"\n", "click 40 20\ndone \"It is there.\"\n"].map(Reply::from),
            false => [
                lines(0.6, 0.1, ["open \"Chat\""]),
                lines(0.6, 0.1, ["click 40 20", "DONE It is there."]),
            ],
        };
        let (world, button) = over_a_chat(settings, replies).await;
        world.asks(holds, NOTE).await;
        world.ends(1).await;
        // Step by step somebody else looks at the end, and nobody is here for that.
        let ended = if steps { End::Failed } else { End::Done };
        assert_eq!(world.orders(), [(NOTE.into(), ended)], "{steps} {holds}");
        assert_eq!(button.done(), ["AXPress"], "{steps} {holds}");
        assert!(world.is_as_they_had_it(), "{steps} {holds}");
        assert!(world.model.prompt(1).contains(ALONE), "{}", world.model.prompt(1));
        world.shows(LEFT).await;
    }
}

/// All of it is one answer of the model, as it is when they say it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_ask_takes_no_more_answers_in_writing_than_aloud() {
    for how in [
        "aloud",
        "in writing while it hears them",
        "in writing",
        "with the keys held",
    ] {
        let settings = match how {
            "aloud" | "in writing while it hears them" => Settings {
                mode: Mode::Background,
                ..Settings::default()
            },
            _ => unheard(how == "with the keys held"),
        };
        let does = lines(0.6, 0.1, ["open \"Chat\"", "click @\"New chat\"", "DONE It is there."]);
        let (world, button) = over_a_chat(settings, [does]).await;
        match how {
            "aloud" => world.says(NOTE).await,
            _ => world.asks(how == "with the keys held", NOTE).await,
        }
        world.ends(1).await;
        assert_eq!(world.orders(), [(NOTE.into(), End::Done)], "{how}");
        assert_eq!(
            (button.done(), world.model.turns()),
            (vec!["AXPress".into()], 1),
            "{how}"
        );
        assert!(world.is_as_they_had_it(), "{how}");
        let told = world.model.prompt(0);
        for part in [
            "[Dardo note] Background is on",
            "The user has \"Editor\" in front of them.",
        ] {
            assert!(told.contains(part), "{how}: {told}");
        }
    }
}

/// The model waited in circles for the next minute, and no word of theirs ended what goes on.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_want_every_minute_goes_on_by_itself_until_they_say_so() {
    const LOOKS: &str = "every 60 look \"See whether the chat says carrot\" until \"The chat says carrot\"";
    for holds in [false, true] {
        let replies = [
            lines(0.6, 0.1, ["open \"Chat\"", LOOKS, "DONE Miro cada minuto."]),
            lines(0.6, 0.1, ["repeat r_1 stop", "DONE Ya no miro."]),
        ];
        let (world, _) = over_a_chat(unheard(holds), replies).await;
        for (n, (says, goes_on)) in [
            ("Cada minuto mira si el chat dice zanahoria, y avísame.", 1),
            ("Para lo de cada minuto.", 0),
        ]
        .into_iter()
        .enumerate()
        {
            world.asks(holds, says).await;
            let view = world.ends(n + 1).await;
            assert_eq!(world.orders()[0], (says.into(), End::Done), "{holds}");
            assert_eq!(
                (view.repeats.len(), world.model.turns()),
                (goes_on, n + 1),
                "{holds}: {says}"
            );
        }
        assert!(world.is_as_they_had_it(), "{holds}");
    }
}

/// It comes up when they have read that it is done. By then the app has forgotten where it worked, and shows them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_the_chat_asks_after_the_end_is_told_with_its_name() {
    let replies = [
        lines(0.6, 0.1, ["open \"Chat\"", "click @\"New chat\"", "DONE It is saved."]),
        lines(0.6, 0.1, ["DONE It asks whether to replace the file."]),
    ];
    let (world, _) = over_a_chat(unheard(false), replies).await;
    world.types("I want to write something");
    world.ends(1).await;
    world.pass(0.5).await;
    let element = |role| FakeElement::new(role).of(CHAT);
    let sheet = element("AXSheet").around(&[element("AXStaticText").holding("Replace the file?")]);
    let window = Attribute::Element(element("AXWindow").placed(SCREEN).around(&[sheet]));
    let app = element("AXApplication").with("AXFocusedWindow", window);
    world.mac.desk.describe(CHAT, app);
    const ASKS: &str = "It asks whether to replace the file.";
    world.comes(|| world.says_to_them(ASKS)).await;
    let told = world.model.prompt(1);
    let there = "\"Replace the file?\". It is \"Chat\", behind the user's windows: open it first.";
    assert!(told.contains(there), "{told}");
}

/// Its last words come before the end of the order, and stand beside the button by then.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_was_done_there_comes_before_them_with_a_button() {
    let writes = vec![
        lines(0.6, 0.1, ["open \"Chat\"", "click 40 20", "DONE It is there."]),
        lines(0.6, 0.1, ["click 40 20", "DONE It is there."]),
    ];
    // The last one needs no model.
    for (live, asked, says, pressed, replies) in [
        (true, NOTE, "It is there", vec!["AXPress"], writes.clone()),
        (false, NOTE, "It is there", vec!["AXPress"], writes),
        (false, "Open Chat.", "It is open", vec![], vec![]),
    ] {
        let settings = Settings {
            mode: Mode::Background,
            live,
            ..Settings::default()
        };
        let (world, button) = over_a_chat(settings, replies).await;
        match live {
            true => world.says(asked).await,
            false => world.types(asked),
        }
        assert_eq!(world.ends(1).await.orders[0].ended, End::Done, "{says}");
        world.pass(1.0).await;
        let read = || world.scene.borrow().read(super::now());
        let there = Some((says.to_owned(), Some("Chat".to_owned())));
        assert_eq!((read().found, read().bubble), (there, None));
        assert!(world.is_as_they_had_it());
        assert_eq!(button.done(), pressed);

        let desk = world.mac.desk.clone();
        world.mac.workspace.then(move || desk.bring_forward(CHAT));
        world.touches.send(Touch::SeeDone).unwrap();
        world
            .comes(|| world.mac.desk.active().is_some_and(|app| app.pid == CHAT))
            .await;
        world.comes(|| read().found.is_none()).await;
    }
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
    world.shows(LEFT).await;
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
        let start = Instant::now();
        world.types("I want to write something");
        world.comes(|| world.model.turns() >= 2).await;
        let waited = start.elapsed();
        assert!(waited < Duration::from_secs(5), "{waited:?}, live: {live}");
        world.ends(1).await;
        assert!(world.model.prompt(1).contains(TOLD), "{}", world.model.prompt(1));
        let refused = world.model.prompt(2);
        assert!(refused.contains("stale_target") && refused.contains(TOLD), "{refused}");
        assert!(world.is_as_they_had_it());
    }
}

/// A job works in the chat for a while, and by then the model has these replies left. Both apps have a button of this name.
/// `theirs`: see [`with_buttons`].
async fn while_a_job_works_there(name: &str, theirs: Rect, replies: [Reply; 5]) -> (World, [Arc<FakeElement>; 2]) {
    let settings = Settings {
        mode: Mode::Background,
        ..Settings::default()
    };
    let first = [
        lines(0.6, 0.0, ["delegate \"write to Ana in the chat\"", "DONE Voy."]),
        lines(0.6, 20.0, ["open \"Chat\"", "press escape", "press escape"]),
    ];
    let replies = first.into_iter().chain(replies);
    let (world, buttons) = with_buttons([name; 2], theirs, settings, replies).await;
    world.says(NOTE).await;
    world
        .comes(|| world.mac.looks_at() == Some(Sight::App(CHAT.to_string())))
        .await;
    world.pass(1.0).await;
    (world, buttons)
}

/// In the picture of the chat the model takes its button for the one that they mean, and a name is looked up in the app of
/// the newest picture. Their window covers the chat, or they have it on the other display.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_order_while_a_job_works_there_is_done_in_their_own_window() {
    let says = || lines(0.6, 0.1, ["DONE Hecho."]);
    for area in [SCREEN, BESIDE] {
        for (name, click, looks_again) in [
            ("Enviar", "click 40 20", true),
            ("Delete account", "click 40 20", true),
            ("Enviar", "click @\"Enviar\"", false),
        ] {
            let clicks = || lines(0.6, 0.1, [click, "DONE Hecho."]);
            let second = if looks_again { clicks() } else { says() };
            let replies = [clicks(), second, says(), says(), says()];
            let (world, [theirs, its]) = while_a_job_works_there(name, area, replies).await;
            world.says(&format!("Dale al botón de {name}, por favor.")).await;
            world.pass(8.0).await;
            assert!(its.done().is_empty(), "{name}: {click}, {area:?}");
            assert_eq!(theirs.done(), ["AXPress"], "{name}: {click}, {area:?}");
        }
    }
}

/// None comes of what they see, and the model goes on with the one of the chat. A stop does not wait for it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn without_a_picture_of_theirs_nothing_is_pressed_in_the_chat() {
    let clicks = || lines(0.6, 0.1, ["click 40 20", "DONE Hecho."]);
    for is_stopped in [false, true] {
        let replies = [clicks(), clicks(), clicks(), clicks(), clicks()];
        let (world, [theirs, its]) = while_a_job_works_there("Enviar", SCREEN, replies).await;
        let turns = world.model.turns();
        world.films(Job::spawn(pending()));
        world.says("Dale al botón de enviar, por favor.").await;
        world.comes(|| world.model.turns() > turns).await;
        // Its first line is there by now, and waits.
        world.pass(0.9).await;
        if is_stopped {
            world.mac.touch(Takeover::StopAll);
            world.pass(0.2).await;
            assert_eq!(world.orders()[0].1, End::ByEsc);
        }
        world.pass(5.0).await;
        assert!(its.done().is_empty() && theirs.done().is_empty(), "{is_stopped}");
        let hears_why = (turns..world.model.turns()).any(|turn| world.model.prompt(turn).contains("stale_target"));
        assert_eq!(hears_why, !is_stopped);
    }
}

/// They write to Nora themselves, and Dardo has written to Ana behind that. When they want it sent, at once or after a
/// while, the model is asked, and hears that its keys go to their window by then.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_want_sent_later_is_not_what_they_write_themselves() {
    for (says, after, words) in [
        ("DONE Escrito a Ana, sin enviar. ¿Lo envío?", 90.0, "Sí, envíalo."),
        ("DONE Escrito a Ana, **sin enviar**.", 5.0, "Envíalo."),
    ] {
        let settings = Settings {
            mode: Mode::Background,
            ..Settings::default()
        };
        let replies = [
            lines(0.6, 0.1, ["open \"Chat\"", "type \"Hola, Ana.\"", says]),
            lines(0.6, 0.1, ["open \"Chat\"", "press enter", "DONE Hecho."]),
        ];
        let (world, _) = over_a_chat(settings, replies).await;
        let theirs = writes(&world, EDITOR, "Nora, todavía no sé");
        writes(&world, CHAT, "");
        world.says(NOTE).await;
        world
            .comes(|| world.mac.looks_at() == Some(Sight::App(CHAT.to_string())))
            .await;
        world.pass(3.0 + after).await;
        world.says(words).await;
        world.pass(8.0).await;
        assert!(world.model.turns() > 1, "{words}: nobody was asked");
        let asked = world.model.prompt(1);
        assert!(asked.contains("in front of them. Keys and text go there"), "{asked}");
        let sent = world.mac.sent.sent();
        assert!(sent.iter().all(|(_, to)| *to == To::Process(CHAT)), "{words}: {sent:?}");
        let is_out = |(input, _): &(Input, To)| matches!(input, Input::KeyDown("return"));
        assert_eq!(sent.iter().filter(|one| is_out(one)).count(), 1, "{words}: {sent:?}");
        assert!(theirs.done().is_empty(), "{words}: {:?}", theirs.done());
    }
}

/// An app with a text that nobody has sent yet, and the keys in it.
fn writes(world: &World, pid: i32, text: &str) -> Arc<FakeElement> {
    let element = |role| FakeElement::new(role).of(pid);
    let field = element("AXTextArea")
        .titled("Message")
        .placed(Rect::new(40.0, 100.0, 80.0, 20.0))
        .holding(text)
        .writing();
    let window = element("AXWindow").placed(SCREEN).around(slice::from_ref(&field));
    let app = element("AXApplication")
        .with("AXWindows", Attribute::Elements(vec![window]))
        .with("AXFocusedUIElement", Attribute::Element(field.clone()));
    world.mac.desk.describe(pid, app);
    field
}

/// They read on the right display, with the pointer there. The chat lies on the left one, and nothing covers it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_ask_next_is_about_the_display_where_they_are() {
    let settings = Settings {
        mode: Mode::Background,
        ..Settings::default()
    };
    let says = || lines(0.6, 0.1, ["DONE Dice hola."]);
    let replies = [lines(0.6, 0.1, ["open \"Chat\"", "DONE It is there."]), says(), says()];
    let (world, _) = with_buttons(["New note", "New chat"], BESIDE, settings, replies).await;
    world.says(NOTE).await;
    world
        .comes(|| world.mac.looks_at() == Some(Sight::App(CHAT.to_string())))
        .await;
    world.ends(1).await;
    world.shows(RIGHT).await;
    world.says("¿Qué pone aquí, en lo que estoy leyendo?").await;
    world.ends(2).await;
    let pictures = world.model.pictures.borrow();
    let last = pictures.last().unwrap().details();
    assert_eq!(last.as_ref().and_then(|picture| picture.display), Some(RIGHT));
}

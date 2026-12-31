//! The page "Voice".

use dardo_language::ENGLISH;
use dardo_ui::testing::options::Is;
use dardo_ui::testing::{Todo, Window};
use dardo_voice::{Kind, Voice};
use futures_util::FutureExt;

use super::{Proof, Windows, at_home};
use crate::together::typed::with_tabs;
use crate::together::world::{NOTE, lines};

const WHEN: &str = ENGLISH.window.when_it_listens;
const ALWAYS: &str = ENGLISH.first_steps.hears_always;
const HELD: &str = "Hold Control to talk";
const MICROPHONE: &str = ENGLISH.window.microphone;
const NUMBERS: &str = ENGLISH.window.numbers;
const ALOUD: &str = ENGLISH.window.speaks;
const HEAR: &str = ENGLISH.window.hear_voice;
const VOICE: &str = ENGLISH.window.voice;
const MORE: &str = ENGLISH.window.more_voices;
const SPEED: &str = ENGLISH.window.speed;
const FETCH: &str = ENGLISH.window.fetch_voice;

const ASKS: &str = "When does Ada come?";
const ANSWER: &str = "Ada comes at nine.";

pub(super) const PROOFS: &[Proof] = &[
    (
        &[(
            Is::Choice,
            WHEN,
            "It hears them all the time, or only while they hold the keys",
        )],
        || when_it_listens().boxed_local(),
    ),
    (
        &[(Is::Choice, MICROPHONE, "It hears them with that one from now on")],
        || with_which_microphone().boxed_local(),
    ),
    (
        &[(
            Is::Switch,
            NUMBERS,
            "“Two” goes to the second tab of the terminal, and off it does not",
        )],
        || which_tab().boxed_local(),
    ),
    (
        &[
            (Is::Switch, ALOUD, "What it answers is read to them"),
            (Is::Play, HEAR, "They hear how it sounds, until they press it again"),
            (Is::Choice, VOICE, "It reads in that voice, which they hear at once"),
            (Is::Choice, SPEED, "It reads so fast, and they hear that at once"),
        ],
        || in_which_voice().boxed_local(),
    ),
    (
        &[(Is::Button, FETCH, "macOS brings the usual voice of their language")],
        || a_voice_that_is_not_here().boxed_local(),
    ),
];

async fn when_it_listens() {
    let click = || lines(0.6, 0.1, ["click 40 20", "DONE It is there."]);
    let mut windows = Windows::new(at_home(), [click(), click()]).await;
    windows.opens(Window::Voice).await;
    assert_eq!(windows.page().options(WHEN).1, Some(ALWAYS));
    assert!(windows.sound.is_open());

    windows.choose(WHEN, HELD).await;
    assert_eq!(windows.page().options(WHEN).1, Some(HELD));
    assert!(!windows.sound.is_open(), "nothing is heard before they hold them");
    windows.says("Baja el volumen.").await;
    windows.pass(10.0).await;
    assert!(windows.did().is_empty() && windows.orders().is_empty());
    windows.holds_and_says(NOTE).await;
    assert_eq!(windows.does().await, ["click"]);
    windows.ends(1).await;
    assert!(!windows.sound.is_open());

    let mut windows = windows.again([click()]).await;
    windows.pass(5.0).await;
    assert_eq!(windows.page().options(WHEN).1, Some(HELD));
    assert!(windows.sound.opened.borrow().is_empty(), "nor does the next one listen");

    windows.choose(WHEN, ALWAYS).await;
    windows.hears_them().await;
    windows.says(NOTE).await;
    assert_eq!(windows.does().await, ["click"]);
}

async fn with_which_microphone() {
    let heard_with = |windows: &Windows| windows.sound.opened.borrow().last().cloned().flatten();
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::Voice).await;
    assert_eq!(windows.page().options(MICROPHONE).1, Some("System default"));
    assert_eq!(heard_with(&windows), None);
    for (name, id) in [("MacBook Pro Microphone", "1"), ("Studio Display Microphone", "2")] {
        windows.choose(MICROPHONE, name).await;
        windows.hears_them().await;
        assert_eq!(heard_with(&windows).as_deref(), Some(id));
    }
    let mut windows = windows.again([]).await;
    assert_eq!(heard_with(&windows).as_deref(), Some("2"));
    assert_eq!(windows.page().options(MICROPHONE).1, Some("Studio Display Microphone"));
    // It is not there today, and what they chose holds for when it is.
    windows.own.microphones.pop();
    let page = windows.page();
    let gone = (
        vec!["System default", "MacBook Pro Microphone", "One that is not connected"],
        2,
    );
    assert_eq!(page.options(MICROPHONE), (gone.0.clone(), Some(gone.0[gone.1])));
    windows.choose(MICROPHONE, "One that is not connected").await;
    assert_eq!(windows.view().settings.microphone.as_deref(), Some("2"));
    windows.choose(MICROPHONE, "System default").await;
    windows.hears_them().await;
    assert_eq!(heard_with(&windows), None);
}

async fn which_tab() {
    let does = || lines(0.1, 0.1, ["DONE There is nothing to do."]);
    let mut settings = at_home();
    settings.live = false;
    let mut windows = Windows::new(settings, [does()]).await;
    let tabs = with_tabs(&windows);
    windows.opens(Window::Voice).await;
    windows.types("dos");
    windows.ends(1).await;
    assert_eq!((tabs[1].done(), windows.model.turns()), (vec!["AXPress".into()], 0));

    windows.turn(NUMBERS, false).await;
    let mut windows = windows.again([does()]).await;
    let tabs = with_tabs(&windows);
    assert!(!windows.page().is_on(NUMBERS));
    windows.types("uno");
    windows.ends(1).await;
    assert_eq!(
        (tabs[0].done(), windows.model.turns()),
        (vec![], 1),
        "it is a word like any other"
    );
    windows.turn(NUMBERS, true).await;
    windows.types("dos");
    windows.ends(2).await;
    assert_eq!((tabs[1].done(), windows.model.turns()), (vec!["AXPress".into()], 1));
}

async fn in_which_voice() {
    let answer = || lines(0.6, 0.3, [&*format!("DONE {ANSWER}")]);
    let mut windows = Windows::new(at_home(), [answer(), answer(), answer()]).await;
    windows.opens(Window::Voice).await;
    assert!(!windows.page().has(VOICE) && !windows.page().has(SPEED));
    windows.says(ASKS).await;
    windows.ends(1).await;
    windows.pass(1.0).await;
    assert!(windows.sound.read.take().is_empty(), "not before they want it");

    windows.turn(ALOUD, true).await;
    windows.says(ASKS).await;
    windows.ends(2).await;
    windows.pass(1.0).await;
    assert_eq!(windows.sound.read.take(), [ANSWER]);
    windows.sound.speaks.set(false);

    let sample = "Hello, I'm Dardo. I have sent the message to Ada.";
    windows.turn(HEAR, true).await;
    assert_eq!(windows.sound.read.take(), [sample]);
    assert!(windows.page().is_on(HEAR));
    windows.turn(HEAR, false).await;
    assert!(!windows.sound.speaks.get() && !windows.page().is_on(HEAR));

    let sam = Voice {
        id: "Sam en-US".into(),
        name: "Sam".into(),
        language: "en-US".into(),
        kind: Kind::Usual,
    };
    windows.own.voices.as_mut().unwrap().push(sam);
    for name in ["Sam", "Samantha", "Sam"] {
        windows.choose(VOICE, name).await;
        assert_eq!(windows.sound.read.take(), [sample], "they hear it at once");
        let id = windows.sound.reading.borrow().voice.clone();
        assert_eq!(id, Some(format!("{name} en-US")));
    }
    let mut rates = vec![];
    for speed in ["Slow", "Normal", "Fast"] {
        windows.choose(SPEED, speed).await;
        assert_eq!(windows.sound.read.take(), [sample]);
        rates.push(windows.sound.reading.borrow().rate);
    }
    assert!(rates[0] < rates[1] && rates[1] < rates[2], "{rates:?}");
    windows.choose(VOICE, MORE).await;
    let leads = |todo: &Todo| matches!(todo, Todo::Browse(page) if page.starts_with("x-apple.systempreferences:"));
    assert!(windows.asked.iter().any(leads));
    assert_eq!(
        windows.page().options(VOICE).1,
        Some("Sam"),
        "nothing is chosen by that"
    );

    let mut windows = windows.again([answer()]).await;
    assert!(windows.page().is_on(ALOUD));
    assert_eq!(windows.page().options(SPEED).1, Some("Fast"));
    windows.says(ASKS).await;
    windows.ends(1).await;
    windows.pass(1.0).await;
    let reading = windows.sound.reading.take();
    assert_eq!((&*reading.text, reading.voice.as_deref()), (ANSWER, Some("Sam en-US")));
    assert!(reading.rate > rates[1]);
    windows.turn(ALOUD, false).await;
    assert!(!windows.sound.speaks.get(), "in the middle of a word");
}

async fn a_voice_that_is_not_here() {
    let mut settings = at_home();
    settings.speaks = true;
    let mut windows = Windows::new(settings, []).await;
    windows.opens(Window::Voice).await;
    let voices = windows.own.voices.as_mut().unwrap();
    let samantha = voices.iter_mut().find(|voice| voice.name == "Samantha").unwrap();
    samantha.kind = Kind::Small;
    windows.press(FETCH).await;
    assert!(matches!(&windows.asked[..], [Todo::Fetch(voice)] if voice.name == "Samantha"));
    assert!(!windows.page().has(FETCH), "it is on its way");
    let mut voices = windows.own.voices.clone().unwrap();
    windows.own.fetched(voices.clone());
    assert!(windows.page().has(FETCH), "it did not come, and they can press again");
    assert!(windows.page().words().contains(&"It did not arrive. Try again"));
    voices.iter_mut().for_each(|voice| voice.kind = Kind::Usual);
    windows.own.fetched(voices);
    assert_eq!(windows.page().options(VOICE).1, Some("Samantha"));
}

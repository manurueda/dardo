//! The page "General".

use dardo_app::{Settings, Used};
use dardo_language::{ENGLISH, Written};
use dardo_protocol::brain::End;
use dardo_stage::TextSize;
use dardo_ui::testing::host::{Login, Trouble};
use dardo_ui::testing::options::Is;
use dardo_ui::testing::{Todo, Window};
use dardo_voice::login_item::State;
use futures_util::FutureExt;

use super::{Proof, SIX_KEYS, Windows, at_home};
use crate::together::SCREEN;
use crate::together::behind::with_buttons;
use crate::together::world::{NOTE, USED, lines};

const BEHIND: &str = ENGLISH.window.works_behind;
const SIZE: &str = ENGLISH.window.text_size;
const LANGUAGE: &str = ENGLISH.window.language;
const LOGIN: &str = ENGLISH.window.at_login;
const ARROW: &str = ENGLISH.window.arrow;
const LIST: &str = ENGLISH.list.in_corner;
const LIMITS: &str = ENGLISH.limits.shows;
const ASKS: &str = "¿Cuándo viene Ada?";

const MODEL: &str = ENGLISH.who_thinks.model;
const EFFORT: &str = ENGLISH.who_thinks.effort;
const LEAVES: &str = "Something can be read under it, and a second press leaves it as it was";

pub(super) const PROOFS: &[Proof] = &[
    (
        &[
            (Is::Button, SIX_KEYS[0], "It thinks, and goes on thinking"),
            (Is::Button, SIX_KEYS[1], LEAVES),
            (Is::Button, SIX_KEYS[2], LEAVES),
            (Is::Button, SIX_KEYS[3], LEAVES),
            (Is::Button, SIX_KEYS[4], LEAVES),
            (Is::Button, SIX_KEYS[5], LEAVES),
        ],
        || each_key_can_be_left_again().boxed_local(),
    ),
    (
        &[
            (Is::Choice, MODEL, "That one thinks from the next order on"),
            (Is::Choice, EFFORT, "It thinks so much from the next order on"),
        ],
        || who_and_how_much().boxed_local(),
    ),
    (
        &[(Is::Switch, BEHIND, "On, their pointer stays theirs. Off, it uses that")],
        || with_whose_pointer().boxed_local(),
    ),
    (&[(Is::Choice, SIZE, "What it answers is so large from now on")], || {
        how_large().boxed_local()
    }),
    (
        &[(Is::Choice, LANGUAGE, "The windows and the cards are in it at once")],
        || in_which_language().boxed_local(),
    ),
    (
        &[(
            Is::Switch,
            LOGIN,
            "macOS is asked for it, and what it says stands there",
        )],
        || at_login().boxed_local(),
    ),
    (
        &[(
            Is::Switch,
            ARROW,
            "Off, it comes when it has something to say, and goes again",
        )],
        || without_the_arrow().boxed_local(),
    ),
    (
        &[(Is::Switch, LIST, "Off, nothing of the list stays in the corner")],
        || in_the_corner().boxed_local(),
    ),
    (
        &[(Is::Switch, LIMITS, "On, one knows how much of the plan is used")],
        || beside_the_icon().boxed_local(),
    ),
];

async fn each_key_can_be_left_again() {
    let says = lines(0.1, 0.0, ["Yes."]);
    let mut windows = Windows::new(at_home(), [says.clone(), says]).await;
    windows.opens(Window::General).await;
    let before = windows.whole();
    for key in &SIX_KEYS[1..] {
        windows.press(key).await;
        let there = windows.whole();
        assert_ne!(there, before, "{key}: there is nothing under it");
        windows.press(key).await;
        assert_eq!(windows.whole(), before, "{key}");
    }
    windows.press(SIX_KEYS[0]).await;
    windows.pass(5.0).await;
    let thinker = windows.view().thinker.expect("somebody thinks");
    assert_eq!((thinker.provider.id, thinker.can), ("claude-code", true));
    assert_eq!(windows.whole(), before);
}

async fn who_and_how_much() {
    let answer = || lines(0.6, 0.1, ["DONE Ada comes at nine."]);
    let mut windows = Windows::new(at_home(), [answer(), answer(), answer()]).await;
    windows.opens(Window::General).await;
    let before = windows.whole();
    windows.says(ASKS).await;
    windows.ends(1).await;
    let first = windows.thinks.borrow().clone();
    windows.choose(MODEL, "Opus 5.6").await;
    windows.choose(EFFORT, "High").await;
    let shown = windows.view().thinker.map(|now| (now.model, now.effort));
    let chosen = ("claude-opus-5-6".to_owned(), Some("high".to_owned()));
    assert_eq!(shown, Some(chosen.clone()));
    windows.says(ASKS).await;
    windows.ends(2).await;
    let asked = (format!("claude-code:{}", chosen.0), chosen.1);
    assert_eq!(*windows.thinks.borrow(), asked);

    let mut windows = windows.again([answer(), answer()]).await;
    // What there is to choose is asked for once the page opens.
    windows.opens(Window::General).await;
    assert_eq!(windows.page().options(MODEL).1, Some("Opus 5.6"));
    assert_eq!(windows.page().options(EFFORT).1, Some("High"));
    windows.says(ASKS).await;
    windows.ends(1).await;
    assert_eq!(*windows.thinks.borrow(), asked);
    windows.choose(MODEL, "Sonnet 5.6").await;
    windows.choose(EFFORT, "Low").await;
    assert_eq!(windows.whole(), before);
    windows.says(ASKS).await;
    windows.ends(2).await;
    assert_eq!(*windows.thinks.borrow(), first);
}

async fn with_whose_pointer() {
    let click = || lines(0.6, 0.1, ["click 40 20", "DONE It is there."]);
    let (world, [button, _]) =
        with_buttons(["New note", "New chat"], SCREEN, at_home(), [click(), click(), click()]).await;
    let mut windows = Windows::of(world);
    windows.opens(Window::General).await;
    windows.says(NOTE).await;
    assert_eq!(windows.does().await, ["click"], "with their pointer");
    windows.ends(1).await;

    windows.turn(BEHIND, true).await;
    let how = "It works behind your windows and tells you when it is done.";
    assert!(windows.page().words().contains(&how));
    windows.says(NOTE).await;
    windows.ends(2).await;
    assert_eq!(button.done(), ["AXPress"]);
    assert!(windows.did().is_empty(), "their pointer is where it was");

    windows.turn(BEHIND, false).await;
    windows.says(NOTE).await;
    assert_eq!(windows.does().await, ["click"], "with their pointer again");
    windows.ends(3).await;

    windows.turn(BEHIND, true).await;
    let windows = windows.again([click()]).await;
    assert!(windows.page().is_on(BEHIND));
    windows.says(NOTE).await;
    windows.ends(1).await;
    assert_eq!(windows.orders(), [(NOTE.into(), End::Done)]);
    assert!(windows.did().is_empty(), "nor does the next one take it");
}

async fn how_large() {
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::General).await;
    let sizes = [
        ("Large", TextSize::Large),
        ("Extra large", TextSize::ExtraLarge),
        ("Standard", TextSize::Standard),
        ("Large", TextSize::Large),
    ];
    for (option, size) in sizes {
        windows.choose(SIZE, option).await;
        assert_eq!(windows.page().options(SIZE).1, Some(option));
        assert_eq!(windows.read().text_size, size);
    }
    let windows = windows.again([]).await;
    assert_eq!(windows.page().options(SIZE).1, Some("Large"));
    assert_eq!(windows.read().text_size, TextSize::Large);
}

async fn in_which_language() {
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::General).await;
    let english = windows.whole();
    // Each has its own name, so whoever cannot read the page finds theirs.
    for language in Written::all() {
        let name = windows
            .view()
            .shown_in
            .map_or(LANGUAGE, |now| now.texts().window.language);
        windows.choose(name, language.name()).await;
        assert_eq!(windows.view().shown_in, Some(language));
        let texts = &language.texts().window;
        assert_eq!(windows.page().options(texts.language).1, Some(language.name()));
        assert!(windows.page().has(texts.arrow), "{:?}", language.name());
    }
    let last = Written::all().last().unwrap();
    let mut windows = windows.again([]).await;
    windows.opens(Window::General).await;
    assert_eq!(windows.view().shown_in, Some(last));
    let texts = &last.texts().window;
    windows.choose(texts.language, texts.as_this_mac).await;
    assert_eq!(windows.whole(), english, "this Mac is in English");
}

async fn at_login() {
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::General).await;
    assert!(!windows.page().is_on(LOGIN));
    windows.turn(LOGIN, true).await;
    assert!(matches!(windows.asked[..], [Todo::OpenAtLogin(true)]));
    windows.own.login = Login {
        state: State::On,
        trouble: None,
    };
    assert!(windows.page().is_on(LOGIN));
    windows.turn(LOGIN, false).await;
    assert!(matches!(
        windows.asked[..],
        [Todo::OpenAtLogin(true), Todo::OpenAtLogin(false)]
    ));
    let trouble = Trouble {
        wanted: false,
        why: "Not permitted".into(),
    };
    windows.own.login.trouble = Some(trouble);
    let page = windows.page();
    assert!(page.is_on(LOGIN), "it is as macOS has it");
    assert!(page.words().contains(&"Could not turn it off: Not permitted"));
}

async fn without_the_arrow() {
    let answer = || lines(0.6, 0.1, ["DONE Ada comes at nine."]);
    let mut windows = Windows::new(at_home(), [answer(), answer()]).await;
    windows.opens(Window::General).await;
    assert!(!windows.read().is_hidden);
    windows.turn(ARROW, false).await;
    windows.pass(30.0).await;
    assert!(windows.read().is_hidden, "at once, and for as long as nothing happens");

    let mut windows = windows.again([answer()]).await;
    windows.pass(30.0).await;
    assert!(windows.read().is_hidden, "nor does the next one show it");
    windows.says(ASKS).await;
    windows.sees(|read| !read.is_hidden && read.bubble.is_some()).await;
    windows.ends(1).await;
    windows.pass(60.0).await;
    assert!(windows.read().is_hidden, "it has said it, and goes");

    windows.turn(ARROW, true).await;
    assert!(!windows.read().is_hidden);
}

async fn in_the_corner() {
    let settings = Settings {
        to_do: vec!["Call Nora".into()],
        ..at_home()
    };
    let mut windows = Windows::new(settings, []).await;
    windows.opens(Window::General).await;
    windows.pass(30.0).await;
    let small = windows.read().small.expect("it is in the corner");
    assert!(small.contains("Call Nora"), "{small}");
    windows.turn(LIST, false).await;
    assert_eq!(windows.read().small, None);
    let mut windows = windows.again([]).await;
    windows.pass(30.0).await;
    assert_eq!(windows.read().small, None, "nor does the next one show it");
    windows.turn(LIST, true).await;
    assert_eq!(windows.read().small, Some(small));
}

async fn beside_the_icon() {
    let is_known = |windows: &Windows| matches!(windows.view().used, Used::So(limit) if limit.percent == USED);
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::General).await;
    windows.pass(5.0).await;
    assert_eq!(windows.view().used, Used::Unknown, "nobody asks for what nobody wants");
    windows.turn(LIMITS, true).await;
    windows.pass(5.0).await;
    assert!(is_known(&windows), "{:?}", windows.view().used);
    let mut windows = windows.again([]).await;
    windows.pass(5.0).await;
    assert!(is_known(&windows), "{:?}", windows.view().used);
    windows.turn(LIMITS, false).await;
    assert_eq!(windows.view().used, Used::Unknown);
}

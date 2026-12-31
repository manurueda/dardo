//! The page "Privacy".

use dardo_language::ENGLISH;
use dardo_protocol::brain::End;
use dardo_server::ask;
use dardo_ui::testing::options::Is;
use dardo_ui::testing::{Shown, Window};
use dardo_usage::EVERY;
use futures_util::FutureExt;
use serde_json::{Value, json};
use tokio::time::{pause, resume};

use super::{Proof, Windows, at_home};
use crate::brains::NO_PORT;
use crate::together::world::{NOTE, World, lines};

const KEEPS: &str = ENGLISH.window.keep;
const RECORDS: &str = ENGLISH.window.record;
const DELETES: &str = ENGLISH.window.delete_recorded;
const READS: &str = ENGLISH.window.read_what_is_sent;
const TELLS: &str = ENGLISH.window.usage;
const SEES: &str = ENGLISH.window.see_what_was_sent;
const BACK: &str = ENGLISH.window.back;
const SCREENSHOTS: &str = ENGLISH.window.in_screenshots;
const PROGRAMS: &str = ENGLISH.window.programs;
const ADDS: &str = ENGLISH.window.add_to_claude;

pub(super) const PROOFS: &[Proof] = &[
    (
        &[(
            Is::Switch,
            KEEPS,
            "On, it is there after a new start. Off, all of it is gone at once",
        )],
        || what_they_asked().boxed_local(),
    ),
    (
        &[
            (
                Is::Switch,
                RECORDS,
                "On, their voice is in a folder of theirs. Off, no more of it is",
            ),
            (Is::Button, DELETES, "Nothing of it is left"),
        ],
        || their_voice().boxed_local(),
    ),
    (
        &[(Is::Button, READS, "The window that says who gets what comes")],
        || who_gets_what().boxed_local(),
    ),
    (
        &[
            (
                Is::Switch,
                TELLS,
                "On, a few numbers go every five minutes. Off, nothing goes",
            ),
            (Is::Button, SEES, "Each of them stands there as it went"),
            (Is::Button, BACK, "From there to the settings"),
            (Is::Esc, "Esc", "The same"),
        ],
        || how_it_is_used().boxed_local(),
    ),
    (
        &[(
            Is::Switch,
            SCREENSHOTS,
            "Off, no picture of the screen has anything of Dardo",
        )],
        || in_a_picture_of_the_screen().boxed_local(),
    ),
    (
        &[
            (
                Is::Switch,
                PROGRAMS,
                "On, another program can ask it for something. Off, it is refused",
            ),
            (Is::Button, ADDS, "Claude Code is one of them from then on"),
        ],
        || another_program().boxed_local(),
    ),
];

async fn what_they_asked() {
    let click = || lines(0.6, 0.1, ["click 40 20", "DONE It is there."]);
    let mut windows = Windows::new(at_home(), [click()]).await;
    windows.opens(Window::Privacy).await;
    windows.turn(KEEPS, true).await;
    windows.says(NOTE).await;
    windows.ends(1).await;
    windows.pass(2.0).await;
    assert!(!windows.files_with(NOTE).is_empty());

    let mut windows = windows.again([click()]).await;
    assert!(windows.page().is_on(KEEPS));
    windows.ends(1).await;
    assert_eq!(windows.orders(), [(NOTE.into(), End::Done)], "it is there the next day");
    windows.turn(KEEPS, false).await;
    windows.pass(2.0).await;
    assert_eq!(windows.files_with(NOTE), [""; 0]);
    assert!(windows.orders().is_empty());
    windows.says(NOTE).await;
    windows.ends(1).await;
    windows.pass(2.0).await;
    assert_eq!(windows.files_with(NOTE), [""; 0]);

    let windows = windows.again([]).await;
    windows.pass(2.0).await;
    assert!(!windows.page().is_on(KEEPS));
    assert!(windows.orders().is_empty());
}

async fn their_voice() {
    let answer = || lines(0.6, 0.1, ["DONE Ada comes at nine."]);
    let mut windows = Windows::new(at_home(), [answer(), answer(), answer()]).await;
    windows.opens(Window::Privacy).await;
    windows.says("¿Cuándo viene Ada?").await;
    windows.ends(1).await;
    windows.pass(2.0).await;
    assert!(windows.recordings() == 0 && !windows.page().has(DELETES));

    windows.turn(RECORDS, true).await;
    windows.says("¿Cuándo viene Nora?").await;
    windows.ends(2).await;
    windows.pass(2.0).await;
    assert_eq!(windows.recordings(), 1);
    windows.press(DELETES).await;
    windows.pass(2.0).await;
    assert_eq!(windows.recordings(), 0);
    assert!(windows.page().is_on(RECORDS) && !windows.page().has(DELETES));

    let mut windows = windows.again([answer(), answer()]).await;
    windows.says("¿Cuándo viene Theo?").await;
    windows.ends(1).await;
    windows.pass(2.0).await;
    assert_eq!(windows.recordings(), 1, "the next one goes on with it");
    windows.turn(RECORDS, false).await;
    assert!(windows.page().has(DELETES), "what is there stays until they delete it");
    windows.says("¿Cuándo viene Marta?").await;
    windows.ends(2).await;
    windows.pass(2.0).await;
    assert_eq!(windows.recordings(), 1);
    windows.press(DELETES).await;
    windows.pass(2.0).await;
    assert_eq!(windows.recordings(), 0);
}

async fn who_gets_what() {
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::Privacy).await;
    windows.press(READS).await;
    assert_eq!(windows.shown, Shown::Window(Window::FirstSteps));
    let words = windows.page().words().join("\n");
    assert!(words.contains("pictures of your screen to Claude"), "{words}");
}

async fn how_it_is_used() {
    let answer = || lines(0.6, 0.1, ["DONE Ada comes at nine."]);
    let world = World::with_letters(at_home(), [answer(), answer(), answer()]).await;
    let mut windows = Windows::of(world);
    let letters = windows.letters.clone().unwrap();
    let five_minutes = EVERY.as_secs_f64() + 5.0;
    windows.opens(Window::Privacy).await;
    windows.says("¿Cuándo viene Ada?").await;
    windows.ends(1).await;
    windows.pass(five_minutes).await;
    assert!(letters.posts().is_empty(), "nobody has said yes: {:?}", letters.posts());
    windows.press(SEES).await;
    assert!(windows.page().words().contains(&ENGLISH.window.for_example));
    windows.press(BACK).await;

    windows.turn(TELLS, true).await;
    windows.says("¿Cuándo viene Nora?").await;
    windows.ends(2).await;
    windows.pass(five_minutes).await;
    let posts = letters.posts();
    assert!(!posts.is_empty());
    let text = format!("{posts:?}");
    assert!(
        !["Ada", "Nora", "nueve", "nine"].iter().any(|word| text.contains(word)),
        "{text}"
    );

    windows.press(SEES).await;
    let page = windows.page();
    let letters_there = page.0.iter().filter_map(|row| row.letter.as_deref());
    let read: Vec<Value> = letters_there
        .map(|letter| serde_json::from_str(letter).unwrap())
        .collect();
    for letter in posts.iter().flatten() {
        assert!(read.contains(letter), "{letter} is not in {read:?}");
    }
    windows.press(BACK).await;
    assert!(windows.page().has(TELLS));
    windows.press(SEES).await;
    windows.press("Esc").await;
    assert!(windows.page().has(TELLS));

    let mut windows = windows.again([answer()]).await;
    assert!(windows.page().is_on(TELLS));
    windows.turn(TELLS, false).await;
    let until_now = letters.posts().len();
    windows.says("¿Cuándo viene Theo?").await;
    windows.pass(five_minutes).await;
    assert_eq!(letters.posts().len(), until_now);
    let windows = windows.again([]).await;
    windows.pass(five_minutes).await;
    assert!(!windows.page().is_on(TELLS));
    assert_eq!(letters.posts().len(), until_now);
}

/// What macOS makes of it is tried with its windows: `mac/stage/tests/windows.rs`.
async fn in_a_picture_of_the_screen() {
    let is_there = |windows: &Windows| !windows.read().is_kept_from_others;
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::Privacy).await;
    assert!(windows.page().is_on(SCREENSHOTS) && is_there(&windows));
    windows.turn(SCREENSHOTS, false).await;
    assert!(!is_there(&windows));
    let mut windows = windows.again([]).await;
    assert!(!windows.page().is_on(SCREENSHOTS) && !is_there(&windows));
    windows.turn(SCREENSHOTS, true).await;
    assert!(is_there(&windows));
}

async fn another_program() {
    /// Whoever asks is another process, which the clock of a test cannot wait for.
    async fn asks(windows: &Windows) -> Result<Option<Value>, String> {
        resume();
        let answer = ask(windows.home.path(), NO_PORT, json!({"op": "see"}), &|_| {}).await;
        pause();
        answer
    }
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::Privacy).await;
    assert!(!windows.page().is_on(PROGRAMS) && !windows.page().has(ADDS));
    let refusal = asks(&windows).await.unwrap_err();
    assert!(refusal.contains("turn that on in its Settings"), "{refusal}");

    windows.turn(PROGRAMS, true).await;
    let seen = asks(&windows).await.unwrap().expect("the app is there");
    assert!(seen["app"] == "Editor" && seen["jpeg"].is_string(), "{seen}");
    windows.press(ADDS).await;
    assert!(windows.view().added_to_claude);
    assert!(windows.page().words().contains(&"Added") && !windows.page().has(ADDS));

    let mut windows = windows.again([]).await;
    assert!(windows.page().is_on(PROGRAMS));
    assert!(asks(&windows).await.is_ok());
    windows.turn(PROGRAMS, false).await;
    assert!(asks(&windows).await.is_err());
}

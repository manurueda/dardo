//! The page "History".

use dardo_app::{Rehearsal, Settings};
use dardo_hands::To;
use dardo_language::ENGLISH;
use dardo_ui::testing::options::Is;
use dardo_ui::testing::{Todo, Window};
use futures_util::FutureExt;

use super::{Proof, THEIRS, Windows, at_home};
use crate::together::world::{NOTE, lines};

const SEARCH: &str = ENGLISH.window.search_history;
const ALL: &str = ENGLISH.window.delete_all;
const CANCEL: &str = ENGLISH.window.cancel;
const DELETE: &str = ENGLISH.window.delete;
const COPY: &str = ENGLISH.window.copy;
const REHEARSE: &str = ENGLISH.window.rehearse;
const BACK: &str = ENGLISH.window.back;

const ASKS: &str = "Recuerda que mi jefa es Ada.";
const REMEMBERS: &str = "Mi jefa es Ada";

pub(super) const PROOFS: &[Proof] = &[
    (
        &[
            (Is::Row, THEIRS, "All there is to know of that one"),
            (Is::Button, BACK, "All of them once more"),
            (Is::Esc, "Esc", "The same, and what they look for goes"),
            (Is::Field, SEARCH, "Only those with these words"),
            (Is::Return, SEARCH, "They stay as they are"),
        ],
        || one_of_them().boxed_local(),
    ),
    (
        &[
            (Is::Button, COPY, "All of it can be pasted where they ask for help"),
            (Is::Button, REHEARSE, "It is shown on the screen, and nothing is done"),
        ],
        || that_one_again().boxed_local(),
    ),
    (
        &[
            (Is::Row, ALL, "It asks first"),
            (Is::Button, CANCEL, "All of it stays"),
            (
                Is::Button,
                DELETE,
                "Nothing of it is left, nor of what it remembers and has recorded",
            ),
        ],
        || all_of_it().boxed_local(),
    ),
];

/// They have asked for two things.
async fn with_two() -> Windows {
    let settings = Settings {
        record: true,
        records_voice: true,
        ..at_home()
    };
    let remembers = format!("remember \"{REMEMBERS}.\"");
    let replies = [
        lines(0.6, 0.1, ["click 40 20", "DONE It is there."]),
        lines(0.6, 0.1, [&*remembers, "DONE Tu jefa es Ada."]),
        // Whoever only shows it is asked in other words.
        lines(0.6, 0.1, ["click 40 20", "done \"It is there.\""]),
    ];
    let mut windows = Windows::new(settings, replies).await;
    windows.opens(Window::History).await;
    windows.says(NOTE).await;
    windows.ends(1).await;
    windows.says(ASKS).await;
    windows.ends(2).await;
    windows.pass(2.0).await;
    windows.did();
    windows
}

impl Windows {
    fn lists(&self, said: &str) -> bool {
        self.page().words().contains(&said)
    }
}

async fn one_of_them() {
    let mut windows = with_two().await;
    assert!(windows.lists(NOTE) && windows.lists(ASKS));
    windows.write(SEARCH, "ADA").await;
    windows.enter(SEARCH).await;
    assert!(!windows.lists(NOTE) && windows.lists(ASKS));
    windows.press("Esc").await;
    assert!(windows.lists(NOTE));
    for back in [BACK, "Esc"] {
        windows.press(NOTE).await;
        assert!(!windows.lists(ASKS));
        let words = windows.page().words().join("\n");
        assert!(words.contains("Clicked") && words.contains("Said"), "{words}");
        windows.press(back).await;
        assert!(windows.lists(NOTE) && windows.lists(ASKS));
    }
}

async fn that_one_again() {
    let mut windows = with_two().await;
    windows.press(NOTE).await;
    windows.press(COPY).await;
    let [Todo::Copy(text)] = &windows.asked[..] else {
        panic!("nothing to copy")
    };
    assert!(text.starts_with(NOTE) && text.contains("click 40 20"), "{text}");
    windows.press(REHEARSE).await;
    windows.pass(20.0).await;
    let clicks = windows.clicks();
    assert!(
        !clicks.is_empty() && clicks.iter().all(|(_, to)| *to == To::Nowhere),
        "{clicks:?}"
    );
    assert_eq!(windows.view().rehearsal, Some(Rehearsal::Done));
}

async fn all_of_it() {
    let mut windows = with_two().await;
    for words in [NOTE, ASKS, REMEMBERS] {
        assert!(!windows.files_with(words).is_empty(), "{words}: {:?}", windows.orders());
    }
    windows.press(ALL).await;
    windows.press(CANCEL).await;
    assert!(windows.lists(NOTE) && windows.lists(ALL));
    windows.press(ALL).await;
    windows.press(DELETE).await;
    windows.pass(2.0).await;
    assert!(!windows.lists(NOTE) && windows.lists("Nothing yet"));
    for words in [NOTE, ASKS, REMEMBERS] {
        assert_eq!(windows.files_with(words), [""; 0], "{words}");
    }
    assert_eq!(windows.recordings(), 0);
    let windows = windows.again([]).await;
    windows.pass(2.0).await;
    assert!(windows.lists("Nothing yet"));
}

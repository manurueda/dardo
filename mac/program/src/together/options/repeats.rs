//! The glass under the rings: what goes on by itself.

use dardo_app::Settings;
use dardo_language::ENGLISH;
use dardo_protocol::brain::{Repeat, RepeatUntil};
use dardo_ui::testing::Shown;
use dardo_ui::testing::options::Is;
use futures_util::FutureExt;

use super::{Proof, THEIRS, Windows, at_home};
use crate::together::world::lines;

const EVERY: &str = ENGLISH.repeats.every;
const NOW: &str = ENGLISH.repeats.at_once;
const STOP: &str = ENGLISH.repeats.stop;
const STOPS_IT: &str = ENGLISH.repeats.they_stop_it;
const IS_SO: &str = ENGLISH.repeats.it_is_so;

pub(super) const PROOFS: &[Proof] = &[
    (
        &[
            (Is::Row, THEIRS, "What can be changed of that one, and folded once more"),
            (Is::Seconds, EVERY, "It comes so often from now on"),
            (Is::Button, NOW, "It is done at once"),
            (Is::Button, STOP, "It is over, and only that one"),
        ],
        || how_often().boxed_local(),
    ),
    (
        &[
            (Is::Button, IS_SO, "It ends once that has happened"),
            (Is::Button, "{}:00", "It ends at that hour"),
            (Is::Button, STOPS_IT, "It does not end by itself"),
        ],
        || until_when().boxed_local(),
    ),
];

impl Windows {
    fn goes_on(&self) -> Vec<Repeat> {
        self.view().repeats.to_vec()
    }
}

async fn how_often() {
    let begins = [
        lines(0.6, 0.1, ["every 600 tell \"Look at the plan\"", "DONE I tell you."]),
        lines(0.6, 0.1, ["every 1800 tell \"Drink water\"", "DONE I tell you."]),
    ];
    let settings = Settings {
        live: false,
        ..at_home()
    };
    let mut windows = Windows::new(settings, begins).await;
    windows.types("tell me every 10 minutes to look at the plan");
    windows.ends(1).await;
    windows.types("tell me every 30 minutes to drink water");
    windows.ends(2).await;
    windows.pass(1.0).await;
    assert_eq!(windows.goes_on().len(), 2);
    windows.shown = Shown::Repeats;
    assert!(!windows.page().has(STOP));
    windows.press("Look at the plan").await;
    assert!(windows.page().has(STOP));
    windows.press("Look at the plan").await;
    assert!(!windows.page().has(STOP));

    windows.press("Look at the plan").await;
    windows.set(EVERY, 300).await;
    let plan = |windows: &Windows| {
        let all = windows.goes_on();
        all.into_iter().find(|one| one.what == "Look at the plan")
    };
    assert_eq!(plan(&windows).unwrap().every, 300);
    windows.press(NOW).await;
    windows.pass(2.0).await;
    let read = format!("{:?}", windows.read());
    assert!(read.contains("Look at the plan"), "{read}");
    windows.pass(20.0).await;
    windows.press(STOP).await;
    assert!(plan(&windows).is_none());
    assert_eq!(windows.goes_on().len(), 1, "the other one goes on");
}

async fn until_when() {
    let begins = lines(
        0.6,
        0.1,
        [
            "every 600 look \"Has Ada written?\" until \"Ada has written\"",
            "DONE I look.",
        ],
    );
    let settings = Settings {
        live: false,
        ..at_home()
    };
    let mut windows = Windows::new(settings, [begins]).await;
    windows.types("look every 10 minutes whether Ada has written");
    windows.ends(1).await;
    windows.pass(1.0).await;
    windows.shown = Shown::Repeats;
    let until = |windows: &Windows| windows.goes_on()[0].until.clone();
    assert!(matches!(until(&windows), Some(RepeatUntil::Is(_))));
    windows.press("22:00").await;
    assert!(
        matches!(until(&windows), Some(RepeatUntil::At(_))),
        "{:?}",
        until(&windows)
    );
    windows.press(STOPS_IT).await;
    assert_eq!(until(&windows), None);
    windows.press(IS_SO).await;
    assert!(matches!(until(&windows), Some(RepeatUntil::Is(is)) if is == "Ada has written"));
}

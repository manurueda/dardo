//! All the settings in a row: pressed faster than anything can follow, changed all
//! at once, and changed while Dardo is at something.

use std::collections::BTreeSet;
use std::iter;

use dardo_app::{Settings, Thinks};
use dardo_language::ENGLISH;
use dardo_protocol::brain::End;
use dardo_ui::testing::Window;
use dardo_ui::testing::options::{Is, One, Use};

use super::{OF_WHO_THINKS, Windows, at_home};
use crate::together::world::{NOTE, lines};

const PAGES: [Window; 4] = [Window::General, Window::Voice, Window::BeforeItActs, Window::Privacy];

/// What macOS alone knows, and what goes on for a while.
const NO_SETTINGS: [&str; 2] = ["Open at login", "Hear the voice"];
/// The first hides the others of its page, and the second calls all of them something else.
const LAST: [(Window, &str); 2] = [
    (Window::BeforeItActs, ENGLISH.window.when_it_acts),
    (Window::General, ENGLISH.window.language),
];

impl Windows {
    /// What they can choose on this page, as it is now.
    fn settings_here(&self) -> Vec<One> {
        let mut all = self.at().all();
        all.retain(|one| {
            let is_setting = matches!(one.found.is, Is::Switch | Is::Choice | Is::Seconds);
            let is_theirs = one.found.made.starts_with(OF_WHO_THINKS);
            is_setting && !is_theirs && !NO_SETTINGS.contains(&&*one.found.name)
        });
        all
    }

    /// All that they have chosen. What Dardo has told them so far is no choice of theirs.
    fn chosen(&self) -> (Settings, Option<Thinks>) {
        let view = self.view();
        let settings = Settings {
            known_lights: BTreeSet::default(),
            ..(*view.settings).clone()
        };
        (settings, view.thinker)
    }

    /// One of them that is not in `changed`, and none of the last ones.
    fn next_setting(&self, changed: &BTreeSet<String>) -> Option<String> {
        let mut names = self.settings_here().into_iter().map(|one| one.found.name);
        let is_last = |name: &str| LAST.iter().any(|(_, last)| *last == name);
        names.find(|name| !changed.contains(name) && !is_last(name))
    }

    /// Something else than now, if there is anything else to choose.
    async fn changes(&mut self, name: &str) -> bool {
        let before = self.chosen();
        let here = self.settings_here();
        let Some(one) = here.iter().find(|one| one.found.name == name) else {
            return false;
        };
        for does in &one.uses {
            does.run(&mut self.own);
            self.comes_of_it().await;
            if self.chosen() != before {
                return true;
            }
        }
        panic!("{name}: nothing comes of it");
    }
}

/// Both ways, one way and the other.
fn ways(one: &One) -> Vec<Use> {
    match &one.uses[0] {
        Use::Turn(turn, on) => vec![Use::Turn(turn.clone(), *on), Use::Turn(turn.clone(), !on)],
        _ => one.uses.clone(),
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_last_of_twenty_quick_presses_holds() {
    let mut windows = Windows::new(at_home(), []).await;
    for page in PAGES {
        windows.opens(page).await;
        for one in windows.settings_here() {
            let ways = ways(&one);
            let (before, _) = windows.chosen();
            for does in ways.iter().cycle().take(20).chain([ways.last().unwrap()]) {
                does.run(&mut windows.own);
            }
            windows.comes_of_it().await;
            let quickly = windows.chosen();
            for does in [&ways[0], ways.last().unwrap()] {
                does.run(&mut windows.own);
                windows.comes_of_it().await;
            }
            assert_eq!(windows.chosen(), quickly, "{:?}", one.found);
            windows.own.change(move |settings| *settings = before);
            windows.comes_of_it().await;
        }
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn all_of_them_changed_are_there_after_a_new_start() {
    let mut windows = Windows::new(at_home(), []).await;
    let mut changed = BTreeSet::new();
    for page in PAGES {
        windows.opens(page).await;
        // One can bring others: the voice that reads aloud, and how fast.
        while let Some(name) = windows.next_setting(&changed) {
            assert!(windows.changes(&name).await, "{name}");
            changed.insert(name);
        }
    }
    for (page, name) in LAST {
        windows.opens(page).await;
        assert!(windows.changes(name).await, "{name}");
    }
    assert!(changed.len() > 15, "{changed:?}");
    windows.pass(1.0).await;
    let then = windows.chosen();
    let windows = windows.again([]).await;
    assert_eq!(windows.chosen(), then);
}

/// Each is pressed after the first thing that it did, and pressed back.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_change_meanwhile_ends_nothing() {
    let mut windows = Windows::new(at_home(), []).await;
    let mut names = vec![];
    for page in PAGES {
        windows.opens(page).await;
        names.extend(windows.settings_here().into_iter().map(|one| (page, one.found.name)));
    }
    let mut ended = vec![];
    for (page, name) in names {
        let goes_on = lines(
            0.6,
            2.0,
            ["click 40 20", "press escape", "press tab", "DONE It is there."],
        );
        let mut windows = Windows::new(at_home(), [goes_on]).await;
        windows.opens(page).await;
        windows.types(NOTE);
        assert_eq!(windows.does().await, ["click"]);
        windows.changes(&name).await;
        let view = windows.ends(1).await;
        let did = windows.did();
        if view.orders[0].ended != End::Done || did != ["escape", "tab"] {
            ended.push((name, view.orders[0].ended, did));
        }
    }
    assert!(ended.is_empty(), "{ended:#?}");
}

/// They let it go by itself, and take that back before it does.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_turn_off_while_it_counts_does_not_go() {
    let texts = &ENGLISH.window;
    let click = lines(0.6, 0.0, ["click 40 20", "DONE It is done."]);
    let leaves = lines(0.6, 0.0, ["DONE I leave it."]);
    // To pay it is written once more, as in the proof of "Pay".
    let bill = ("Pagar 41,20 €", "Paga la factura.", 2);
    let delete = ("Delete account", "Pulsa ese botón de ahí.", 1);
    for ((button, said, times), asks) in [(bill, false), (bill, true), (delete, true)] {
        let replies = iter::repeat_n(click.clone(), times).chain([leaves.clone()]);
        let settings = Settings {
            pays: true,
            countdown: 10,
            ..at_home()
        };
        let mut windows = Windows::with(button, settings, replies).await;
        windows.opens(Window::BeforeItActs).await;
        windows.says(said).await;
        windows
            .sees(|read| read.notice.is_some() || read.payment == Some("counts"))
            .await;
        match asks {
            true => windows.choose(texts.when_it_acts, texts.ask_me).await,
            false => windows.turn(texts.pays, false).await,
        }
        windows.pass(30.0).await;
        assert!(windows.did().is_empty(), "{said} It asks for all: {asks}");
        assert_eq!(windows.read().notice, None);
    }
}

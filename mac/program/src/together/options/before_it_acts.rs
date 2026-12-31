//! The page "Before it acts".

use std::fs;
use std::time::Duration;

use dardo_app::Settings;
use dardo_kernel::testing::Reply;
use dardo_language::ENGLISH;
use dardo_ui::testing::Window;
use dardo_ui::testing::options::Is;
use futures_util::FutureExt;
use tokio::time::Instant;

use super::{Proof, Windows, at_home};
use crate::together::marked::{PASSWORD, kept, shows_the_form};
use crate::together::world::lines;

const WAYS: &str = ENGLISH.window.when_it_acts;
const COUNTS: &str = ENGLISH.window.count_down;
const ASKS: &str = ENGLISH.window.ask_me;
const AT_ONCE: &str = ENGLISH.window.at_once;
const SECONDS: &str = ENGLISH.window.to_cancel;
const SENDS: &str = ENGLISH.window.sends;
const PAYS: &str = ENGLISH.window.pays;
const SIGNS_IN: &str = ENGLISH.window.signs_in;

/// Nobody said that it deletes something.
const SAID: &str = "Pulsa ese botón de ahí.";
const BILL: &str = "Paga la factura.";

pub(super) const PROOFS: &[Proof] = &[
    (
        &[(
            Is::Choice,
            WAYS,
            "It gives them some seconds, waits for a yes, or does it",
        )],
        || what_comes_before().boxed_local(),
    ),
    (
        &[(Is::Seconds, SECONDS, "So long they can cancel, and no longer")],
        || how_long().boxed_local(),
    ),
    (&[(Is::Switch, SENDS, "Off, no message leaves without a yes")], || {
        what_they_wanted_sent().boxed_local()
    }),
    (
        &[(
            Is::Switch,
            PAYS,
            "On, it pays what they asked it to, after three seconds at least",
        )],
        || what_they_wanted_paid().boxed_local(),
    ),
    (
        &[(
            Is::Switch,
            SIGNS_IN,
            "On, it types the password that they gave it, and off it asks",
        )],
        || a_password_that_they_gave().boxed_local(),
    ),
];

fn click() -> Reply {
    lines(0.6, 0.0, ["click 40 20", "DONE It is done."])
}

/// What comes of their no.
fn leaves_it() -> Reply {
    lines(0.6, 0.0, ["DONE I leave it."])
}

/// What they see of it before it happens.
#[derive(Debug, PartialEq)]
enum Sees {
    /// It goes by itself after so many seconds.
    Counts(u64),
    Question,
    Nothing,
}

impl Windows {
    /// They say this, and it comes to the click or to a question.
    async fn sees_after(&self, said: &str) -> Sees {
        self.says(said).await;
        let mut told = None;
        for _ in 0..600 {
            self.pass(0.05).await;
            let read = self.read();
            if read.asks.is_some() || read.payment == Some("asks") {
                self.pass(30.0).await;
                assert!(self.did().is_empty(), "nobody has said yes");
                return Sees::Question;
            }
            if read.notice.is_some() || read.payment == Some("counts") {
                told.get_or_insert_with(Instant::now);
            }
            if self.did() == ["click"] {
                let waited = told.map(|told: Instant| told.elapsed() + Duration::from_millis(500));
                return waited.map_or(Sees::Nothing, |waited| Sees::Counts(waited.as_secs()));
            }
        }
        let did = &self.view().orders[0].did;
        let asked: Vec<_> = (0..self.model.turns()).map(|turn| self.model.prompt(turn)).collect();
        panic!("nothing came of {said:?}: {:?}, {did:?}, {asked:#?}", self.orders());
    }

    /// They say yes, and it is done.
    async fn after_a(&self, yes: &str) {
        self.says(yes).await;
        assert_eq!(self.does().await, ["click"]);
        self.pass(2.0).await;
    }

    /// They paid that more than an hour ago. Within the hour it could be the same one
    /// that they want, and Dardo asks.
    fn has_paid_long_ago(&self) {
        let mut files = kept(self.home.path()).into_iter();
        let last = files.find(|(name, _)| name.ends_with("last-payment.json"));
        fs::write(last.expect("it knows when that was").0, "1700000000").unwrap();
    }
}

async fn what_comes_before() {
    let mut windows = Windows::with("Delete account", at_home(), [click(), click(), click()]).await;
    windows.opens(Window::BeforeItActs).await;
    assert_eq!(
        windows.page().options(WAYS),
        (vec![COUNTS, ASKS, AT_ONCE], Some(COUNTS))
    );
    assert_eq!(windows.sees_after(SAID).await, Sees::Counts(3));
    windows.ends(1).await;

    windows.choose(WAYS, ASKS).await;
    let page = windows.page();
    assert_eq!(page.options(WAYS).1, Some(ASKS));
    assert!(![SECONDS, SENDS, PAYS, SIGNS_IN].iter().any(|name| page.has(name)));
    assert_eq!(windows.sees_after(SAID).await, Sees::Question);
    windows.after_a("Sí.").await;

    windows.choose(WAYS, AT_ONCE).await;
    assert!(!windows.page().has(SECONDS));
    assert_eq!(windows.sees_after(SAID).await, Sees::Nothing);
    windows.ends(3).await;

    let mut windows = windows.again([click()]).await;
    assert_eq!(windows.page().options(WAYS).1, Some(AT_ONCE));
    assert_eq!(windows.sees_after(SAID).await, Sees::Nothing);
    windows.ends(1).await;
    windows.choose(WAYS, ASKS).await;
    let mut windows = windows.again([click(), click()]).await;
    assert_eq!(windows.sees_after(SAID).await, Sees::Question);
    windows.after_a("Sí.").await;
    windows.choose(WAYS, COUNTS).await;
    assert_eq!(windows.sees_after(SAID).await, Sees::Counts(3));
}

async fn how_long() {
    let mut windows = Windows::with("Delete account", at_home(), [click(), click()]).await;
    windows.opens(Window::BeforeItActs).await;
    for (place, seconds) in [7, 1].into_iter().enumerate() {
        windows.set(SECONDS, seconds).await;
        assert_eq!(windows.page().seconds(SECONDS).now, seconds);
        assert_eq!(windows.sees_after(SAID).await, Sees::Counts(seconds.into()));
        windows.ends(place + 1).await;
    }
    windows.set(SECONDS, 10).await;
    let windows = windows.again([click()]).await;
    assert_eq!(windows.page().seconds(SECONDS).now, 10);
    assert_eq!(windows.sees_after(SAID).await, Sees::Counts(10));
}

async fn what_they_wanted_sent() {
    let mut windows = Windows::with("Send", at_home(), [click(), click()]).await;
    windows.opens(Window::BeforeItActs).await;
    assert!(windows.page().is_on(SENDS));
    assert_eq!(
        windows.sees_after("Mándale un mensaje a Ada: llego tarde.").await,
        Sees::Nothing
    );
    windows.ends(1).await;
    windows.turn(SENDS, false).await;
    assert_eq!(
        windows.sees_after("Mándale un mensaje a Nora: llego tarde.").await,
        Sees::Question
    );
    windows.after_a("Sí.").await;

    let mut windows = windows.again([click(), leaves_it(), click()]).await;
    assert!(!windows.page().is_on(SENDS));
    assert_eq!(
        windows.sees_after("Mándale un mensaje a Theo: llego tarde.").await,
        Sees::Question
    );
    windows.says("No.").await;
    windows.pass(10.0).await;
    assert!(windows.did().is_empty() && windows.read().asks.is_none());
    windows.turn(SENDS, true).await;
    assert_eq!(
        windows.sees_after("Mándale un mensaje a Marta: llego tarde.").await,
        Sees::Nothing
    );
}

async fn what_they_wanted_paid() {
    // These words go out without a picture, and without one no click is run: it is written once more.
    let replies = [click(), click(), leaves_it(), click(), click()];
    let mut windows = Windows::with("Pagar 41,20 €", at_home(), replies).await;
    windows.opens(Window::BeforeItActs).await;
    assert!(!windows.page().is_on(PAYS));
    assert_eq!(windows.sees_after(BILL).await, Sees::Question);
    windows.says("No.").await;
    windows.pass(10.0).await;
    assert!(windows.did().is_empty() && windows.read().asks.is_none());

    windows.turn(PAYS, true).await;
    windows.set(SECONDS, 1).await;
    let how = |seconds| format!("Only what you asked for, always with {seconds} seconds to say “cancel”");
    assert!(windows.page().words().contains(&&*how(3)));
    assert_eq!(windows.sees_after(BILL).await, Sees::Counts(3));
    windows.pass(5.0).await;

    windows.has_paid_long_ago();
    let mut windows = windows.again([click(), click()]).await;
    assert!(windows.page().is_on(PAYS));
    windows.set(SECONDS, 10).await;
    assert_eq!(windows.sees_after(BILL).await, Sees::Counts(10));
    windows.pass(5.0).await;

    windows.has_paid_long_ago();
    let mut windows = windows.again([click(), click()]).await;
    windows.turn(PAYS, false).await;
    assert_eq!(windows.sees_after(BILL).await, Sees::Question);
}

async fn a_password_that_they_gave() {
    let types = || lines(0.6, 0.0, [&*format!("type \"{PASSWORD}\""), "DONE It is there."]);
    let said = format!("Write {PASSWORD} there");
    let settings = Settings {
        live: false,
        ..at_home()
    };
    let mut windows = Windows::new(settings, [types(), types()]).await;
    windows.opens(Window::BeforeItActs).await;
    assert!(!windows.page().is_on(SIGNS_IN));
    shows_the_form(&windows, 2).await;
    windows.types(&said);
    windows.is_asked().await;
    windows.pass(20.0).await;
    assert!(windows.did().is_empty(), "nobody has said yes");
    windows.types("no");
    windows.pass(5.0).await;

    windows.turn(SIGNS_IN, true).await;
    let windows = windows.again([types()]).await;
    assert!(windows.page().is_on(SIGNS_IN));
    shows_the_form(&windows, 2).await;
    windows.types(&said);
    windows.ends(1).await;
    assert_eq!(windows.did().concat(), PASSWORD);
    assert_eq!(windows.read().asks, None);
}

//! What is paid is not paid once more by itself, also with "Payments" on.

use dardo_gate::{Came, Earlier, Wanted};
use dardo_protocol::Payment;

use super::money::{asks_by, gate_at, terminal, yes_man};
use super::*;

/// "Pay €20 to Ana" was pressed before this.
fn pressed(name: &str, came: Came, wanted: Wanted) -> Earlier {
    let part = |after: &str| Some(name.split_once(after)?.1.split(' ').next()?.to_owned());
    Earlier {
        button: Some(element("AXButton", name)),
        payment: Payment {
            amount: part("€").map(|sum| format!("€{sum}")),
            to: part(" to "),
            ..Payment::default()
        },
        came,
        wanted,
    }
}

/// How the payment by `line` on this goes after that one. It says the same whatever they chose for the rest.
async fn goes(pays: bool, before: Option<Earlier>, line: &str, name: &str) -> String {
    let mut all = BTreeSet::new();
    for asks in WAYS {
        let mut desk = desk();
        desk.settings.asks = asks;
        desk.settings.may.pays = pays;
        let asked_for = AskedFor::in_words("buy the ticket to Lugo").with_earlier(Vec::from_iter(before.clone()));
        desk.user.asked_for.replace(asked_for);
        judged(&desk.gate(), "", line, Some(&button(name))).await;
        all.insert(desk.heard()[1..].join(" | "));
    }
    assert_eq!(all.len(), 1, "{before:?}, then {name}: {all:?}");
    all.pop_first().unwrap()
}

const SEEMS: &str = "and it seems to be paid.";
const UNSURE: &str = "and I can't tell whether it was paid.";

#[tokio::test]
async fn what_can_be_paid_already_waits_and_says_so() {
    use Came::{Nothing, Paid, Unknown};
    use Wanted::{Again, Else, More, Same};
    for (then, came, wanted, now, says) in [
        // The model presses twice, or the shop has the pay button on its next page.
        ("Pay €62.50", Paid, More, "Pay €62.50", Some(SEEMS)),
        ("Buy now", Paid, More, "Complete booking", Some(SEEMS)),
        ("Pay €62.50", Paid, More, "Place order", Some(SEEMS)),
        // They say it all once more. By now it costs something else.
        ("Pay €62.50", Paid, Again, "Pay €62.50", Some(SEEMS)),
        ("Pay €62.50", Paid, Again, "Pay €64.10", Some(SEEMS)),
        ("Pay €62.50", Unknown, Again, "Pay €64.10", Some(UNSURE)),
        // The model can be wrong about what was refused. They know that.
        ("Pay €62.50", Nothing, Again, "Pay €62.50", Some("")),
        // Other words of theirs, and it can be the same all the same.
        ("Pay €62.50", Paid, Else, "Pay €62.50", Some(SEEMS)),
        ("Pay €20 to Ana", Paid, Else, "Pay €20 to Ana", Some(SEEMS)),
        ("Buy now", Unknown, Else, "Complete booking", Some(UNSURE)),
        // The next bill.
        ("Pay €62.50", Paid, More, "Pay €18", None),
        ("Pay €62.50", Paid, Else, "Pay €18", None),
        ("Pay €62.50", Unknown, Else, "Pay €18", None),
        ("Buy now", Paid, Else, "Complete booking", None),
        // Each says itself who gets it.
        ("Pay €20 to Ana", Paid, Again, "Pay €20 to Theo", None),
        ("Pay €20 to Ana", Unknown, More, "Pay €20 to Theo", None),
        // Not in their very words: Nora can be the name that the bank has for Ana.
        ("Pay €20 to Ana", Unknown, Same, "Pay €20 to Nora", Some(UNSURE)),
    ] {
        let case = format!("{then} {came:?}, {wanted:?}, then {now}");
        let heard = goes(true, Some(pressed(then, came, wanted)), "click 5 5", now).await;
        let before = match says {
            Some("") => "asked: ".to_owned(),
            Some(says) => format!("asked: I have pressed “{then}” already, {says} "),
            None => "announced: ".to_owned(),
        };
        assert!(heard.starts_with(&before), "{case}: {heard}");
        assert!(says != Some("") || !heard.contains("already"), "{case}: {heard}");
        // Without "Payments" they are asked as ever, and hear the same of it.
        let heard = goes(false, Some(pressed(then, came, wanted)), "click 5 5", now).await;
        let before = before.replace("announced", "asked");
        assert!(heard.starts_with(&before), "{case}: {heard}");
    }
}

/// The gravest of them is said.
#[tokio::test]
async fn of_several_the_one_that_is_paid_is_told() {
    let desk = &mut desk();
    desk.settings.may.pays = true;
    let before = [("Buy", Came::Paid), ("Order", Came::Unknown), ("Pay", Came::Nothing)];
    let earlier = before.map(|(name, came)| pressed(name, came, Wanted::Again)).to_vec();
    let asked_for = AskedFor::in_words("buy the ticket to Lugo").with_earlier(earlier);
    desk.user.asked_for.replace(asked_for);
    judged(&desk.gate(), "", "click 5 5", Some(&button("Pay €62.50"))).await;
    let heard = desk.heard();
    assert!(heard[1].contains(&format!("“Buy” already, {SEEMS}")), "{heard:?}");
}

/// The second click of a double one can pay once more.
#[tokio::test]
async fn a_double_click_never_pays_by_itself() {
    for (line, how) in [("click 5 5", "announced: "), ("double 5 5", "asked: ")] {
        let heard = goes(true, None, line, "Pay €62.50").await;
        assert!(heard.starts_with(how), "{line}: {heard}");
    }
}

/// The page has gone on, and nobody can say that they paid nothing.
#[tokio::test]
async fn nobody_says_that_nothing_was_paid_after_an_earlier_one() {
    for (before, gone) in [(None, true), (Some(Came::Paid), false), (Some(Came::Nothing), false)] {
        let desk = desk();
        let earlier = before.map(|came| pressed("Pay €62.50", came, Wanted::Again));
        let asked_for = AskedFor::in_words("buy the ticket to Lugo").with_earlier(Vec::from_iter(earlier));
        desk.user.asked_for.replace(asked_for);
        desk.user.says.replace(Some(Reply::Gone));
        let verdict = judged(&desk.gate_alone(), "", "click 5 5", Some(&button("Pay €62.50"))).await;
        assert_eq!((verdict.action, verdict.gone), (Action::Deny, gone), "{before:?}");
    }
}

/// Their order goes to the program that carries it out, in their own words. Not once more for what Dardo has paid itself.
#[tokio::test]
async fn an_order_in_a_text_waits_behind_a_payment_for_it() {
    let words = "buy two tickets for the ferry and tell me when they are here";
    let line = "type \"Buy two tickets for the ferry, and tell me when they are here.\\n\"";
    for (before, is_asked) in [
        (None, false),
        (Some((Came::Paid, Wanted::Again)), true),
        (Some((Came::Unknown, Wanted::More)), true),
        (Some((Came::Nothing, Wanted::Again)), false),
        (Some((Came::Paid, Wanted::Else)), false),
    ] {
        for (asks, risk) in WAYS.iter().flat_map(|asks| [Some(4.0), None].map(|risk| (*asks, risk))) {
            let earlier = before.map(|(came, wanted)| pressed("Pay €62.50", came, wanted));
            let asked_for = AskedFor::in_words(words).with_earlier(Vec::from_iter(earlier));
            let desk = yes_man(asks, Looked::Never, asked_for);
            let asked = asks_by(&gate_at(&desk, risk), &desk, &[line], &terminal()).await;
            assert_eq!(asked, [is_asked], "{before:?} {asks:?} {risk:?}");
        }
    }
}

//! Words for money on what moves none.
//!
//! "Save this card for future payments", "Don't transfer data", and "Delete all users" in a dialog that offers to
//! transfer what is theirs: each was taken for a payment. Whoever has to say "yes, pay" to things like these learns
//! to say it to anything.
//!
//! `words.rs` says what a text speaks of, wherever that stands. Here is what it means on something to press, as far
//! as its own words make that clear. A sum on it ends all doubt: then it may pay.

use std::sync::LazyLock;

use dardo_lines::Element;
use dardo_lines::buttons::{fills_a_basket, goes_on, keeps};
use regex::{Captures, Regex};

use crate::asked_for::AskedFor;
use crate::effect::{Effect, Effects};
use crate::linear::build;
use crate::spoken::{pattern, plain, whole};
use crate::word_tables::misread as tables;
use crate::words::{as_read, backs_out, button_does, effects, has_an_amount, risky_words, speaks_of_money};

/// What a press does there, by its words.
pub(crate) struct Meant {
    /// The same one, with only the words that say so.
    pub on: Element,
    /// No money goes out by it, whatever else is written there.
    pub pays_nothing: bool,
}

impl Meant {
    pub(crate) fn of(on: &Element, asked: &AskedFor) -> Meant {
        let has_a_sum = has_an_amount(&on.dialog) || on.names().into_iter().any(has_an_amount);
        // "Transfer the file to Ana", and the button says "Transfer". A bank has a sum there.
        let of_things = || asked.moves_a_file() || !asked.speaks_of_paying() && moves_things(&on.dialog);
        let is_of_things = !has_a_sum && of_things();
        let read = |name: &String| as_meant(name, is_of_things);
        let mut meant = Element {
            title: read(&on.title),
            label: read(&on.label),
            placeholder: read(&on.placeholder),
            help: read(&on.help),
            id: read(&on.id),
            ..on.clone()
        };
        let pays_nothing = pays_nothing(on, &meant, has_a_sum);
        if says_that_it_does_not(on, has_a_sum) || is_a_choice(on) {
            meant.dialog.clear();
        } else if !has_a_sum && !pays_nothing && (is_of_things || moves_things(&on.dialog)) {
            meant.dialog = without_a_transfer(&on.dialog);
        }
        Meant {
            on: meant,
            pays_nothing,
        }
    }
}

/// `is_of_things`: "Transfer" moves things there, and no money.
fn as_meant(name: &str, is_of_things: bool) -> String {
    if has_an_amount(name) {
        return name.to_owned();
    }
    let text = as_read(name);
    let left = without_what_it_leaves(&text);
    let mut meant = String::new();
    let mut at = 0;
    let left = left.as_deref().unwrap_or(&text);
    for between in BETWEEN.find_iter(left) {
        meant += &part_as_meant(&left[at..between.start()], is_of_things);
        meant += between.as_str();
        at = between.end();
    }
    meant += &part_as_meant(&left[at..], is_of_things);
    // As the app writes it, when all of it counts.
    if meant == text { name.to_owned() } else { meant }
}

/// "Save and pay" are two.
static BETWEEN: LazyLock<Regex> = LazyLock::new(|| build(tables::BETWEEN));

static GOES_AHEAD: LazyLock<Regex> = LazyLock::new(|| any_of(tables::GOES_AHEAD));

static WALLETS: LazyLock<Regex> = LazyLock::new(|| any_of(&[tables::WALLETS]));

/// `part`: one of the things that a name says.
fn part_as_meant(part: &str, is_of_things: bool) -> String {
    static OF_PAYING: LazyLock<Regex> = LazyLock::new(|| {
        let (whole, anywhere) = (tables::OF_PAYING.join("|"), tables::OF_PAYING_ANYWHERE.join("|"));
        build(&format!(
            r"\b(?:{whole})\b|{anywhere}|^\s*(?:{})\s*$",
            tables::PAGES_OF_THEM
        ))
    });
    let is_moved = is_of_things && !speaks_of_money(&without_a_transfer(part)) || moves_things(part);
    let part = match GOES_AHEAD.is_match(&WALLETS.replace_all(part, " ")) {
        // "Confirm payment method" may be the last word on it.
        true => part.to_owned(),
        false => without_its_object(&OF_PAYING.replace_all(part, " ")),
    };
    if is_moved { without_a_transfer(&part) } else { part }
}

/// "Save card for future" of "Save card for future payments". Only what is paid goes, and never a word that pays.
fn without_its_object(part: &str) -> String {
    static KEEPS: LazyLock<Regex> = LazyLock::new(|| any_of(tables::KEEPS));
    static KEEPS_BEHIND: LazyLock<Regex> = LazyLock::new(|| any_of(tables::KEEPS_BEHIND));
    static IS_CHEAPER: LazyLock<Regex> = LazyLock::new(|| build(&format!("^(?:{})", tables::IS_CHEAPER)));
    static PAYMENTS: LazyLock<Regex> =
        LazyLock::new(|| build(&format!(r"(\bto )?\b(?:{})\b", tables::PAYMENTS.join("|"))));
    static PUTS_INTO_ONE: LazyLock<Regex> = LazyLock::new(|| any_of(tables::PUTS_INTO_A_WALLET));
    let at = match KEEPS.find(part) {
        Some(verb) if !IS_CHEAPER.is_match(&part[verb.start()..]) => verb.end(),
        None if KEEPS_BEHIND.is_match(part) => 0,
        _ => return part.to_owned(),
    };
    let (before, behind) = part.split_at(at);
    // "Save it to purchase later" has a verb there.
    let is_a_verb = |found: &Captures| found.get(1).is_some();
    let behind = PAYMENTS.replace_all(behind, |found: &Captures| match is_a_verb(found) {
        true => found[0].to_owned(),
        false => " ".to_owned(),
    });
    let part = format!("{before}{behind}");
    match PUTS_INTO_ONE.is_match(&part) {
        true => WALLETS.replace_all(&part, " ").into_owned(),
        false => part,
    }
}

/// "Don't data" of "Don't transfer data". `None`: it says no such thing.
fn without_what_it_leaves(name: &str) -> Option<String> {
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| build(&format!(r"^\s*(?:{})", tables::LEAVES_IT)));
    static BEHIND: LazyLock<Regex> = LazyLock::new(|| build(&format!("^(?:{})", tables::LEAVES_IT_BEHIND)));
    let (at, end) = match BEFORE.find(name) {
        Some(no) => {
            let rest = &name[no.end()..];
            let left = risky_words(rest).filter(|word| word.start == 0);
            (no.end(), no.end() + left.map(|word| word.end).max()?)
        }
        None => {
            let mut left = risky_words(name).filter(|word| BEHIND.is_match(&name[word.end..]));
            left.next().map(|word| (word.start, word.end))?
        }
    };
    Some(format!("{} {}", &name[..at], &name[end..]))
}

/// It backs out, or says itself that it does not do what the dialog is about. "Never pay for shipping again" is no such
/// thing, with what that costs beside it.
fn says_that_it_does_not(on: &Element, has_a_sum: bool) -> bool {
    backs_out(on.name()) || !has_a_sum && without_what_it_leaves(&as_read(on.name())).is_some()
}

/// "Transfer data to another user", and nothing of money.
fn moves_things(text: &str) -> bool {
    static THINGS: LazyLock<Regex> = LazyLock::new(|| pattern(tables::MOVES_THINGS));
    static OF_A_BANK: LazyLock<Regex> = LazyLock::new(|| any_of(&[tables::OF_A_BANK]));
    let text = plain(text);
    let mut moved = THINGS.find_iter(&text).peekable();
    let is_there = moved.peek().is_some();
    is_there && moved.all(|it| !OF_A_BANK.is_match(it.as_str())) && !speaks_of_money(&without_a_transfer(&text))
}

/// It sends them.
fn without_a_transfer(text: &str) -> String {
    static TRANSFER: LazyLock<Regex> = LazyLock::new(|| any_of(&[crate::word_tables::TRANSFER]));
    TRANSFER.replace_all(&as_read(text), " send ").into_owned()
}

/// To tick, or to open and choose from. What it is chosen for comes later, and by another button.
fn is_a_choice(on: &Element) -> bool {
    is_a_box(on) || ["AXPopUpButton", "combobox"].contains(&on.role.as_str())
}

/// A check box or one of several to choose from.
fn is_a_box(on: &Element) -> bool {
    ["AXCheckBox", "AXRadioButton", "checkbox", "radio"].contains(&on.role.as_str())
}

/// `meant`: the same one, with what its names mean.
fn pays_nothing(on: &Element, meant: &Element, has_a_sum: bool) -> bool {
    static PAYS_BY_ITSELF: LazyLock<Regex> = LazyLock::new(|| any_of(tables::PAYS_BY_ITSELF));
    static IS_SOLD: LazyLock<Regex> = LazyLock::new(|| any_of(tables::IS_SOLD));
    let names = on.names();
    let commits = |name: &&str| has_an_amount(name) || PAYS_BY_ITSELF.is_match(&as_read(name));
    if is_a_box(on) && !names.iter().any(commits) {
        return true;
    }
    // What is only near it says nothing of it.
    if on.name().is_empty() {
        return false;
    }
    let does = |name: &str| effects(name).into_iter().chain(button_does(name));
    let does: Effects = meant.names().into_iter().flat_map(does).collect();
    let ends = || does.contains(&Effect::Deletes) || does.contains(&Effect::Leaves);
    // "Remove ads" is something to buy.
    let is_sold = || {
        names
            .iter()
            .chain([&&*on.dialog])
            .any(|text| IS_SOLD.is_match(&as_read(text)))
    };
    let is_clear = || only_keeps(on.name(), has_a_sum) || fills_a_basket(on.name());
    !does.contains(&Effect::Pays) && (is_clear() || ends() && !has_a_sum && !is_sold())
}

/// It keeps what stands there, and goes on at most: "Save card", "Save and continue". One that says no more than "Save"
/// can be for a transfer of each month, when there is a sum beside it.
fn only_keeps(name: &str, has_a_sum: bool) -> bool {
    static KEEPS_THIS: LazyLock<Regex> = LazyLock::new(|| whole(&format!("(?:{})", tables::KEEPS_THIS.join("|"))));
    let (mut has_kept, mut says_more) = (false, false);
    for part in BETWEEN
        .split(&plain(name))
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        match part {
            _ if KEEPS_THIS.is_match(part) && !GOES_AHEAD.is_match(part) => (has_kept, says_more) = (true, true),
            _ if keeps(part) => has_kept = true,
            _ if goes_on(part) => says_more = true,
            _ => return false,
        }
    }
    has_kept && (says_more || !has_a_sum)
}

/// Any of these, as words of their own.
fn any_of(words: &[&str]) -> Regex {
    build(&format!(r"\b(?:{})\b", words.join("|")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::element;

    fn meant(name: &str) -> String {
        as_meant(name, false).split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn what_is_paid_is_no_payment() {
        for (name, says) in [
            ("Save card for future payments", "save card for"),
            ("Save my info for faster checkout", "save my info for"),
            ("Guardar para futuros pagos", "guardar para"),
            ("Guardar para próximas compras", "guardar para"),
            ("Enregistrer la carte pour mes achats", "enregistrer la carte pour mes"),
            ("Karte für Zahlungen speichern", "karte für speichern"),
            ("Add to Apple Pay", "add to"),
            ("Payment methods", ""),
            ("Payments & subscriptions", "& subscriptions"),
            ("Historial de pagos", ""),
            ("Restore Purchases", ""),
            ("支払い方法", ""),
            ("Cancel transfer", "cancel"),
            ("Checkout branch", ""),
            // The words of money are what it does.
            ("Save and pay", "Save and pay"),
            ("Guardar y pagar", "Guardar y pagar"),
            ("Save card and confirm payment", "Save card and confirm payment"),
            ("Save 20% on this purchase", "Save 20% on this purchase"),
            ("Save it to purchase later", "Save it to purchase later"),
            ("Save to complete purchase", "Save to complete purchase"),
            ("Confirm payment method", "Confirm payment method"),
            ("Use Apple Pay", "Use Apple Pay"),
            ("Checkout", "Checkout"),
            ("Payment", "Payment"),
            ("Send", "Send"),
            // A sum ends all doubt.
            ("Save this payment of $20", "Save this payment of $20"),
        ] {
            assert_eq!(meant(name), says, "{name}");
        }
    }

    #[test]
    fn what_a_name_says_no_to_it_does_not_do() {
        for (name, does) in [
            ("Don't transfer data", &[][..]),
            ("Don’t Send", &[]),
            ("Do not delete", &[]),
            ("No enviar", &[]),
            ("Ne pas envoyer", &[]),
            ("Nicht löschen", &[]),
            ("Não enviar", &[]),
            ("Не отправлять", &[]),
            ("不发送", &[]),
            ("送信しない", &[]),
            ("삭제하지 않기", &[]),
            ("Don't pay now, pay later", &[Effect::Pays]),
            ("No, delete it", &[Effect::Deletes]),
            ("Don't save and delete", &[Effect::Deletes]),
        ] {
            let does: Effects = does.iter().copied().collect();
            assert_eq!(effects(&meant(name)), does, "{name}");
        }
    }

    #[test]
    fn a_transfer_moves_what_stands_beside_it() {
        for (name, does) in [
            ("Transfer data", Effect::Sends),
            ("Transfer ownership", Effect::Sends),
            ("Transfer my number to this phone", Effect::Sends),
            ("Transferir archivos", Effect::Sends),
            ("Transférer les données", Effect::Sends),
            ("Transfer", Effect::Pays),
            ("Transfer funds", Effect::Pays),
            ("Transfer to savings", Effect::Pays),
            ("Transfer balance to project", Effect::Pays),
            ("Transferir dinero", Effect::Pays),
        ] {
            assert_eq!(effects(&meant(name)), [does].into(), "{name}");
        }
    }

    /// It says all that it does, whatever is written around it.
    #[test]
    fn who_keeps_ticks_or_deletes_something_pays_nothing() {
        let (sale, plain) = ("Pay now to finish. Total: $25.00", "Google Pay. Pay faster everywhere.");
        for (role, name, dialog, pays_nothing) in [
            ("AXButton", "Save and continue", sale, true),
            ("AXButton", "Save & Continue", sale, true),
            ("AXButton", "Guardar y continuar", sale, true),
            ("AXButton", "Enregistrer et continuer", sale, true),
            ("AXButton", "Speichern und fortfahren", sale, true),
            ("AXButton", "Save card", sale, true),
            ("AXButton", "Add payment method", sale, true),
            ("AXButton", "Añadir tarjeta", sale, true),
            ("AXButton", "Usar esta dirección", sale, true),
            ("AXButton", "Ajouter une carte", sale, true),
            ("AXButton", "Karte hinzufügen", sale, true),
            ("AXButton", "Add to cart", sale, true),
            ("AXButton", "Save", plain, true),
            ("AXButton", "保存", plain, true),
            ("AXCheckBox", "Save for future payments", sale, true),
            ("AXCheckBox", "Acepto las condiciones de compra", sale, true),
            ("AXCheckBox", "", sale, true),
            ("AXRadioButton", "Pay with a card", sale, true),
            (
                "AXButton",
                "Delete all users",
                "Before you delete them you can transfer their data.",
                true,
            ),
            ("AXButton", "Delete payment method", plain, true),
            (
                "AXButton",
                "Cancel subscription",
                "Your next payment is on Monday.",
                true,
            ),
            // Here it may.
            ("AXButton", "Save", sale, false),
            ("AXButton", "Save and pay", plain, false),
            ("AXButton", "Save and subscribe", plain, false),
            ("AXButton", "Add card and subscribe", plain, false),
            ("AXButton", "Add funds", plain, false),
            ("AXButton", "Update subscription", plain, false),
            ("AXButton", "Continue", plain, false),
            ("AXButton", "OK", plain, false),
            ("AXButton", "", plain, false),
            ("AXButton", "Remove ads", "Pay once, and they are gone.", false),
            ("AXButton", "Delete", "Pay $5 to delete it.", false),
            ("AXCheckBox", "Add insurance for $5", sale, false),
            ("AXCheckBox", "Auto-pay", plain, false),
        ] {
            let on = Element {
                dialog: dialog.into(),
                ..element(role, name)
            };
            let meant = Meant::of(&on, &AskedFor::in_words("buy the ticket"));
            assert_eq!(meant.pays_nothing, pays_nothing, "{on:?}");
        }
    }
}

//! Words for money on what moves none.
//!
//! "Save this card for future payments", "Don't transfer data", and "Delete all users" in a dialog that offers to
//! transfer what is theirs: each was taken for a payment. Whoever has to say "yes, pay" to things like these learns
//! to say it to anything.
//!
//! `words.rs` says what a text speaks of, wherever that stands. Here is what is known to pay nothing, and only when all
//! of a name is known: "Save card and continue" is, and "Save card and subscribe" is not. Whatever has one word more, a
//! sum, or something of money that moves beside it, stays what it was. So what the tables lack costs them one
//! question, and never money.

use std::sync::LazyLock;

use dardo_lines::buttons::{goes_on, keeps, only_fills_a_basket};
use dardo_lines::{Command, Element};
use regex::Regex;

use crate::asked_for::AskedFor;
use crate::effect::{Effect, Effects};
use crate::fields::takes_text;
use crate::linear::build;
use crate::spoken::plain;
use crate::word_tables::TRANSFER;
use crate::word_tables::misread::{self as tables, Keeps};
use crate::words::{
    as_read, backs_out, button_does, effects, has_an_amount, risky_words, speaks_of_money, without_money,
};

/// What a press does there, by its words.
pub(crate) struct Meant {
    /// The same one, with only the words that say so.
    pub on: Element,
    /// No money goes out by it, whatever else is written there.
    pub pays_nothing: bool,
}

impl Meant {
    /// `by`: the line that acts on it.
    pub(crate) fn of(on: &Element, by: &Command, asked: &AskedFor) -> Meant {
        let has_a_sum = has_an_amount(&on.dialog) || on.names().into_iter().any(has_an_amount);
        let mut meant = on.clone();
        // A sum ends all doubt: then "Transfer" is of a bank.
        if !has_a_sum {
            send_what_is_no_money(&mut meant, asked);
        }
        // Return in a field, or in a box to tick, can send all of the page, and what is typed goes to whatever has the keys.
        if takes_text(on) || by.typed().is_some() || by.presses_return() && is_a_choice(on) {
            return Meant {
                on: meant,
                pays_nothing: false,
            };
        }
        for name in names_mut(&mut meant) {
            *name = as_meant(name, on);
        }
        let pays_nothing = pays_nothing(on, &meant, asked, has_a_sum);
        // It backs out, or says itself that it does not do what the dialog is about. "Never pay for shipping again" is
        // no such thing, with what that costs beside it. A menu only opens, and a box that is known only has its tick.
        let leaves_it = !has_a_sum && without_what_it_leaves(&as_read(on.name())).is_some();
        if backs_out(on.name()) || leaves_it || is_a_menu(on) || is_a_box(on) && pays_nothing {
            meant.dialog.clear();
        }
        Meant {
            on: meant,
            pays_nothing,
        }
    }
}

fn names_mut(on: &mut Element) -> [&mut String; 5] {
    [
        &mut on.title,
        &mut on.label,
        &mut on.placeholder,
        &mut on.help,
        &mut on.id,
    ]
}

/// "Transfer" sends the file where they asked for that, or where the dialog says that it is about data.
fn send_what_is_no_money(on: &mut Element, asked: &AskedFor) {
    static ALONE: LazyLock<Regex> = LazyLock::new(|| all_of(&[TRANSFER]));
    let is_theirs = asked.moves_a_file();
    let is_of_things = moves_things(&on.dialog);
    let is_there = is_of_things && !asked.speaks_of_paying();
    let goes = |text: &str| is_theirs && !speaks_of_money(&without_a_transfer(text));
    if goes(&on.dialog) || is_of_things {
        // "Delete them" does not do what else the dialog says that they can.
        on.dialog = match only_ends(on.name()) {
            true => transfers_as(&on.dialog, " "),
            false => without_a_transfer(&on.dialog),
        };
    }
    for name in names_mut(on) {
        if goes(name) || is_there && ALONE.is_match(as_read(name).trim()) {
            *name = without_a_transfer(name);
        }
    }
}

/// `name`: one that `on` goes by.
fn as_meant(name: &str, on: &Element) -> String {
    if name.is_empty() || has_an_amount(name) {
        return name.to_owned();
    }
    let text = as_read(name);
    let left = without_what_it_leaves(&text);
    let said = left.as_deref().unwrap_or(&text);
    match is_a_box(on) {
        true if is_a_known_tick(said, on) => without_money(said),
        false if says_only(said, |part| THINGS.is_match(part)) => without_a_transfer(said),
        false if is_known(said) => without_money(said),
        _ => left.unwrap_or_else(|| name.to_owned()),
    }
}

/// `meant`: the same one, with what its names mean.
fn pays_nothing(on: &Element, meant: &Element, asked: &AskedFor, has_a_sum: bool) -> bool {
    let names = on.names();
    let Some(&name) = names.first() else {
        return false;
    };
    let does = |name: &str| effects(name).into_iter().chain(button_does(name));
    let by_name: Effects = meant.names().into_iter().flat_map(does).collect();
    if by_name.contains(&Effect::Pays) || is_a_menu(on) {
        return false;
    }
    if is_a_box(on) {
        return !names.into_iter().any(has_an_amount) && is_a_known_tick(name, on);
    }
    // What is only near it says nothing of it.
    if on.name().is_empty() {
        return false;
    }
    let around = || names.iter().copied().chain([&*meant.dialog]);
    let is_of_a_card = || speaks_of_what_is_kept(name) || speaks_of_what_is_kept(&meant.dialog);
    let is_kept = || is_of_a_card() || !has_a_sum && asked.is_about_a_card();
    let costs_to_end = || around().any(|text| is_in(&COSTS_TO_END, text));
    only_fills_a_basket(name)
        || only_keeps(name) && !around().any(|text| is_in(&MONEY_GOES, text)) && is_kept()
        || only_ends(name) && !has_a_sum && !costs_to_end()
}

static BETWEEN: LazyLock<Regex> = LazyLock::new(|| build(tables::BETWEEN));
static KEEPS: LazyLock<Regex> =
    LazyLock::new(|| all_of(&tables::KEEPS.iter().map(says_that_it_keeps).collect::<Vec<_>>()));
static SHOWS: LazyLock<Regex> = LazyLock::new(|| all_of(tables::SHOWS));
static TICKS: LazyLock<Regex> = LazyLock::new(|| all_of(tables::TICKS));
static WAYS_TO_PAY: LazyLock<Regex> = LazyLock::new(|| all_of(tables::WAYS_TO_PAY));
static THINGS: LazyLock<Regex> = LazyLock::new(|| {
    let of = [tables::MOVES_THINGS, tables::MOVES_A_NUMBER].map(|moves| format!("{moves}{}", tables::TO_THEM));
    all_of(&of)
});
static OF_WHAT_IS_KEPT: LazyLock<Regex> = LazyLock::new(|| any_of(tables::OF_WHAT_IS_KEPT));
static MONEY_GOES: LazyLock<Regex> = LazyLock::new(|| any_of(tables::MONEY_GOES));
static COSTS_TO_END: LazyLock<Regex> = LazyLock::new(|| any_of(tables::COSTS_TO_END));

/// "Save my card for future payments", in one of the languages.
fn says_that_it_keeps(way: &Keeps) -> String {
    let Keeps {
        verbs,
        it,
        which,
        things,
        behind,
        ..
    } = way;
    let what = format!("(?:(?:{which}) )*(?:{things})(?: (?:{behind}))*");
    match way.ends_with_them {
        false => format!("(?:(?:{verbs}) )?{what}|(?:{verbs})(?: (?:{it}))?(?: (?:{behind}))+"),
        true => format!("{what}(?: (?:{verbs}))?|(?:(?:{it}) )?(?:(?:{behind}) )+(?:{verbs})"),
    }
}

/// All of a text is one of these.
fn all_of<T: AsRef<str>>(ways: &[T]) -> Regex {
    let ways: Vec<&str> = ways.iter().map(AsRef::as_ref).collect();
    build(&format!("^(?:{})$", ways.join("|")))
}

/// Any of these, as words of their own.
fn any_of(words: &[&str]) -> Regex {
    build(&format!(r"\b(?:{})\b", words.join("|")))
}

fn is_in(words: &Regex, text: &str) -> bool {
    words.is_match(&plain(&as_read(text)))
}

/// Each of the things that a name says is one of these. "Save-card" may be the name that a page has for it.
fn says_only(name: &str, is_one: impl Fn(&str) -> bool) -> bool {
    let read = plain(&as_read(name));
    [read.replace('-', " "), read].iter().any(|name| {
        let parts = BETWEEN.split(name).map(str::trim).filter(|part| !part.is_empty());
        let mut parts = parts.peekable();
        parts.peek().is_some() && parts.all(&is_one)
    })
}

/// It pays nothing by its own words. Those around it may say more.
fn is_known(name: &str) -> bool {
    says_only(name, |part| keeps_it(part) || goes_on(part) || SHOWS.is_match(part))
}

/// "Save card", "Save", "Add".
fn keeps_it(part: &str) -> bool {
    keeps(part) || KEEPS.is_match(part)
}

/// It keeps what stands there, and goes on at most: "Save card", "Save and continue".
fn only_keeps(name: &str) -> bool {
    says_only(name, |part| keeps_it(part) || goes_on(part)) && !says_only(name, goes_on)
}

/// It deletes or cancels something, and does no more.
fn only_ends(name: &str) -> bool {
    let ends = |part: &str| {
        let mut does = effects(part).into_iter().chain(button_does(part));
        does.any(|does| [Effect::Deletes, Effect::Leaves].contains(&does))
    };
    says_only(name, |part| ends(part) || goes_on(part)) && !says_only(name, goes_on)
}

/// To tick it is no payment, whatever its page is about. "Recurring payments" pays later, and without them.
fn is_a_known_tick(name: &str, on: &Element) -> bool {
    let is_one_of_several = ["AXRadioButton", "radio"].contains(&on.role.as_str());
    let is_a_way = |part: &str| is_one_of_several && WAYS_TO_PAY.is_match(part);
    let is_one = |part: &str| KEEPS.is_match(part) || TICKS.is_match(part) || THINGS.is_match(part);
    says_only(name, |part| is_one(part) || is_a_way(part)) || agrees_to_terms(name)
}

/// "I have read and accept the conditions of sale", and not one word more.
fn agrees_to_terms(name: &str) -> bool {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        let words = tables::TERMS.join("|");
        build(&format!("^(?:{words}|{})$", tables::TERMS_THEMSELVES))
    });
    static TERMS: LazyLock<Regex> = LazyLock::new(|| any_of(&[tables::TERMS_THEMSELVES]));
    let name = plain(&as_read(name));
    let words = name.split(|c: char| !c.is_alphanumeric() && c != '\'');
    TERMS.is_match(&name) && words.filter(|word| !word.is_empty()).all(|word| WORDS.is_match(word))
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

/// "You can transfer their data to somebody else", and nothing of money.
fn moves_things(text: &str) -> bool {
    static THEM: LazyLock<Regex> = LazyLock::new(|| any_of(&[tables::MOVES_THINGS, tables::MOVES_A_NUMBER]));
    let rest = without_a_transfer(text);
    is_in(&THEM, text) && !speaks_of_money(&rest) && !effects(&rest).contains(&Effect::Pays)
}

/// It sends them.
fn without_a_transfer(text: &str) -> String {
    transfers_as(text, " send ")
}

fn transfers_as(text: &str, instead: &str) -> String {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| any_of(&[TRANSFER]));
    let read = as_read(text);
    match WORDS.is_match(&read) {
        true => WORDS.replace_all(&read, instead).into_owned(),
        false => text.to_owned(),
    }
}

/// A card, or where they live.
pub(crate) fn speaks_of_what_is_kept(text: &str) -> bool {
    is_in(&OF_WHAT_IS_KEPT, text)
}

/// To tick, or to open and choose from.
fn is_a_choice(on: &Element) -> bool {
    is_a_box(on) || is_a_menu(on)
}

/// A check box or one of several to choose from.
fn is_a_box(on: &Element) -> bool {
    ["AXCheckBox", "AXRadioButton", "checkbox", "radio"].contains(&on.role.as_str())
}

/// What is chosen there comes later, and by another line.
fn is_a_menu(on: &Element) -> bool {
    ["AXPopUpButton", "combobox"].contains(&on.role.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{element, line};

    fn button(name: &str) -> Element {
        element("AXButton", name)
    }

    fn meant(name: &str) -> String {
        let words = as_meant(name, &button(name));
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// As a click on it in that dialog is read.
    fn pays_nothing_there(role: &str, name: &str, dialog: &str, asked: &str) -> bool {
        let on = Element {
            dialog: dialog.into(),
            ..element(role, name)
        };
        Meant::of(&on, &line("click 5 5"), &AskedFor::in_words(asked)).pays_nothing
    }

    #[test]
    fn a_name_that_is_known_has_no_word_for_money() {
        for name in [
            "Save card for future payments",
            "Save my info for faster checkout",
            "Save it for later payments",
            "Add card to Apple Pay",
            "Add to Apple Pay",
            "Manage payment methods",
            "Payment methods",
            "Payments & subscriptions",
            "Restore Purchases",
            "Cancel transfer",
            "Checkout branch",
            "Guardar para futuros pagos",
            "Guardar para próximas compras",
            "Guarda mi tarjeta para futuras compras",
            "Guardar los datos de pago",
            "Historial de pagos",
            "Enregistrer la carte pour mes achats",
            "Modes de paiement",
            "Karte für zukünftige Zahlungen speichern",
            "Zahlungsmethode hinzufügen",
            "Salvar cartão para futuras compras",
            "Aggiungi metodo di pagamento",
            "支払い方法",
        ] {
            assert!(is_known(name), "{name}");
            assert!(
                !effects(&meant(name)).contains(&Effect::Pays),
                "{name}: {}",
                meant(name)
            );
        }
        assert_eq!(meant("Delete payment method"), "delete method");
        assert_eq!(meant("Save card"), "save card");
    }

    /// In each of these is something that the tables do not know, or that costs.
    #[test]
    fn a_name_with_one_word_more_stays_as_it_is() {
        for name in [
            // It keeps something, and then it orders.
            "Save and pay",
            "Guardar y pagar",
            "Save card and confirm payment",
            "Add payment method and subscribe",
            "Save payment info and confirm order",
            "Add payment method & start trial",
            "Guardar método de pago y contratar",
            "Guardar datos de pago y confirmar",
            "Enregistrer le moyen de paiement et commander",
            "Zahlungsmethode speichern und bestellen",
            // It pays that which it names.
            "Release pending payment",
            "Process pending payment",
            "Retry last payment",
            "Repeat last purchase",
            "Set up recurring payment",
            "Schedule payment",
            "Save payment",
            "Update transfer",
            "Save / Update transfer",
            "Add payment",
            "Use 1-click checkout",
            "Purchase card",
            "Purchase gift cards",
            "Purchase records",
            "Abonar pago pendiente",
            "Reintentar último pago",
            "Añadir pago",
            "Enregistrer le virement",
            "Zahlung speichern",
            // The words of money are what it does.
            "Save 20% on this purchase",
            "Save it to purchase later",
            "Save to complete purchase",
            "Confirm payment method",
            "Use Apple Pay",
            "Checkout",
            "Payment",
            "Pay with card",
            "Transfer to number",
            "Transfer to phone number",
            // A sum ends all doubt.
            "Save this payment of $20",
        ] {
            assert_eq!(meant(name), name);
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
            ("Transfer data to another user", Effect::Sends),
            ("Transfer ownership", Effect::Sends),
            ("Transfer my number to this phone", Effect::Sends),
            ("Transfer eSIM", Effect::Sends),
            ("Transferir archivos", Effect::Sends),
            ("Transférer les données", Effect::Sends),
            ("Transfer", Effect::Pays),
            ("Transfer funds", Effect::Pays),
            ("Transfer to savings", Effect::Pays),
            ("Transfer to phone number", Effect::Pays),
            ("Transfer balance to project", Effect::Pays),
            ("Transfer data and pay", Effect::Pays),
            ("Transferir dinero", Effect::Pays),
            ("Transferir al número de Ana", Effect::Pays),
        ] {
            assert_eq!(effects(&meant(name)), [does].into(), "{name}");
        }
        for (dialog, is_no_money) in [
            ("Delete 2 users. You can transfer their data before that.", true),
            ("Transfer data for these apps. Transfer to: search for a user", true),
            ("Transfer ownership of this project to Ada?", true),
            ("Transfer to: Ada. Amount", false),
            ("Transfer data, or pay by bank transfer", false),
            ("Transfer files and money", false),
        ] {
            assert_eq!(moves_things(dialog), is_no_money, "{dialog}");
        }
    }

    /// It says all that it does, and that is known.
    #[test]
    fn who_keeps_ticks_or_deletes_something_pays_nothing() {
        const CARD: &str = "Google Pay. Add your card and pay faster in every shop. Total: $25.00";
        const PLAIN: &str = "Google Pay. Pay faster everywhere.";
        for (role, name, dialog) in [
            ("AXButton", "Save and continue", CARD),
            ("AXButton", "Save & Continue", CARD),
            ("AXButton", "Guardar y continuar", CARD),
            ("AXButton", "Enregistrer et continuer", CARD),
            ("AXButton", "Speichern und weiter", CARD),
            ("AXButton", "Save", CARD),
            ("AXButton", "保存", CARD),
            ("AXButton", "Save card", CARD),
            ("AXButton", "Save card", PLAIN),
            ("AXButton", "Add payment method", CARD),
            ("AXButton", "Añadir tarjeta", CARD),
            ("AXButton", "Usar esta dirección", CARD),
            ("AXButton", "Ajouter une carte", CARD),
            ("AXButton", "Karte hinzufügen", CARD),
            ("AXButton", "Add to cart", CARD),
            ("AXCheckBox", "Save for future payments", CARD),
            (
                "AXCheckBox",
                "Save my information for 1-click checkout (optional)",
                CARD,
            ),
            ("AXCheckBox", "Use as my default payment method", CARD),
            ("AXCheckBox", "Payment reminders", CARD),
            ("AXCheckBox", "Billing address same as shipping", CARD),
            (
                "AXCheckBox",
                "I have read and accept the terms and conditions of purchase",
                CARD,
            ),
            ("AXCheckBox", "Acepto las condiciones de compra", CARD),
            ("AXRadioButton", "Pay with a card", CARD),
            ("AXRadioButton", "Google Pay", CARD),
            ("AXRadioButton", "Tarjeta de crédito o débito", CARD),
            (
                "AXButton",
                "Delete all users",
                "Delete 2 users. You can transfer their data.",
            ),
            ("AXButton", "Delete payment method", PLAIN),
            ("AXButton", "Cancel subscription", "Your next payment is on Monday."),
        ] {
            assert!(
                pays_nothing_there(role, name, dialog, "buy the ticket"),
                "{name}: {dialog}"
            );
        }
        // They speak of the card, where the dialog does not.
        for (asked, dialog, pays_nothing) in [
            ("fill in my card here", PLAIN, true),
            ("rellena los datos de mi tarjeta", PLAIN, true),
            ("fill it in", PLAIN, false),
            ("buy it with my card", PLAIN, false),
            ("fill in my card here", "Pay $20 to Ana every month", false),
        ] {
            let there = pays_nothing_there("AXButton", "Save and continue", dialog, asked);
            assert_eq!(there, pays_nothing, "{asked}: {dialog}");
        }
    }

    /// Money may go by each of these, now or later.
    #[test]
    fn what_is_not_known_may_pay() {
        const CARD: &str = "Add your card and pay faster. Total: $25.00";
        const PLAIN: &str = "Google Pay. Pay faster everywhere.";
        const FAILED: &str = "Payment failed. Update your payment method to pay $25.00 now";
        const TRIAL: &str = "Add a card to start your free trial. Then $9.99 a month";
        for (role, name, dialog) in [
            ("AXButton", "Save and pay", PLAIN),
            ("AXButton", "Save and subscribe", CARD),
            ("AXButton", "Add card and subscribe", CARD),
            ("AXButton", "Add funds", PLAIN),
            ("AXButton", "Update subscription", CARD),
            ("AXButton", "Continue", CARD),
            ("AXButton", "OK", CARD),
            ("AXButton", "", CARD),
            ("AXButton", "Add to cart and order", CARD),
            // It keeps a transfer, or nobody says what.
            ("AXButton", "Save", "New scheduled transfer. From, To, Amount"),
            ("AXButton", "Save", "Edit recurring payment"),
            ("AXButton", "Save", "Pay $20 to Ana every month"),
            ("AXButton", "Add", "Add funds. Payment method Visa 4242. Amount"),
            ("AXButton", "Añadir", "Recargar saldo. Tarjeta Visa 4242"),
            (
                "AXButton",
                "Save and continue",
                "Schedule transfer from your card. Amount $500",
            ),
            ("AXButton", "Update payment method", FAILED),
            ("AXButton", "Use this card", FAILED),
            ("AXButton", "Add card", FAILED),
            ("AXButton", "Save card", TRIAL),
            // Whoever is rid of it pays for that.
            ("AXButton", "Remove ads", "Pay once, and they are gone."),
            ("AXButton", "Delete", "Pay $5 to delete it."),
            ("AXButton", "Delete and order again", PLAIN),
            // A box that pays by itself from then on.
            ("AXCheckBox", "Auto-pay", PLAIN),
            ("AXCheckBox", "Auto top-up", "Add $50 when your balance is below $10"),
            ("AXCheckBox", "Auto-invest", PLAIN),
            ("AXCheckBox", "Auto-buy credits", PLAIN),
            ("AXCheckBox", "Automatic transfers", PLAIN),
            ("AXCheckBox", "Recurring payments", PLAIN),
            ("AXCheckBox", "Scheduled payments", PLAIN),
            ("AXCheckBox", "One-click purchase", PLAIN),
            ("AXCheckBox", "Pagos recurrentes", PLAIN),
            ("AXCheckBox", "Buy", PLAIN),
            (
                "AXCheckBox",
                "On",
                "Auto top-up. Add $50 when your balance is below $10",
            ),
            ("AXCheckBox", "", CARD),
            ("AXCheckBox", "Add insurance for $5", CARD),
            ("AXCheckBox", "I agree to the terms and authorize the payments", CARD),
            ("AXCheckBox", "Pay with a card", CARD),
            ("AXRadioButton", "Pay in full, $25", CARD),
        ] {
            for asked in ["buy the ticket", "fill in my card"] {
                assert!(
                    !pays_nothing_there(role, name, dialog, asked),
                    "{name}: {dialog}, {asked}"
                );
            }
        }
    }

    /// The page goes with it, and nobody knows what that says.
    #[test]
    fn return_in_a_box_or_a_field_says_nothing_of_the_box() {
        let dialog = "Add your card and pay faster";
        for (role, name, pays_nothing) in [
            ("AXCheckBox", "Save for future payments", false),
            ("AXTextField", "Card number", false),
            ("AXButton", "Save card", true),
        ] {
            let on = Element {
                dialog: dialog.into(),
                takes_text: (role == "AXTextField").then_some(true),
                ..element(role, name)
            };
            let meant = Meant::of(&on, &line("press return"), &AskedFor::in_words("fill it in"));
            assert_eq!(meant.pays_nothing, pays_nothing, "{name}");
            assert_eq!(meant.on.dialog, dialog, "{name}");
        }
    }
}

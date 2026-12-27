//! Words for money on what moves none.
//!
//! "Save this card for future payments", "Don't transfer data", and "Delete all users" in a dialog that offers to
//! transfer what is theirs: each was taken for a payment. Whoever has to say "yes, pay" to things like these learns
//! to say it to anything.
//!
//! `words.rs` says what a text speaks of, wherever that stands. Here is what is known to pay nothing, and only when all
//! of it is known: every word of its names, and every word of the dialog around it, read to its end (`form.rs`). "Save
//! card and continue" is, and "Save card and subscribe" is not. Whatever has one word more, such as a name, a sum or a
//! plan, stays what it was. So what the tables lack costs them one question, and never money.

use std::ops::Range;
use std::sync::LazyLock;

use dardo_lines::buttons::{goes_on, keeps, only_fills_a_basket};
use dardo_lines::{Command, Element};
use regex::Regex;

use crate::asked_for::AskedFor;
use crate::effect::{Effect, Effects};
use crate::fields::takes_text;
use crate::form::{is_of_a_form, is_of_an_end};
use crate::linear::build;
use crate::spoken::plain;
use crate::title::is_a_title;
use crate::word_tables::TRANSFER;
use crate::word_tables::misread::{self as tables, Keeps};
use crate::words::{
    as_read, button_does, effects, has_an_amount, only_backs_out, risky_words, speaks_of_money, without_money,
    without_words_for,
};

/// What a press does there, by its words.
pub(crate) struct Meant {
    /// The same one, with only the words that say so.
    pub on: Element,
    /// No money goes out by it, whatever else is written there.
    pub pays_nothing: bool,
    /// It stops some that would have: "Cancel transfer".
    pub ends_a_payment: bool,
}

impl Meant {
    /// `by`: the line that acts on it.
    pub(crate) fn of(on: &Element, by: &Command, asked: &AskedFor) -> Meant {
        // Return in a field, or in a box to tick, can send all of the page, and what is typed goes to whatever has the
        // keys.
        let is_only_pressed = !(takes_text(on) || by.typed().is_some() || by.presses_return() && is_a_choice(on));
        let around = format!("{}{}", on.dialog, on.rest_of_dialog);
        let has_a_sum = has_an_amount(&around) || on.names().into_iter().any(has_an_amount);
        let mut meant = on.clone();
        let ends_a_payment = on.names().into_iter().any(ends_a_payment);
        // "Never pay for shipping again" leaves nothing, with what that costs beside it.
        let name = as_read(on.name());
        let left = left_by(&name).filter(|_| is_only_pressed && !has_a_sum);
        if let Some(left) = left.as_ref().filter(|left| left.is_all_that(&name)) {
            meant.dialog = without_the_same(&name[left.word.clone()], &meant.dialog);
        }
        // A sum ends all doubt: then "Transfer" is of a bank.
        if !has_a_sum {
            send_what_is_no_money(&mut meant, asked);
        }
        if !is_only_pressed {
            return Meant {
                on: meant,
                pays_nothing: false,
                ends_a_payment,
            };
        }
        let dialog = meant.all_of_its_dialog();
        let is_quiet = is_all_known(on, dialog.as_deref());
        for name in names_mut(&mut meant) {
            *name = as_meant(name, on, is_quiet);
        }
        let may_cost = has_a_sum || asked.speaks_of_paying() || asked.is_after_a_payment();
        let only_shows = || !may_cost && !has_money(&around) && is_a_title(on);
        let pays_nothing = pays_nothing(on, &meant, asked, has_a_sum, is_quiet) || only_shows();
        // It backs out, or it goes on with what they have. A menu only opens, and a box only has its tick.
        let is_only_ticked = is_a_menu(on) || is_a_box(on) && (pays_nothing || left.is_some());
        let only_stays = only_stays(&name) && dialog.is_some_and(|all| !has_money(&all));
        if only_backs_out(on.name()) || only_stays || is_only_ticked {
            meant.dialog.clear();
        }
        Meant {
            on: meant,
            pays_nothing,
            ends_a_payment,
        }
    }
}

/// "Keep plan" where the dialog would end it. "Keep Pro and pay $9.99 a month" is something else.
fn only_stays(name: &str) -> bool {
    static STAYS: LazyLock<Regex> = LazyLock::new(|| build(r"^\s*keep\b"));
    STAYS.is_match(name) && !has_money(name)
}

/// Any word for it, also one that stands on the form of a card.
fn has_money(text: &str) -> bool {
    has_an_amount(text) || speaks_of_money(text) || effects(text).contains(&Effect::Pays)
}

/// All that it is called is known to pay nothing, and so is all that the dialog around it says. `dialog`: `None` when
/// that goes on.
fn is_all_known(on: &Element, dialog: Option<&str>) -> bool {
    let ends = only_ends(on.name());
    let says = if ends { is_of_an_end } else { is_of_a_form };
    let is_one = |name: &str| match is_a_box(on) {
        true => is_a_known_tick(name, on),
        false => is_known(name) || ends && button_does(name).is_some_and(is_an_end),
    };
    // An id is not for them to read. A word for money in it counts all the same.
    let names = [&on.title, &on.label, &on.placeholder, &on.help];
    let mut names = names.into_iter().filter(|name| !name.is_empty());
    // To tick a box does what the box says, whatever its page is about, and a menu only opens. With another card to pay
    // with, the page has a say, and nobody knows what one is about that is no dialog.
    let is_its_own = is_a_choice(on) && !names.clone().any(|name| may_pay_with_it(name));
    let is_unknown = is_a_choice(on) && dialog == Some("");
    names.all(|name| is_one(name) || says(name)) && (is_its_own || !is_unknown && dialog.is_some_and(says))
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

/// "Transfer" sends the file where they asked for that, or where somebody is deleted who has data. "Transfer Note Ana
/// Amount" is of a bank, and all that a dialog says stands in one line. So "Delete" before it and "Remove contact"
/// behind it may be other buttons there, and what they asked to delete may be something else.
fn send_what_is_no_money(on: &mut Element, asked: &AskedFor) {
    static ALONE: LazyLock<Regex> = LazyLock::new(|| all_of(&[TRANSFER]));
    static OF_A_BANK: LazyLock<Regex> = LazyLock::new(|| any_of(tables::OF_A_BANK));
    static HAS_DATA: LazyLock<Regex> = LazyLock::new(|| any_of(&[tables::HAS_DATA]));
    if is_in(&OF_A_BANK, &on.dialog) {
        return;
    }
    let is_theirs = asked.moves_a_file();
    let ends_first = || {
        let before = before_a_transfer(&on.dialog);
        is_in(&HAS_DATA, &before) && effects(&before).into_iter().any(is_an_end)
    };
    let is_of_things = (is_theirs || only_ends(on.name()) || ends_first()) && moves_things(&on.dialog);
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

/// `name`: one that `on` goes by. `is_quiet`: see [`is_all_known`].
fn as_meant(name: &str, on: &Element, is_quiet: bool) -> String {
    if name.is_empty() || has_an_amount(name) {
        return name.to_owned();
    }
    let text = as_read(name);
    let left = left_by(&text).map(|left| format!("{} {}", &text[..left.word.start], &text[left.word.end..]));
    let said = left.as_deref().unwrap_or(&text);
    match is_a_box(on) {
        true if is_quiet && is_a_known_tick(said, on) => without_money(said),
        false if says_only(said, |part| THINGS.is_match(part)) => without_a_transfer(said),
        false if is_quiet && is_known(said) && !may_pay_with_it(said) => without_money(said),
        _ => left.unwrap_or_else(|| name.to_owned()),
    }
}

/// `meant`: the same one, with what its names mean. `is_quiet`: as above.
fn pays_nothing(on: &Element, meant: &Element, asked: &AskedFor, has_a_sum: bool, is_quiet: bool) -> bool {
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
        return is_quiet && !names.into_iter().any(has_an_amount) && is_a_known_tick(name, on);
    }
    // What is only near it says nothing of it.
    if on.name().is_empty() {
        return false;
    }
    let is_of_a_card = || speaks_of_what_is_kept(name) || speaks_of_what_is_kept(&meant.dialog);
    let is_kept = || is_of_a_card() || !has_a_sum && asked.is_about_a_card();
    let keeps = || only_keeps(name) && !may_pay_with_it(name) && is_kept();
    only_fills_a_basket(name) || is_quiet && (keeps() || only_ends(name) && !has_a_sum)
}

/// What was not paid with the last card may be paid with this one: "Update payment method", "Use this card". So may
/// what comes next, with "Save as my default card".
fn may_pay_with_it(name: &str) -> bool {
    static THIS_ONE: LazyLock<Regex> = LazyLock::new(|| any_of(&[tables::THIS_ONE]));
    static THE_FIRST: LazyLock<Regex> = LazyLock::new(|| any_of(&[tables::THE_FIRST]));
    let pays = |part: &String| {
        let (uses, chooses) = (USES.is_match(part), CHOOSES.is_match(part));
        let is_that_one = uses || chooses && THIS_ONE.is_match(part);
        let keeps_it = || uses || chooses || SAVES.is_match(part) || SETS_UP.is_match(part);
        is_that_one && A_CARD.is_match(part) || THE_FIRST.is_match(part) && keeps_it()
    };
    read_as(name).iter().flatten().any(pays)
}

static BETWEEN: LazyLock<Regex> = LazyLock::new(|| build(tables::BETWEEN));
static KEEPS: LazyLock<Regex> =
    LazyLock::new(|| all_of(&tables::KEEPS.iter().map(says_that_it_keeps).collect::<Vec<_>>()));
static SAVES: LazyLock<Regex> = LazyLock::new(|| build(&tables::SAVES.join("|")));
static USES: LazyLock<Regex> = LazyLock::new(|| build(&tables::USES.join("|")));
static SETS_UP: LazyLock<Regex> = LazyLock::new(|| build(&tables::SETS_UP.join("|")));
static CHOOSES: LazyLock<Regex> = LazyLock::new(|| build(&tables::CHOOSES.join("|")));
static A_CARD: LazyLock<Regex> = LazyLock::new(|| any_of(&[tables::A_CARD]));
static ENDS_A_PAYMENT: LazyLock<Regex> = LazyLock::new(|| all_of(tables::ENDS_A_PAYMENT));
static SHOWS: LazyLock<Regex> = LazyLock::new(|| all_of(tables::SHOWS));
static TICKS: LazyLock<Regex> = LazyLock::new(|| all_of(tables::TICKS));
static WAYS_TO_PAY: LazyLock<Regex> = LazyLock::new(|| all_of(tables::WAYS_TO_PAY));
static THINGS: LazyLock<Regex> = LazyLock::new(|| {
    let of = [tables::MOVES_THINGS, tables::MOVES_A_NUMBER].map(|moves| format!("{moves}{}", tables::TO_THEM));
    all_of(&of)
});
static OF_WHAT_IS_KEPT: LazyLock<Regex> = LazyLock::new(|| any_of(tables::OF_WHAT_IS_KEPT));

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

/// The things that a name says, one by one: "save card" and "continue". "Save-card" may be the name that a page has for
/// it, and so there are two ways to read it.
fn read_as(name: &str) -> [Vec<String>; 2] {
    let read = plain(&as_read(name));
    [read.replace('-', " "), read].map(|name| {
        let parts = BETWEEN.split(&name).map(str::trim).filter(|part| !part.is_empty());
        parts.map(str::to_owned).collect()
    })
}

/// Each of the things that a name says is one of these.
fn says_only(name: &str, is_one: impl Fn(&str) -> bool) -> bool {
    let is_all = |parts: &Vec<String>| !parts.is_empty() && parts.iter().all(|part| is_one(part));
    read_as(name).iter().any(is_all)
}

/// It pays nothing by its own words. Those around it may say more.
fn is_known(name: &str) -> bool {
    let is_one = |part: &str| SHOWS.is_match(part) || ENDS_A_PAYMENT.is_match(part);
    says_only(name, |part| keeps_it(part) || goes_on(part) || is_one(part))
}

/// "Stop payment", "Cancel transfer and close".
fn ends_a_payment(name: &str) -> bool {
    says_only(name, |part| ENDS_A_PAYMENT.is_match(part) || goes_on(part)) && !says_only(name, goes_on)
}

/// "Save card", "Save", "Add".
fn keeps_it(part: &str) -> bool {
    keeps(part) || keeps_a_thing(part)
}

/// "Save card for future payments". "Use this card for all future payments" is how they are paid from then on, and "Add
/// data" sells some at a phone company.
fn keeps_a_thing(part: &str) -> bool {
    static LATER: LazyLock<Regex> = LazyLock::new(|| any_of(&[tables::FOR]));
    KEEPS.is_match(part) && (!LATER.is_match(part) || SAVES.is_match(part)) && !may_be_bought(part)
}

/// Data, a number or an account, and not what stands on a card or where they live.
fn may_be_bought(part: &str) -> bool {
    static GETS: LazyLock<Regex> = LazyLock::new(|| build(&tables::GETS.join("|")));
    static SOLD: LazyLock<Regex> = LazyLock::new(|| any_of(&[tables::SOLD]));
    let gets = [&*GETS, &*USES, &*CHOOSES].iter().any(|gets| gets.is_match(part));
    gets && SOLD.is_match(part) && !A_CARD.is_match(part) && !OF_WHAT_IS_KEPT.is_match(part)
}

/// It keeps what stands there, and goes on at most: "Save card", "Save and continue".
fn only_keeps(name: &str) -> bool {
    says_only(name, |part| keeps_it(part) || goes_on(part)) && !says_only(name, goes_on)
}

/// It deletes or cancels something, and does no more.
fn only_ends(name: &str) -> bool {
    let ends = |part: &str| effects(part).into_iter().chain(button_does(part)).any(is_an_end);
    says_only(name, |part| ends(part) || goes_on(part)) && !says_only(name, goes_on)
}

fn is_an_end(does: Effect) -> bool {
    [Effect::Deletes, Effect::Leaves].contains(&does)
}

/// To tick it is no payment, whatever its page is about. "Recurring payments" pays later, and without them.
fn is_a_known_tick(name: &str, on: &Element) -> bool {
    let is_one_of_several = ["AXRadioButton", "radio"].contains(&on.role.as_str());
    let is_a_way = |part: &str| is_one_of_several && WAYS_TO_PAY.is_match(part);
    let is_one = |part: &str| keeps_a_thing(part) || TICKS.is_match(part) || THINGS.is_match(part);
    says_only(name, |part| is_one(part) || is_a_way(part)) || agrees_to_terms(name)
}

/// "I have read and accept the conditions of sale", and not one word more. "I accept the payments and the conditions"
/// has one.
fn agrees_to_terms(name: &str) -> bool {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        let words = tables::TERMS.join("|");
        build(&format!("^(?:{words}|{})$", tables::TERMS_THEMSELVES))
    });
    static TERMS: LazyLock<Regex> = LazyLock::new(|| any_of(&[tables::TERMS_THEMSELVES]));
    static OF_WHAT: LazyLock<Regex> =
        LazyLock::new(|| build(&format!(r"\b({})\s{}\b", tables::TERMS_THEMSELVES, tables::TERMS_OF)));
    static WHICH: LazyLock<Regex> = LazyLock::new(|| build(&format!(r"\bpayment ({})\b", tables::TERMS_THEMSELVES)));
    let name = plain(&as_read(name));
    let name = WHICH.replace_all(&OF_WHAT.replace_all(&name, "$1"), "$1").into_owned();
    let words = name.split(|c: char| !c.is_alphanumeric() && c != '\'');
    TERMS.is_match(&name) && words.filter(|word| !word.is_empty()).all(|word| WORDS.is_match(word))
}

/// What a name says no to: "Don't transfer data".
struct Left {
    /// Where the word for it stands: "transfer".
    word: Range<usize>,
    /// What else the name says: "data".
    rest: String,
}

impl Left {
    /// Nothing is left there that it may do instead. "Don't buy insurance" goes on with the order, and with "Don't pay
    /// now" they pay later.
    fn is_all_that(&self, name: &str) -> bool {
        self.rest.trim().is_empty() || THINGS.is_match(&plain(&name[self.word.start..]))
    }
}

/// `None`: it says no such thing.
fn left_by(name: &str) -> Option<Left> {
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| build(&format!(r"^\s*(?:{})", tables::LEAVES_IT)));
    static BEHIND: LazyLock<Regex> = LazyLock::new(|| build(&format!("^(?:{})", tables::LEAVES_IT_BEHIND)));
    if let Some(no) = BEFORE.find(name) {
        let words = risky_words(&name[no.end()..]).filter(|word| word.start == 0);
        let word = no.end()..no.end() + words.map(|word| word.end).max()?;
        let rest = name[word.end..].to_owned();
        return Some(Left { word, rest });
    }
    let mut words = risky_words(name).filter_map(|word| {
        let no = BEHIND.find(&name[word.end..])?;
        let rest = [&name[..word.start], &name[word.end + no.end()..]].concat();
        Some(Left { word, rest })
    });
    words.next()
}

/// What a dialog may still do when they say no to this word of it: "Delete this event?" when nobody is told.
fn without_the_same(word: &str, dialog: &str) -> String {
    match without_a_transfer(word) == word {
        true => effects(word)
            .into_iter()
            .fold(as_read(dialog), |left, does| without_words_for(does, &left)),
        false => transfers_as(dialog, " "),
    }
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

static A_TRANSFER: LazyLock<Regex> = LazyLock::new(|| any_of(&[TRANSFER]));

fn transfers_as(text: &str, instead: &str) -> String {
    let read = as_read(text);
    match A_TRANSFER.is_match(&read) {
        true => A_TRANSFER.replace_all(&read, instead).into_owned(),
        false => text.to_owned(),
    }
}

/// What stands there before the first word for one, and nothing where there is none.
fn before_a_transfer(text: &str) -> String {
    let read = as_read(text);
    A_TRANSFER
        .find(&read)
        .map_or("", |found| &read[..found.start()])
        .to_owned()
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
        let words = as_meant(name, &button(name), true);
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
            // What the last card did not pay may be paid with this one.
            "Update payment method",
            "Use this payment method",
            "Change payment method and continue",
            "Actualizar método de pago",
            "Modifier le mode de paiement",
            "Zahlungsmethode aktualisieren",
            "Atualizar forma de pagamento",
            "Aggiorna metodo di pagamento",
            "Set as default payment method",
            "Make this my default payment method",
            "Set up as default payment method",
            "Establecer como método de pago predeterminado",
            "Configurar como método de pago predeterminado",
            "Configurer comme moyen de paiement par défaut",
            "Als Standardzahlungsmethode einrichten",
            "Configurar como forma de pagamento padrão",
            "Configura come metodo di pagamento predefinito",
            "Use backup payment method",
            "Use primary payment method",
            "Use preferred payment method",
            "Use selected payment method",
            "Use stored payment method",
            "Use company payment method",
            "Use current payment method",
            "Use backup card",
            "Update expired payment method",
            "Update current payment method",
            "Update default payment method",
            "Update primary payment method",
            "Update expired card",
            "Replace expired payment method",
            "Replace current payment method",
            "Replace expired card",
            "Change default payment method",
            "Change primary payment method",
            "Set as primary payment method",
            "Set as preferred payment method",
            "Set as main payment method",
            "Set as backup payment method",
            "Make this my primary payment method",
            "Make primary",
            "Save as primary payment method",
            "Add as backup payment method",
            "Set payment method",
            "Choose selected payment method",
            "Select saved payment method",
            "Choose card ending in 4242",
            "Establecer como método de pago principal",
            "Usar como método de pago principal",
            "Guardar como método de pago principal",
            "Elegir como método de pago preferido",
            "Establecer como método de pago habitual",
            "Usar como tarjeta principal",
            "Enregistrer comme moyen de paiement principal",
            "Utiliser comme moyen de paiement principal",
            "Salvar como forma de pagamento principal",
            "Usar como forma de pagamento principal",
            "Usa come metodo di pagamento principale",
            "Aggiorna le informazioni di pagamento",
            "Update billing information",
            "Update billing info",
            "Actualizar los datos de tu tarjeta",
            "Kartendaten aktualisieren",
            "Debitkarte verwenden",
            "Karte als Standardkarte speichern",
            "Atualizar dados do cartão",
            "Aggiorna i dati della carta",
            "Modifier les informations de la carte",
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
        // To tick a box does what the box says, whatever its page is about.
        const PAGE: &str = "Checkout. Ana's flowers. Total $25.00";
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
            ("AXCheckBox", "Save for future payments", PAGE),
            ("AXCheckBox", "Payment reminders", PAGE),
            ("AXCheckBox", "Billing address same as shipping", PAGE),
            (
                "AXCheckBox",
                "I have read and accept the terms and conditions of purchase",
                PAGE,
            ),
            ("AXCheckBox", "Acepto las condiciones de compra", PAGE),
            ("AXRadioButton", "Pay with a card", PAGE),
            ("AXRadioButton", "Google Pay", PAGE),
            ("AXRadioButton", "Tarjeta de crédito o débito", PAGE),
            ("AXButton", "Delete payment method", PLAIN),
            (
                "AXButton",
                "Cancel plan",
                "Cancel your plan? Your payment method is deleted, too.",
            ),
            (
                "AXButton",
                "Cancel plan",
                "Cancel plan? Your payment method stays in your account.",
            ),
            (
                "AXButton",
                "Cancelar suscripción",
                "¿Cancelar tu suscripción? Tu método de pago se queda en tu cuenta.",
            ),
            ("AXButton", "Remove card", "Remove this card? Visa ending in 4242"),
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
            // It says which sums it is about, and that is not known.
            ("AXButton", "Save", "Card number. Ana's flowers"),
            ("AXButton", "Use this card for all future payments", PLAIN),
            ("AXButton", "Choose this card", PLAIN),
            ("AXButton", "Diese Karte wählen", PLAIN),
            ("AXButton", "Save as default payment method", PLAIN),
            (
                "AXButton",
                "Use backup payment method",
                "Payment method. Card number CVC",
            ),
            ("AXButton", "Use backup payment method", ""),
            ("AXLink", "Set as primary payment method", ""),
            ("AXButton", "Add card to continue", PLAIN),
            // Whoever is rid of it pays for that.
            ("AXButton", "Remove ads", "Pay once, and they are gone."),
            ("AXButton", "Remove ads", "Payment method. Card number CVC"),
            ("AXButton", "Delete", "Pay $5 to delete it."),
            (
                "AXButton",
                "Cancel plan",
                "If you cancel now you will have to pay for the remaining months.",
            ),
            (
                "AXButton",
                "Cancelar suscripción",
                "Si cancelas ahora, tendrás que pagar los meses que quedan.",
            ),
            (
                "AXButton",
                "Cancel subscription",
                "Your last payment is taken when you cancel.",
            ),
            ("AXButton", "Delete pocket", "Transfer its money to your main account"),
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
            ("AXCheckBox", "I consent to payments and the terms", CARD),
            ("AXCheckBox", "Acepto los pagos y las condiciones", CARD),
            ("AXCheckBox", "Pay with a card", CARD),
            ("AXCheckBox", "Use this card for all future payments", CARD),
            (
                "AXCheckBox",
                "Use as my default payment method",
                "Payment failed. Card number",
            ),
            // What that page is about, nobody knows.
            ("AXCheckBox", "Use backup payment method", ""),
            (
                "AXCheckBox",
                "Add data to my account",
                "Payment method. Card number CVC",
            ),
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

    /// Nothing there but the form of a card, or something more: a sum, a plan, what was not paid.
    #[test]
    fn who_keeps_a_card_may_pay_where_more_is_said_than_what_a_form_says() {
        let english = [
            "Save",
            "Add",
            "Save changes",
            "Save and continue",
            "Save card",
            "Add payment method",
        ];
        let spanish = [
            "Guardar",
            "Añadir",
            "Guardar y continuar",
            "Guardar tarjeta",
            "Añadir método de pago",
        ];
        let french = [
            "Enregistrer",
            "Ajouter",
            "Enregistrer la carte",
            "Ajouter un moyen de paiement",
        ];
        let german = [
            "Speichern",
            "Hinzufügen",
            "Karte speichern",
            "Zahlungsmethode hinzufügen",
        ];
        let portuguese = ["Salvar", "Adicionar", "Salvar cartão", "Adicionar forma de pagamento"];
        let italian = ["Salva", "Aggiungi", "Salva carta", "Aggiungi metodo di pagamento"];
        for (names, only_a_form, more) in [
            (
                &english[..],
                &[
                    "Payment method. Card number CVC",
                    "Add a card. Card number, expiry date, security code. Billing address, ZIP code",
                    "Google Pay. Your payment info is stored securely. Card number",
                    "Save card? To pay faster next time, save your card and billing address to your account.",
                    "Google Pay. Add your card and pay faster in every shop. Total: $25.00",
                    "Google Pay ada@example.com Add credit or debit card Card number MM/YY CVC Name on card Billing \
                     address Spain (ES) Address line 1 Postal code City Phone number By continuing, you agree to the \
                     Google Payments Terms of Service. The Privacy Notice describes how your data is handled. Cancel \
                     Save and continue",
                ][..],
                &[
                    "First month free, then $9.99 a month. Cancel anytime. Payment method Card number CVC",
                    "Free for 7 days. Billed yearly after that. Payment method Card number CVC",
                    "Change plan. Payment method Visa ending in 4242",
                    "Add people to the team. E-mail address. You pay for each seat.",
                    "Add credits. $10 $20 $50. Payment method Visa ending in 4242",
                    "Daily budget $20. Payment method Visa ending in 4242",
                    "We are having a problem billing your account. Update your payment method.",
                    "Your payment did not go through. Card ending in 4242",
                    "Outstanding balance $25.00. Payment method Card number CVC",
                    "Your order will ship once your payment method is updated. Total $25.00",
                    "Your account is on hold. Payment method Visa ending in 4242",
                    "New regular payment. Payee Ana. Address Main Street 1. Every month",
                    "New payment. Payee Ana. Address Main Street 1. Reference Rent",
                    "Your card will be billed $25.00 when your order ships. Payment method",
                    "Checkout. Total $25.00. Card ending in 4242",
                    "Checkout. Google Pay. Total $25.00. Card ending in 4242",
                    "Google Pay. Card number. Total $25.00, then $9.99",
                    // No word for money is in what makes these pay.
                    "Your payment method was rejected. Add another card to keep your service. Card number CVC",
                    "Extend your parking by one hour. Payment method Card number CVC",
                    "Place your bet. Payment method Card number CVC",
                    "Total EUR 12.90. Payment method Card number CVC",
                    "Total Rs. 499. Payment method Card number CVC",
                ][..],
            ),
            (
                &spanish,
                &[
                    "Método de pago. Número de tarjeta CVC",
                    "Google Pay. Añade tu tarjeta y paga más rápido en todas las tiendas. Total: 25,00 €",
                    "Datos de pago. Titular, caducidad. Dirección de facturación",
                ],
                &[
                    "Primer mes gratis, luego 9,99 € al mes. Método de pago Número de tarjeta CVC",
                    "Gratis durante 7 días. Después se factura cada año. Método de pago",
                    "Añadir a alguien al equipo. Dirección de correo. Pagas 10 € al mes por cada persona.",
                    "Hay un problema con tu último pago. Actualiza tu método de pago.",
                    "El pago no se ha podido procesar. Tarjeta terminada en 4242",
                    "Nuevo pago periódico. Beneficiaria Ana. Dirección Calle Mayor 1. Cada mes",
                    "Añade 1 GB por 5 €. Usaremos tu método de pago.",
                ],
            ),
            (
                &french,
                &[
                    "Moyen de paiement. Numéro de carte",
                    "Carte de paiement. Adresse de facturation",
                ],
                &[
                    "Premier mois gratuit, puis 9,99 € par mois. Moyen de paiement Numéro de carte",
                    "Un problème est survenu avec votre dernier paiement. Carte se terminant par 4242",
                    "Votre forfait est renouvelé chaque mois. Moyen de paiement. Numéro de carte",
                ],
            ),
            (
                &german,
                &[
                    "Zahlungsmethode. Kartennummer Prüfziffer",
                    "Karte hinzufügen und schneller bezahlen. Kartennummer",
                ],
                &[
                    "Erster Monat gratis, danach 9,99 € im Monat. Zahlung mit Karte. Kartennummer",
                    "Ihre Zahlung war nicht erfolgreich. Karte endet auf 4242",
                    "Offene Rechnung. Schneller bezahlen mit Karte. Kartennummer",
                ],
            ),
            (
                &portuguese,
                &["Forma de pagamento. Número do cartão"],
                &[
                    "Primeiro mês grátis, depois R$ 9,99 por mês. Forma de pagamento Número do cartão",
                    "Há um problema com o seu último pagamento. Cartão com final 4242",
                ],
            ),
            (
                &italian,
                &["Metodo di pagamento. Numero della carta"],
                &[
                    "Primo mese gratis, poi 9,99 € al mese. Metodo di pagamento Numero della carta",
                    "Il pagamento non è andato a buon fine. Carta che termina con 4242",
                ],
            ),
        ] {
            for name in names {
                for (dialogs, pays_nothing) in [(only_a_form, true), (more, false)] {
                    for dialog in dialogs {
                        for asked in ["fill in the form and save it", "save my card"] {
                            let there = pays_nothing_there("AXButton", name, dialog, asked);
                            assert_eq!(there, pays_nothing, "{name}: {dialog}, {asked}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn what_they_add_may_be_bought() {
        const ENGLISH: &str = "Payment method. Card number CVC";
        const SPANISH: &str = "Método de pago. Número de tarjeta CVC";
        for (names, dialog) in [
            (
                &[
                    "Add data",
                    "Add number",
                    "Add a phone number",
                    "Add another account",
                    "Add data to my account",
                    "Add data for my next trip",
                    "Add a number to my account",
                    "Add primary number",
                    "Set up account",
                    "Use my data",
                    "Replace my phone",
                    "Change my number",
                    "Keep my number",
                ][..],
                ENGLISH,
            ),
            (
                &[
                    "Añadir datos",
                    "Añadir datos a mi cuenta",
                    "Añadir número",
                    "Añadir un número a mi cuenta",
                    "Agregar otra cuenta",
                    "Usar mis datos",
                    "Cambiar mi número",
                    "Conservar mi número",
                ],
                SPANISH,
            ),
            (
                &[
                    "Ajouter des données",
                    "Ajouter un numéro de téléphone",
                    "Ajouter un numéro à mon compte",
                ],
                "Moyen de paiement. Numéro de carte",
            ),
            (
                &[
                    "Nummer hinzufügen",
                    "Nummer zu meinem Konto hinzufügen",
                    "Neues Konto einrichten",
                ],
                "Zahlungsmethode. Kartennummer",
            ),
            (
                &["Adicionar dados", "Adicionar dados à minha conta", "Adicionar conta"],
                "Forma de pagamento. Número do cartão",
            ),
            (
                &[
                    "Aggiungi dati",
                    "Aggiungi dati al mio account",
                    "Aggiungi un altro numero",
                ],
                "Metodo di pagamento. Numero della carta",
            ),
        ] {
            for name in names {
                assert!(!pays_nothing_there("AXButton", name, dialog, "go on"), "{name}");
            }
        }
        for (name, dialog) in [
            ("Save data", ENGLISH),
            ("Save my number", ENGLISH),
            ("Add card data", ENGLISH),
            ("Add card to my account", ENGLISH),
            ("Add billing address", ENGLISH),
            ("Set up payment method", ENGLISH),
            ("Set up payment method", ""),
            ("Guardar mis datos", SPANISH),
            ("Añadir datos de la tarjeta", SPANISH),
        ] {
            assert!(pays_nothing_there("AXButton", name, dialog, "go on"), "{name}");
        }
    }

    /// What a dialog says stands in one line there: "Transfer", "Note", "Ana", "Amount".
    #[test]
    fn a_form_of_a_bank_transfers_money_whatever_stands_in_it() {
        let meant = |name: &str, dialog: &str, asked: &str| {
            let on = Element {
                dialog: dialog.into(),
                ..button(name)
            };
            let on = Meant::of(&on, &line("click 5 5"), &AskedFor::in_words(asked)).on;
            effects(&format!("{} {}", on.title, on.dialog))
        };
        for dialog in [
            "Transfer Note Ana Amount",
            "Transfer Contacts Ana Grace IBAN Reference",
            "Transfer Messages Ana",
            "Transferir Nota Ana Importe",
        ] {
            for asked in ["send Ana 20 for dinner", "press confirm", "go on"] {
                assert!(
                    meant("Confirm", dialog, asked).contains(&Effect::Pays),
                    "{dialog}, {asked}"
                );
            }
        }
        let dialog = "Transfer Note Ana Amount";
        assert!(meant("Transfer", dialog, "transfer the photos to Ana").contains(&Effect::Pays));
        // What is deleted is another thing, or it is deleted by another button.
        for (dialog, asked) in [
            ("Transfer Contacts Ana Grace Remove contact", "press confirm"),
            ("Remove contact Transfer Contacts Ana Grace", "press confirm"),
            ("Delete Transfer Note Ana", "press confirm"),
            ("Transfer Notes Ana Cancel transfer", "press confirm"),
            ("Transfer Contacts Ana Grace", "delete the note and go on"),
        ] {
            assert!(
                meant("Confirm", dialog, asked).contains(&Effect::Pays),
                "{dialog}, {asked}"
            );
        }
        // Something is deleted there, and its data may go to somebody first.
        for (name, dialog) in [
            ("Continue", "Delete 2 users. You can transfer their data before that."),
            ("Continuar", "Eliminar 2 usuarios. Puedes transferir sus datos antes."),
            ("Continue", "Delete account. Transfer ownership of your projects first."),
            (
                "Delete all users",
                "Transfer data for these apps. Transfer to: search for a user",
            ),
        ] {
            assert!(
                !meant(name, dialog, "go on").contains(&Effect::Pays),
                "{name}: {dialog}"
            );
        }
    }

    /// It does all the rest that stands there.
    #[test]
    fn who_says_no_to_one_thing_says_it_to_that_one() {
        for (role, name, dialog, does) in [
            (
                "AXButton",
                "Don't send",
                "Delete this event? Send an e-mail to the guests?",
                &[Effect::Deletes][..],
            ),
            (
                "AXButton",
                "No enviar",
                "¿Eliminar este evento? ¿Quieres enviar correos?",
                &[Effect::Deletes],
            ),
            (
                "AXButton",
                "Don't transfer data",
                "Delete 2 users. You can transfer their data.",
                &[Effect::Deletes],
            ),
            (
                "AXRadioButton",
                "Don't transfer data",
                "Delete 2 users. You can transfer their data.",
                &[],
            ),
            (
                "AXButton",
                "Don't transfer",
                "Transfer data. Transfer to: search for a user",
                &[],
            ),
            ("AXButton", "Don't delete", "Delete 2 users?", &[]),
            // It goes on with the order.
            (
                "AXButton",
                "Don't buy insurance",
                "Buy your tickets now. Buy insurance?",
                &[Effect::Pays],
            ),
            // They pay later.
            (
                "AXButton",
                "Don't pay now",
                "Buy now, pay later. Visa ending in 4242",
                &[Effect::Pays],
            ),
            ("AXButton", "Don't buy", "Buy your tickets now", &[]),
            ("AXButton", "삭제하지 않기", "삭제할까요?", &[]),
            ("AXButton", "Don't notify", "Delete this event?", &[Effect::Deletes]),
            (
                "AXButton",
                "Cancel",
                "Delete this event? Send an e-mail to the guests?",
                &[],
            ),
            ("AXButton", "Keep files", "Delete 2 files?", &[]),
            (
                "AXButton",
                "Keep Pro",
                "Your trial ends today. Keep Pro and buy it for a year",
                &[Effect::Pays],
            ),
        ] {
            let on = Element {
                dialog: dialog.into(),
                ..element(role, name)
            };
            let dialog = Meant::of(&on, &line("click 5 5"), &AskedFor::in_words("go on"))
                .on
                .dialog;
            assert_eq!(effects(&dialog), does.iter().copied().collect(), "{name}: {dialog}");
        }
    }

    /// What it costs may stand behind all that has been read of it.
    #[test]
    fn a_dialog_that_goes_on_may_say_that_it_pays() {
        const FORM: &str = "Payment method. Card number, expiry date, security code. By pressing the button you agree";
        const ENDS: &str = "Your payment method is deleted, too";
        for (name, dialog, rest, silent) in [
            ("Save card", FORM, "", true),
            ("Save card", FORM, " to the terms of the card", true),
            ("Save card", FORM, " to the terms and to pay each month", false),
            ("Save card", FORM, " to the terms. $9.99", false),
            ("Save card", FORM, " to the terms and…", false),
            ("Save card", FORM, " to the terms and to extend your parking", false),
            ("Save card", "Payment method. Card number…", "", false),
            ("Add payment method", FORM, "", true),
            ("Add payment method", FORM, " to the terms and…", false),
            ("Cancel plan", ENDS, "", true),
            ("Cancel plan", ENDS, " You have to pay for the remaining months.", false),
            ("Cancel plan", ENDS, " By…", false),
        ] {
            let on = Element {
                dialog: dialog.into(),
                rest_of_dialog: rest.into(),
                ..button(name)
            };
            let meant = Meant::of(&on, &line("click 5 5"), &AskedFor::in_words("go on"));
            assert_eq!(meant.pays_nothing, silent, "{name}: {dialog}{rest}");
        }
        // Its name has no word for money only when nothing around it has one.
        for (dialog, rest, is_left) in [
            ("Billing address", "", true),
            ("Billing address…", "", false),
            ("Billing address of Ana's flowers", "", false),
            ("Review and submit your order. Card ending in 4242", "", false),
            ("Add somebody to the team. 10 € each. E-mail address", "", false),
            ("Billing address", " and what you owe", false),
        ] {
            let on = Element {
                dialog: dialog.into(),
                rest_of_dialog: rest.into(),
                ..button("Add payment method")
            };
            let on = Meant::of(&on, &line("click 5 5"), &AskedFor::in_words("go on")).on;
            assert_eq!(effects(&on.title).is_empty(), is_left, "{dialog}{rest}: {}", on.title);
        }
    }

    /// A label may say one thing, and what shows when they point at it another.
    #[test]
    fn each_of_its_names_has_a_say() {
        const FORM: &str = "Payment method. Card number, expiry date, security code";
        for (role, name, label, help, silent) in [
            ("AXButton", "Save", "", "", true),
            ("AXButton", "Save", "Save card", "Card", true),
            ("AXButton", "Save", "Save", "Save and subscribe", false),
            ("AXButton", "Save", "", "Starts your plan", false),
            ("AXButton", "Save", "Extend parking", "", false),
            ("AXButton", "Cancel plan", "", "Plan", true),
            ("AXButton", "Cancel plan", "", "The fee is due now", false),
            ("AXCheckBox", "Save for future payments", "", "", true),
            ("AXCheckBox", "Save for future payments", "", "Card number", true),
            ("AXCheckBox", "Save for future payments", "", "Top up by itself", false),
        ] {
            let on = Element {
                label: label.into(),
                help: help.into(),
                dialog: FORM.into(),
                ..element(role, name)
            };
            let meant = Meant::of(&on, &line("click 5 5"), &AskedFor::in_words("go on"));
            assert_eq!(meant.pays_nothing, silent, "{name}, {label}, {help}");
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

//! Names of pages, documents and messages.
//!
//! "How to pay less for servers" is about money, and a click on it pays none: it shows what goes by that name. A button
//! says what it does, as "Pay now" and "Go to checkout". A title asks something, begins with "the" or "your", ends as a
//! file does, or goes on for longer than an order. What is none of these stays what its words say.

use std::sync::LazyLock;

use dardo_lines::Element;
use dardo_lines::buttons::{Does, does};
use regex::Regex;

use crate::effect::Effect;
use crate::linear::build;
use crate::spoken::plain;
use crate::word_tables::misread::BETWEEN;
use crate::word_tables::title as tables;
use crate::words::{agrees, as_read, button_does, effects, risky_words};

/// Nothing is pressed in a list but what stands there, and a text is one to read: with so many words it is no button.
const LISTED: &[&str] = &[
    "cell",
    "heading",
    "image",
    "radiobutton",
    "row",
    "statictext",
    "tab",
    "text",
];
const LONG: usize = 5;
/// A page can make a button of one of these, and then it says what it does.
const SHOWN: &[&str] = &["group", "link", "menuitem"];

/// Each of its names that speaks of paying is one of these, and there is one.
pub(crate) fn is_a_title(on: &Element) -> bool {
    let pays = |name: &&str| effects(name).contains(&Effect::Pays) || button_does(name) == Some(Effect::Pays);
    let names: Vec<&str> = on.names().into_iter().filter(pays).collect();
    let kind = on.kind();
    !names.is_empty() && names.into_iter().all(|name| is_one(name, &kind))
}

fn is_one(name: &str, kind: &str) -> bool {
    static WAYS: LazyLock<Regex> = LazyLock::new(|| {
        let (asks, anywhere, several) = (tables::ASKS.join("|"), tables::ASKS_ANYWHERE, tables::SEVERAL);
        build(&format!(
            r"^\W*(?:(?:{asks}|{several})\b|(?:{anywhere}))|\w\.(?:{})$",
            tables::FILES
        ))
    });
    static IS_ABOUT: LazyLock<Regex> = LazyLock::new(|| begins(tables::IS_ABOUT));
    static PARTS: LazyLock<Regex> = LazyLock::new(|| build(BETWEEN));
    let name = plain(&as_read(name));
    let name = name.trim();
    // "How it works | Buy now"
    if PARTS.split(name).any(|part| does(part) == Does::Pays) {
        return false;
    }
    let is_listed = LISTED.contains(&kind);
    let is_long = || name.split_whitespace().count() >= LONG && !is_an_order(name);
    WAYS.is_match(name) || (is_listed || SHOWN.contains(&kind)) && IS_ABOUT.is_match(name) || is_listed && is_long()
}

/// "Pay your bill of March here", "Click here to pay".
fn is_an_order(name: &str) -> bool {
    static ORDERS: LazyLock<Regex> = LazyLock::new(|| begins(tables::ORDERS));
    ORDERS.is_match(name) || agrees(name) || risky_words(name).any(|word| word.start == 0)
}

fn begins(words: &[&str]) -> Regex {
    build(&format!(r"^\W*(?:{})\b", words.join("|")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::element;

    #[test]
    fn what_shows_something_goes_by_a_title() {
        for (role, name) in [
            ("AXLink", "How to pay less for servers - Google Docs"),
            ("AXButton", "How do I pay?"),
            ("AXButton", "¿Cuánto paga cada cliente?"),
            ("AXLink", "Comment payer moins"),
            ("AXLink", "Wie bezahle ich?"),
            ("AXLink", "Как оплатить счёт"),
            ("AXLink", "如何付款"),
            ("AXLink", "Your payment of March, Acme"),
            ("AXLink", "La compra de la semana"),
            ("AXMenuItem", "The best way to pay"),
            ("AXButton", "Invoice to pay.pdf"),
            ("AXButton", "Payments 2026"),
            ("AXLink", "Pagos de marzo"),
            ("AXRow", "Theo I will pay you tomorrow"),
            ("AXRow", "Acme, we have received the payment, 10:45"),
            ("AXStaticText", "Best places to buy a bike"),
            ("AXRadioButton", "Best places to buy a bike"),
            ("row", "Factura de la luz: pago aceptado"),
        ] {
            assert!(is_a_title(&element(role, name)), "{role}: {name}");
        }
    }

    #[test]
    fn a_button_says_what_it_does() {
        for name in [
            "Pay",
            "Pay now",
            "Buy now",
            "Checkout",
            "Checkout – Shop",
            "Proceed to checkout",
            "Continue to payment",
            "Go to secure payment and finish",
            "Click here to pay your bill now",
            "Complete your purchase in one step",
            "Pay your bill of March here",
            "Review your order and pay for it",
            "Yes, pay it with this card",
            "Buy tickets",
            "How it works | Buy now",
            "Your order. Pay now",
            "Pagar ahora",
            "Pago seguro con tarjeta",
            "Ir a pagar",
            "A pagar",
            "Finalizar la compra de tu cesta ahora",
            "Haz clic aquí para pagar tu factura",
            "Payer maintenant",
            "Passer au paiement de votre commande maintenant",
            "Jetzt kaufen",
            "Zur Zahlung mit Ihrer Karte gehen",
            "Pagar agora",
            "Paga ora",
            "Оплатить",
            "立即购买",
            "支払う",
            "결제하기",
        ] {
            for role in [
                "AXLink",
                "AXRow",
                "AXStaticText",
                "AXButton",
                "AXRadioButton",
                "AXGroup",
                "text",
            ] {
                assert!(!is_a_title(&element(role, name)), "{role}: {name}");
            }
        }
        // On a button only what asks, what is a file and what is several.
        for name in ["Your payment", "The purchase", "Theo I will pay you tomorrow"] {
            assert!(!is_a_title(&element("AXButton", name)), "{name}");
        }
        // It speaks of no payment, and so nobody asks.
        assert!(!is_a_title(&element("AXRow", "The report of the last week")));
        // Another of its names is one to pay with.
        let both = Element {
            help: "Pay now".into(),
            ..element("AXLink", "How to pay")
        };
        assert!(!is_a_title(&both));
    }
}

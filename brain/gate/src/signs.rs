//! Whether money can go out where something is pressed: a price, a basket, a card, a button that buys.
//!
//! What somebody asked for is none of these. "Buy two tickets" is said long before there is anything to pay.

use std::sync::LazyLock;

use dardo_lines::Element;
use regex::Regex;

use crate::effect::Effect;
use crate::linear::{IGNORE_CASE, build};
use crate::misread::has_money;
use crate::word_tables::{CURRENCIES, CURRENCY_SIGNS, signs as tables};
use crate::words::{any_of, as_read, button_does, confirms, has, orders};

/// An app tells no more characters than this of a text in a window.
const CUT: usize = 120;

/// This text says so.
pub(crate) fn is_about_money(text: &str) -> bool {
    static SIGNS: LazyLock<Regex> = LazyLock::new(|| any_of(tables::SIGNS, tables::SIGNS_ANYWHERE, IGNORE_CASE));
    has_money(text) || has_a_price(text) || has(&SIGNS, &as_read(text))
}

/// As a shop in any country writes it: with a sign, beside a money, or with two decimals. In pieces, too: of "24", "90" and
/// "€" the last one says it.
fn has_a_price(text: &str) -> bool {
    static PRICE: LazyLock<Regex> = LazyLock::new(|| {
        let of = tables::MONEYS;
        build(
            &[
                r"\p{Sc}",
                r"(?:\A|[^\d.,:])\d{1,3}(?:[\s.,'’]?\d{3})*[.,٫]\d{2}(?:[^\d.,]|\z)",
                &format!(r"\d\s?(?:{of})(?:\W|\z)"),
                &format!(r"(?:\A|\W)(?:(?:{of})[\s.]{{0,2}}\d|R\s?\d{{1,3}}\s?\d{{2}})"),
                &format!(r"\A\W*(?:[{CURRENCY_SIGNS}]|(?i:{CURRENCIES})|{of})\W*\z"),
            ]
            .join("|"),
        )
    });
    PRICE.is_match(text)
}

/// It says so itself, or the dialog that it is in does.
pub(crate) fn asks_for_money(on: &Element) -> bool {
    on.names().into_iter().any(is_for_money) || is_about_money(&dialog_of(on))
}

/// The same, or what is in it or around it does: the words of a page have no name, and are what they hold. "Confirm" is
/// always for something, and may be for that. So may be what nobody is told: the rest of a long text or of a dialog, and
/// what is in the field of a card.
pub(crate) fn shows_money(on: &Element) -> bool {
    let around = [&on.value, &on.ancestor, &on.first_text, &on.layer];
    let is_one = |text: &String| is_for_money(text) || text.chars().count() >= CUT;
    let is_untold = on.hidden.is_some() || dialog_of(on).ends_with('…');
    asks_for_money(on) || around.into_iter().any(is_one) || confirms(on.name()) || is_untold
}

fn is_for_money(name: &str) -> bool {
    is_about_money(name) || orders(name).is_some() || button_does(name) == Some(Effect::Pays)
}

fn dialog_of(on: &Element) -> String {
    format!("{}{}", on.dialog, on.rest_of_dialog)
}

#[cfg(test)]
mod tests {
    use dardo_protocol::brain::Hidden;

    use super::*;
    use crate::testing::element;

    #[test]
    fn a_price_a_basket_a_card_and_what_buys_are_signs() {
        for name in [
            "24,90 €",
            "from $12.50",
            "€",
            "US$",
            "EUR",
            "元",
            "¥1,200",
            "Cart",
            "Cart (2)",
            "Carrito",
            "Panier",
            "Warenkorb",
            "Carrinho",
            "Корзина",
            "购物车",
            "カート",
            "장바구니",
            "السلة",
            "कार्ट",
            "Card number",
            "Visa •••• 4242",
            "Mastercard",
            "Apple Pay",
            "Número de tarjeta",
            "Visa ending in 4242, credit card",
            "Checkout",
            "Pay now",
            "Place order",
            "Buy tickets",
            "Book now",
            "Rent",
            "Order summary",
            "Subtotal",
            "Coupon",
            "Start free trial",
            "Suscripción anual",
            "Price",
            "Precio",
            "Confirm",
        ] {
            assert!(shows_money(&element("AXButton", name)), "{name}");
        }
        for (dialog, around) in [("Total: 24,90 €", ""), ("", "Your order"), ("Send money", "")] {
            let next = Element {
                dialog: dialog.into(),
                ancestor: around.into(),
                ..element("AXButton", "Next")
            };
            assert!(shows_money(&next), "{dialog}{around}");
        }
    }

    /// The words of a page, which have no name.
    fn words(value: &str) -> Element {
        Element {
            value: value.into(),
            ..element("AXStaticText", "")
        }
    }

    #[test]
    fn what_nobody_is_told_may_be_one() {
        for value in ["24,90 €", "Book now", "Your cart", &"a".repeat(CUT), &"é".repeat(CUT)] {
            assert!(shows_money(&words(value)), "{value}");
        }
        assert!(!shows_money(&words(&"é".repeat(CUT - 1))));
        for (dialog, rest) in [("Two tickets to Lugo…", ""), ("Two tickets", " to Lugo…")] {
            let next = Element {
                dialog: dialog.into(),
                rest_of_dialog: rest.into(),
                ..element("AXButton", "Next")
            };
            assert!(shows_money(&next), "{dialog}{rest}");
        }
        for hidden in [Hidden::Filled, Hidden::Empty] {
            assert!(shows_money(&Element {
                hidden: Some(hidden),
                ..element("AXTextField", "")
            }));
        }
        assert!(!shows_money(&element("AXSecureTextField", "Password")));
    }

    /// The shop can be in any country, also in one whose language no table here knows.
    #[test]
    fn a_price_is_one_in_any_money() {
        for price in [
            "499 Kč",
            "Kč",
            "1 299 kr",
            "kr 499",
            "12 990 Ft",
            "99 lei",
            "99 Lei",
            "AED 99",
            "EUR 24",
            "24,90",
            "1.299,00",
            "1'299.00",
            "฿500",
            "₴ 450",
            "450 грн",
            "R 1 299",
            "R500",
            "Rs. 1,299",
            "Rp 150.000",
            "RM 45",
            "S/ 120",
            "99 ر.س",
            "٩٩ ريال",
            "٢٤٫٩٠",
        ] {
            assert!(shows_money(&words(price)), "{price}");
        }
        for text in [
            "09:40",
            "10:30–12:45",
            "Gate 24",
            "3.5",
            "1.2.3",
            "12.01.2027",
            "Terminal 1",
            "80 %",
            "Try 2 of 5",
            "2 h 35 min",
            "192.168.1.10",
            "Row 12, seat 3",
            "6 ft",
            "R2",
            "DIN A4",
            "24 kg",
        ] {
            assert!(!shows_money(&words(text)), "{text}");
        }
    }

    #[test]
    fn a_basket_and_what_pays_are_signs_there_too() {
        for name in [
            "Betalen",
            "Winkelwagen",
            "Prijs",
            "Till kassan",
            "Varukorg",
            "Köp nu",
            "Betal nå",
            "Handlekurv",
            "Læg i kurv",
            "Ostoskori",
            "Maksa",
            "Zapłać",
            "Koszyk",
            "Kup teraz",
            "Košík",
            "Zaplatit",
            "Fizetés",
            "Kosár",
            "Coșul meu",
            "Plătește",
            "Καλάθι",
            "ΠΛΗΡΩΜΗ",
            "Sepete ekle",
            "Satın al",
            "Ödeme",
            "Кошик",
            "Оплатити",
            "Плащане",
            "Giỏ hàng",
            "Thanh toán",
            "Keranjang",
            "Bayar",
            "ตะกร้า",
            "ชำระเงิน",
            "סל קניות",
            "לתשלום",
            "سبد خرید",
            "پرداخت",
        ] {
            assert!(
                shows_money(&words(name)) && shows_money(&element("AXButton", name)),
                "{name}"
            );
        }
    }

    #[test]
    fn what_any_page_has_is_none() {
        for name in [
            "",
            "Next",
            "Siguiente",
            "Search",
            "Address and search bar",
            "Bookmark this tab",
            "Outbound flights",
            "Lugo, 3 January",
            "2 adults",
            "24",
            "US",
            "元気",
            "공원",
            "Departure 09:40",
            "Continue",
            "OK",
            "Accept all cookies",
            "Message",
            "Sort by time",
        ] {
            assert!(
                !shows_money(&element("AXButton", name)) && !shows_money(&words(name)),
                "{name}"
            );
        }
    }
}

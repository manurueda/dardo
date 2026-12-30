//! What did not work, as its card says it: what is the matter, and under that the buttons to go on.

use crate::touch::Touch;

/// Of a word that is the unit of the number before it, in characters: "euros".
const UNIT: usize = 5;

/// A button under what did not work.
#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    pub says: String,
    pub icon: Icon,
    pub press: Touch,
}

/// What the picture before its words is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Again,
    File,
    App,
    Page,
    Person,
    Settings,
    GoesOn,
}

impl Icon {
    pub const ALL: [Icon; 7] = [
        Icon::Again,
        Icon::File,
        Icon::App,
        Icon::Page,
        Icon::Person,
        Icon::Settings,
        Icon::GoesOn,
    ];

    /// As whoever proposes the way calls it. Any other word goes on.
    pub fn named(name: &str) -> Icon {
        match name {
            "again" => Icon::Again,
            "file" => Icon::File,
            "app" => Icon::App,
            "page" => Icon::Page,
            "person" => Icon::Person,
            "settings" => Icon::Settings,
            _ => Icon::GoesOn,
        }
    }
}

/// Where a line is full, no number parts from its unit: "1,240 €", "$ 20", "3 MB".
pub(crate) fn with_their_units(words: &str) -> String {
    let mut parts = words.split(' ').peekable();
    let mut all = String::with_capacity(words.len());
    while let Some(part) = parts.next() {
        all += part;
        if let Some(next) = parts.peek() {
            all.push(if are_one(part, next) { '\u{a0}' } else { ' ' });
        }
    }
    all
}

/// Whether they are a number and what it is of.
fn are_one(before: &str, after: &str) -> bool {
    let is_figure = |c: Option<char>| c.is_some_and(char::is_numeric);
    let unit = after.trim_end_matches(|c: char| c.is_ascii_punctuation() && c != '%' && c != '$');
    let is_unit = |word: &str| (1..=UNIT).contains(&word.chars().count()) && !word.contains(char::is_numeric);
    is_figure(before.chars().next_back()) && is_unit(unit) || is_money(before) && is_figure(after.chars().next())
}

/// A sign alone, which some write before the number.
fn is_money(word: &str) -> bool {
    let mut letters = word.chars();
    let is_sign = |c: char| matches!(c, '$' | '£' | '¥' | '\u{20a0}'..='\u{20cf}');
    letters.next().is_some_and(is_sign) && letters.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_stays_with_its_unit() {
        for (words, set) in [
            ("Where do I put the 1,240 €?", "Where do I put the 1,240_€?"),
            ("Son 1.240 euros, y faltan 3 %.", "Son 1.240_euros, y faltan 3_%."),
            ("It has 20 pages and costs $ 5", "It has 20_pages and costs $_5"),
            ("Es kostet € 1.240", "Es kostet €_1.240"),
            ("Find 12 invoices", "Find 12 invoices"),
            ("Call 612 345 678", "Call 612 345 678"),
            ("Ana - 3 - Theo", "Ana - 3 - Theo"),
            ("No  number", "No  number"),
            ("", ""),
        ] {
            assert_eq!(with_their_units(words).replace('\u{a0}', "_"), set);
        }
    }

    #[test]
    fn an_icon_that_nobody_knows_goes_on() {
        let names = ["again", "file", "app", "page", "person", "settings", "umbrella"];
        assert_eq!(names.map(Icon::named), Icon::ALL);
        assert_eq!(Icon::named(""), Icon::GoesOn);
    }
}

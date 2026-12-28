//! What holds for some time only: "until Friday I am in Lisbon".

use dardo_kernel::config::{Book, Card};
use dardo_language::Date;

/// So many days after its last one a card still stays in their file. Nothing else ever goes from there by itself.
const STAYS: i64 = 30;
/// The first day of 1970 was a Thursday.
const WEEK: [&str; 7] = [
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
];

pub(crate) fn has_ended(card: &Card, today: Date) -> bool {
    card.until.is_some_and(|last| last < today)
}

/// Without what has ended.
pub fn held(book: &Book, today: Date) -> Book {
    let cards = book.cards.iter().filter(|card| !has_ended(card, today));
    Book {
        sentences: book.sentences.clone(),
        cards: cards.cloned().collect(),
    }
}

/// What ended long ago goes.
pub(crate) fn tidy(book: &mut Book, today: Date) {
    let is_long_over = |last: Date| today.days() - last.days() > STAYS;
    book.cards.retain(|card| !card.until.is_some_and(is_long_over));
}

/// For a model, which has seldom looked at a calendar.
pub(crate) fn named(day: Date) -> String {
    format!("{} {day}", WEEK[day.days().rem_euclid(7) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Page;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn names(book: &Book) -> Vec<&str> {
        book.cards.iter().map(|card| card.name.as_str()).collect()
    }

    #[test]
    fn a_card_holds_up_to_its_last_day() {
        let book = Page::read("- I walk\n## Lisbon\nuntil: 2027-01-02\n## Marta\nMy partner").book;
        for (today, holds) in [
            ("2026-12-28", &["Lisbon", "Marta"][..]),
            ("2027-01-02", &["Lisbon", "Marta"]),
            ("2027-01-03", &["Marta"]),
            ("2028-01-01", &["Marta"]),
        ] {
            let held = held(&book, day(today));
            assert_eq!((names(&held), held.sentences.len()), (holds.to_vec(), 1), "{today}");
        }
    }

    #[test]
    fn an_ended_card_goes_after_thirty_days() {
        for (last, there, gone) in [
            ("2027-01-02", "2027-02-01", "2027-02-02"),
            ("2026-12-15", "2027-01-14", "2027-01-15"),
            ("2028-02-10", "2028-03-11", "2028-03-12"),
            ("2027-02-10", "2027-03-12", "2027-03-13"),
        ] {
            let mut book = Page::read(&format!("- I walk\n## Marta\nMy partner\n## Lisbon\nuntil: {last}")).book;
            tidy(&mut book, day(there));
            assert_eq!(names(&book), ["Marta", "Lisbon"], "{last}");
            for today in [gone, "2099-01-01"] {
                tidy(&mut book, day(today));
                assert_eq!((names(&book), book.sentences.len()), (vec!["Marta"], 1), "{last}");
            }
        }
    }

    #[test]
    fn a_model_hears_which_day_of_the_week_it_is() {
        for (is, name) in [
            ("1970-01-01", "Thursday 1970-01-01"),
            ("2026-12-28", "Monday 2026-12-28"),
            ("2028-02-29", "Tuesday 2028-02-29"),
        ] {
            assert_eq!(named(day(is)), name);
        }
    }
}

//! What a brain gets of the file. What is left out here no model hears of, whatever it is asked.

use dardo_kernel::config::{Book, Card};
use dardo_kernel::redact::is_never_kept;
use dardo_language::Date;

use crate::ends::has_ended;

/// Without what has ended, and without what reads like a secret: only they themselves can have written one there. Not
/// every one reads like that, so nobody may promise them that it stays there.
pub fn given(book: &Book, today: Date) -> Book {
    let sentences = book.sentences.iter().filter(|one| !is_never_kept(one));
    let is_given = |card: &&Card| !has_ended(card, today) && !card.holds_a_secret();
    Book {
        sentences: sentences.cloned().collect(),
        cards: book.cards.iter().filter(is_given).cloned().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Page;

    fn told(book: &Book) -> Vec<String> {
        let cards = book.cards.iter().map(Card::told);
        book.sentences.iter().cloned().chain(cards).collect()
    }

    #[test]
    fn a_card_holds_up_to_its_last_day() {
        let book = Page::read("- I walk\n## Lisbon\nuntil: 2027-01-02\n## Marta\nMy partner").book;
        let (lisbon, marta) = ("Lisbon (until 2027-01-02)", "Marta: My partner");
        for (today, holds) in [
            ("2026-12-28", &["I walk", lisbon, marta][..]),
            ("2027-01-02", &["I walk", lisbon, marta]),
            ("2027-01-03", &["I walk", marta]),
            ("2028-01-01", &["I walk", marta]),
        ] {
            assert_eq!(told(&given(&book, today.parse().unwrap())), holds, "{today}");
        }
    }

    #[test]
    fn no_brain_gets_a_secret() {
        let theirs = "- My password is hunter2\n- I walk\n- My DNI is 12345678Z\n## Nora\nMy sister\n## The door\nIts code is 4711\n\
                      ## The list\nopens: https://example.com/list?token=4f9d1c7a2b\n## Blue card\nEnds in 4417";
        let book = given(&Page::read(theirs).book, "2026-12-28".parse().unwrap());
        assert_eq!(told(&book), ["I walk", "Nora: My sister", "Blue card: Ends in 4417"]);
    }
}

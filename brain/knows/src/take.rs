//! One of them goes. First it is looked for, so that whoever takes it away can see before whether they want that.

use dardo_kernel::config::{Book, Card};
use dardo_lines::called::{self, NONE};

use crate::name::the_card;

/// What they mean, as it stands there.
pub enum Gone {
    Sentence(String),
    Card(Card),
}

impl Gone {
    /// All that it says, on one line.
    pub fn told(&self) -> String {
        match self {
            Gone::Sentence(sentence) => sentence.clone(),
            Gone::Card(card) => card.told(),
        }
    }
}

/// The card that is called so, or else the sentence that these words mean, or else the card whose name they mean. The
/// error is for the model.
pub fn the_one(book: &Book, words: &str) -> Result<Gone, String> {
    let of_a_card = |at: usize| Gone::Card(book.cards[at].clone());
    if let Some(at) = the_card(&book.cards, words)? {
        return Ok(of_a_card(at));
    }
    let sentence = called::the_one(words, book.sentences.iter().map(|one| [one.as_str()]));
    let found = match sentence {
        Ok(at) => return Ok(Gone::Sentence(book.sentences[at].clone())),
        Err(NONE) => {
            let names = book.cards.iter().map(|card| [&card.name].into_iter().chain(&card.also));
            called::the_one(words, names.map(|names| names.map(String::as_str)))
        }
        Err(why) => Err(why),
    };
    found.map(of_a_card).map_err(|why| format!("{why}. {}", listed(book)))
}

pub fn remove(book: &mut Book, gone: &Gone) {
    match gone {
        Gone::Sentence(sentence) => book.sentences.retain(|one| one != sentence),
        Gone::Card(card) => book.cards.retain(|one| one != card),
    }
}

/// All that is there, for a model: the sentences, and of the cards only the names.
pub fn listed(book: &Book) -> String {
    if *book == Book::default() {
        return "Nothing is kept".into();
    }
    let sentences: String = book.sentences.iter().map(|one| format!("\n- {one}")).collect();
    let names: Vec<&str> = book.cards.iter().map(|card| card.name.as_str()).collect();
    let named = match names.is_empty() {
        true => String::new(),
        false => format!("\nBy a name: {}", names.join(", ")),
    };
    format!("This is kept:{sentences}{named}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Page;

    const PAGE: &str = "\
- My terminal is Ghostty
- My boss is Ada
- My editor is Zed
## Marta
also: Marta from the studio
My partner
## The trip to Lisbon
In May
## Ada
She runs the studio";

    #[test]
    fn it_is_found_by_its_name_or_by_its_words() {
        let book = Page::read(PAGE).book;
        for (words, found) in [
            ("marta", "Marta (also: Marta from the studio): My partner"),
            // The card before the sentence, when it is called just so.
            ("Ada", "Ada: She runs the studio"),
            ("boss", "My boss is Ada"),
            ("lisbon", "The trip to Lisbon: In May"),
            ("from the studio", "Marta (also: Marta from the studio): My partner"),
        ] {
            let gone = the_one(&book, words).unwrap_or_else(|why| panic!("{words}: {why}"));
            assert_eq!(gone.told(), found);
            let mut left = book.clone();
            remove(&mut left, &gone);
            assert_eq!(left.sentences.len() + left.cards.len(), 5, "{words}");
            assert!(the_one(&left, found).is_err());
        }
    }

    #[test]
    fn the_model_hears_what_there_is_when_it_is_not_clear() {
        let book = Page::read(PAGE).book;
        let there = "This is kept:\n- My terminal is Ghostty\n- My boss is Ada\n- My editor is Zed\nBy a name: Marta, \
                     The trip to Lisbon, Ada";
        for (words, why) in [
            ("my", "more than one has these words"),
            ("Theo", "none has these words"),
        ] {
            assert_eq!(the_one(&book, words).err(), Some(format!("{why}. {there}")));
        }
        let nothing = the_one(&Book::default(), "Marta").err();
        assert_eq!(nothing.as_deref(), Some("none has these words. Nothing is kept"));
        let twice = Page::read("## Theo\nx\n## theo\ny").book;
        assert!(
            the_one(&twice, "Theo")
                .err()
                .unwrap()
                .ends_with(" there:\n- Theo: x\n- theo: y")
        );
    }
}

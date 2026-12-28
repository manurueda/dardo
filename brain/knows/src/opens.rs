//! "Open Lince": what they call by a name can be an app, a folder or a page, and then no model has to look for it.

use dardo_kernel::config::Book;
use dardo_lines::sounds;

use crate::name::names;

#[derive(Debug, PartialEq, Eq)]
pub enum Opens {
    /// It is on the card with the name `of`.
    This { what: String, of: String },
    /// A model has to read what they told of it: that says nothing of what it opens, or two are called so.
    Unclear,
    /// Nothing is called so.
    Nothing,
}

/// The whole of a name, however it was written down, and with "la" or "mi" in front or without.
pub fn opens(book: &Book, name: &str) -> Opens {
    let called = sounds::of_a_name(name);
    let is_it = |one: &String| !called.is_empty() && sounds::of_a_name(one) == called;
    let mut cards = book.cards.iter().filter(|card| names(card).any(is_it));
    match (cards.next(), cards.next()) {
        (None, _) => Opens::Nothing,
        (Some(card), None) => card.opens.as_ref().map_or(Opens::Unclear, |what| Opens::This {
            what: what.clone(),
            of: card.name.clone(),
        }),
        _ => Opens::Unclear,
    }
}

/// A line opened nothing with this, and just that stands on a card. For a model: whose it is, and how it gets right again.
pub fn mends(book: &Book, what: &str) -> Option<String> {
    // Another disk may only not be connected.
    let mut cards = book.cards.iter().filter(|_| !what.starts_with("/Volumes/"));
    let name = &cards.find(|card| card.opens.as_deref() == Some(what))?.name;
    Some(format!(
        "Their card {name:?} says that it opens this, and nothing is there. Look where it is now and tell them. Once they \
         say that it is the one, write: remember {name:?} \"opens: …\""
    ))
}

/// Whatever they can say to open one of them.
pub fn openable(book: &Book) -> Vec<String> {
    let cards = book.cards.iter().filter(|card| card.opens.is_some());
    cards.flat_map(names).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Page;

    #[test]
    fn a_card_that_opens_nothing_says_so_to_the_model() {
        let book = Page::read("## Lince\nopens: ~/work/lince-web\n## The photos\nopens: /Volumes/Photos/2026").book;
        assert!(
            mends(&book, "~/work/lince-web").is_some_and(|told| told.starts_with("Their card \"Lince\" says")
                && told.ends_with(" write: remember \"Lince\" \"opens: …\""))
        );
        for what in ["/Volumes/Photos/2026", "~/work/lince", "Lince", ""] {
            assert_eq!(mends(&book, what), None, "{what}");
        }
    }

    #[test]
    fn a_name_means_the_card_that_is_called_so() {
        let book = Page::read(
            "## Lince\nalso: la app de fotos\nopens: ~/work/lince-web\n## El molino\nopens: https://example.com/mill\n\
             ## Marta\nMy partner\n## Theo\nopens: Slack\n## Teo\nopens: Mail\n## Iker\nalso: 🚲\nopens: Notes",
        );
        for (name, what) in [
            ("Lince", "~/work/lince-web"),
            ("linse", "~/work/lince-web"),
            ("LINCE", "~/work/lince-web"),
            ("la app de fotos", "~/work/lince-web"),
            ("mi app de fotos", "~/work/lince-web"),
            ("molino", "https://example.com/mill"),
            ("the Molino", "https://example.com/mill"),
            ("Íquer", "Notes"),
        ] {
            assert!(
                matches!(opens(&book.book, name), Opens::This { what: it, .. } if it == what),
                "{name}"
            );
        }
        for name in ["Marta", "Theo", "Teo"] {
            assert_eq!(opens(&book.book, name), Opens::Unclear, "{name}");
        }
        for name in ["", "la", "Lince web", "app", "fotos", "la web del molino", "🚲", "Nora"] {
            assert_eq!(opens(&book.book, name), Opens::Nothing, "{name}");
        }
        let names = ["Lince", "la app de fotos", "El molino", "Theo", "Teo", "Iker", "🚲"];
        assert_eq!(openable(&book.book), names);
    }
}

//! What a card is called.

use dardo_kernel::config::Card;
use dardo_lines::called::plain;
use dardo_text::text::lower;

/// The same for all ways to write a name. Of one that is only a picture nothing would be left without its signs.
pub(crate) fn key(name: &str) -> String {
    Some(plain(name))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| lower(name))
}

pub(crate) fn names(card: &Card) -> impl Iterator<Item = &String> {
    [&card.name].into_iter().chain(&card.also)
}

/// Its name or one of the others.
pub(crate) fn is_called(card: &Card, name: &str) -> bool {
    let name = key(name);
    names(card).any(|one| key(one) == name)
}

/// Where the card stands that is called so. The error is for the model: only by hand can two have come in.
pub(crate) fn the_card(cards: &[Card], name: &str) -> Result<Option<usize>, String> {
    let all: Vec<usize> = (0..cards.len()).filter(|at| is_called(&cards[*at], name)).collect();
    if let [] | [_] = all[..] {
        return Ok(all.first().copied());
    }
    let lines: String = all.iter().map(|at| format!("\n- {}", cards[*at].told())).collect();
    Err(format!(
        "more than one is called so, as they wrote it by hand into their file. Ask them to give one of them another \
         name there:{lines}"
    ))
}

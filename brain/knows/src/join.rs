//! Two changes at once: they wrote in their file by hand, and in the same minute they told Dardo something.

use dardo_kernel::config::{Book, Card};

use crate::name::key;

/// What a brain changed, done to what stands in the file now. `before` is what the brain was given, and `after` what it
/// has. What nobody changed there stays as they wrote it.
pub fn joined(mut there: Book, before: &Book, after: &Book) -> Book {
    there
        .sentences
        .retain(|one| after.sentences.contains(one) || !before.sentences.contains(one));
    for one in &after.sentences {
        if !before.sentences.contains(one) && !there.sentences.contains(one) {
            there.sentences.push(one.clone());
        }
    }
    // A card is another one as soon as one part of it is. By its name it is still the same.
    let changed = |card: &Card| {
        after
            .cards
            .iter()
            .find(|one| one.name == card.name && !before.cards.contains(one))
    };
    let place = |there: &Book, card: &Card| {
        let same = there.cards.iter().position(|one| one == card);
        same.or_else(|| there.cards.iter().position(|one| key(&one.name) == key(&card.name)))
    };
    for card in before.cards.iter().filter(|card| !after.cards.contains(card)) {
        match (place(&there, card), changed(card)) {
            (Some(at), Some(now)) => take_over(&mut there.cards[at], card, now),
            (Some(at), None) => drop(there.cards.remove(at)),
            (None, Some(now)) => there.cards.push(now.clone()),
            (None, None) => {}
        }
    }
    let is_new = |card: &&Card| !before.cards.iter().any(|one| one.name == card.name);
    for card in after.cards.iter().filter(is_new) {
        match place(&there, card) {
            Some(at) => take_over(&mut there.cards[at], &Card::default(), card),
            None => there.cards.push(card.clone()),
        }
    }
    there
}

/// Each part that is another one than before.
fn take_over(there: &mut Card, before: &Card, after: &Card) {
    if before.also != after.also {
        there.also.clone_from(&after.also);
    }
    if before.opens != after.opens {
        there.opens.clone_from(&after.opens);
    }
    if before.text != after.text {
        there.text.clone_from(&after.text);
    }
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

    use super::*;
    use crate::page::Page;

    fn comes_to(there: &str, before: &str, after: &str) -> String {
        let read = |text: &str| Page::read(text).book;
        let book = joined(read(there), &read(before), &read(after));
        let page = Page {
            title: Some("All".into()),
            book,
        };
        page.write(Written::default().texts())
    }

    #[test]
    fn by_hand_and_by_voice_at_once_both_stay() {
        let before = "- I walk\n- I use Zed\n## Marta\nalso: Tita\nopens: Mail\nMy partner\n## Nora\nMy sister\n## Lisbon\nIn May";
        // By voice: another editor, Marta has left, Nora has gone, and somebody new.
        let after = "- I walk\n- I use Helix\n## Marta\nalso: Tita\nopens: Mail\nShe has left\n## Lisbon\nIn May\n## Theo\nHer son";
        // By hand: no walk any more, a train, Marta by Slack, Lisbon in June, and Theo too.
        let there = "- I use Zed\n- I take the train\n## Lisbon\nIn June\n## Marta\nalso: Tita, Martita\nopens: Slack\nMy partner\n\
                     ## Nora\nMy sister\n## Theo\nopens: Notes\nA neighbour";
        assert_eq!(
            comes_to(there, before, after),
            "# All\n\n- I take the train\n- I use Helix\n\n## Lisbon\nIn June\n\n## Marta\nalso: Tita, Martita\nopens: \
             Slack\nShe has left\n\n## Theo\nopens: Notes\nHer son\n"
        );
        // Nobody wrote by hand: it is what the brain has.
        assert_eq!(comes_to(before, before, after), comes_to(after, after, after));
        // The brain changed nothing: it is what they wrote.
        assert_eq!(comes_to(there, before, before), comes_to(there, there, there));
    }

    #[test]
    fn what_one_took_away_and_the_other_changed() {
        let before = "- I walk\n## Marta\nMy partner\n## Marta\nMy neighbour";
        // They deleted her by hand, and told Dardo something new of her.
        let after = "- I walk\n## Marta\nMy partner, on leave\n## Marta\nMy neighbour";
        assert_eq!(
            comes_to("- I walk", before, after),
            "# All\n\n- I walk\n\n## Marta\nMy partner, on leave\n"
        );
        // Of two that are called the same, the one goes that they meant.
        let after = "- I walk\n## Marta\nMy partner";
        assert_eq!(
            comes_to(before, before, after),
            "# All\n\n- I walk\n\n## Marta\nMy partner\n"
        );
        // All of it goes, but for what the brain never had.
        assert_eq!(
            comes_to(&format!("{before}\n## Theo\nNew"), before, ""),
            "# All\n\n## Theo\nNew\n"
        );
    }
}

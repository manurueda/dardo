//! What they told Dardo to remember is shown to them once it is in their file.

use dardo_kernel::config::Book;

use super::App;
use crate::show::now;

impl App {
    /// `after` is in there now, and until now it was `before`. Nothing is said of what is gone from there.
    pub(super) fn show_what_is_kept(&mut self, before: &Book, after: &Book) {
        let what = new_in(after, before);
        if !what.is_empty() {
            let texts = &self.tongue.texts().knows;
            self.show.stage.kept(texts.saving, &texts.saved(&what), now());
        }
    }
}

/// Each sentence that is new or has other words, and each card by its name.
fn new_in(after: &Book, before: &Book) -> String {
    let sentences = after.sentences.iter().filter(|one| !before.sentences.contains(one));
    let cards = after.cards.iter().filter(|card| !before.cards.contains(card));
    let new: Vec<&str> = sentences
        .chain(cards.map(|card| &card.name))
        .map(String::as_str)
        .collect();
    new.join(". ")
}

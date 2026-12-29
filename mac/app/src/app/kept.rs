//! What they told Dardo to remember is shown to them once it is in their file. A press on that opens it.

use dardo_kernel::config::Book;
use dardo_language::ENGLISH;
use dardo_lines::itself::knows_about;

use super::App;
use crate::show::now;

impl App {
    /// `after` is in there now, and until now it was `before`. Nothing is said of what is gone from there.
    pub(super) fn show_what_is_kept(&mut self, before: &Book, after: &Book) {
        let Some((what, opens)) = new_in(after, before) else {
            return;
        };
        let texts = &self.tongue.texts().knows;
        let saved = texts.saved(&what);
        self.show.stage.kept(texts.saving, &saved, &opens, now());
    }
}

/// Each sentence that is new or has other words, and each card by its name. And what `open` calls the place where all of
/// that stands.
fn new_in(after: &Book, before: &Book) -> Option<(String, String)> {
    let sentences = after.sentences.iter().filter(|one| !before.sentences.contains(one));
    let cards = after.cards.iter().filter(|card| !before.cards.contains(card));
    let sentences: Vec<&str> = sentences.map(String::as_str).collect();
    let cards: Vec<&str> = cards.map(|card| &*card.name).collect();
    let opens = match (&*sentences, &*cards) {
        ([], []) => return None,
        ([], [card]) => knows_about(card),
        (_, []) => knows_about(ENGLISH.window.about_me),
        _ => "Dardo knows".into(),
    };
    Some(([sentences, cards].concat().join(". "), opens))
}

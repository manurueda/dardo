//! What they call by a name goes on a card: who somebody is, what a job of theirs opens. A model writes it for them, only
//! when they asked for that, and only in their words.

use dardo_data::today;
use dardo_kernel::Config;
use dardo_kernel::config::Book;
use dardo_knows::{Change, New};
use dardo_lines::called::plain;

use super::own_words::not_theirs;
use super::ways::wants_it_kept;
use super::{NEVER_KEPT, NO_MEMORY, NOT_THEIRS, is_to_go, offered};
use crate::session::asked::Theirs;

const NOT_ASKED: &str = "the user did not ask to remember that: ask them whether to";

/// `parts`: what else they call it, what it opens, until when, how it is. What is not named stays as it was. Both answers are for the
/// model.
pub fn know(config: &Config, name: &str, parts: &[String], said: &Theirs) -> Result<String, String> {
    let change = |book: &mut Book| {
        let new = New::read(name, parts)?;
        let words = new.words();
        let change = new.on(book, today())?;
        if change.after.holds_a_secret() {
            return Err(NEVER_KEPT.into());
        }
        let strange = strange(&words, &change, &config.apps.list(), said);
        if !strange.is_empty() {
            return Err(format!("the user did not say {strange:?}. {NOT_THEIRS}"));
        }
        let is_asked = wants_it_kept(&said.now) || !offered(said).is_empty();
        let is_no_longer_so = || change.before.as_ref().is_some_and(|card| is_to_go(&card.text, said));
        if !is_asked && !is_no_longer_so() {
            return Err(NOT_ASKED.into());
        }
        Ok(change.done_to(book))
    };
    config.remembered.change_book(change).ok_or(NO_MEMORY)?
}

/// What of it is not theirs: they did not say it, nor what they said yes to, and it was not on that card before.
fn strange(words: &str, change: &Change, apps: &[String], said: &Theirs) -> Vec<String> {
    let before = change.before.as_ref();
    let told = before.map(|card| card.told()).unwrap_or_default();
    let theirs = format!("{}\n{told}\n{}", said.all, offered(said).join("\n"));
    let mut strange = not_theirs(words, &theirs, apps);
    // No page can bring an app, and what was opened for them is what they see.
    let is_an_app = |what: &str| apps.iter().any(|app| plain(app) == plain(what));
    let is_open = |what: &str| said.opened.iter().any(|one| one == what);
    let opens = change.after.opens.as_deref();
    if let Some(what) = opens.filter(|what| !is_an_app(what) && !is_open(what)) {
        strange.extend(not_theirs(what, &theirs, apps));
    }
    strange.into_iter().map(str::to_owned).collect()
}

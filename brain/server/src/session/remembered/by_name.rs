//! What they call by a name goes on a card: who somebody is, what a job of theirs opens. A model writes it for them, only
//! when they asked for that, and only in their words.

use std::iter;

use dardo_data::today;
use dardo_kernel::Config;
use dardo_kernel::config::{Book, Card};
use dardo_knows::{Change, New, fits};
use dardo_lines::called::plain;
use dardo_lines::links::is_link;

use super::ends::says_when_it_ends;
use super::own_words::{self, is_heard, not_theirs, share_a_word, speak_of_the_same};
use super::ways::wants_it_kept;
use super::{NEVER_KEPT, NO_MEMORY, NOT_THEIRS, is_to_go, offered};
use crate::session::asked::Theirs;

const NOT_ASKED: &str = "the user did not ask to remember that: ask them whether to";
/// The same, for an app that asks them itself.
const OFFER_IT: &str = "the user did not ask to remember that. If it helps the next time, too, write it as offer, as your \
                        last command: Dardo asks them itself";

const NOT_MEANT: &str = "it stays as it was. If that is to change, ask them whether to remember it, with that name and \
                         all of it in the question";

const NO_END: &str = "the user did not say that it holds for some time only: write it without \"until: …\", or ask them \
                      whether to remember it until then, with that day in the question";

/// `parts`: what else they call it, what it opens, until when, how it is. What is not named stays as it was. Both answers
/// are for the model.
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
            let opens = change.after.opens.as_deref();
            let seen = opens.filter(|what| said.opened.iter().any(|one| one == what));
            let is_enough = |name| format!(". Of what it opens it is enough to name {name}");
            let is_enough = seen.and_then(goes_by).map(is_enough).unwrap_or_default();
            return Err(format!("the user did not say {strange:?}. {NOT_THEIRS}{is_enough}"));
        }
        if ends(&change) && !says_when_it_ends(&theirs(said)) {
            return Err(NO_END.into());
        }
        let is_asked = wants_it_kept(&said.now) || !offered(said).is_empty();
        let is_no_longer_so = || change.before.as_ref().is_some_and(|card| is_to_go(&card.text, said));
        if !is_asked && !is_no_longer_so() {
            return Err(NOT_ASKED.into());
        }
        let is_another = |card: &&Card| !is_meant(card, book, &change.after, said);
        if let Some(Card { name, .. }) = change.before.as_ref().filter(is_another) {
            return Err(format!("the user did not speak of {name:?} now, and {NOT_MEANT}"));
        }
        Ok(change.done_to(book))
    };
    config.remembered.change_book(change).ok_or(NO_MEMORY)?
}

/// Whoever wrote it unasked need not ask them in words of its own.
pub fn is_to_be_offered(why: String) -> String {
    if why == NOT_ASKED { OFFER_IT.into() } else { why }
}

/// It gets a last day, or another one. No model is told of it after that.
fn ends(change: &Change) -> bool {
    let before = change.before.as_ref().and_then(|card| card.until);
    change.after.until.is_some_and(|last| before != Some(last))
}

/// Of late, and what they were asked and said yes to.
pub(super) fn theirs(said: &Theirs) -> String {
    format!("{}\n{}", said.all, offered(said).join("\n"))
}

/// Whether they speak of this card. "Remember that she is on leave" is about one that they named before, and then only
/// words of theirs go on it. Nobody can read in them whether a day or an app is right.
fn is_meant(card: &Card, book: &Book, after: &Card, said: &Theirs) -> bool {
    let only_words = (&card.opens, card.until) == (&after.opens, after.until);
    let spoken = match wants_it_kept(&said.now) && !only_words {
        true => &said.now,
        false => &said.all,
    };
    let spoken = format!("{spoken}\n{}", offered(said).join("\n"));
    let mut names = iter::once(&card.name).chain(&card.also);
    fits(book, &spoken).contains(&card)
        || names.any(|name| share_a_word(name, &spoken))
        || speak_of_the_same(&card.text, &spoken)
}

/// What of it is not theirs: they did not say it, nor what they said yes to, and it was not on that card before.
pub(super) fn strange(words: &str, change: &Change, apps: &[String], said: &Theirs) -> Vec<String> {
    let before = change.before.as_ref();
    let told = before.map(|card| card.told()).unwrap_or_default();
    let theirs = format!("{}\n{told}", theirs(said));
    let mut strange = not_theirs(words, &theirs, apps);
    // What was opened for them is what they see. But a page can have the model open another one of its own, or a file that
    // it has just brought here, so they have to have named it, or to hear what it is. No page can bring an app.
    let is_opened = |what: &str| said.opened.iter().any(|one| plain(one) == plain(what));
    let is_an_app = |what: &str| {
        let is_one = apps.iter().any(|app| plain(app) == plain(what));
        is_one && (is_opened(what) || is_heard(what, &theirs))
    };
    let is_known = |what: &str| match goes_by(what) {
        Some(site) if is_link(what) => names(&theirs, site),
        Some(name) => speak_of_the_same(&own_words::words(name).join(" "), &theirs),
        None => false,
    };
    let is_open = |what: &str| said.opened.iter().any(|one| one == what) && is_known(what);
    let opens = change.after.opens.as_deref();
    if let Some(what) = opens.filter(|what| !is_an_app(what) && !is_open(what)) {
        strange.extend(not_theirs(what, &theirs, apps));
    }
    strange.into_iter().map(str::to_owned).collect()
}

/// `studio.example` for a page there, and `lince-web` for the folder with that path.
pub(super) fn goes_by(what: &str) -> Option<&str> {
    match is_link(what) {
        true => site_of(what),
        false => what.trim_end_matches('/').rsplit('/').next(),
    }
}

fn site_of(link: &str) -> Option<&str> {
    let (scheme, rest) = link.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let is_page = ["http", "https"].iter().any(|one| scheme.eq_ignore_ascii_case(one)) && !host.is_empty();
    is_page.then(|| host.strip_prefix("www.").unwrap_or(host))
}

/// The whole of it: "notstudio.example" and "studio.example.net" are others.
fn names(text: &str, site: &str) -> bool {
    let is_of_a_site = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | ':');
    let mut words = text
        .split(|c| !is_of_a_site(c))
        .map(|word| word.trim_matches(['.', ':']));
    words.any(|word| word.strip_prefix("www.").unwrap_or(word).eq_ignore_ascii_case(site))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_is_named_whole() {
        let link = "https://www.studio.example/new?id=7";
        assert_eq!(site_of(link), Some("studio.example"));
        for (said, is_named) in [
            ("¿Recuerdo que el estudio es studio.example?", true),
            ("Remember www.Studio.example.", true),
            ("It is https://studio.example/old, as before", true),
            ("notstudio.example", false),
            ("studio.example.net", false),
            ("the studio", false),
            ("", false),
        ] {
            assert_eq!(names(said, site_of(link).unwrap()), is_named, "{said}");
        }
        for what in [
            "mailto:ada@studio.example",
            "notes://open/7",
            "https:///new",
            "~/work/lince-web",
        ] {
            assert_eq!(site_of(what), None, "{what}");
        }
    }
}

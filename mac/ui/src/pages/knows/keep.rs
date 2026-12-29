//! What they wrote there goes where it stands from then on: with all else that Dardo knows, or in the settings.

use std::sync::Arc;

use dardo_app::{Known, Settings, View, Wish};
use dardo_instant::{is_taken, meaning, named, opens_something, put as put_shortcut, shortcut};
use dardo_kernel::config::{Card, SpokenShortcut};
use dardo_kernel::redact::is_never_kept;
use dardo_knows::{Fields, Wrong, names_in, put, sentences};
use dardo_language::Date;
use dardo_text::text::{len, strip};
use dardo_text::tongue::Tongue;

use super::state::{Refused, Which, Whole};
use crate::own::Own;

/// Of a word that it hears wrong, in letters.
const MOST_OF_A_WORD: usize = 60;

/// What it has to know to keep one of them.
#[derive(Clone)]
pub struct Keeper {
    pub which: Which,
    /// As it stands there now.
    pub there: Whole,
    /// The same, in its fields.
    pub fields: Fields,
    known: Arc<Known>,
    settings: Arc<Settings>,
    tongue: Tongue,
}

impl Keeper {
    pub fn new(which: Which, there: Whole, fields: Fields, view: &View) -> Keeper {
        Keeper {
            which,
            there,
            fields,
            known: view.known.clone(),
            settings: view.settings.clone(),
            tongue: view.tongue,
        }
    }

    pub fn write(&self, own: &mut Own, write: impl FnOnce(&mut Fields)) {
        own.knows.write(&self.which, (&self.there, &self.fields), write);
    }

    /// They pressed Return or the button. What cannot stay says why, and they can write on.
    pub fn keep(&self, own: &mut Own) {
        let Some(draft) = own.knows.draft(&self.which).filter(|draft| draft.kept.is_none()) else {
            return;
        };
        let (written, was) = (draft.fields.clone(), draft.was.clone());
        if written == self.fields && was == self.there && was != Whole::New {
            return own.knows.drop_draft(&self.which);
        }
        match self.put(&written, was, own) {
            Ok(Some(now)) => own.knows.has_kept(&self.which, now),
            Ok(None) => own.knows.drop_draft(&self.which),
            Err(wrong) => own.knows.wrong = Some(wrong),
        }
    }

    /// By which name it stands there. `None`: it is as it was.
    fn put(&self, written: &Fields, was: Whole, own: &mut Own) -> Result<Option<Which>, Refused> {
        match was {
            Whole::Sentences(was) => {
                let change = sentences(&written.text, &was).map_err(Refused::Card)?;
                own.wish(Wish::Know(Box::new(change)));
                Ok(Some(Which::Me))
            }
            Whole::Words(was) => self.put_words(&written.text, was, own),
            Whole::Card(was) => self.put_card(written, Some(was), own),
            Whole::Shortcut(was) => self.put_shortcut(written, Some(was), own),
            Whole::New if is_shortcut(written) => self.put_shortcut(written, None, own),
            Whole::New => self.put_card(written, None, own),
        }
    }

    fn put_card(&self, written: &Fields, was: Option<Card>, own: &mut Own) -> Result<Option<Which>, Refused> {
        let today: Date = own.clock.this_day();
        let card = written
            .read(&self.known.book, was.as_ref(), today)
            .map_err(Refused::Card)?;
        if was.as_ref() == Some(&card) {
            return Ok(None);
        }
        let now = Which::Card(card.name.clone());
        own.wish(Wish::Know(Box::new(move |book| put(book, was.as_ref(), card))));
        Ok(Some(now))
    }

    fn put_shortcut(
        &self,
        written: &Fields,
        was: Option<SpokenShortcut>,
        own: &mut Own,
    ) -> Result<Option<Which>, Refused> {
        let is_missing = strip(&written.name).is_empty() || strip(&written.text).is_empty();
        let unfit = if is_missing { Wrong::Missing } else { Wrong::TooLong };
        let new = shortcut(&written.name, &written.text).ok_or(Refused::Card(unfit))?;
        if is_never_kept(&new.means) {
            return Err(Refused::Card(Wrong::Secret));
        }
        if was.as_ref() == Some(&new) {
            return Ok(None);
        }
        let all = &self.settings.shortcuts;
        // One that they have goes on doing what stands here, also where its words are an order by now.
        if meaning(&new.says, all).is_none() && is_taken(&new.says, self.tongue) {
            return Err(Refused::Order(new.says));
        }
        if let Some(other) = named(&new.says, all).filter(|other| was.as_ref() != Some(*other)) {
            return Err(Refused::Card(Wrong::Taken(other.says.clone())));
        }
        let now = Which::Shortcut(new.says.clone());
        own.change(move |settings| {
            let all = &mut settings.shortcuts;
            match was.and_then(|was| all.iter().position(|one| *one == was)) {
                Some(at) => all[at] = new,
                None => put_shortcut(all, new),
            }
        });
        Ok(Some(now))
    }

    fn put_words(&self, text: &str, was: Vec<String>, own: &mut Own) -> Result<Option<Which>, Refused> {
        let mut words: Vec<String> = vec![];
        for word in names_in(text) {
            if !words.contains(&word) {
                words.push(word);
            }
        }
        let is_new = |word: &&String| !was.contains(word);
        if words.iter().filter(is_new).any(|word| is_never_kept(word)) {
            return Err(Refused::Card(Wrong::Secret));
        }
        if words.iter().filter(is_new).any(|word| len(word) > MOST_OF_A_WORD) {
            return Err(Refused::Card(Wrong::TooLong));
        }
        if words == was {
            return Ok(None);
        }
        own.change(move |settings| {
            let there = std::mem::take(&mut settings.words);
            // Those that they told it while they wrote.
            let told = there
                .into_iter()
                .filter(|word| !was.contains(word) && !words.contains(word));
            let told: Vec<String> = told.collect();
            settings.words = words;
            settings.words.extend(told);
        });
        Ok(Some(Which::Words))
    }

    /// It goes, as they see it. What Dardo was told of it a moment ago stays, and they see that.
    pub fn delete(&self, own: &mut Own) {
        match self.there.clone() {
            Whole::Card(gone) => own.wish(Wish::Know(Box::new(move |book| {
                book.cards.retain(|card| *card != gone);
            }))),
            Whole::Shortcut(gone) => own.change(move |settings| settings.shortcuts.retain(|one| *one != gone)),
            Whole::Sentences(_) | Whole::Words(_) | Whole::New => return,
        }
        own.knows.drop_draft(&self.which);
        own.knows.look_at(None);
    }
}

/// A word of theirs for an order, and nobody and nothing by a name: that is in quotes, or what they wrote under it opens
/// something.
fn is_shortcut(written: &Fields) -> bool {
    let mut letters = written.name.trim().chars();
    let is_quoted = letters.next().is_some_and(is_a_mark) && letters.next_back().is_some_and(is_a_mark);
    let has_no_more = [&written.also, &written.opens, &written.until]
        .iter()
        .all(|part| part.trim().is_empty());
    has_no_more && (is_quoted || opens_something(&written.text))
}

fn is_a_mark(letter: char) -> bool {
    matches!(
        letter,
        '"' | '“' | '”' | '„' | '‟' | '«' | '»' | '「' | '」' | '『' | '』'
    )
}

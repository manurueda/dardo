//! What they told Dardo to remember. It is in a file that they can read and change, and stands in the one of an older
//! version, too.

use std::collections::BTreeSet;
use std::io;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use dardo_data::today;
use dardo_kernel::config::{Book, Card};
use dardo_knows::{Knows, given};

use super::did::Did;
use super::{App, knows_file, memory_file};
use crate::memory::Memory;
use crate::mind::Learned;
use crate::view::Known;

impl App {
    /// What the brain has learned of them since this was called last is kept. The answer: all that it may know now, and
    /// those of the cards that sleep. `None`: they want no memory.
    pub(super) fn learns_of_them(&mut self) -> Option<(Book, BTreeSet<String>)> {
        self.follow_a_clean_slate();
        if let Some(Learned {
            words,
            shortcuts,
            to_do,
            remembered,
        }) = self.mind.learned()
        {
            self.change(|settings| (settings.words, settings.shortcuts, settings.to_do) = (words, shortcuts, to_do));
            self.keep(remembered);
        }
        let used = self.mind.needed();
        let Some(knows) = self.knows.as_mut().filter(|_| self.view.settings.memory) else {
            self.view.known = Arc::default();
            return None;
        };
        let asleep = knows.asleep(&used, seconds());
        let seen = &self.view.known;
        let known = Known {
            book: knows.book().clone(),
            last: knows.last(),
            asleep: asleep.clone(),
        };
        if **seen != known {
            self.view.known = Arc::new(known);
        }
        let known = given(knows.book(), today());
        // Their own file has all of it, so nobody has to hear why the other one cannot be written.
        let _ = self.tell_older(&asleep);
        Some((known, asleep))
    }

    /// What they wrote there by hand counts from now on, and so does what they told an older version. For whoever wants
    /// no memory nothing is read and nothing written.
    pub(super) fn look_in_their_file(&mut self) {
        if !self.view.settings.memory {
            self.knows = None;
            return;
        }
        let is_new = self.knows.is_none();
        let path = knows_file(&self.ports.places);
        let mut done = self.knows.get_or_insert_with(|| Knows::new(path)).look();
        if is_new {
            // Until they mend it, this one goes by what an older version would.
            if done.is_err() {
                self.memory.stands_in(vec![]);
            }
            done = done.and(self.take_over());
        }
        self.saved(self.shown().notices.memory_not_saved, done);
        if is_new {
            self.look_at_what_it_knows();
        }
    }

    /// What stands in the file of an older version, and not in theirs.
    fn take_over(&mut self) -> io::Result<()> {
        let texts = self.shown();
        match (&mut self.knows, self.memory.not_in_knows()) {
            (Some(knows), Some(there)) => knows.take_over(&there, today(), texts)?,
            _ => return Ok(()),
        }
        self.memory.taken_over();
        Ok(())
    }

    /// Whoever goes back to an older version finds it there. What that one wrote since comes here first.
    fn tell_older(&mut self, asleep: &BTreeSet<String>) -> io::Result<()> {
        self.take_over()?;
        let (texts, known) = (self.shown(), self.knows.as_ref());
        let older = known.and_then(|knows| knows.for_older(&self.memory.kept(), asleep, today()));
        let (Some(knows), Some(older)) = (known, older) else {
            return Ok(());
        };
        let file = memory_file(&self.ports.places);
        self.memory.copy(&file)?;
        // What they had forgotten there is still beside their file.
        let wrote_another = self.memory.is_of_another();
        let is_new = self.memory.follow(older.lines());
        if is_new {
            self.memory.save(&file)?;
        }
        if is_new || wrote_another {
            let gone = knows.stands_there(older, texts)?;
            self.memory.forget_in_copy(&file, &gone)?;
        }
        Ok(())
    }

    /// They told Dardo to forget all of it, and not only what a brain knows: also what an older app noted by itself, and
    /// every copy.
    fn follow_a_clean_slate(&mut self) {
        if !self.mind.was_cleared() {
            return;
        }
        let gone = match &mut self.knows {
            Some(knows) => knows.clear(),
            None => Knows::delete(&knows_file(&self.ports.places)),
        };
        let copies = Memory::delete_copies(&memory_file(&self.ports.places));
        self.saved(self.shown().notices.memory_not_saved, gone.and(copies));
        self.memory.forget_all();
        self.save_memory();
    }

    /// All that they told the brain to remember. It has that already.
    fn keep(&mut self, all: Option<Book>) {
        let Some(all) = all.filter(|_| self.view.settings.memory) else {
            return;
        };
        // They may have had all of it deleted while it learned this.
        if self.knows.is_none() {
            self.look_in_their_file();
        }
        let (given, texts) = (self.mind.given(), self.shown());
        let Some(knows) = self.knows.as_mut().filter(|_| all != given) else {
            return;
        };
        let done = knows.learn(&given, &all, today(), texts);
        if self.has_learned(&given, &all, done) {
            self.show_what_is_kept(&given, &all);
        }
    }

    /// They changed it themselves, on the page where all of it stands. They see it there, so nothing says that it is kept.
    pub(super) fn change_what_it_knows(&mut self, change: impl FnOnce(&mut Book)) {
        // What they told the brain a moment ago is there first, and once: it is not to come back after this. And so is what
        // they wrote by hand.
        let known = self.learns_of_them();
        self.mind.choose(&self.view.settings, known);
        self.look_in_their_file();
        let texts = self.shown();
        let Some(knows) = &mut self.knows else {
            return;
        };
        let before = knows.book().clone();
        let done = knows.change(change, today(), texts);
        let after = knows.book().clone();
        self.has_learned(&before, &after, done);
    }

    /// `after` is known now, and until now it was `before`. Whether it is in their file, as `done` says.
    fn has_learned(&mut self, before: &Book, after: &Book, done: io::Result<()>) -> bool {
        if done.is_err() {
            self.memory.stands_in(new_lines(before, after));
            let _ = self.memory.save(&memory_file(&self.ports.places));
        }
        if self.memory.forget(&new_lines(after, before)) {
            self.save_memory();
        }
        let is_there = self.saved(self.shown().notices.memory_not_saved, done);
        let count = |book: &Book| book.sentences.len() + book.cards.len();
        if count(after) > count(before) {
            self.did(Did::ToldItMore);
        }
        self.look_at_what_it_knows();
        is_there
    }
}

/// Since 1970.
fn seconds() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default().as_secs()
}

/// What `after` has more, or in other words.
fn new_lines(before: &Book, after: &Book) -> Vec<String> {
    let sentences = after.sentences.iter().filter(|one| !before.sentences.contains(one));
    let cards = after.cards.iter().filter(|card| !before.cards.contains(card));
    sentences.cloned().chain(cards.map(Card::told)).collect()
}

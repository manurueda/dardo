//! When the Director is asked, and what is over with its answer.

use std::collections::{BTreeMap, BTreeSet};
use std::mem::take;

use dardo_kernel::Sentence;

use super::hands::begins_again;
use super::whole::is_whole;
use super::{List, Then};
use crate::entry::{By, Entry, Id, State, What};
use crate::event::Event;

/// That the Director has to be asked now, with all that was heard and what is on
/// the list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    /// They have finished: nothing more comes.
    pub finished: bool,
    /// Its lines that were not taken, and why.
    pub refused: Vec<String>,
}

/// The question that it answers now.
#[derive(Debug, Default)]
pub(super) struct Asking {
    /// The last sentence of it.
    pub(super) until: u64,
    /// Some are new in it. Else it is asked once more about the same.
    pub(super) is_new: bool,
    /// They have finished and nothing else is in it: it only has to say whether what
    /// waits may go out.
    is_last: bool,
    /// It is about words that a hand has already, as this entry.
    pub(super) whole: Option<Id>,
    /// The entries that it was told of.
    pub(super) told: BTreeSet<Id>,
    /// The numbers that it gave to others, and the ones that these have.
    pub(super) called: BTreeMap<Id, Id>,
    before: Before,
}

/// What a question and its answer change, as it was before them.
#[derive(Debug, Default)]
struct Before {
    new: Vec<u64>,
    refused: Vec<String>,
    waited: Option<u32>,
    spoken_of: BTreeMap<Id, u32>,
}

impl List {
    /// Whether it has to be asked now. From then on it is, until it has `answered`
    /// or is `lost`.
    pub fn asks(&mut self) -> Option<Asked> {
        if self.asking.is_some() {
            return None;
        }
        let asked = self.question()?;
        let before = Before {
            new: self.last_new.clone(),
            refused: take(&mut self.refused),
            waited: self.waited,
            spoken_of: self.spoken_of.clone(),
        };
        self.is_corrected |= asked.finished && !asked.refused.is_empty();
        self.knows_the_end = asked.finished;
        self.asked += 1;
        // As long as something is on trial nobody knows whether more belongs to it.
        let whole = self.trial.as_ref().map(|trial| trial.id).filter(|_| self.talks);
        let new: Vec<u64> = match whole {
            Some(id) => self.new_in(id).collect(),
            None => self.unheard().collect(),
        };
        if whole.is_none() {
            self.goes_on_from_there(&new);
        }
        let until = match whole {
            Some(_) => new.iter().copied().max().unwrap_or(self.answered),
            None => self.last_heard(),
        };
        let is_new = !new.is_empty();
        if is_new {
            self.last_new = new;
        } else if self.last_new.is_empty() {
            // What was new to it last they had never said.
            self.last_new = self.heard.iter().map(|sentence| sentence.number).collect();
        }
        self.numbers_the_rest(whole);
        let told = self.seen(whole).into_iter().map(|entry| entry.id);
        self.asking = Some(Asking {
            until,
            is_new,
            is_last: asked.finished && asked.refused.is_empty() && !is_new,
            whole,
            told: told.collect(),
            called: BTreeMap::new(),
            before,
        });
        Some(asked)
    }

    /// The number of the question whose answer somebody waits for.
    pub(crate) fn is_asked(&self) -> Option<u32> {
        self.asking.as_ref().map(|_| self.asked)
    }

    /// What it hears with the question that it answers now, and which of the sentences it
    /// has not to answer: a hand has them, or they are on the list.
    pub(crate) fn told(&self) -> (Vec<Entry>, Vec<Sentence>, Vec<u64>) {
        let Some(asking) = &self.asking else {
            return (vec![], vec![], vec![]);
        };
        let entries = self
            .seen(asking.whole)
            .into_iter()
            .filter(|entry| asking.told.contains(&entry.id))
            .map(|entry| self.by_its_number(entry));
        let sentences = self.heard.iter().filter(|sentence| sentence.number <= asking.until);
        let numbers = sentences.clone().map(|sentence| sentence.number);
        let is_taken = |number: &u64| !(asking.is_new && self.last_new.contains(number));
        (
            entries.collect(),
            sentences.cloned().collect(),
            numbers.filter(is_taken).collect(),
        )
    }

    /// A step or a text as the Director knows it, which may have another number for it.
    fn by_its_number(&self, mut entry: Entry) -> Entry {
        if let What::Send(text) = &mut entry.what {
            *text = self.numbers_for(*text).first().copied().unwrap_or(*text);
        }
        if let (false, [number]) = (is_whole(&entry), &entry.also[..]) {
            (entry.id, entry.also) = (*number, vec![]);
        }
        entry
    }

    /// The entries with the numbers that it has for them. What is on trial it does not see:
    /// for it those words are still to be written down, and what they changed is as it was.
    fn seen(&self, whole: Option<Id>) -> Vec<Entry> {
        let trial = self.trial.as_ref().filter(|trial| whole == Some(trial.id));
        let entries = trial.map_or_else(|| self.entries.clone(), |trial| self.without(trial));
        let numbered = |entry: Entry| match self.numbers_of(&entry) {
            numbers if whole != Some(entry.id) && numbers != [entry.id] => Entry { also: numbers, ..entry },
            _ => entry,
        };
        let is_there = |entry: &Entry| !self.went_along.contains(&entry.id);
        entries.into_iter().filter(is_there).map(numbered).collect()
    }

    /// Nobody has to answer these any more, or `instead` stands for them. When the
    /// question was about nothing else, it is as if nobody had asked it.
    pub(super) fn asks_no_more(&mut self, gone: &[u64], instead: Option<u64>) {
        self.nobodys.retain(|number| !gone.contains(number));
        if !self.last_new.iter().any(|number| gone.contains(number)) {
            return;
        }
        self.last_new.retain(|number| !gone.contains(number));
        self.last_new.extend(instead);
        if !self.last_new.is_empty() {
            return;
        }
        // What was wrong with its answer is about them, too.
        self.refused.clear();
        if let Some(Asking { before, .. }) = self.asking.take_if(|asking| asking.is_new) {
            (self.last_new, self.refused, self.is_corrected) = (before.new, before.refused, false);
            (self.waited, self.spoken_of) = (before.waited, before.spoken_of);
            self.asks_no_more(gone, None);
        }
    }

    /// Its answer is over.
    pub fn answered(&mut self) -> Vec<Event> {
        let Some(asking) = self.asking.take() else {
            return vec![];
        };
        self.answered = self.answered.max(asking.until);
        if asking.whole.is_none() {
            let waits = self.waited == Some(self.asked);
            self.leaves_to_nobody(asking.is_new, waits);
            if waits {
                self.held_by.extend(&self.last_new);
            }
            self.is_held = self.knows_the_end && waits;
            if asking.is_last && self.knows_the_end && !waits {
                self.waited = None;
            }
            // It had its second try.
            self.is_lost |= !self.talks && self.is_corrected && !self.refused.is_empty();
        }
        self.settles(vec![])
    }

    /// It gave no answer, or not in time. Nothing more of this order begins early,
    /// and at the end all of their words go to the first Operator, unless a hand has all
    /// of them already.
    pub fn lost(&mut self) -> Vec<Event> {
        match self.asking.take() {
            Some(Asking { whole: Some(_), .. }) => self.gave_up = true,
            Some(_) => self.is_lost = true,
            None => return vec![],
        }
        self.settles(vec![])
    }

    /// It has to hear nothing of what was said until now.
    pub(super) fn is_answered(&mut self) {
        self.asking = None;
        self.answered = self.last_heard();
        self.nobodys.clear();
        (self.waited, self.is_held) = (None, false);
        self.refused.clear();
    }

    pub(super) fn last_heard(&self) -> u64 {
        let last = self.heard.iter().map(|sentence| sentence.number).max();
        last.unwrap_or(0).max(self.answered)
    }

    pub(super) fn question(&self) -> Option<Asked> {
        self.needs_it().filter(|_| !self.is_lost && !self.gave_up)
    }

    /// What it has to be asked, whether it answers or not.
    pub(super) fn needs_it(&self) -> Option<Asked> {
        if let Some(trial) = self.trial.as_ref().filter(|_| self.talks) {
            let is_new = self.new_in(trial.id).next().is_some();
            return is_new.then(Asked::default);
        }
        let finished = !self.talks;
        // As long as nothing has begun one hand gets all that they say.
        // What was on trial and went away it does not read twice: one hand has that in the end.
        if self.unheard().any(|number| number <= self.was_tried) {
            return None;
        }
        let is_new = self.has_unheard() && !self.may_go_whole();
        let is_unclear = !self.is_held && self.of_this_order().any(|entry| self.is_unclear(entry));
        let is_wrong = !self.refused.is_empty() && !self.is_corrected;
        // One hand would have read what it waited with, had the first sentence not gone early.
        let has_waited = self.waited == Some(self.asked) && !self.knows_the_end;
        let is_left = self.went_early && has_waited && !self.nobodys.is_empty();
        (is_new || finished && (is_unclear || is_wrong || is_left)).then(|| Asked {
            finished,
            refused: self.refused.clone(),
        })
    }

    /// What neither it has answered nor a hand has as a part of all their words.
    pub(super) fn unheard(&self) -> impl Iterator<Item = u64> {
        let is_all = |it: &Entry| is_whole(it) || self.were_whole.contains(&it.id);
        let has_it = move |number: u64| self.of_this_order().any(|it| is_all(it) && it.from.contains(&number));
        let numbers = self.heard.iter().map(|sentence| sentence.number);
        numbers.filter(move |number| *number > self.answered && !has_it(*number))
    }

    pub(super) fn has_unheard(&self) -> bool {
        self.unheard().next().is_some()
    }

    /// What they said for that entry in this round and the Director has not answered.
    fn new_in(&self, id: Id) -> impl Iterator<Item = u64> {
        let from = self.get(id).map(|entry| entry.from.clone()).unwrap_or_default();
        let round = self.trial.as_ref().map_or(0, |trial| trial.round);
        from.into_iter()
            .filter(move |number| *number > self.answered.max(round))
    }

    /// It waits for the end, and they asked to wait after the last line about it, or
    /// about the text that it sends. So nobody knows yet whether it may go out.
    fn is_unclear(&self, entry: &Entry) -> bool {
        let last = |id: &Id| self.spoken_of.get(id).copied();
        let last = match &entry.what {
            What::Send(text) => last(&entry.id).max(last(text)),
            _ => last(&entry.id),
        };
        let has_waited = self.waited.is_some_and(|waited| last <= Some(waited));
        // Nothing goes out with what they are only told.
        let goes_out = !matches!(entry.what, What::Answer(_));
        has_waited && goes_out && entry.by == By::Voice && self.waits(entry)
    }

    /// It does now, or will once its hand has let go of it and it has gone back.
    fn waits(&self, entry: &Entry) -> bool {
        let is_another = self.then.get(&entry.id) == Some(&Then::Changed) || self.again.contains(&entry.id);
        let begins = begins_again(entry, self.by_gate.get(&entry.id));
        matches!(entry.state, State::Ready(_)) || is_another && begins != State::Now
    }
}

//! All that they said goes to one hand, as one entry.

use std::mem::take;

use dardo_kernel::one_text;
use dardo_text::sentences::{ENDS, needs_no_space};
use tokio::time::Instant;

use super::director::add_new;
use super::{List, News, Then, has_asked, one};
use crate::entry::{By, Entry, Hand, Id, State, What};
use crate::event::Event;
use crate::work::Given;

impl List {
    /// They have finished, and all that is new [`may_go_whole`](List::may_go_whole). So
    /// it goes to the first Operator, which has heard these `words` and has an answer by
    /// now. It is also the answer to what a hand had asked them. Until something comes of
    /// it they may go on, and then it can still be [`not_yet`](List::not_yet).
    pub fn goes_whole(&mut self, words: String, now: Instant) -> (Given, Vec<Event>) {
        self.goes_to_the_first(words, true, now)
    }

    /// The same behind a sentence that is over, and they go on. They have not finished, so the round goes on as well: what
    /// nobody can take back waits, and once something has come of it, the rest is for the Director.
    pub fn goes_early(&mut self, words: String, now: Instant) -> (Given, Vec<Event>) {
        self.goes_to_the_first(words, false, now)
    }

    fn goes_to_the_first(&mut self, words: String, have_finished: bool, now: Instant) -> (Given, Vec<Event>) {
        self.begins(vec![]);
        self.stands_by_itself();
        let (before, round) = (self.as_it_is(), self.round);
        self.went_early |= !have_finished;
        if have_finished {
            self.round_ends();
        }
        // Whatever the Director could not write down of them, that hand has it now. It is
        // not asked again in this order all the same.
        self.gave_up |= take(&mut self.is_lost);
        self.refused.clear();
        let new = self.heard.iter().map(|sentence| sentence.number);
        let new: Vec<u64> = new.filter(|number| *number > round).collect();
        let nobodys = self.nobodys_words();
        if !nobodys.is_empty() && words.starts_with(&nobodys) {
            self.goes_on_from_there(&new);
            self.nobodys.clear();
        }
        let (id, mut events) = self.is_one_entry(words.clone(), new);
        events.extend(self.takes(id, Hand::Operator(0), now));
        self.is_tried(id, round, before);
        let entry = self.get(id);
        let given = Given {
            id,
            what: entry.map_or(What::Whole(words), |entry| entry.what.clone()),
            said: self.heard.clone(),
            from: entry.map_or(vec![], |entry| self.with_their_beginning(entry.from.clone())),
            is_named: true,
            found: vec![],
            not_wanted: vec![],
            undoes: vec![],
        };
        (given, self.settles(events))
    }

    /// One entry for these words. They are the answer to what hands had asked them, with the
    /// questions: one of those entries goes on with it, and what waited for the others waits
    /// for that one now. Nothing goes back. While they talked they saw no question, so it
    /// answers none that they were not told yet.
    pub(super) fn is_one_entry(&mut self, words: String, from: Vec<u64>) -> (Id, Vec<Event>) {
        // Before anything is answered.
        let is_theirs = |entry: &&Entry| match entry.by {
            By::Voice => self.is_of_this_order(entry),
            By::Typed => true,
            By::Program(_) => false,
        };
        let is_seen = |entry: &&Entry| !self.untold.iter().any(|(id, _)| *id == entry.id);
        let waits: Vec<Id> = self
            .of_this_order()
            .filter(|entry| !has_asked(entry) && self.waits_for_an_answer(entry))
            .map(|entry| entry.id)
            .collect();
        let asked = self.entries.iter().filter(|entry| has_asked(entry));
        let (mut said, typed): (Vec<&Entry>, Vec<&Entry>) = asked
            .filter(is_theirs)
            .filter(is_seen)
            .partition(|entry| entry.by == By::Voice);
        let goes_on = said.pop().map(|entry| entry.id);
        let others: Vec<Id> = said.into_iter().chain(typed).map(|entry| entry.id).collect();
        let mut events = vec![];
        for id in &others {
            if let Some(entry) = one(&mut self.entries, *id) {
                entry.state = State::Dropped;
                events.push(Event::Is(*id));
            }
        }
        let id = match goes_on {
            Some(id) => {
                events.extend(self.hears_the_answer(id, &words, from));
                // Only the hand that asked hears it, and it can be about these as well: "Nora. But I tell them myself."
                let last = self.last_heard();
                for waits in &waits {
                    self.unsure.insert(*waits, last);
                    self.sure.remove(waits);
                }
                id
            }
            None => {
                let id = self.push(By::Voice, What::Whole(words), State::Now, from);
                events.push(Event::Added(id));
                id
            }
        };
        if !others.is_empty() {
            self.comes_before(id, &waits);
        }
        // The Director can have written some of it down: before it was lost, or while they said the rest.
        let from = self.get(id).map_or(vec![], |entry| entry.from.clone());
        events.extend(self.takes_in(id, &from));
        (id, events)
    }

    /// Its hand had asked them, and goes on with these words behind those that it has.
    /// Whatever they answer, nobody else would do what is left of it.
    fn hears_the_answer(&mut self, id: Id, words: &str, new: Vec<u64>) -> Vec<Event> {
        let mut events = self.is_done_as_said(id);
        if let Some(entry) = one(&mut self.entries, id)
            && let What::Whole(before) = &entry.what
        {
            entry.what = What::Whole(one_text(before, words));
            (entry.state, entry.is_early) = (State::Now, true);
            add_new(&mut entry.from, new);
        }
        self.by_gate.remove(&id);
        self.plays.remove(&id);
        events.extend([Event::Changed(id), Event::Is(id)]);
        events
    }

    /// From now on one hand has all of it in their own words. Of a step only the Director's
    /// words are its own: the same sentence can have asked for others.
    pub(super) fn is_done_as_said(&mut self, id: Id) -> Vec<Event> {
        let step = match self.get(id).map(|entry| &entry.what) {
            Some(What::Text { .. } | What::Send(_)) => return self.is_written_as_said(id),
            Some(What::Do(step) | What::Answer(step)) => step.trim_end(),
            Some(What::Find(quest)) => quest.asks.trim_end(),
            Some(What::Whole(_)) | None => return vec![],
        };
        let end = match step.ends_with(ENDS) {
            true => "",
            false if step.ends_with(needs_no_space) => "。",
            false => ".",
        };
        let words = format!("{step}{end}");
        if let Some(entry) = one(&mut self.entries, id) {
            entry.what = What::Whole(words);
            entry.from.clear();
        }
        vec![]
    }

    /// This entry stands in front of the others, which wait for it.
    fn comes_before(&mut self, id: Id, others: &[Id]) {
        let first = self.entries.iter().position(|entry| others.contains(&entry.id));
        let is_at = self.entries.iter().position(|entry| entry.id == id);
        let (Some(first), Some(is_at)) = (first, is_at) else {
            return;
        };
        let mut entry = self.entries.remove(is_at);
        entry.after.retain(|before| !others.contains(before));
        self.entries.insert(first.min(is_at), entry);
        for other in &mut self.entries {
            if others.contains(&other.id) {
                add_new(&mut other.after, vec![id]);
            }
        }
    }

    /// Its words with these sentences behind them.
    pub(super) fn words_with(&self, id: Id, new: &[u64]) -> String {
        let Some(entry) = self.get(id) else {
            return String::new();
        };
        let mut of_it = self.with_their_beginning(entry.from.clone());
        add_new(&mut of_it, new.to_vec());
        self.words_behind(&self.words_of_no_sentence(entry), &of_it)
    }

    /// What was left from before a restart begins with words that no sentence has.
    pub(super) fn words_of_no_sentence(&self, entry: &Entry) -> String {
        let What::Whole(words) = &entry.what else {
            return String::new();
        };
        let of_it = self.words_from(&self.with_their_beginning(entry.from.clone()));
        words.strip_suffix(&*of_it).unwrap_or_default().trim_end().to_owned()
    }

    /// The words of these sentences, behind the ones that were `left`.
    pub(super) fn words_behind(&self, left: &str, of_it: &[u64]) -> String {
        let all = self.before.iter().chain(&self.heard);
        let all = all.filter(|sentence| of_it.contains(&sentence.number));
        all.fold(left.to_owned(), |before, sentence| sentence.after(&before))
    }

    /// Whoever has all of these sentences as they said them, and still wants that.
    pub(super) fn has_all(&self, numbers: &[u64]) -> Option<Id> {
        let has_them = |entry: &&Entry| is_whole(entry) && numbers.iter().all(|number| entry.from.contains(number));
        let is_over = |entry: &Entry| matches!(entry.state, State::Done(_) | State::Failed(_));
        let mut all = self.of_this_order().filter(has_them);
        let has_it = all.find(|entry| is_over(entry) || self.is_left(entry))?;
        (!numbers.is_empty()).then_some(has_it.id)
    }

    /// Nobody has begun with it.
    pub(super) fn is_untouched(&self, entry: &Entry) -> bool {
        let has_begun = !entry.ran.is_empty() || self.held.contains(&entry.id);
        matches!(entry.state, State::Now | State::Ready(_)) && !has_begun
    }

    /// That hand has these sentences from now on. What the Director has made of them, and
    /// nobody is at, would be done twice: it is a part of that.
    pub(super) fn takes_in(&mut self, whole: Id, numbers: &[u64]) -> Vec<Event> {
        let is_of_them = |entry: &Entry| entry.from.iter().all(|number| numbers.contains(number));
        let is_a_part = |entry: &&Entry| entry.by == By::Voice && entry.id != whole && !entry.from.is_empty();
        let parts = self.of_this_order().filter(is_a_part);
        let parts: Vec<Id> = parts
            .filter(|entry| self.is_untouched(entry) && is_of_them(entry))
            .map(|entry| entry.id)
            .collect();
        let mut events = vec![];
        for part in parts {
            let numbers = self.numbers_for(part);
            events.push(self.goes_away(part));
            numbers.into_iter().for_each(|number| self.is_called(whole, number));
            if let Some(asking) = &mut self.asking {
                let its = asking.called.values_mut().filter(|id| **id == part);
                its.for_each(|id| *id = whole);
            }
        }
        events
    }

    /// Nothing of it is done twice: what waits is dropped, and whoever is at something
    /// leaves it as it is. It is the answer, too, to what a hand asked about something
    /// that they had typed. What only goes on from before, as after a look at the steps,
    /// is not in the words of this order, and nobody else would do it.
    pub(super) fn gives_way(&mut self) -> (Vec<Id>, Vec<Event>) {
        let is_in_them = |entry: &Entry| self.heard.iter().any(|it| entry.from.contains(&it.number));
        let goes = |entry: &&Entry| match entry.by {
            By::Voice => {
                let is_one = has_asked(entry) || entry.state.is_open() && is_in_them(entry);
                is_one && self.is_of_this_order(entry)
            }
            By::Typed => has_asked(entry),
            By::Program(_) => false,
        };
        // What they took back before that goes back all the same.
        let goes_back = |id: &Id| self.then.get(id) == Some(&Then::GoesBack);
        let ids = self.entries.iter().filter(goes).map(|entry| entry.id);
        let ids: Vec<Id> = ids.filter(|id| !goes_back(id)).collect();
        let mut events = vec![];
        for id in ids.iter().copied() {
            let is_unread = self.news.get(&id) == Some(&News::Changes);
            let is_another = is_unread || self.then.get(&id) == Some(&Then::Changed);
            self.tell(id, News::TakenBack);
            match one(&mut self.entries, id) {
                Some(entry) if matches!(entry.state, State::Taken(_)) => {
                    let then = match is_another {
                        true => Then::StaysHalf,
                        false => Then::Stays,
                    };
                    self.then.insert(id, then);
                }
                Some(entry) if entry.state != State::Undoing => {
                    entry.state = State::Dropped;
                    events.push(Event::Is(id));
                }
                _ => {
                    self.again.remove(&id);
                }
            }
        }
        (ids, events)
    }

    /// All that they said. `parts`: what [gave way](Self::gives_way) to it. What the Director says of those is about
    /// this one from now on, or it would be done beside it.
    pub(super) fn adds_whole(&mut self, words: String, parts: Vec<Id>) -> Id {
        let from = self.heard.iter().map(|sentence| sentence.number).collect();
        let id = self.push(By::Voice, What::Whole(words), State::Now, from);
        for part in parts {
            let numbers = self.numbers_for(part);
            self.went_along.insert(part);
            numbers.into_iter().for_each(|number| self.is_called(id, number));
            self.has_more.insert(id);
        }
        id
    }
}

/// One hand does all that they said there.
pub(super) fn is_whole(entry: &Entry) -> bool {
    entry.by == By::Voice && matches!(entry.what, What::Whole(_))
}

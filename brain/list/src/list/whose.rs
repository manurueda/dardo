//! Whose a sentence is. Each is with one of these at a time: with nobody yet, with the
//! entries that the Director made of it, or with one hand that does all of it as they said
//! it. Whoever has it is told when it changes hands: else it is done twice, or by nobody.

use std::collections::BTreeSet;

use dardo_gate::early::{Early, Why};
use dardo_gate::{has_a_no, is_neither, lets_go};
use dardo_kernel::Sentence;

use super::director::add_new;
use super::whole::is_whole;
use super::{List, SOON, one};
use crate::entry::{By, Entry, Id, State, What};
use crate::event::Event;

impl List {
    /// Without the writer a text is written in one go, by a hand that reads what they said
    /// and not what the Director made of it.
    pub(super) fn is_as_said(&self, entry: &Entry) -> bool {
        matches!(entry.what, What::Text { .. } | What::Send(_)) && !self.is_the_writers(entry)
    }

    /// The same sentences can have asked for more than that text, or have taken some of it
    /// back. So its hand has all that they said with it, and what is still to be done of
    /// that is a part of it: it reads that, and nobody else does it as well.
    pub(super) fn is_written_as_said(&mut self, id: Id) -> Vec<Event> {
        let from = self.said_with(id);
        let words = self.words_from(&from);
        let parts: Vec<Id> = self.parts_of(id).map(|entry| entry.id).collect();
        let mut events = vec![];
        let (mut also, mut ran) = (self.numbers_for(id), vec![]);
        for part in parts {
            ran.extend(self.get(part).into_iter().flat_map(|entry| entry.ran.clone()));
            also.extend(self.numbers_for(part));
            events.push(self.goes_away(part));
        }
        let Some(entry) = one(&mut self.entries, id) else {
            return events;
        };
        (entry.what, entry.from) = (What::Whole(words), from);
        add_new(&mut entry.also, also);
        add_new(&mut entry.ran, ran);
        entry.ran.sort();
        events.push(Event::Changed(id));
        events
    }

    /// All that is to be done with it, for one hand does it as they said it. What still goes
    /// back, or waits for an answer of theirs, comes before all of that.
    pub(super) fn parts_of(&self, id: Id) -> impl Iterator<Item = &Entry> {
        let is_said = self.get(id).is_some_and(|entry| self.is_as_said(entry));
        let from = if is_said { self.said_with(id) } else { vec![] };
        let is_with_it =
            move |entry: &&Entry| entry.what == What::Send(id) || entry.from.iter().any(|number| from.contains(number));
        self.of_this_order().filter(move |entry| {
            let is_part = entry.by == By::Voice && entry.id != id && !is_whole(entry);
            is_said && is_part && entry.state.is_open() && is_with_it(entry)
        })
    }

    /// The sentences of that entry, with all of whatever shares one with it. Of what they
    /// took back these are also the ones that said so.
    pub(super) fn said_with(&self, id: Id) -> Vec<u64> {
        let Some(entry) = self.get(id) else {
            return vec![];
        };
        let order = entry.order;
        let is_of_it = |other: &&Entry| other.id == id || other.what == What::Send(id);
        let all = || self.entries.iter().filter(|other| other.order == order);
        let mut from: BTreeSet<u64> = all().filter(is_of_it).flat_map(|other| self.said_of(other)).collect();
        loop {
            let before = from.len();
            let is_other = |other: &&Entry| other.by == By::Voice && !is_whole(other);
            for other in all().filter(is_other) {
                if other.from.iter().any(|number| from.contains(number)) {
                    from.extend(self.said_of(other));
                }
            }
            from.extend(self.with_their_beginning(from.iter().copied().collect()));
            if from.len() == before {
                return from.into_iter().collect();
            }
        }
    }

    fn said_of(&self, entry: &Entry) -> Vec<u64> {
        let taken_back = self.taken_back_in.get(&entry.id).into_iter().flatten();
        entry.from.iter().chain(taken_back).copied().collect()
    }

    /// They took that back with these words.
    pub(super) fn is_taken_back_in(&mut self, id: Id, said: &[u64]) {
        add_new(self.taken_back_in.entry(id).or_default(), said.to_vec());
    }

    /// Whether one of what is done with it cannot go along: then it waits for that.
    pub(super) fn waits_for_a_part(&self, id: Id, with: &[Id]) -> bool {
        let is_apart = |part: &Entry| {
            let may_come = matches!(part.state, State::Now | State::Ready(_));
            !(may_come && with.contains(&part.id))
        };
        self.parts_of(id).any(is_apart)
    }

    /// What the Director could make nothing of yet, in their words. Whoever gets what they
    /// say next has to read this first.
    pub fn nobodys_words(&self) -> String {
        self.words_from(&self.with_their_beginning(self.nobodys.clone()))
    }

    /// They asked for something there, and no line about it could be taken. So it is no thinking aloud.
    pub fn has_refused_words(&self) -> bool {
        self.nobodys.iter().any(|number| self.refused_about.contains(number))
    }

    /// It can be the beginning of what they say soon after it, also when nothing was left to do in between.
    pub(super) fn nobodys_before(&self, next: &Sentence) -> Vec<u64> {
        let last = self.heard.iter().rfind(|it| self.nobodys.contains(&it.number));
        match last.is_some_and(|last| next.began.saturating_duration_since(last.ended) < SOON) {
            true => self.with_their_beginning(self.nobodys.clone()),
            false => vec![],
        }
    }

    /// What is done as they said it, not `but` that one, and they asked for it before they said the `new` ones.
    fn whole_before(&self, but: Option<Id>, new: &[u64]) -> Option<&Entry> {
        let was_there = |entry: &Entry| entry.from.iter().any(|before| new.iter().any(|number| before < number));
        let is_at_it = |entry: &&Entry| {
            is_whole(entry)
                && Some(entry.id) != but
                && self.is_left(entry)
                && entry.state != State::Left
                && was_there(entry)
        };
        self.of_this_order().filter(is_at_it).last()
    }

    /// They took back what they had before this order, `but`. That can be about the same thing as what somebody does now,
    /// who does not hear of it. So from there on [that is in doubt](Self::is_in_doubt).
    pub(super) fn is_unsure(&mut self, but: Id, new: &[u64]) {
        let whole = self.whole_before(Some(but), new).map(|entry| entry.id);
        if let (Some(id), Some(last)) = (whole, new.last()) {
            self.unsure.insert(id, *last);
            self.sure.remove(&id);
        }
    }

    /// The last "no" of theirs since they asked for this one, when nobody who had something to do by then was told of it.
    /// The Director can have misread it, and made something new of it.
    pub(super) fn missed_no(&self, id: Id) -> Option<u64> {
        let is_missed = |it: &&Sentence| {
            let first = self
                .with_their_beginning(vec![it.number])
                .first()
                .copied()
                .unwrap_or(it.number);
            let was_there = |entry: &&Entry| entry.from.iter().any(|number| *number < first);
            let mut told = self.entries.iter().filter(was_there);
            self.get(id).is_some_and(|entry| was_there(&entry))
                && !told.any(|entry| self.said_of(entry).contains(&it.number))
                && !self.held_by.contains(&it.number)
                && has_a_no(&it.words)
        };
        self.heard.iter().rfind(is_missed).map(|it| it.number)
    }

    /// Whoever does something as they said it reads these as well: it may be the "no" to a part of that, and the Director
    /// has found no such part, or found it in what is done, `but`.
    pub(super) fn reads_these_too(&mut self, but: Option<Id>, new: Vec<u64>) -> Vec<Event> {
        let Some(whole) = self.whole_before(but, &new) else {
            return vec![];
        };
        // A yes and thanks change nothing of it.
        let says_nothing = |words: &str| lets_go(words) || is_neither(words);
        let is_news = |it: &&Sentence| new.contains(&it.number) && !whole.from.contains(&it.number);
        let news = self.heard.iter().filter(is_news).filter(|it| !says_nothing(&it.words));
        let (id, news): (Id, Vec<u64>) = (whole.id, news.map(|it| it.number).collect());
        match news.is_empty() {
            true => vec![],
            // It begins like all that they said.
            false => self
                .does_these_too(id, self.with_their_beginning(news), &|_, _| Early::Waits(Why::Unknown))
                .unwrap_or_default(),
        }
    }

    /// These sentences go on from there.
    pub(super) fn goes_on_from_there(&mut self, new: &[u64]) {
        if let Some(first) = new.first() {
            self.beginnings.insert(*first, self.nobodys.clone());
        }
    }

    /// The Director has answered. What it waits for, or makes nothing of, is nobody's until
    /// something is made of what they say next. `is_new`: it was asked about sentences that
    /// it had not heard before.
    pub(super) fn leaves_to_nobody(&mut self, is_new: bool, waits: bool) {
        let has_written = self.spoken_of.values().any(|asked| *asked == self.asked);
        match has_written {
            false if is_new => add_new(&mut self.nobodys, self.last_new.clone()),
            false => {}
            // What it wrote is of those before.
            true if waits && is_new => self.nobodys = self.last_new.last().copied().into_iter().collect(),
            true => self.nobodys.clear(),
        }
    }

    /// These sentences in their order, each with all that it goes on from: with the end of
    /// one alone nobody can do anything.
    pub(super) fn with_their_beginning(&self, mut numbers: Vec<u64>) -> Vec<u64> {
        let mut at = 0;
        while let Some(number) = numbers.get(at).copied() {
            let place = self.heard.iter().position(|sentence| sentence.number == number);
            let goes_on = place.filter(|at| *at > 0 && self.heard[*at].goes_on.is_some());
            let before = goes_on.map(|at| self.heard[at - 1].number);
            let others = self.beginnings.get(&number).into_iter().flatten().copied();
            add_new(&mut numbers, before.into_iter().chain(others).collect());
            at += 1;
        }
        let place = |number: &u64| self.heard.iter().position(|sentence| sentence.number == *number);
        // Those of an order before stand in front.
        numbers.sort_by_key(|number| (place(number), *number));
        numbers
    }
}

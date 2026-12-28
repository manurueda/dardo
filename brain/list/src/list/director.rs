//! What becomes of the lines of the Director.

use std::collections::BTreeSet;

use dardo_gate::early::{Early, Way};
use dardo_kernel::Sentence;
use dardo_writer::{Said, Text, Unsaid};

use super::whole::is_whole;
use super::{List, News, Then, goes_back_first, has_asked, one};
use crate::entry::{By, Entry, Hold, Id, State, What};
use crate::event::Event;
use crate::line::{Line, Part, Step};
use crate::quest::Quest;

impl List {
    /// One line of its answer. `allows`: what the gate says to a step of what they
    /// said. A line that cannot be is told to it with the next question.
    pub fn tells(&mut self, line: Line, allows: impl Fn(&str, &str) -> Early) -> Vec<Event> {
        let Some(asking) = &self.asking else {
            return vec![];
        };
        if let Some(whole) = asking.whole {
            return self.is_a_part(whole, line, &allows);
        }
        if line == Line::Wait {
            self.waited = Some(self.asked);
        }
        let about = line.about();
        let done = match self.is_of_a_whole(&line) {
            Some(id) => self.says_more(id, &line, &allows),
            None if self.is_with_a_whole(&line) => Ok(vec![]),
            None => self.follows(line, &allows),
        };
        match done {
            Ok(events) => {
                // Also when the list had it like that already.
                if let Some(id) = about.and_then(|number| self.known(number).ok()) {
                    self.spoken_of.insert(id, self.asked);
                }
                events
            }
            Err(why) => {
                self.refused.push(why);
                let new = self.new_ones();
                add_new(&mut self.refused_about, new);
                vec![]
            }
        }
    }

    fn follows(&mut self, line: Line, allows: &impl Fn(&str, &str) -> Early) -> Result<Vec<Event>, String> {
        match line {
            Line::Now(number, step) => self.writes(number, step.into(), true, allows),
            Line::Ready(number, step) => self.writes(number, step.into(), false, allows),
            Line::Find(number, quest) => self.writes(number, What::Find(quest), true, allows),
            Line::Text(number, to) => {
                let text = Text::new(self.tongue);
                self.writes(number, What::Text { to, text }, true, allows)
            }
            Line::Add(number, part) => self.adds_to(number, part),
            Line::Change(number, step) => self.known(number).and_then(|id| self.changes(id, step, allows)),
            Line::Mend(number, piece, words) => {
                self.writes_into(number, None, |text, from, said| text.change(piece, &words, from, said))
            }
            Line::Undo(number) => self.known(number).map(|id| self.takes_off(id)),
            Line::UndoAll => Ok(self.undo_all()),
            Line::Wait | Line::Done => Ok(vec![]),
        }
    }

    /// The entry that the line is about, when one hand does all that they said there. A
    /// text that it writes it sends, too.
    fn is_of_a_whole(&self, line: &Line) -> Option<Id> {
        let numbers = line.about().into_iter().chain(line.sends());
        let mut all = numbers.filter_map(|number| self.known(number).ok());
        all.find(|id| self.get(*id).is_some_and(is_whole))
    }

    /// The line would begin something anew that is over, and one hand has got all the
    /// words for that since.
    fn is_with_a_whole(&self, line: &Line) -> bool {
        let about = line.about().filter(|_| !matches!(line, Line::Undo(_)));
        let entry = about.and_then(|number| self.get(self.known(number).ok()?));
        entry.filter(|entry| !entry.state.is_open()).is_some_and(|entry| {
            let words: Vec<u64> = entry.from.iter().chain(&self.last_new).copied().collect();
            self.has_all(&words).is_some()
        })
    }

    /// Its hand knows best what it did for their words. So it hears what they say, and
    /// not what the Director makes of that. It goes back when they want no part of it.
    fn says_more(&mut self, id: Id, line: &Line, allows: &impl Fn(&str, &str) -> Early) -> Result<Vec<Event>, String> {
        self.is_spoken_of(id);
        if let (Line::Undo(part), Some(entry)) = (line, one(&mut self.entries, id)) {
            // By the last one the Director still knows it.
            if !entry.also.contains(part) || entry.also == [*part] {
                let is_of_this_order = self.of_this_order().any(|entry| entry.id == id);
                let new = self.new_ones();
                let mut events = self.undo(id);
                match is_of_this_order {
                    true => events.extend(self.reads_these_too(Some(id), new)),
                    false => self.is_unsure(id, &new),
                }
                return Ok(events);
            }
            entry.also.retain(|number| number != part);
        } else if let Some(number) = line.about().filter(|number| *number != id) {
            self.is_called(id, number);
        }
        let new = self.with_their_beginning(self.last_new.clone());
        self.does_these_too(id, new, allows)
    }

    /// Its hand has these sentences from now on, and all that was made of them.
    pub(super) fn does_these_too(
        &mut self,
        id: Id,
        new: Vec<u64>,
        allows: &impl Fn(&str, &str) -> Early,
    ) -> Result<Vec<Event>, String> {
        // Something can come from what it had before and from these.
        let mut all = self.get(id).map_or(vec![], |entry| entry.from.clone());
        add_new(&mut all, new.clone());
        let mut events = self.takes_in(id, &all);
        let words = self.words_with(id, &new);
        events.extend(self.becomes(id, What::Whole(words), true, allows)?);
        if let Some(entry) = one(&mut self.entries, id) {
            add_new(&mut entry.from, new);
        }
        Ok(events)
    }

    /// The entry that it means. The error is for it, like all of them here.
    pub(super) fn known(&self, number: Id) -> Result<Id, String> {
        let asking = self.asking.as_ref();
        let called = asking.and_then(|asking| asking.called.get(&number).copied());
        let is_told = |entry: &&Entry| asking.is_some_and(|asking| asking.told.contains(&entry.id));
        let has_it = |entry: &&Entry| self.numbers_of(entry).contains(&number);
        let told = self.entries.iter().filter(is_told).find(has_it);
        let id = called.or(told.map(|entry| entry.id));
        id.filter(|id| self.get(*id).is_some())
            .ok_or_else(|| format!("{number}: there is no {number} on the list"))
    }

    /// The sentences that it had not answered before.
    fn new_ones(&self) -> Vec<u64> {
        match &self.asking {
            Some(asking) if asking.is_new => self.last_new.clone(),
            _ => vec![],
        }
    }

    /// What the gate says to its words holds each time that it begins.
    fn heeds(&mut self, id: Id, state: &State, plays: bool) {
        match state {
            State::Ready(Hold::Gate(why)) => self.by_gate.insert(id, *why),
            _ => self.by_gate.remove(&id),
        };
        match plays {
            true => self.plays.insert(id),
            false => self.plays.remove(&id),
        };
    }

    /// A number that it knows is that entry, and this is what it is now. What a hand has
    /// already, as they said it, is no entry of its own.
    fn writes(
        &mut self,
        number: Id,
        what: What,
        is_early: bool,
        allows: &impl Fn(&str, &str) -> Early,
    ) -> Result<Vec<Event>, String> {
        if self.known(number).is_err()
            && let Some(whole) = self.has_all(&self.last_new)
        {
            self.is_called(whole, number);
            return Ok(vec![]);
        }
        let what = self.checked(number, what)?;
        if let Ok(id) = self.known(number) {
            return self.becomes(id, what, is_early, allows);
        }
        let (state, plays) = self.begins_as(&what, is_early, allows);
        let id = self.push(By::Voice, what, state.clone(), self.last_new.clone());
        self.heeds(id, &state, plays);
        self.is_written_as(id, number);
        Ok(vec![Event::Added(id)])
    }

    /// What is sent has to be a text.
    fn checked(&self, number: Id, what: What) -> Result<What, String> {
        match what {
            What::Send(text) => {
                let id = self.known(text)?;
                let is_text = self.get(id).is_some_and(|entry| is_text(&entry.what));
                let send = is_text.then_some(What::Send(id));
                send.ok_or_else(|| format!("{number}: {text} is no text"))
            }
            what => Ok(what),
        }
    }

    /// How far it is at its beginning, and whether it only plays something.
    pub(super) fn begins_as(
        &self,
        what: &What,
        is_early: bool,
        allows: &impl Fn(&str, &str) -> Early,
    ) -> (State, bool) {
        let state = match what {
            // They look it up on the screen, and for that all of it is said first.
            What::Find(quest) if !quest.may_go_out(&self.said()) => State::Ready(Hold::SaidSo),
            What::Find(_) | What::Text { .. } => State::Now,
            What::Do(step) if is_early => {
                return match allows(&self.said(), step) {
                    Early::Yes(way) => (State::Now, way == Way::Plays),
                    Early::Waits(why) => (State::Ready(Hold::Gate(why)), false),
                };
            }
            What::Whole(_) if is_early => State::Now,
            What::Whole(_) | What::Do(_) | What::Answer(_) | What::Send(_) => State::Ready(Hold::SaidSo),
        };
        (state, false)
    }

    fn changes(&mut self, id: Id, step: Step, allows: &impl Fn(&str, &str) -> Early) -> Result<Vec<Event>, String> {
        let Some(entry) = self.get(id) else {
            return Ok(vec![]);
        };
        let what = match (&entry.what, step) {
            (What::Text { .. }, _) => {
                return Err(format!(
                    "CHANGE {id}: {id} is a text. TEXT {id} to … says where it goes, and CHANGE {id} s… its words"
                ));
            }
            (What::Find(quest), Step::Do(asks)) => What::Find(Quest {
                asks,
                within: quest.within,
            }),
            (_, step) => step.into(),
        };
        let is_early = entry.is_early;
        let what = self.checked(id, what)?;
        self.becomes(id, what, is_early, allows)
    }

    /// The entry is this now. What it did for other words goes back first.
    pub(super) fn becomes(
        &mut self,
        id: Id,
        mut what: What,
        is_early: bool,
        allows: &impl Fn(&str, &str) -> Early,
    ) -> Result<Vec<Event>, String> {
        let Some(entry) = self.get(id) else {
            return Ok(vec![]);
        };
        if entry.by != By::Voice {
            return Err(format!("{id}: they did not say that one. UNDO {id} takes it back"));
        }
        match (is_text(&entry.what), is_text(&what)) {
            (true, false) => return Err(format!("{id}: {id} is a text")),
            (false, true) => return Err(format!("{id}: {id} is no text")),
            _ => {}
        }
        if let (What::Text { text: old, .. }, What::Text { text, .. }) = (&entry.what, &mut what) {
            text.clone_from(old);
        }
        let (state, plays) = self.begins_as(&what, is_early, allows);
        // What is sent, or told at the end, is never early, whatever the line says.
        let is_early = state != State::Ready(Hold::SaidSo);
        let is_there = match entry.state {
            State::Now | State::Ready(_) => entry.is_early == is_early,
            State::Taken(_) => !self.then.contains_key(&id),
            State::Done(_) => true,
            _ => false,
        };
        if is_there && entry.what == what {
            return Ok(vec![]);
        }

        let (order, new) = (self.order, self.new_ones());
        if self.is_on_trial(id) {
            self.stands_by_itself();
        }
        self.tell(id, News::Changes);
        self.heeds(id, &state, plays);
        // They have said since how they want it. Of a text and a whole that says nothing about the rest.
        let is_since = |lost: u64| new.iter().any(|number| *number > lost);
        if !matches!(what, What::Whole(_) | What::Text { .. }) && self.lost_after.is_some_and(is_since) {
            self.sure.insert(id, self.last_heard());
        }
        let Some(entry) = one(&mut self.entries, id) else {
            return Ok(vec![]);
        };
        // It may be from the order before, and is of this one now.
        (entry.what, entry.is_early, entry.order) = (what, is_early, order);
        add_new(&mut entry.from, new);
        if matches!(entry.state, State::Taken(_)) {
            if !is_text(&entry.what) || self.then.contains_key(&id) {
                self.then.insert(id, Then::Changed);
            }
            return Ok(vec![Event::Changed(id)]);
        }
        // What it did before it asked them still holds. What goes back already is with
        // whoever puts it back.
        let goes_back = entry.state == State::Undoing || goes_back_first(entry) && !has_asked(entry);
        entry.state = match goes_back {
            true => {
                self.again.insert(id);
                State::Undoing
            }
            false => state,
        };
        Ok(vec![Event::Changed(id), Event::Is(id)])
    }

    fn adds_to(&mut self, number: Id, part: Part) -> Result<Vec<Event>, String> {
        match part {
            Part::Said(said) => {
                let until = self.asking.as_ref().map_or(0, |asking| asking.until);
                let is_told = |it: &&Sentence| it.number == said && said <= until;
                let sentence = self.heard.iter().find(is_told).cloned();
                let sentence = sentence.ok_or_else(|| format!("ADD {number}: there is no s{said}"))?;
                self.writes_into(number, Some(said), |text, _, _| {
                    text.add(&sentence);
                    Ok(())
                })
            }
            Part::Words(words) => self.writes_into(number, None, |text, from, said| text.put(from, &words, said)),
        }
    }

    /// The text grows, or it is another one, because of the sentence `with` or of the
    /// new ones. Whoever writes it puts all of it in its place again, so nothing has
    /// to go back first.
    fn writes_into(
        &mut self,
        number: Id,
        with: Option<u64>,
        write: impl FnOnce(&mut Text, &[u64], &Said) -> Result<(), Unsaid>,
    ) -> Result<Vec<Event>, String> {
        let id = self.known(number)?;
        let (order, said, new) = (self.order, self.said_for(id), self.new_ones());
        let Some(entry) = one(&mut self.entries, id) else {
            return Ok(vec![]);
        };
        let What::Text { text, .. } = &mut entry.what else {
            return Err(format!("{number}: {number} is no text"));
        };
        write(text, &new, &said).map_err(|unsaid| format!("{number}: {}", unsaid.told()))?;
        add_new(&mut entry.from, with.map_or(new, |number| vec![number]));
        entry.order = order;
        let is_taken = matches!(entry.state, State::Taken(_));
        if entry.state == State::Undoing {
            self.again.insert(id);
        } else if !is_taken {
            entry.state = State::Now;
        } else if self.then.contains_key(&id) {
            self.then.insert(id, Then::Changed);
        }
        self.tell(id, News::Changes);
        Ok(match is_taken {
            true => vec![Event::Changed(id)],
            false => vec![Event::Changed(id), Event::Is(id)],
        })
    }

    /// All that they said since that text was opened, and what opened it.
    fn said_for(&self, id: Id) -> Said {
        let from = self.get(id).and_then(|entry| entry.from.iter().min().copied());
        let all = self.before.iter().chain(&self.heard);
        Said {
            sentences: all.filter(|sentence| Some(sentence.number) >= from).cloned().collect(),
            tongue: self.tongue,
            names: self.names.clone(),
        }
    }

    /// Of all that it knows, what belongs to the last order: what it was told of, and what
    /// it wrote before that line.
    fn undo_all(&mut self) -> Vec<Event> {
        let asking = self.asking.iter();
        let knows = asking.flat_map(|asking| asking.told.iter().chain(asking.called.values()));
        let knows: BTreeSet<Id> = knows.copied().collect();
        self.undo_the_last_of(|entry| knows.contains(&entry.id))
    }

    /// Whoever does something else of the same words has to read these as well.
    pub(super) fn takes_off(&mut self, id: Id) -> Vec<Event> {
        let said = self.new_ones();
        let is_before = self.get(id).is_some_and(|entry| !self.is_of_this_order(entry));
        self.is_taken_back_in(id, &said);
        let events = self.undo(id);
        if is_before {
            // "Leave the name": the same can be what somebody does now, who does not hear of it.
            self.is_unsure(id, &said);
        }
        events
    }
}

/// `new`, without what is there already.
pub(super) fn add_new<T: PartialEq>(all: &mut Vec<T>, new: Vec<T>) {
    for number in new {
        if !all.contains(&number) {
            all.push(number);
        }
    }
}

fn is_text(what: &What) -> bool {
    matches!(what, What::Text { .. })
}

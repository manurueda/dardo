//! An answer that may still be taken back. They were taken to have finished, all
//! their words went to the first Operator as one question, and now they go on. As long
//! as nothing has come of that, one question with all of it is better than two, and it
//! is as if nobody had asked. What the Director says about those words meanwhile is
//! only whether they stand by themselves, and what else on the list they are about.

use std::collections::{BTreeMap, BTreeSet};
use std::mem::take;

use dardo_gate::early::{Early, Why};
use dardo_writer::Text;

use super::director::add_new;
use super::whole::is_whole;
use super::{List, has_asked, one};
use crate::entry::{By, Entry, Id, State, What};
use crate::event::Event;
use crate::line::Line;

#[derive(Debug)]
pub(super) struct Trial {
    pub(super) id: Id,
    /// The last sentence before the round that it is from.
    pub(super) round: u64,
    before: Before,
    /// Those that were there and are not as they were: these words are the answer to what
    /// hands had asked.
    changed: BTreeSet<Id>,
}

/// The list as it was, for it can still be as if nobody had asked.
#[derive(Debug)]
pub(super) struct Before {
    entries: Vec<Entry>,
    by_gate: BTreeMap<Id, Why>,
    last_ended: Option<Id>,
    nobodys: Vec<u64>,
    /// They had finished, at some time in this order.
    had_finished: bool,
}

/// What the Director made of words that a hand has got before it said anything of them.
#[derive(Debug, Default)]
pub(super) struct Parts {
    /// The numbers that it gave.
    numbers: Vec<Id>,
    /// It spoke of something else as well, and that hand does this, too. So all of these
    /// can go, and something is left.
    has_more: bool,
}

impl Trial {
    fn was_there(&self, id: Id) -> bool {
        self.before.entries.iter().any(|entry| entry.id == id)
    }
}

impl List {
    /// Whether all that they say now can be one question to the first Operator, as
    /// without a list: nothing else of theirs is under way or waits for its turn, and
    /// nothing goes back, also of the order before. Nobody would do that to its end.
    pub fn may_go_whole(&self) -> bool {
        let is_in_the_way = |entry: &Entry| {
            // Nobody takes what a scout finds: it is there, or not yet.
            let has_begun = entry.began.is_some() || matches!(entry.state, State::Done(_));
            let is_of_this_round = entry.from.iter().any(|number| *number > self.round);
            has_begun && is_of_this_round || entry.state.is_open() && !self.waits_for_an_answer(entry)
        };
        let is_owed = self.asking.as_ref().is_some_and(|asking| {
            let whole = asking.whole.filter(|id| self.is_on_trial(*id));
            whole.is_none()
        });
        // They went on before the Director was even asked about the round before.
        let is_late = self.talks && self.unheard().any(|number| number <= self.round);
        let theirs = |entry: &&Entry| entry.by == By::Voice && !self.is_on_trial(entry.id);
        let goes_back = self.entries.iter().any(|entry| entry.state == State::Undoing);
        !is_owed && !is_late && !goes_back && !self.of_this_order().filter(theirs).any(is_in_the_way)
    }

    pub(super) fn as_it_is(&self) -> Before {
        Before {
            entries: self.entries.clone(),
            by_gate: self.by_gate.clone(),
            last_ended: self.last_ended,
            nobodys: self.nobodys.clone(),
            had_finished: self.was_told,
        }
    }

    /// One hand has got all of this `round`, as this entry.
    pub(super) fn is_tried(&mut self, id: Id, round: u64, before: Before) {
        let is_same = |was: &Entry, is: &Entry| {
            let after = was.after.clone();
            *was == Entry { after, ..is.clone() }
        };
        let is_changed = |was: &&Entry| !self.get(was.id).is_some_and(|is| is_same(was, is));
        self.trial = Some(Trial {
            id,
            round,
            changed: before.entries.iter().filter(is_changed).map(|entry| entry.id).collect(),
            before,
        });
    }

    /// Nothing has come of it yet, and they may have more to say to it.
    pub(crate) fn is_on_trial(&self, id: Id) -> bool {
        self.trial.as_ref().is_some_and(|trial| trial.id == id)
    }

    /// Its hand asked them something, or it stands behind one of those. What they typed
    /// stands behind nothing.
    pub(super) fn waits_for_an_answer(&self, entry: &Entry) -> bool {
        // A text goes only with all that was said with it.
        self.is_behind_a_question(entry) || self.parts_of(entry.id).any(|part| self.is_behind_a_question(part))
    }

    fn is_behind_a_question(&self, entry: &Entry) -> bool {
        let is_asked = |id: &Id| self.get(*id).is_some_and(has_asked);
        let waits = entry.by == By::Voice && matches!(entry.state, State::Now | State::Ready(_));
        has_asked(entry) || waits && entry.after.iter().any(is_asked) && !self.is_free(entry, &[])
    }

    /// The hand has begun a line for it, or they have seen a word of it. The list hears
    /// of a line only when that has ended.
    pub fn came_of(&mut self, id: Id) {
        if self.is_on_trial(id) {
            self.stands_by_itself();
        }
    }

    /// Nobody throws its answer away any more. What the Director wrote down for its
    /// words is that entry.
    pub(super) fn stands_by_itself(&mut self) {
        let Some(trial) = self.trial.take() else {
            return;
        };
        let Parts { numbers, has_more } = take(&mut self.parts);
        if let Some(entry) = one(&mut self.entries, trial.id) {
            // Until now it had only its own one, when the Director knew it at all.
            let had_its_own = trial.was_there(trial.id) && entry.also.is_empty();
            let its_own = (had_its_own && !numbers.is_empty()).then_some(trial.id);
            add_new(&mut entry.also, its_own.into_iter().chain(numbers).collect());
        }
        if has_more {
            self.has_more.insert(trial.id);
        }
    }

    /// The numbers that the Director has for it. When there are several, its own does not
    /// count: that can be the next one that the Director gives, unless it is one of these.
    pub(super) fn numbers_of(&self, entry: &Entry) -> Vec<Id> {
        if self.went_along.contains(&entry.id) {
            return vec![];
        }
        let mut numbers = entry.also.clone();
        if self.is_on_trial(entry.id) && !self.parts.numbers.is_empty() {
            let was_there = self.trial.as_ref().is_some_and(|trial| trial.was_there(entry.id));
            numbers.extend((was_there && entry.also.is_empty()).then_some(entry.id));
            add_new(&mut numbers, self.parts.numbers.clone());
        }
        match numbers.is_empty() {
            true => vec![entry.id],
            false => numbers,
        }
    }

    pub(super) fn numbers_for(&self, id: Id) -> Vec<Id> {
        self.get(id).map_or(vec![], |entry| self.numbers_of(entry))
    }

    /// They have finished, and said nothing new since. When it has ended meanwhile, they
    /// hear now what came of it, and what only waited for that goes out.
    pub(super) fn its_end_counts(&mut self) {
        let trial = self.trial.as_ref().and_then(|trial| self.get(trial.id));
        if trial.is_some_and(|entry| !matches!(entry.state, State::Taken(_))) {
            self.stands_by_itself();
        }
    }

    /// One hand has sentences that the Director was never asked about, or did not find a
    /// number for. That gets one of its own: they can want this alone, and none of the parts
    /// that it knows. `whole`: that one it does not see.
    pub(super) fn numbers_the_rest(&mut self, whole: Option<Id>) {
        for at in 0..self.entries.len() {
            let entry = &self.entries[at];
            let (id, is_tried) = (entry.id, self.is_on_trial(entry.id));
            // Without a part it is known by its own, which stands for all of it.
            let has_parts = !entry.also.is_empty() || is_tried && !self.parts.numbers.is_empty();
            let is_unheard = entry.from.iter().any(|number| *number > self.answered);
            let has_more = is_unheard || self.has_more.contains(&id) || is_tried && self.parts.has_more;
            let is_wanted = self.is_left(entry) || matches!(entry.state, State::Done(_) | State::Asks(_));
            if is_whole(entry) && is_wanted && has_parts && has_more && whole != Some(id) {
                self.highest += 1;
                self.has_more.remove(&id);
                match is_tried {
                    true => (self.parts.numbers.push(self.highest), self.parts.has_more = false).0,
                    false => self.entries[at].also.push(self.highest),
                }
            }
        }
    }

    /// They went on before anything came of it: it is as if it had never been there, and its
    /// words wait for the next question. Its hand has let go of it.
    pub fn not_yet(&mut self, id: Id) -> Vec<Event> {
        let Some(trial) = self.trial.take_if(|trial| trial.id == id) else {
            return vec![];
        };
        // It does not read twice what it was asked about, so nothing would come of that.
        let asked = self.asking.take_if(|asking| asking.whole == Some(id));
        let until = asked.map_or(self.answered, |asking| asking.until.max(self.answered));
        self.was_tried = self.was_tried.max(until);
        self.is_let_go(id);
        self.entries = self.without(&trial);
        self.by_gate.extend(trial.before.by_gate);
        self.last_ended = self.last_ended.or(trial.before.last_ended);
        self.nobodys = trial.before.nobodys;
        // They had not finished after all.
        self.went_early = false;
        (self.is_told, self.was_told) = (false, trial.before.had_finished);
        self.round = trial.round;
        self.answered = self.answered.min(trial.round);
        let changed = trial.changed.into_iter().map(Event::Is);
        [Event::Changed(id)].into_iter().chain(changed).collect()
    }

    /// The entries, if nobody had asked that question. They may have changed since.
    pub(super) fn without(&self, trial: &Trial) -> Vec<Entry> {
        let is_it = |id: &Id| *id == trial.id && !trial.was_there(trial.id);
        let as_it_was = |was: &Entry| match trial.changed.contains(&was.id) {
            true => Some(was.clone()),
            false => {
                let after = was.after.clone();
                self.get(was.id).map(|is| Entry { after, ..is.clone() })
            }
        };
        let mut all: Vec<Entry> = trial.before.entries.iter().filter_map(as_it_was).collect();
        for entry in &self.entries {
            if entry.id != trial.id && !trial.was_there(entry.id) {
                let mut entry = entry.clone();
                entry.after.retain(|before| !is_it(before));
                all.push(entry);
            }
        }
        all
    }

    /// It is as if it had never been there, and nobody can find it any more.
    pub(super) fn goes_away(&mut self, id: Id) -> Event {
        self.entries.retain(|entry| entry.id != id);
        for entry in &mut self.entries {
            entry.after.retain(|before| *before != id);
        }
        self.is_let_go(id);
        Event::Changed(id)
    }

    /// Nobody has it or hears what came of it.
    fn is_let_go(&mut self, id: Id) {
        self.untold.retain(|(told, _)| *told != id);
        self.last_ended.take_if(|ended| *ended == id);
        self.news.remove(&id);
        self.then.remove(&id);
        self.held.remove(&id);
    }

    /// They want this one back, or no longer. When it is what is on trial, or was changed by
    /// that, nobody can make as if that had never been.
    pub(super) fn is_spoken_of(&mut self, id: Id) {
        let is_of_it = |trial: &Trial| trial.id == id || trial.changed.contains(&id);
        if self.trial.as_ref().is_some_and(is_of_it) {
            self.stands_by_itself();
        }
    }

    /// The Director has this number for something else.
    fn is_anothers(&self, number: Id, id: Id) -> bool {
        let mut others = self.entries.iter().filter(|entry| entry.id != id);
        others.any(|entry| self.numbers_of(entry).contains(&number))
    }

    /// The Director wrote that down under this number and goes on with it, also when the
    /// list has given it to somebody of whom the Director does not know.
    pub(super) fn is_written_as(&mut self, id: Id, number: Id) {
        if let Some(asking) = &mut self.asking {
            asking.called.insert(number, id);
        }
        if number != id && !self.is_anothers(number, id) {
            self.highest = self.highest.max(number);
            if let Some(entry) = one(&mut self.entries, id) {
                entry.also = vec![number];
            }
        }
    }

    /// The Director has this number for a part of what that hand does.
    pub(super) fn is_called(&mut self, whole: Id, number: Id) {
        if self.known(number).is_ok() {
            return;
        }
        if let Some(asking) = &mut self.asking {
            asking.called.insert(number, whole);
        }
        // When somebody else got it meanwhile it is another one, as always.
        let is_taken = self.is_anothers(number, whole);
        let number = if is_taken { self.highest + 1 } else { number };
        // No entry gets one that stands for something else already.
        self.highest = self.highest.max(number);
        if self.is_on_trial(whole) {
            return add_new(&mut self.parts.numbers, vec![number]);
        }
        let was_told = self.asking.as_ref().is_some_and(|asking| asking.told.contains(&whole));
        if let Some(entry) = one(&mut self.entries, whole) {
            // Until now it had only its own one for all of it.
            let its_own = (was_told && entry.also.is_empty()).then_some(whole);
            add_new(&mut entry.also, its_own.into_iter().chain([number]).collect());
        }
    }

    /// A line about words that one hand has already. It makes no entry of its own: its
    /// number is that entry from then on. What may begin at once can stand by itself.
    pub(super) fn is_a_part(&mut self, whole: Id, line: Line, allows: &impl Fn(&str, &str) -> Early) -> Vec<Event> {
        let others = self.is_about_others(whole, &line);
        if !others.is_empty() {
            return self.reaches(whole, &line, others, allows);
        }
        let is_its_own = line.about().is_some_and(|number| self.known(number) == Ok(whole));
        let (number, what) = match line {
            Line::Now(number, step) => (number, Some(step.into())),
            Line::Find(number, quest) => (number, Some(What::Find(quest))),
            Line::Text(number, to) => {
                let text = Text::new(self.tongue);
                // Whoever writes it in one go begins when all of it is said.
                (number, self.helpers.writer.then_some(What::Text { to, text }))
            }
            Line::Ready(number, _) => (number, None),
            Line::Undo(number) if is_its_own => {
                // By the last one the Director still knows it.
                let is_one = self.get(whole).is_some_and(|entry| self.numbers_of(entry).len() == 1);
                if let Some(entry) = one(&mut self.entries, whole).filter(|_| !is_one) {
                    self.parts.numbers.retain(|part| *part != number);
                    entry.also.retain(|part| *part != number);
                }
                return vec![];
            }
            line => {
                self.parts.has_more |= !is_its_own && line.about().is_some();
                return vec![];
            }
        };
        self.is_called(whole, number);
        if what.is_some_and(|what| self.begins_as(&what, true, allows).0 == State::Now) {
            self.came_of(whole);
        }
        vec![]
    }

    /// What else is still to be done and that line is about: what they do not want, the last
    /// one first, or what they change and nobody has begun with.
    fn is_about_others(&self, whole: Id, line: &Line) -> Vec<Id> {
        let is_theirs = |entry: &&Entry| !matches!(entry.by, By::Program(_)) && entry.state.is_open();
        let is_other = |entry: &&Entry| entry.id != whole && is_theirs(entry);
        let is_new = |entry: &&Entry| entry.by == By::Voice && !is_whole(entry) && self.is_untouched(entry);
        let numbers = line.about().into_iter().chain(line.sends());
        let known = numbers.filter_map(|number| self.get(self.known(number).ok()?));
        let known = known.filter(is_other);
        let others: Vec<&Entry> = match line {
            Line::UndoAll => {
                let all = self.entries.iter().rev();
                all.filter(|entry| self.is_of_this_order(entry))
                    .filter(is_other)
                    .collect()
            }
            Line::Undo(_) => known.collect(),
            _ => known.filter(is_new).collect(),
        };
        others.into_iter().map(|entry| entry.id).collect()
    }

    /// They said it in words that this hand has. What they do not want nobody does then, and
    /// what they change that hand does as well: else two would do the same sentence.
    fn reaches(
        &mut self,
        whole: Id,
        line: &Line,
        others: Vec<Id>,
        allows: &impl Fn(&str, &str) -> Early,
    ) -> Vec<Event> {
        let goes_back = matches!(line, Line::Undo(_) | Line::UndoAll);
        let mut events = vec![];
        for id in others {
            self.spoken_of.insert(id, self.asked);
            if goes_back {
                events.extend(self.takes_off(id));
            } else {
                self.is_spoken_of(whole);
                let new = self.said_with(id);
                events.extend(self.does_these_too(whole, new, allows).unwrap_or_default());
            }
        }
        if let Some(number) = line.about().filter(|_| !goes_back) {
            self.is_called(whole, number);
        }
        events
    }
}

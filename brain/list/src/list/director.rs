//! What the Director is asked, and what becomes of its lines.

use std::collections::{BTreeMap, BTreeSet};

use dardo_gate::early::Early;
use dardo_kernel::Sentence;
use dardo_writer::{Said, Text, Unsaid};

use super::hands::begins_again;
use super::{List, News, Then, goes_back_first, has_asked, one};
use crate::entry::{By, Entry, Hold, Id, State, What};
use crate::event::Event;
use crate::line::{Line, Part, Step};
use crate::quest::Quest;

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
    until: u64,
    /// Some are new in it. Else it is asked once more about the same.
    is_new: bool,
    /// They have finished and nothing else is in it: it only has to say whether what
    /// waits may go out.
    is_last: bool,
    /// The entries that it was told of.
    told: BTreeSet<Id>,
    /// The numbers that it gave to others, and the ones that these have.
    called: BTreeMap<Id, Id>,
}

impl List {
    /// Whether it has to be asked now. From then on it is, until it has `answered`
    /// or is `lost`.
    pub fn asks(&mut self) -> Option<Asked> {
        if self.asking.is_some() {
            return None;
        }
        let asked = self.question()?;
        self.is_corrected |= asked.finished && !asked.refused.is_empty();
        self.knows_the_end = asked.finished;
        self.refused.clear();
        self.asked += 1;
        let new = self.heard.iter().map(|sentence| sentence.number);
        let new: Vec<u64> = new.filter(|number| *number > self.answered).collect();
        let is_new = !new.is_empty();
        if is_new {
            self.last_new = new;
        }
        self.asking = Some(Asking {
            until: self.last_heard(),
            is_new,
            is_last: asked.finished && asked.refused.is_empty() && !is_new,
            told: self.entries.iter().map(|entry| entry.id).collect(),
            called: BTreeMap::new(),
        });
        Some(asked)
    }

    /// Somebody waits for its answer.
    pub(crate) fn is_asked(&self) -> bool {
        self.asking.is_some()
    }

    /// Nobody has to answer these any more, or `instead` stands for them. An answer
    /// to nothing else is for nobody, nor is what was wrong with it.
    pub(super) fn asks_no_more(&mut self, gone: &[u64], instead: Option<u64>) {
        let before = self.last_new.len();
        self.last_new.retain(|number| !gone.contains(number));
        if self.last_new.len() == before {
            return;
        }
        self.last_new.extend(instead);
        if self.last_new.is_empty() {
            self.asking.take_if(|asking| asking.is_new);
            self.refused.clear();
        }
    }

    /// One line of its answer. `allows`: what the gate says to a step of what they
    /// said. A line that cannot be is told to it with the next question.
    pub fn tells(&mut self, line: Line, allows: impl Fn(&str, &str) -> Early) -> Vec<Event> {
        if self.asking.is_none() {
            return vec![];
        }
        if line == Line::Wait {
            self.waited = Some(self.asked);
        }
        let about = line.about();
        let done = match line {
            Line::Now(number, step) => self.writes(number, step.into(), true, &allows),
            Line::Ready(number, step) => self.writes(number, step.into(), false, &allows),
            Line::Find(number, quest) => self.writes(number, What::Find(quest), true, &allows),
            Line::Text(number, to) => {
                let text = Text::new(self.tongue);
                self.writes(number, What::Text { to, text }, true, &allows)
            }
            Line::Add(number, part) => self.adds_to(number, part),
            Line::Change(number, step) => self.known(number).and_then(|id| self.changes(id, step, &allows)),
            Line::Mend(number, piece, words) => {
                self.writes_into(number, None, |text, from, said| text.change(piece, &words, from, said))
            }
            Line::Undo(number) => self.known(number).map(|id| self.undo(id)),
            Line::UndoAll => Ok(self.undo_all()),
            Line::Wait | Line::Done => Ok(vec![]),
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
                vec![]
            }
        }
    }

    /// Its answer is over.
    pub fn answered(&mut self) -> Vec<Event> {
        let waits = self.waited == Some(self.asked);
        if let Some(asking) = self.asking.take() {
            self.answered = asking.until;
            if asking.is_last && self.knows_the_end && !waits {
                self.waited = None;
            }
        }
        self.is_held = self.knows_the_end && waits;
        // It had its second try.
        self.is_lost |= !self.talks && self.is_corrected && !self.refused.is_empty();
        self.settles(vec![])
    }

    /// It gave no answer, or not in time. Nothing more of this order begins early,
    /// and at the end all of their words go to the first Operator.
    pub fn lost(&mut self) -> Vec<Event> {
        self.asking = None;
        self.is_lost = true;
        self.settles(vec![])
    }

    /// It has to hear nothing of what was said until now.
    pub(super) fn is_answered(&mut self) {
        self.asking = None;
        self.answered = self.last_heard();
        (self.waited, self.is_held) = (None, false);
        self.refused.clear();
    }

    pub(super) fn last_heard(&self) -> u64 {
        let last = self.heard.iter().map(|sentence| sentence.number).max();
        last.unwrap_or(0).max(self.answered)
    }

    pub(super) fn question(&self) -> Option<Asked> {
        let finished = !self.talks;
        let is_new = self.last_heard() > self.answered && !self.is_for_one_alone();
        let is_unclear = !self.is_held && self.of_this_order().any(|entry| self.is_unclear(entry));
        let is_wrong = !self.refused.is_empty() && !self.is_corrected;
        (!self.is_lost && (is_new || finished && (is_unclear || is_wrong))).then(|| Asked {
            finished,
            refused: self.refused.clone(),
        })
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
        has_waited && entry.by == By::Voice && self.waits(entry)
    }

    /// It does now, or will once its hand has let go of it and it has gone back.
    fn waits(&self, entry: &Entry) -> bool {
        let is_another = self.then.get(&entry.id) == Some(&Then::Changed) || self.again.contains(&entry.id);
        let begins = begins_again(entry, self.by_gate.get(&entry.id));
        matches!(entry.state, State::Ready(_)) || is_another && begins != State::Now
    }

    /// One sentence, and nothing else of theirs is left to do: whoever answers one
    /// today does it as quickly as ever. What a hand asked them is not to do, and
    /// while nothing else has begun the sentence is for that hand.
    fn is_for_one_alone(&self) -> bool {
        let is_asked = self.of_this_order().any(has_asked) && !self.has_begun();
        let is_new = |sentence: &&Sentence| !is_asked || sentence.number > self.answered;
        let mut new = self.heard.iter().filter(is_new);
        let (Some(only), None) = (new.next(), new.next()) else {
            return false;
        };
        let theirs = |entry: &Entry| !matches!(entry.by, By::Program(_)) && entry.state.is_open();
        only.may_change && !self.of_this_order().any(|entry| theirs(entry) && !has_asked(entry))
    }

    /// The entry that it means. The error is for it, like all of them here.
    fn known(&self, number: Id) -> Result<Id, String> {
        let asking = self.asking.as_ref();
        let called = asking.and_then(|asking| asking.called.get(&number).copied());
        let told = asking.is_some_and(|asking| asking.told.contains(&number));
        let id = called.or(told.then_some(number));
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
    fn heeds(&mut self, id: Id, state: &State) {
        match state {
            State::Ready(Hold::Gate(why)) => self.by_gate.insert(id, *why),
            _ => self.by_gate.remove(&id),
        };
    }

    /// A number that it knows is that entry, and this is what it is now.
    fn writes(
        &mut self,
        number: Id,
        what: What,
        is_early: bool,
        allows: &impl Fn(&str, &str) -> Early,
    ) -> Result<Vec<Event>, String> {
        let what = self.checked(number, what)?;
        if let Ok(id) = self.known(number) {
            return self.becomes(id, what, is_early, allows);
        }
        let state = self.begins_as(&what, is_early, allows);
        let id = self.push(By::Voice, what, state.clone(), self.last_new.clone());
        self.heeds(id, &state);
        if let Some(asking) = &mut self.asking {
            asking.called.insert(number, id);
        }
        Ok(vec![Event::Added(id)])
    }

    /// What is sent has to be a text, and what somebody looks up may hold nothing
    /// that stays here.
    fn checked(&self, number: Id, what: What) -> Result<What, String> {
        match what {
            What::Send(text) => {
                let id = self.known(text)?;
                let is_text = self.get(id).is_some_and(|entry| is_text(&entry.what));
                let send = is_text.then_some(What::Send(id));
                send.ok_or_else(|| format!("{number}: {text} is no text"))
            }
            What::Find(quest) if !quest.may_go_out(&self.said()) => Err(format!("{number}: that may not go out")),
            what => Ok(what),
        }
    }

    fn begins_as(&self, what: &What, is_early: bool, allows: &impl Fn(&str, &str) -> Early) -> State {
        match what {
            What::Find(_) | What::Text { .. } => State::Now,
            What::Do(step) if is_early => match allows(&self.said(), step) {
                Early::Yes(_) => State::Now,
                Early::Waits(why) => State::Ready(Hold::Gate(why)),
            },
            What::Whole(_) if is_early => State::Now,
            What::Whole(_) | What::Do(_) | What::Answer(_) | What::Send(_) => State::Ready(Hold::SaidSo),
        }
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
            (What::Whole(_), Step::Do(words)) => What::Whole(words),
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
    fn becomes(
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
        let state = self.begins_as(&what, is_early, allows);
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
        self.comes_off(id);
        self.tell(id, News::Changes);
        self.heeds(id, &state);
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
                let sentence = self.heard.iter().find(|sentence| sentence.number == said).cloned();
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

    /// Of all that it was told, what belongs to the last order.
    fn undo_all(&mut self) -> Vec<Event> {
        let asking = self.asking.as_ref();
        let told = asking.map_or(BTreeSet::new(), |asking| asking.told.clone());
        self.undo_the_last_of(|entry| told.contains(&entry.id))
    }
}

/// `new`, without what is there already.
fn add_new(all: &mut Vec<u64>, new: Vec<u64>) {
    for number in new {
        if !all.contains(&number) {
            all.push(number);
        }
    }
}

fn is_text(what: &What) -> bool {
    matches!(what, What::Text { .. })
}

//! What the Director is asked, and what becomes of its lines.

use std::collections::{BTreeMap, BTreeSet};

use dardo_gate::early::Early;
use dardo_writer::{Said, Text, Unsaid};

use super::{List, News, Then, goes_back_first, one};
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
    /// The last sentence of it, and those that are new in it.
    until: u64,
    new: Vec<u64>,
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
        self.waits = false;
        self.refused.clear();
        let new = self.heard.iter().map(|sentence| sentence.number);
        self.asking = Some(Asking {
            until: self.last_heard(),
            new: new.filter(|number| *number > self.answered).collect(),
            told: self.entries.iter().map(|entry| entry.id).collect(),
            called: BTreeMap::new(),
        });
        Some(asked)
    }

    /// One line of its answer. `allows`: what the gate says to a step of what they
    /// said. A line that cannot be is told to it with the next question.
    pub fn tells(&mut self, line: Line, allows: impl Fn(&str, &str) -> Early) -> Vec<Event> {
        if self.asking.is_none() {
            return vec![];
        }
        self.waits |= line == Line::Wait;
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
        done.unwrap_or_else(|why| {
            self.refused.push(why);
            vec![]
        })
    }

    /// Its answer is over.
    pub fn answered(&mut self) -> Vec<Event> {
        if let Some(asking) = self.asking.take() {
            self.answered = asking.until;
        }
        self.is_held = self.knows_the_end && self.waits;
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
        (self.waits, self.is_held) = (false, false);
        self.refused.clear();
    }

    pub(super) fn last_heard(&self) -> u64 {
        let last = self.heard.iter().map(|sentence| sentence.number).max();
        last.unwrap_or(0).max(self.answered)
    }

    pub(super) fn question(&self) -> Option<Asked> {
        let finished = !self.talks;
        let is_new = self.last_heard() > self.answered && !self.is_for_one_alone();
        let is_unclear = self.waits && !self.knows_the_end && self.is_left_to_do();
        let is_wrong = !self.refused.is_empty() && !self.is_corrected;
        (!self.is_lost && (is_new || finished && (is_unclear || is_wrong))).then(|| Asked {
            finished,
            refused: self.refused.clone(),
        })
    }

    /// One sentence, and nothing else of theirs is left to do: whoever answers one
    /// today does it as quickly as ever.
    fn is_for_one_alone(&self) -> bool {
        let [only] = &self.heard[..] else {
            return false;
        };
        let theirs = |entry: &Entry| !matches!(entry.by, By::Program(_)) && entry.state.is_open();
        only.may_change && !self.of_this_order().any(theirs)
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
        self.asking.as_ref().map_or(vec![], |asking| asking.new.clone())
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
        let id = self.push(By::Voice, what, state, self.new_ones());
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
        let is_there = match entry.state {
            State::Now | State::Ready(_) => entry.is_early == is_early,
            State::Taken(_) => !self.then.contains_key(&id),
            State::Done(_) => true,
            _ => false,
        };
        if is_there && entry.what == what {
            return Ok(vec![]);
        }

        let (state, new) = (self.begins_as(&what, is_early, allows), self.new_ones());
        self.comes_off(id);
        self.tell(id, News::Changes);
        let Some(entry) = one(&mut self.entries, id) else {
            return Ok(vec![]);
        };
        (entry.what, entry.is_early) = (what, is_early);
        add_new(&mut entry.from, new);
        if matches!(entry.state, State::Taken(_)) {
            if !is_text(&entry.what) || self.then.contains_key(&id) {
                self.then.insert(id, Then::Changed);
            }
            return Ok(vec![Event::Changed(id)]);
        }
        // What it did before it asked them still holds.
        let has_asked = matches!(entry.state, State::Asks(_));
        entry.state = match goes_back_first(entry) && !has_asked {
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
        let (said, new) = (self.said_for(id), self.new_ones());
        let Some(entry) = one(&mut self.entries, id) else {
            return Ok(vec![]);
        };
        let What::Text { text, .. } = &mut entry.what else {
            return Err(format!("{number}: {number} is no text"));
        };
        write(text, &new, &said).map_err(|unsaid| format!("{number}: {}", unsaid.told()))?;
        add_new(&mut entry.from, with.map_or(new, |number| vec![number]));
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

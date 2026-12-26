//! All that they said goes to one hand, as one entry.

use tokio::time::Instant;

use super::trial::Trial;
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
        self.begins();
        self.stands_by_itself();
        let round = self.round;
        self.round_ends();
        let new = self.heard.iter().map(|sentence| sentence.number);
        let from = new.filter(|number| *number > round).collect();
        // Before anything is answered.
        let is_theirs = |entry: &&Entry| match entry.by {
            By::Voice => self.is_of_this_order(entry),
            By::Typed => true,
            By::Program(_) => false,
        };
        let waits: Vec<Id> = self
            .of_this_order()
            .filter(|entry| !has_asked(entry) && self.waits_for_an_answer(entry))
            .map(|entry| entry.id)
            .collect();
        let asked: Vec<(Id, String)> = self
            .entries
            .iter()
            .filter(is_theirs)
            .filter_map(|entry| match &entry.state {
                State::Asks(question) => Some((entry.id, question.clone())),
                _ => None,
            })
            .collect();
        let mut events = vec![];
        for (id, _) in &asked {
            if let Some(entry) = one(&mut self.entries, *id) {
                entry.state = State::Dropped;
                events.push(Event::Is(*id));
            }
        }
        let id = self.push(By::Voice, What::Whole(words.clone()), State::Now, from);
        events.push(Event::Added(id));
        self.comes_before(id, &waits);
        events.extend(self.takes(id, Hand::Operator(0), now));
        self.trial = Some(Trial { id, round, asked });
        let given = Given {
            id,
            what: What::Whole(words),
            said: self.said(),
            is_named: true,
            found: vec![],
            undoes: vec![],
        };
        (given, self.settles(events))
    }

    /// The last entry stands in front of these, which wait for it.
    fn comes_before(&mut self, id: Id, others: &[Id]) {
        let at = self.entries.iter().position(|entry| others.contains(&entry.id));
        let Some(at) = at else {
            return;
        };
        let Some(mut entry) = self.entries.pop() else {
            return;
        };
        entry.after.retain(|before| !others.contains(before));
        for other in &mut self.entries {
            if others.contains(&other.id) {
                other.after.push(id);
            }
        }
        self.entries.insert(at, entry);
    }

    /// Nothing of it is done twice: what waits is dropped, and whoever is at something
    /// leaves it as it is. It is the answer, too, to what a hand asked about something
    /// that they had typed.
    pub(super) fn gives_way(&mut self) -> Vec<Event> {
        let goes = |entry: &&Entry| match entry.by {
            By::Voice => entry.state.is_open() && self.is_of_this_order(entry),
            By::Typed => has_asked(entry),
            By::Program(_) => false,
        };
        let ids: Vec<Id> = self.entries.iter().filter(goes).map(|entry| entry.id).collect();
        let mut events = vec![];
        for id in ids {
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
        events
    }

    pub(super) fn adds_whole(&mut self, words: String) -> Id {
        let from = self.heard.iter().map(|sentence| sentence.number).collect();
        self.push(By::Voice, What::Whole(words), State::Now, from)
    }
}

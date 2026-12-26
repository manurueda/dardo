//! All that they said goes to one hand, as one entry.

use tokio::time::Instant;

use super::{List, News, Then, has_asked, one};
use crate::entry::{By, Entry, Hand, Id, State, What};
use crate::event::Event;
use crate::work::Given;

impl List {
    /// They have finished, and nothing has begun. So all of it goes to the first
    /// Operator, which has heard these `words` and has an answer by now. What the
    /// Director wrote down for it is not needed.
    pub fn goes_whole(&mut self, words: String, now: Instant) -> (Given, Vec<Event>) {
        self.begins();
        (self.talks, self.is_lost) = (false, false);
        self.is_answered();
        let mut events = self.gives_way();
        let id = self.adds_whole(words.clone());
        events.push(Event::Added(id));
        events.extend(self.takes(id, Hand::Operator(0), now));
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

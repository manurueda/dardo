//! What is not over: for whoever waits until it is, and for whoever keeps it for
//! after a restart.

use std::collections::BTreeSet;

use super::{List, Then};
use crate::entry::{By, Entry, State, What};

impl List {
    /// Something that they said or typed is not over.
    pub fn has_open(&self) -> bool {
        let is_said = !self.heard.is_empty() || self.of_this_order().any(is_theirs);
        let is_left = |entry: &Entry| is_theirs(entry) && entry.state.is_open();
        self.is_open && is_said || self.entries.iter().any(is_left)
    }

    /// All of that in the user's own words, one text for each entry, as they said
    /// them. The words of the Director are not theirs, so nobody finds them there.
    pub fn left(&self) -> Vec<String> {
        let mut said = BTreeSet::new();
        let mut left = vec![];
        for entry in self.entries.iter().filter(|entry| self.is_left(entry)) {
            // Several can come from the same sentences.
            let from: BTreeSet<u64> = entry.from.iter().copied().collect();
            if !from.is_empty() && !said.insert(from) {
                continue;
            }
            left.push(match &entry.what {
                What::Whole(words) => words.clone(),
                _ => self.words_from(&entry.from),
            });
        }
        left.retain(|words| !words.is_empty());
        left
    }

    /// They still want it: it does not only go back, and nobody else does it.
    fn is_left(&self, entry: &Entry) -> bool {
        let goes_on = match (&entry.state, self.then.get(&entry.id)) {
            (State::Undoing, _) => self.again.contains(&entry.id),
            (State::Taken(_), then) => matches!(then, None | Some(Then::Changed)),
            (state, _) => state.is_open() || *state == State::Left,
        };
        is_theirs(entry) && goes_on
    }
}

fn is_theirs(entry: &Entry) -> bool {
    !matches!(entry.by, By::Program(_))
}

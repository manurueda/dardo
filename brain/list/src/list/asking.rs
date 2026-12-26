//! When the Director is asked, and what is over with its answer.

use std::collections::{BTreeMap, BTreeSet};
use std::mem::take;

use dardo_kernel::Sentence;

use super::hands::begins_again;
use super::{List, Then, has_asked};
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
    until: u64,
    /// Some are new in it. Else it is asked once more about the same.
    pub(super) is_new: bool,
    /// They have finished and nothing else is in it: it only has to say whether what
    /// waits may go out.
    is_last: bool,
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
        let heard = self.heard.iter().map(|sentence| sentence.number);
        let new: Vec<u64> = heard.clone().filter(|number| *number > self.answered).collect();
        let is_new = !new.is_empty();
        if is_new {
            self.last_new = new;
        } else if self.last_new.is_empty() {
            // What was new to it last they had never said.
            self.last_new = heard.collect();
        }
        self.asking = Some(Asking {
            until: self.last_heard(),
            is_new,
            is_last: asked.finished && asked.refused.is_empty() && !is_new,
            told: self.entries.iter().map(|entry| entry.id).collect(),
            called: BTreeMap::new(),
            before,
        });
        Some(asked)
    }

    /// Somebody waits for its answer.
    pub(crate) fn is_asked(&self) -> bool {
        self.asking.is_some()
    }

    /// Nobody has to answer these any more, or `instead` stands for them. When the
    /// question was about nothing else, it is as if nobody had asked it.
    pub(super) fn asks_no_more(&mut self, gone: &[u64], instead: Option<u64>) {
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
        if let Some(asking) = self.asking.take() {
            let waits = self.waited == Some(self.asked);
            self.answered = asking.until;
            self.is_held = self.knows_the_end && waits;
            if asking.is_last && self.knows_the_end && !waits {
                self.waited = None;
            }
        }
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
}

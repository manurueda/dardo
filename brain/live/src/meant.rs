//! For whom it is meant what they say while Dardo works: for the list, for the model, for the hand, or for nobody.
//!
//! All that they say until they have finished is one go. Whoever runs the conversation tells what the ears hear of it, in
//! that order, and does what follows. Nothing here waits, asks or acts.

use std::mem::take;
use std::time::Duration;

use dardo_kernel::Sentence;
use dardo_speech::{is_murmur, is_mute, is_stop, may_be_for_dardo};
use tokio::time::Instant;

/// So long the model waits for the rest of a sentence. Two of three pauses in a long order are in the middle of one, and a
/// question that is thrown away costs them their plan.
const MAY_GO_ON: Duration = Duration::from_millis(300);

/// What is at work when they are silent for a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// Nothing of theirs.
    Rest,
    /// A hand, with something that counts.
    Work,
    /// They had finished, all their words went to the model as one question, and nothing has come of it yet.
    Trial,
}

/// What all their words of this go are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Are {
    /// No words, a murmur, or an answer to the line that waits: whoever heard them has done with them what is to be done.
    Nothing,
    /// An order to stop everything.
    Stop,
    /// They want that nobody hears them any more. What is under way goes on.
    Mute,
    Words,
}

/// They are silent for a moment.
pub struct Pause {
    pub are: Are,
    pub at: At,
    /// A line of the hand waits for their yes, for a look, or for what only they can do, and these words do not answer it.
    pub is_for_the_hand: bool,
    /// All that they say now can still be one question to the model (`Keeper::may_go_whole`).
    pub may_go_whole: bool,
    /// Something before these words would be a part of the same question.
    pub has_heard: bool,
    /// Their last sound (`Ears::quiet_since`).
    pub quiet_since: Instant,
}

/// What follows.
#[derive(Debug, Default, PartialEq)]
pub struct Then {
    /// For the list, one after the other.
    pub list: Vec<Tell>,
    pub hand: Goes,
    pub asks: Asks,
}

/// As the list calls it.
#[derive(Debug, PartialEq)]
pub enum Tell {
    Hears(Sentence),
    Stands(u64),
    LeavesOut(u64),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Goes {
    /// Whatever is at work goes on as if they had said nothing.
    #[default]
    On,
    /// It lets go, and nothing more begins until they have finished or talk on.
    Stops,
    /// It lets go, because these words are for it.
    Listens,
}

/// When all their words go to the model as they are. Whoever asks it anew while the last answer is on trial takes that back
/// first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Asks {
    #[default]
    Not,
    Now,
    /// Unless they say something before: then [`Meant::is_quiet`].
    At(Instant),
}

/// They have finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Everything is to stop.
    Stops,
    /// Their last words are for the model, and it was not asked about them yet: now, and they count at once.
    Asks,
    /// Whoever has their words knows what to do.
    Counts,
}

/// One go of theirs, and after it the next one.
#[derive(Default)]
pub struct Meant {
    /// What they said in it that is not for nobody, in its order.
    said: Vec<Sentence>,
    /// The list has so many of these, from the first one on. The others are held.
    listed: usize,
    /// One ended since they began to talk last, and nothing came after it.
    ends: bool,
    /// They are silent, and this says what becomes of a sentence that comes late. The hand has listened by then, and
    /// `may_go_whole` stays only while the moment of [`Asks::At`] is still to come.
    paused: Option<Pause>,
}

impl Meant {
    /// They begin, or go on after a pause. Then a stop was none: "stop the music".
    pub fn talks(&mut self) -> Then {
        (self.ends, self.paused) = (false, None);
        self.tells(self.said.len())
    }

    /// `waits`: a line waits for them.
    pub fn hears(&mut self, mut sentence: Sentence, waits: bool) -> Then {
        // It stands where those stood that were heard wrong, and names only what the list has of them.
        let replaces = take(&mut sentence.replaces);
        let is_wrong = |it: &Sentence| replaces.contains(&it.number);
        let place = self.said.iter().position(is_wrong).unwrap_or(self.said.len());
        let listed = self.said[..self.listed].iter().filter(|it| is_wrong(it));
        let wrong: Vec<u64> = listed.map(|it| it.number).collect();
        self.said.retain(|it| !is_wrong(it));
        self.listed -= wrong.len();

        // Only a pause can say whether that is all they want, unless the list has more behind it.
        let words = &sentence.words;
        let is_unclear = place >= self.listed && (is_stop(words) || is_mute(words) || is_murmur(words));
        let is_said = !words.is_empty();
        let mut list = vec![];
        if wrong.is_empty() || is_unclear {
            list.extend(wrong.into_iter().map(Tell::LeavesOut));
        } else {
            sentence.replaces = wrong;
            self.listed += usize::from(is_said);
            list.push(Tell::Hears(sentence.clone()));
        }
        if !is_said {
            return Then {
                list,
                ..Then::default()
            };
        }
        // One that comes late ends with the pause, too.
        self.ends |= sentence.may_change || self.paused.is_some();
        self.said.insert(place, sentence);
        let then = match self.paused.take() {
            Some(pause) => self.pauses(pause),
            None if waits || is_unclear => Then::default(),
            // They went on, so what was held before it are words like others.
            None => self.tells(place + 1),
        };
        list.extend(then.list);
        Then { list, ..then }
    }

    /// They went on, and this one stays.
    pub fn stands(&mut self, number: u64) -> Then {
        let mut then = Then::default();
        if let Some(place) = self.said.iter().position(|it| it.number == number) {
            self.said[place].may_change = false;
            then.list.extend((place < self.listed).then_some(Tell::Stands(number)));
        }
        then
    }

    pub fn pauses(&mut self, mut pause: Pause) -> Then {
        // "Para Dardo" is "for Dardo", too. Then it belongs to the question that is on trial.
        let is_for_dardo = |words: &str| pause.at == At::Trial && may_be_for_dardo(words);
        let stops = |last: &Sentence| self.ends && is_stop(&last.words) && !is_for_dardo(&last.words);
        if pause.are == Are::Words && pause.at != At::Rest && self.said.last().is_some_and(stops) {
            pause.are = Are::Stop;
        }
        let (hand, asks) = match pause.are {
            Are::Stop if pause.at != At::Rest => (Goes::Stops, Asks::Not),
            Are::Nothing | Are::Mute | Are::Stop => (Goes::On, Asks::Not),
            Are::Words if pause.is_for_the_hand => (Goes::Listens, Asks::Now),
            // The list has them.
            Are::Words if !pause.may_go_whole => (Goes::On, Asks::Not),
            Are::Words if !pause.has_heard || self.ends => (Goes::On, Asks::Now),
            Are::Words => (Goes::On, Asks::At(pause.quiet_since + MAY_GO_ON)),
        };
        let list = match pause.are {
            Are::Nothing | Are::Mute => {
                let listed = self.said.drain(..).take(take(&mut self.listed));
                listed.map(|it| Tell::LeavesOut(it.number)).collect()
            }
            Are::Stop => vec![],
            Are::Words => self.tells(self.said.len()).list,
        };
        (pause.is_for_the_hand, pause.may_go_whole) = (false, matches!(asks, Asks::At(_)));
        self.paused = Some(pause);
        Then { list, hand, asks }
    }

    /// The moment of [`Asks::At`] has come, and they have said nothing more.
    pub fn is_quiet(&mut self, may_go_whole: bool) -> Then {
        let is_due = self.paused.as_mut().is_some_and(|pause| take(&mut pause.may_go_whole));
        let asks = if is_due && may_go_whole { Asks::Now } else { Asks::Not };
        Then {
            asks,
            ..Then::default()
        }
    }

    /// What they say next is another go.
    pub fn finishes(&mut self) -> End {
        match take(self).paused {
            Some(Pause { are: Are::Stop, .. }) => End::Stops,
            Some(Pause { may_go_whole: true, .. }) => End::Asks,
            _ => End::Counts,
        }
    }

    /// What they have said in this go is for nobody. What the list has of it, whoever says so tells the list.
    pub fn forgets(&mut self) {
        *self = Meant::default();
    }

    /// The list hears what is held in front of this place.
    fn tells(&mut self, place: usize) -> Then {
        let held = self.said.iter().take(place).skip(self.listed);
        let list = held.cloned().map(Tell::Hears).collect();
        self.listed = self.listed.max(place);
        Then {
            list,
            ..Then::default()
        }
    }
}

#[cfg(test)]
mod tests;

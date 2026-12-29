//! All that they want, in the order in which they said it, and how far it is.
//! Nothing here waits, asks or acts: each call says what has happened, and
//! whoever keeps the list tells the others.
//!
//! An order begins when they say something and nothing that they said is left to
//! do, and it is over when they have finished and nothing of it is left. What
//! they say meanwhile belongs to it. The order before it stays until then: it
//! may still be taken back.

mod asking;
mod back;
mod director;
mod hands;
mod left;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
#[cfg(test)]
mod tests;
mod trial;
mod untold;
mod whole;
mod whose;

use std::collections::{BTreeMap, BTreeSet};
use std::mem::take;
use std::time::Duration;

use dardo_gate::early::{Early, Why};
use dardo_gate::{Looked, agrees, agrees_to_send};
use dardo_kernel::Sentence;
use dardo_lines::LineId;
use dardo_text::tongue::Tongue;

use self::asking::Asking;
use self::trial::{Parts, Trial};
use self::whole::is_whole;
use crate::entry::{By, Entry, Hand, Hold, Id, State, What};
use crate::event::Event;
use crate::quest::{Finding, Quest};

pub use self::asking::Asked;
pub use self::back::Which;
pub use self::untold::Told;

/// They may stop in the middle of a sentence, and look up how it goes on.
const SOON: Duration = Duration::from_secs(10);

/// Who there is beside the Operators. What nobody else does, one of those does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Helpers {
    pub writer: bool,
    pub scouts: bool,
}

/// What the hand that has an entry has to hear of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum News {
    Changes,
    TakenBack,
    Finished,
}

/// What becomes of an entry once its hand lets go of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Then {
    /// It is another one by now.
    Changed,
    /// Nobody wants it.
    GoesBack,
    /// Somebody else goes on from where it is.
    Stays,
    /// The same, and it is another one by now: what its hand did was not that.
    StaysHalf,
}

#[derive(Debug, Default)]
pub struct List {
    helpers: Helpers,
    tongue: Tongue,
    /// Words of their own that Dardo knows how to spell.
    names: Vec<String>,
    entries: Vec<Entry>,
    /// The highest number of an entry.
    highest: Id,

    /// The number of the last order.
    order: u32,
    /// It is not over.
    is_open: bool,
    /// What they said in it.
    heard: Vec<Sentence>,
    /// What they said before it, as long as an entry comes from it.
    before: Vec<Sentence>,
    /// They talk, or paused only.
    talks: bool,
    /// They have finished, and nobody has said more since.
    is_told: bool,
    /// They had, at some time in this order.
    was_told: bool,
    /// The first hand has the beginning of it from before that, and something may have come of it.
    went_early: bool,
    /// The last sentence before words of theirs that nobody could tell, or that were cut off.
    lost_after: Option<u64>,
    /// The last sentence behind which they looked for a word, and whether they have said nothing since.
    looked_behind: Option<u64>,
    is_unfinished: bool,
    /// They have wanted these all the same since: until which sentence.
    sure: BTreeMap<Id, u64>,
    /// The Director answered these with a "wait": all that waits heard of them.
    held_by: BTreeSet<u64>,
    /// What they took back with that sentence can be about these as well, and their hands have not heard it.
    unsure: BTreeMap<Id, u64>,
    /// The last sentence before this round: from their first sound until they are taken
    /// to have finished.
    round: u64,
    trial: Option<Trial>,
    /// What the Director wrote down of what is on trial, or was before.
    parts: Parts,
    /// One hand does these, and the Director has no number for something of it.
    has_more: BTreeSet<Id>,

    asking: Option<Asking>,
    /// The number of the last question to the Director, and so of its answer.
    asked: u32,
    /// The Director has answered to all sentences up to this one.
    answered: u64,
    /// It was asked about all up to this one while they were on trial, and they went away.
    /// So one hand gets them, whatever comes.
    was_tried: u64,
    /// Those that were new to it last. What it writes when none is comes from these.
    last_new: Vec<u64>,
    /// Those of which it said only that it is not clear yet, and nobody has them.
    nobodys: Vec<u64>,
    /// What was nobody's when that sentence came.
    beginnings: BTreeMap<u64, Vec<u64>>,
    /// In which answer it had a line about an entry last.
    spoken_of: BTreeMap<Id, u32>,
    /// In which answer it waited last, maybe beside other lines. `None`: in none of
    /// this order, or it has let go since, when it was asked at the end.
    waited: Option<u32>,
    /// It waited even when they had finished: they asked for that, and nobody has
    /// said go.
    is_held: bool,
    /// It knows already that nothing more comes.
    knows_the_end: bool,
    /// Lines of it that were not taken, and why.
    refused: Vec<String>,
    /// A line about these was not taken, whatever it wrote after that.
    refused_about: Vec<u64>,
    /// It was asked for better ones after the end.
    is_corrected: bool,
    /// It does not answer any more in this order.
    is_lost: bool,
    /// The same, and nobody has needed it since.
    gave_up: bool,

    /// What the hands have not read yet.
    news: BTreeMap<Id, News>,
    then: BTreeMap<Id, Then>,
    /// They wait, and their hand still has the line that goes out after that.
    held: BTreeSet<Id>,
    /// The writer or the scouts could not do these, so an Operator does.
    by_hand: BTreeSet<Id>,
    /// The gate lets nobody try the words of these before the end.
    by_gate: BTreeMap<Id, Why>,
    /// Who puts back what they did.
    goes_back: BTreeMap<Id, Hand>,
    /// They begin again after that.
    again: BTreeSet<Id>,
    /// Whoever got all that they said does these as well, and the Director knows that one by their numbers.
    went_along: BTreeSet<Id>,
    /// Those were all that they said, and are a text by now.
    were_whole: BTreeSet<Id>,
    /// The sentences of this order in which they took these back.
    taken_back_in: BTreeMap<Id, Vec<u64>>,
    /// They took these back without a word before anybody had begun with them: by a button of the app, or by an order that
    /// is not for the list. Whoever reads the words for them has to know.
    wordless: BTreeSet<Id>,
    /// These only play something, which leads nowhere.
    plays: BTreeSet<Id>,
    /// They were stopped, and this hand has not let go yet: a line of it may still be
    /// under way.
    stopped: BTreeMap<Id, Hand>,
    /// The app has these lines, and nobody knows yet what came of them.
    under_way: BTreeSet<LineId>,
    /// In this order they stopped everything last, and nobody had begun with these.
    put_off: (u32, Vec<Id>),
    found: Vec<(Quest, Finding)>,
    last_ended: Option<Id>,
    /// What they have not seen yet.
    untold: Vec<(Id, Told)>,
}

/// What they say.
impl List {
    pub fn new(helpers: Helpers) -> List {
        List {
            helpers,
            ..List::default()
        }
    }

    /// What they speak now.
    pub fn speaks(&mut self, tongue: Tongue) {
        self.tongue = tongue;
    }

    /// The words of their own that Dardo knows how to spell.
    pub fn knows(&mut self, names: Vec<String>) {
        self.names = names;
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn get(&self, id: Id) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// The sentences of this order.
    pub fn heard(&self) -> &[Sentence] {
        &self.heard
    }

    /// All of them as one text.
    pub fn said(&self) -> String {
        joined(self.heard.iter())
    }

    pub(crate) fn is_talking(&self) -> bool {
        self.talks
    }

    /// They make a sound. It may be a noise.
    pub fn talks(&mut self) -> Vec<Event> {
        self.talks = true;
        if !take(&mut self.is_told) {
            return vec![];
        }
        self.news.retain(|_, news| *news != News::Finished);
        vec![Event::GoesOn]
    }

    pub fn hears(&mut self, sentence: Sentence) -> Vec<Event> {
        self.begins(self.nobodys_before(&sentence));
        let mut events = self.talks();
        // With its rest it can be heard as one.
        if self
            .looked_behind
            .is_some_and(|behind| sentence.replaces.contains(&behind))
        {
            (self.looked_behind, self.is_unfinished) = (Some(sentence.number), false);
        }
        (self.knows_the_end, self.is_corrected, self.is_held) = (false, false, false);
        if !sentence.replaces.is_empty() {
            events.extend(self.was_heard_wrong(&sentence));
        } else if !sentence.words.is_empty() {
            self.heard.push(sentence);
        }
        events
    }

    /// They went on with something else.
    pub fn stands(&mut self, number: u64) {
        let it = self.heard.iter_mut().find(|sentence| sentence.number == number);
        it.into_iter().for_each(|sentence| sentence.may_change = false);
    }

    /// It is for nobody here: the answer to what waited for them, or an order that
    /// was done at once. So it is as if they had never said it, and they may have
    /// finished by then.
    pub fn leaves_out(&mut self, number: u64) -> Vec<Event> {
        let it = self.heard.iter().find(|sentence| sentence.number == number);
        let never = it.map(|it| Sentence {
            words: String::new(),
            replaces: vec![number],
            ..it.clone()
        });
        let events = never.map_or(vec![], |never| self.was_heard_wrong(&never));
        self.settles(events)
    }

    /// They have finished, and what they said is not one question to a hand. If it was only
    /// a noise, all is as before that.
    pub fn finishes(&mut self) -> Vec<Event> {
        self.round_ends();
        self.settles(vec![])
    }

    /// The same, and nobody could tell what they said last, or it was cut off. It may have
    /// been "no, not to Ana", so all that they wanted until then [is in doubt](Self::is_in_doubt).
    pub fn misses_the_end(&mut self) -> Vec<Event> {
        self.lost_after = Some(self.last_heard());
        self.sure.clear();
        self.finishes()
    }

    /// Words of theirs were lost since they asked for this, or [nobody was told](Self::missed_no) of
    /// a "no" of theirs, and nothing that they said after that is clearly about it: a yes, the same
    /// once more, or how they want it instead. Then nothing of it that nobody can take back goes out
    /// without a yes.
    pub fn is_in_doubt(&self, id: Id) -> bool {
        let sure = self.sure.get(&id).copied();
        let lost = self.lost_after.max(self.unsure.get(&id).copied());
        let missed = self.missed_no(id).filter(|no| sure < Some(*no));
        let Some(lost) = lost.filter(|_| sure.is_none()).max(missed) else {
            return false;
        };
        let is_before = |number: u64| number <= lost;
        let entry = self.get(id).filter(|entry| entry.by == By::Voice);
        let Some(entry) = entry.filter(|entry| entry.from.iter().any(|number| is_before(*number))) else {
            return false;
        };
        let of_it = self
            .heard
            .iter()
            .filter(|it| is_before(it.number) && entry.from.contains(&it.number));
        // It can be one of several things that they said, and nobody knows with which words.
        let all: String = of_it.map(|it| letters(&it.words)).collect();
        let step = match &entry.what {
            What::Do(step) => letters(step),
            _ => String::new(),
        };
        let is_it = |words: String| !words.is_empty() && [&all, &step].contains(&&words);
        let mut since = self.heard.iter().filter(|it| !is_before(it.number));
        !since.any(|it| agrees(&it.words) || is_it(letters(&it.words)))
    }

    /// What they said last needs more behind it: "tell her that…", "eh…". No word of theirs was lost, so there is nothing
    /// to ask them now.
    pub fn looks_for_a_word(&mut self) -> Vec<Event> {
        (self.looked_behind, self.is_unfinished) = (Some(self.last_heard()), true);
        vec![]
    }

    /// They were asked about something, and what they said last goes on instead. So they had only seemed to have finished,
    /// and they may do that again: it is as if they had looked for a word.
    pub fn goes_on_over_a_question(&mut self) -> Vec<Event> {
        (self.looked_behind, self.is_unfinished) = (Some(self.last_heard()), false);
        vec![]
    }

    /// Whether they looked for a word while they said this. Once they say that it may go, that is over.
    pub fn looked_for_a_word(&self, id: Id) -> Looked {
        let Some(behind) = self.looked_behind.filter(|behind| self.sure.get(&id) < Some(behind)) else {
            return Looked::Never;
        };
        let is_of_it = |entry: &Entry| entry.by == By::Voice && entry.from.iter().any(|number| *number <= behind);
        let mut since = self.heard.iter().filter(|it| it.number > behind);
        let may_go = since.any(|it| agrees(&it.words) || agrees_to_send(&it.words));
        if may_go || !self.get(id).is_some_and(is_of_it) {
            return Looked::Never;
        }
        // Whatever else they say is no rest of it: to somebody who came in, or a noise that was written down.
        let has_its_rest = |entry: &Entry| entry.from.iter().any(|number| *number > behind);
        match self.is_unfinished && !self.get(id).is_some_and(has_its_rest) {
            true => Looked::Last,
            false => Looked::Before,
        }
    }

    /// They said yes to a line of it.
    pub fn is_sure(&mut self, id: Id) {
        self.sure.insert(id, self.last_heard());
    }

    /// They have finished, and what waited for that still does.
    pub fn is_held_back(&self) -> bool {
        self.is_held && !self.talks
    }

    /// They are in an order and have not finished. What they only typed is over with its
    /// last letter.
    pub fn goes_on(&self) -> bool {
        self.is_open && !self.is_told && (self.talks || !self.heard.is_empty())
    }

    /// There is a sentence of this round. What is on trial still belongs to it.
    pub fn has_heard(&self) -> bool {
        let before = self.trial.as_ref().map_or(self.round, |trial| trial.round);
        self.is_open && self.heard.iter().any(|sentence| sentence.number > before)
    }

    /// Whether what cannot be taken back may go out for it. Nothing else says so.
    pub fn has_finished(&self, id: Id) -> bool {
        self.get(id).is_some_and(|entry| entry.by != By::Voice || self.is_told)
    }

    /// `sentence` stands for others. What had come of one that was never said is not
    /// wanted.
    fn was_heard_wrong(&mut self, sentence: &Sentence) -> Vec<Event> {
        let is_wrong = |number: &u64| sentence.replaces.contains(number);
        // Whoever does all of it as they said it has the old words among its own.
        let wholes = self
            .entries
            .iter()
            .filter(|entry| is_whole(entry) && entry.from.iter().any(is_wrong));
        let wholes = wholes.filter(|entry| self.is_wanted(entry));
        let wholes: Vec<(Id, String)> = wholes
            .map(|entry| (entry.id, self.words_of_no_sentence(entry)))
            .collect();
        let at = self.heard.iter().position(|it| is_wrong(&it.number));
        self.heard.retain(|it| !is_wrong(&it.number));
        let instead = (!sentence.words.is_empty()).then_some(sentence.number);
        self.asks_no_more(&sentence.replaces, instead);
        let mut events = vec![];
        let (mut never_wanted, mut rewritten) = (vec![], vec![]);
        for entry in &mut self.entries {
            if !entry.from.iter().any(is_wrong) {
                continue;
            }
            entry.from.retain(|number| !is_wrong(number));
            if !sentence.words.is_empty() {
                entry.from.push(sentence.number);
            } else if entry.from.is_empty() {
                never_wanted.push(entry.id);
            }
            if let What::Text { text, .. } = &mut entry.what {
                // What was put in other words the Director puts again: it hears the
                // sentence, and which one it stands for.
                text.hears(sentence);
                // Also when the first hand had written it.
                if !sentence.words.is_empty() {
                    self.were_whole.remove(&entry.id);
                }
                rewritten.push(entry.id);
            }
        }
        if !sentence.words.is_empty() {
            let at = at.unwrap_or(self.heard.len());
            self.heard.insert(at, sentence.clone());
        }
        for id in rewritten {
            self.tell(id, News::Changes);
            events.push(Event::Changed(id));
        }
        for (id, left) in wholes {
            if never_wanted.contains(&id) {
                continue;
            }
            let from = self.get(id).map_or(vec![], |entry| entry.from.clone());
            let of_it = self.with_their_beginning(from);
            let what = What::Whole(self.words_behind(&left, &of_it));
            let news = self.becomes(id, what, true, &|_, _| Early::Waits(Why::Unknown));
            events.extend(news.unwrap_or_default());
        }
        for id in never_wanted {
            events.extend(self.undo(id));
        }
        events
    }

    /// Nobody has taken it back.
    fn is_wanted(&self, entry: &Entry) -> bool {
        let is_gone = matches!(
            entry.state,
            State::Dropped | State::Undoing | State::Undone(_) | State::Left
        );
        !is_gone && self.then.get(&entry.id) != Some(&Then::GoesBack)
    }
}

/// What follows from it.
impl List {
    /// They have finished, and all that they said stands. Nobody waits any more for what
    /// the Director says of words that a hand has already.
    fn round_ends(&mut self) {
        self.talks = false;
        let last = self.heard.iter().map(|sentence| sentence.number).max();
        self.round = self.round.max(last.unwrap_or(0));
        for sentence in &mut self.heard {
            sentence.may_change = false;
        }
        self.asking.take_if(|asking| asking.whole.is_some());
    }

    /// A new order, unless they are in one. `nobodys`: what goes on in it.
    fn begins(&mut self, nobodys: Vec<u64>) {
        if self.is_open {
            return;
        }
        self.order += 1;
        self.is_open = true;
        (self.is_told, self.was_told, self.lost_after) = (false, false, None);
        (self.looked_behind, self.is_unfinished) = (None, false);
        self.sure.clear();
        self.unsure.clear();
        self.held_by.clear();
        (self.waited, self.is_held, self.knows_the_end) = (None, false, false);
        (self.is_corrected, self.is_lost, self.gave_up) = (false, false, false);
        (self.trial, self.went_early) = (None, false);
        self.parts = Parts::default();
        self.refused.clear();
        self.refused_about.clear();
        self.spoken_of.clear();
        self.nobodys = nobodys;
        self.beginnings.clear();
        self.taken_back_in.clear();
        self.wordless.clear();
        self.found.clear();
        self.before.append(&mut self.heard);
        let (entries, nobodys) = (&self.entries, &self.nobodys);
        let is_from =
            |number: &u64| nobodys.contains(number) || entries.iter().any(|entry| entry.from.contains(number));
        self.before.retain(|sentence| is_from(&sentence.number));
    }

    pub(crate) fn is_of_this_order(&self, entry: &Entry) -> bool {
        entry.order == self.order
    }

    fn of_this_order(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|entry| self.is_of_this_order(entry))
    }

    /// Of what they said. What they typed or a program asks for goes on beside it.
    fn is_left_to_do(&self) -> bool {
        self.of_this_order()
            .any(|entry| entry.by == By::Voice && entry.state.is_open())
    }

    /// The Director has nothing more to say to it. They can ask to wait only with what is
    /// left to do.
    fn is_all_answered(&self) -> bool {
        let is_held = self.is_held && self.is_left_to_do();
        !is_held && !self.is_owed_an_answer()
    }

    /// The Director has still to say what follows from it.
    fn is_owed_an_answer(&self) -> bool {
        self.asking.is_some() || self.question().is_some()
    }

    fn settles(&mut self, mut events: Vec<Event>) -> Vec<Event> {
        if !self.is_open || self.talks {
            return events;
        }
        if !self.is_told && self.is_all_answered() {
            let is_missed = self.gave_up && self.needs_it().is_some();
            if take(&mut self.is_lost) || is_missed && take(&mut self.gave_up) {
                self.stands_by_itself();
                let (parts, gone) = self.gives_way();
                events.extend(gone);
                let words = self.said();
                if !words.is_empty() {
                    events.push(Event::Added(self.adds_whole(words, parts)));
                }
                self.is_answered();
            } else if self.has_unheard() {
                // Nobody asked a model about it, so the first hand is asked now.
                self.stands_by_itself();
                let new: Vec<u64> = self.unheard().collect();
                self.goes_on_from_there(&new);
                let words = self.words_from(&self.with_their_beginning(new.clone()));
                events.extend(self.is_one_entry(words, new).1);
            }
            if self.of_this_order().next().is_none() {
                // It was a noise, or for somebody else.
                self.is_open = false;
                self.order -= 1;
                return events;
            }
            // Whoever is on trial has read all that they said.
            let is_lost = |number: &u64| {
                let is_nobodys = self.has_all(&[*number]).is_none();
                self.trial.is_none() && self.refused_about.contains(number) && is_nobodys
            };
            let lost = self.nobodys.iter().copied().filter(is_lost).collect();
            events.extend(self.reads_these_too(None, lost));
            (self.is_told, self.was_told) = (true, true);
            self.its_end_counts();
            events.push(Event::Finished);
            for entry in &self.entries {
                if matches!(entry.state, State::Taken(_)) {
                    self.news.entry(entry.id).or_insert(News::Finished);
                }
            }
        }
        if self.is_told && !self.is_left_to_do() {
            (self.is_open, self.is_told) = (false, false);
            events.push(Event::Over(self.order));
            events.extend(self.forgets(self.order - 1));
        }
        events
    }

    fn push(&mut self, by: By, what: What, state: State, from: Vec<u64>) -> Id {
        self.highest += 1;
        let after = self.of_this_order().map(|entry| entry.id).collect();
        self.entries.push(Entry {
            by,
            from,
            after,
            is_early: state != State::Ready(Hold::SaidSo),
            state,
            is_added: self.was_told,
            order: self.order,
            ..Entry::new(self.highest, what)
        });
        self.highest
    }

    /// Whoever has it, or holds a line of it, hears that. After the last thing that
    /// it can hear nothing else counts.
    fn tell(&mut self, id: Id, news: News) {
        let has_it = |entry: &Entry| matches!(entry.state, State::Taken(_)) || self.held.contains(&id);
        if self.get(id).is_some_and(has_it) && self.news.get(&id) != Some(&News::TakenBack) {
            self.news.insert(id, news);
        }
    }
}

fn one(entries: &mut [Entry], id: Id) -> Option<&mut Entry> {
    entries.iter_mut().find(|entry| entry.id == id)
}

/// Its hand asked them something, so nobody is at it.
fn has_asked(entry: &Entry) -> bool {
    matches!(entry.state, State::Asks(_))
}

/// Lines ran for it, and none of them may hold for other words. Whoever does all
/// of an order, or writes a text, knows what still does.
fn goes_back_first(entry: &Entry) -> bool {
    !entry.ran.is_empty() && !matches!(entry.what, What::Whole(_) | What::Text { .. })
}

/// Without what the speech model hears one way today and another tomorrow.
fn letters(words: &str) -> String {
    let letters = words.chars().filter(|c| c.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

fn joined<'a>(sentences: impl Iterator<Item = &'a Sentence>) -> String {
    sentences.fold(String::new(), |before, sentence| sentence.after(&before))
}

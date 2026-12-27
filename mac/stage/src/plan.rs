//! The parts of a long request, and what they add to it or to a shorter one:
//! how long the user sees the list of them.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dardo_language::list::Texts;
use dardo_protocol::Label;
use dardo_protocol::brain::numbered;

use crate::life::Life;
use crate::list::{DONE, Kind, List, Part, Sign, Step, fold, is_from_right};
use crate::small::Small;
use crate::strip::{Ending, Piece, State, Strip, capital};
use crate::touch::Touch;
use crate::unfolding::Unfolding;

/// How long it stays when the agent leaves off before all of it is done: it
/// waits for a word of the user. The brain takes away what nobody goes on with.
const LEFT_OFF: Duration = Duration::from_secs(60);
/// They have stopped it, and something is at work again. It is not this one when it
/// has not come by then.
const COMES_AGAIN: Duration = Duration::from_secs(10);
/// Fewer parts than that are no list, unless the agent begins with one.
const LONG: usize = 3;
/// So many lines fit on the smallest display of a Mac. Longer lists are rare, and they are
/// to see all of what it does.
const MOST: usize = 24;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Plan {
    /// What all of it is about. Empty: nobody has said it.
    title: String,
    steps: Arc<[ToDo]>,
    /// So many of them, from the first one. The agent is at the next one.
    done: usize,
    /// They asked for more while the agent had no list: one sees only that.
    is_short: bool,
    since: Instant,
    /// So many were done before, until then.
    before: Option<(usize, Instant)>,
    /// What one sees end.
    ending: Option<Ending>,
    /// When all of it is out under the strip.
    unfolding: Unfolding,
    /// What the agent does now.
    label: Label,
    /// The model thinks: about what they said in the conversation, or about what comes next. Between
    /// two steps the label rests meanwhile.
    thinks: bool,
    /// The next step waits for a word of the user.
    waits: bool,
    /// What the question that is there wants of them.
    wants: Option<Wants>,
    stopped: Stopped,
    /// Since when the strip says what it does, but for what one sees end.
    says_since: Instant,
    /// The user has said something since it was shown.
    has_asked: bool,
    /// `None`: there is nothing to see of it.
    life: Option<Life>,
    /// By the user, who does not want to see it again. Only what is short can be.
    is_closed: bool,
    /// Something of it did not work, and nobody goes on with it.
    is_given_up: bool,
    /// They were asked about it: messages, in the middle of something else.
    was_asked_about: bool,
}

/// What a question wants of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wants {
    Yes,
    /// What only they can do, such as to tick a box that asks whether they are a person.
    Theirs,
}

/// Whether they have stopped it. That holds until it comes again, whatever the agent
/// does meanwhile: they may have asked for something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stopped {
    No,
    Yes,
    /// Something is at work since.
    Left,
}

/// What goes on with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    /// Something acts or thinks.
    Works,
    /// A line waits for them. One that goes ahead by itself after a while waits for nobody.
    Asks,
    /// Nothing acts, for its next step waits for an answer.
    Waits,
    /// Nothing acts, and nobody has said why.
    Rests,
    Stopped,
}

/// One of the parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToDo {
    pub says: String,
    /// They asked for it while the agent was at something else.
    pub is_added: bool,
    /// How far it is, when it is over and nobody did it.
    pub undone: Option<Part>,
    /// Why nobody did it. Empty: nobody has said it.
    pub why: String,
    /// It is a message, and this is who gets it. Others can read the bar, and the message is on the list alone.
    pub to: Option<String>,
}

impl Plan {
    pub fn new(steps: Arc<[ToDo]>, done: usize, label: Label, thinks: bool, now: Instant) -> Plan {
        let mut plan = Plan {
            title: String::new(),
            is_short: is_short(&steps),
            unfolding: Unfolding::new(steps.len(), now),
            steps,
            done,
            since: now,
            before: None,
            ending: None,
            label,
            thinks,
            waits: false,
            wants: None,
            stopped: Stopped::No,
            says_since: now,
            has_asked: false,
            life: Some(Life::open(now)),
            is_closed: false,
            is_given_up: false,
            was_asked_about: false,
        };
        plan.unfolding.end(plan.is_through(), now);
        plan.stay(now);
        plan
    }

    /// Whether it is still this list when so many are done. A new one begins
    /// with none, and can be what they add to one that is there, unless they have
    /// put that away.
    pub fn is_same(&self, done: usize) -> bool {
        done > 0 || (self.done == 0 && self.is_at_hand())
    }

    /// They have said nothing since, or it is still there: what comes with nothing done is
    /// not what they ask for now.
    pub fn is_at_hand(&self) -> bool {
        !self.has_asked || self.life.is_some() && !self.unfolding.is_put_away()
    }

    /// What was there before it goes on after it: they have said nothing since, or what they said
    /// is their answer to these messages.
    pub fn came_between(&self) -> bool {
        !self.has_asked || self.was_asked_about && !self.is_through()
    }

    /// They have closed it, and somebody can go on with it after another one.
    pub fn is_put_away(&self) -> bool {
        let is_closed = self.is_closed || !self.is_short && self.unfolding.is_put_away();
        is_closed && !self.is_given_up && !self.is_through()
    }

    pub fn ends(&self) -> Option<[String; 2]> {
        ends(&self.steps)
    }

    /// The agent goes on with it, and it is there again.
    pub fn go_on(&mut self, steps: Arc<[ToDo]>, done: usize, now: Instant) {
        // The one from before comes back when the messages are out. What one saw end was of those,
        // and nothing of this one ends now.
        let is_another = ends(&steps) != self.ends();
        if is_another {
            (self.before, self.ending) = (None, None);
        } else if done != self.done {
            self.before = Some((self.done, now));
        }
        let ended = |place: &usize| self.steps.get(*place).is_none_or(|step| step.undone.is_none());
        let ended: Vec<usize> = (self.done..done).filter(ended).collect();
        if !ended.is_empty() && !is_another {
            let is_done = |place: usize| steps.get(place).is_some_and(|step| step.undone.is_none());
            self.ending = Some(Ending::go_on(self.ending.take(), ended, is_done, now));
        }
        let (did, was_short) = (self.does(), self.is_short);
        if self.steps.get(self.done).map(plain) != steps.get(done).map(plain) {
            self.says_since = now;
        }
        let has_news = has_news(&self.steps, &steps, done);
        // What one has seen of a list stays.
        self.is_short &= is_short(&steps);
        // Another one can take its place before anything of it is done.
        self.was_asked_about &= !is_another;
        (self.steps, self.done) = (steps, done);
        (self.has_asked, self.is_given_up, self.stopped) = (false, false, Stopped::No);
        let begins = was_short && !self.is_short;
        if begins {
            // It has a strip from now on, whatever they did with the card.
            (self.unfolding, self.is_closed) = (Unfolding::new(self.steps.len(), now), false);
        }
        self.unfolding.end(self.is_through(), now);
        if has_news && !begins {
            self.unfolding.has_news(now);
        }
        if !self.is_closed {
            self.life = self.life(now).or(Some(Life::open(now)));
        }
        self.stay(now);
        self.says_after(did, now);
    }

    /// In a few words, what it is about.
    pub fn name(&mut self, title: &str) {
        title.clone_into(&mut self.title);
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn unfolding(&self) -> Unfolding {
        self.unfolding
    }

    pub fn label(&mut self, label: Label, now: Instant) {
        self.change(now, |plan| {
            // The same can be said once more after it came again.
            let stops = label == Label::Paused && plan.label != label;
            if stops && plan.is_short {
                // It has no place to say so, and comes again when somebody goes on with it.
                (plan.life, plan.is_given_up) = (None, true);
            } else if stops && plan.stopped == Stopped::No && !plan.is_through() {
                // Nothing thinks any more either, and that is told right after this.
                (plan.stopped, plan.thinks) = (Stopped::Yes, false);
            }
            plan.label = label;
        });
    }

    /// What the question that is there wants of them. `None`: there is none.
    pub fn asks(&mut self, wants: Option<Wants>, now: Instant) {
        self.change(now, |plan| plan.wants = wants);
    }

    /// Whether the model thinks about what they said in the conversation, while nothing acts:
    /// between two lines it is still at work.
    pub fn thinks(&mut self, thinks: bool, now: Instant) {
        self.change(now, |plan| plan.thinks = thinks);
    }

    /// Whether the next step waits for a word of the user. `is_asked_about`: that is about
    /// all of it, which they have to see.
    pub fn wait(&mut self, waits: bool, is_asked_about: bool, now: Instant) {
        self.change(now, |plan| plan.waits = waits);
        self.unfolding.ask(is_asked_about, self.steps.len(), now);
        if is_asked_about {
            self.was_asked_about = true;
            // They may have closed it when something else was on it.
            self.come_back(now);
        }
    }

    /// Something else goes on now, or nothing does.
    fn change(&mut self, now: Instant, change: impl FnOnce(&mut Plan)) {
        let (did, was_at_work, stopped) = (self.does(), self.is_at_work(), self.stopped);
        change(self);
        if self.stopped == Stopped::Yes && self.is_anything_at_work() {
            self.stopped = Stopped::Left;
        }
        self.says_after(did, now);
        if (self.is_at_work(), self.stopped) == (was_at_work, stopped) {
            return;
        }
        if !was_at_work {
            self.life = self.life(now);
        }
        self.stay(now);
    }

    /// The strip may say something else than when it `did` that. At rest it goes on with
    /// the step that it is at.
    fn says_after(&mut self, did: Does, now: Instant) {
        let said = |does: Does| if does == Does::Rests { Does::Works } else { does };
        if said(self.does()) != said(did) {
            self.says_since = now;
        }
    }

    /// Who wants something new has no use for one that is through. What they say
    /// may be what another one waits for.
    pub fn user_begins(&mut self) {
        self.has_asked = true;
        if self.is_through() {
            self.life = None;
        }
    }

    /// The user wants to see no more of all its steps. The strip of a long one stays.
    pub fn close(&mut self, now: Instant) {
        if self.is_short {
            (self.life, self.is_closed) = (None, true);
        } else {
            self.unfolding.unfold(false, now);
        }
    }

    /// They want to see less. While nothing is at work on it the strip goes, too: else
    /// nobody could be rid of it before its time.
    pub fn clear(&mut self, now: Instant) {
        if self.is_short || self.is_at_work() && self.unfolding.is_open(now) {
            self.close(now);
        } else if !self.is_at_work() {
            self.life = None;
        }
    }

    /// What is short stays away, as if they had closed it. A long one comes back when
    /// somebody goes on with it.
    pub fn give_up(&mut self) {
        (self.life, self.is_closed, self.is_given_up) = (None, self.is_short, true);
    }

    /// The user wants to see all of its steps after all.
    pub fn open(&mut self, now: Instant) {
        self.come_back(now);
        self.unfolding.unfold(true, now);
    }

    fn come_back(&mut self, now: Instant) {
        self.is_closed = false;
        self.life = self.life(now).or(Some(Life::open(now)));
        self.stay(now);
    }

    /// `None`: there is nothing to see of it.
    pub fn list(&self, now: Instant) -> Option<List<'_>> {
        let seen: Vec<(usize, &ToDo)> = self.seen().collect();
        // Of a long one those around the one that it is at.
        let at = seen.iter().take_while(|(n, _)| *n < self.done).count();
        let (places, more) = fold(seen.len(), MOST, |place| place.abs_diff(at));
        let steps = places.into_iter().map(|place| {
            let (n, step) = seen[place];
            let Piece { part, was } = self.piece(n, step);
            Step {
                place,
                says: &step.says,
                why: &step.why,
                part,
                was,
            }
        });
        Some(List {
            since: self.since,
            kind: if self.is_short { Kind::Short } else { Kind::Steps },
            steps: steps.collect(),
            more,
            changes: None,
            is_going_on: self.is_going_on(),
            life: self.life(now)?,
            closes: Touch::DismissPlan,
        })
    }

    /// How far that one is, and how far it was before.
    fn piece(&self, place: usize, step: &ToDo) -> Piece {
        let part = match step.part(place, self.done) {
            Part::Now if matches!(self.does(), Does::Asks | Does::Waits) => Part::Waits,
            part => part,
        };
        let was = self.before.map(|(done, until)| (step.part(place, done), until));
        Piece {
            part,
            was: was.filter(|(was, _)| *was != part && part != Part::Waits),
        }
    }

    /// `None`: there is nothing to see of it. What they add to something shorter than a
    /// list has none.
    pub fn strip(&self, words: &Texts, now: Instant) -> Option<Strip<'_>> {
        let life = self.life(now).filter(|_| !self.is_short)?;
        let undone = |place: usize| self.steps.get(place).and_then(|step| step.undone);
        let ending = self.ending.as_ref().map(|ending| {
            let only = match ending.steps[..] {
                [only] => Some(only),
                _ => None,
            };
            (ending, only, ending.until(only.and_then(undone)))
        });
        let ends = ending.as_ref().filter(|(.., until)| now < *until);
        // Since when it is as it is, for all but what one sees end.
        let opened = Some(self.unfolding.since(now)).filter(|_| !self.title.is_empty());
        let ended = ending.as_ref().map(|(.., until)| *until);
        let since = [Some(self.since), Some(self.says_since), opened, ended];
        let since = since.into_iter().flatten().filter(|since| *since <= now);
        let since = since.max().unwrap_or(now);
        let count = |at: usize| self.count(at, words);
        let here = self.steps.get(self.done);
        let strip = |says, sign, state, count| Strip {
            says,
            sign,
            state,
            is_crossed_off: false,
            since,
            count,
            pieces: self.seen().map(|(place, step)| self.piece(place, step)).collect(),
            changes: ends.map(|(.., until)| *until),
            life,
            is_from_right: is_from_right(self.seen().map(|(_, step)| &*step.says)),
        };
        let does = self.does();
        let state = match does {
            _ if self.is_through() => State::Done,
            Does::Works | Does::Rests => State::Works,
            Does::Asks | Does::Waits => State::Waits,
            Does::Stopped => State::Stopped,
        };
        if self.unfolding.is_open(now) && !self.title.is_empty() && !self.is_through() {
            let title = Cow::Borrowed(self.title.as_str());
            let sign = if state == State::Stopped {
                Sign::Pause
            } else {
                Sign::Dart
            };
            return Some(strip(title, sign, state, count(self.done)));
        }
        if let Some((ending, only, _)) = ends {
            let Some(only) = *only else {
                let done = ending.steps.iter().filter(|step| undone(**step).is_none()).count();
                let several = words.several(done as u64);
                let several = strip(several.into(), Sign::Check, State::Done, None);
                return Some(Strip {
                    since: ending.last,
                    ..several
                });
            };
            let step = self.steps.get(only)?;
            let why = if step.why.is_empty() {
                on_the_bar(step, words)
            } else {
                capital(&step.why).into()
            };
            let (says, sign, state) = match step.undone {
                None => (on_the_bar(step, words), Sign::Check, State::Done),
                Some(Part::Failed) => (why, Sign::Cross, State::Failed),
                Some(_) => (why, Sign::Dash, State::Works),
            };
            return Some(Strip {
                is_crossed_off: step.undone.is_none(),
                since: ending.since,
                ..strip(says, sign, state, count(only))
            });
        }
        Some(match (state, here) {
            (State::Done, _) | (_, None) => {
                let done = self.seen().filter(|(_, step)| step.undone.is_none()).count();
                let says = words.over(&self.seen().count().to_string(), &done.to_string());
                strip(says.into(), Sign::Check, State::Done, None)
            }
            (State::Waits, _) => {
                let is_for_a_yes = does == Does::Asks && self.wants == Some(Wants::Yes);
                let says = if is_for_a_yes { words.waits } else { words.asks };
                strip(says.into(), Sign::Dart, state, count(self.done))
            }
            (State::Stopped, _) => strip(words.stopped.into(), Sign::Pause, state, count(self.done)),
            (_, Some(step)) => strip(on_the_bar(step, words), Sign::Dart, state, count(self.done)),
        })
    }

    /// The step that it is at, while they do not see the card of what is short. A long one
    /// has its strip.
    pub fn small(&self, words: &Texts, now: Instant) -> Option<Small<'_>> {
        let is_seen = self.life(now).is_some();
        let step = self.steps.get(self.done);
        let step = step.filter(|_| self.is_short && !is_seen && self.is_at_work())?;
        Some(Small {
            says: plain(step),
            part: step.part(self.done, self.done),
            count: self.count(self.done, words),
            is_going_on: self.is_going_on(),
            opens: Touch::OpenPlan,
        })
    }

    /// The same in words: "7 of 17".
    fn count(&self, at: usize, words: &Texts) -> Option<String> {
        let (at, all) = self.place(at)?;
        Some(words.step(&all.to_string(), &at.to_string()))
    }

    /// The number of the step at that place, and that of the last one. Whoever counts
    /// them asks here and counts no lines: a card shows only some of a long one. `None`:
    /// it is one that was added on the way, which has no number, or all are over.
    fn place(&self, at: usize) -> Option<(usize, usize)> {
        let number = |place: usize| {
            let step = self.steps.get(place).filter(|step| !step.is_added)?;
            // One of a written procedure brings its own: 11 of "11.3".
            let own = numbered(&step.says).and_then(|(number, _)| number.split('.').next()?.parse().ok());
            own.or_else(|| Some(self.steps[..=place].iter().filter(|step| !step.is_added).count()))
        };
        let last = (0..self.steps.len()).rev().find_map(number)?;
        Some((number(at)?, last))
    }

    /// Whether the pointer is on all of it now.
    pub fn point(&mut self, is_on: bool, now: Instant) {
        if let Some(life) = &mut self.life {
            life.point(is_on, now);
        }
        self.unfolding.point(is_on, now);
    }

    /// Whether there is something to see of it on a strip. Else it is on a card.
    pub fn has_strip(&self, now: Instant) -> bool {
        !self.is_short && self.life(now).is_some()
    }

    fn life(&self, now: Instant) -> Option<Life> {
        self.life.filter(|life| !life.is_gone(now))
    }

    /// Those that one sees, and the place of each.
    fn seen(&self) -> impl Iterator<Item = (usize, &ToDo)> {
        let steps = self.steps.iter().enumerate();
        steps.filter(|(_, step)| step.is_added || !self.is_short)
    }

    fn is_through(&self) -> bool {
        self.seen().all(|(n, _)| n < self.done)
    }

    fn does(&self) -> Does {
        match self.label {
            _ if self.stopped != Stopped::No => Does::Stopped,
            Label::Asking if self.wants.is_some() => Does::Asks,
            _ if self.is_anything_at_work() => Does::Works,
            _ if self.waits && !self.is_short => Does::Waits,
            _ => Does::Rests,
        }
    }

    /// It can be something else than this.
    fn is_anything_at_work(&self) -> bool {
        !self.label.is_rest() || self.thinks
    }

    fn is_at_work(&self) -> bool {
        !self.is_through() && !self.is_given_up && matches!(self.does(), Does::Works | Does::Asks)
    }

    /// It does not wait for the user.
    fn is_going_on(&self) -> bool {
        self.is_at_work() && self.does() == Does::Works
    }

    /// From now on, for as long as it is of use.
    fn stay(&mut self, now: Instant) {
        let lasts = match self.does() {
            _ if self.is_through() => Some(DONE),
            Does::Works | Does::Asks => None,
            Does::Stopped if self.stopped == Stopped::Left => Some(COMES_AGAIN),
            Does::Waits | Does::Rests | Does::Stopped => Some(LEFT_OFF),
        };
        if let Some(life) = &mut self.life {
            life.stay(lasts, now);
        }
    }
}

impl ToDo {
    /// How far it is at that place, when so many are done.
    fn part(&self, place: usize, done: usize) -> Part {
        self.undone.unwrap_or_else(|| match place.cmp(&done) {
            Ordering::Less => Part::Done,
            Ordering::Equal => Part::Now,
            Ordering::Greater if self.is_added => Part::Added,
            Ordering::Greater => Part::ToCome,
        })
    }
}

/// What the bar says of it.
fn on_the_bar<'a>(step: &'a ToDo, words: &Texts) -> Cow<'a, str> {
    match &step.to {
        Some(who) => words.write_to(who).into(),
        None => plain(step).into(),
    }
}

/// Its words. The count says its number.
fn plain(step: &ToDo) -> &str {
    numbered(&step.says).map_or(&step.says, |(_, words)| words)
}

/// The first and the last words of a list. They stay the same however far it is, and tell it from
/// another one.
pub(crate) fn ends(steps: &[ToDo]) -> Option<[String; 2]> {
    Some([steps.first()?, steps.last()?].map(|step| step.says.clone()))
}

/// They asked for more, and what the agent is at is no list without that.
fn is_short(steps: &[ToDo]) -> bool {
    let added = steps.iter().filter(|step| step.is_added).count();
    added > 0 && steps.len() - added < LONG
}

/// Whether there is more to see on it than that it goes on: other steps than before, or one
/// is over whose turn has not come.
fn has_news(before: &[ToDo], steps: &[ToDo], done: usize) -> bool {
    let is_same = |(was, step): (&ToDo, &ToDo)| was.says == step.says;
    let is_over_now = |(was, step): (&ToDo, &ToDo)| was.undone.is_none() && step.undone.is_some();
    let both = || before.iter().zip(steps);
    before.len() != steps.len() || !both().all(is_same) || both().skip(done).any(is_over_now)
}

#[cfg(test)]
mod tests {
    use dardo_language::ENGLISH;

    use super::*;

    struct World {
        plan: Plan,
        start: Instant,
    }

    impl World {
        /// The agent begins with three parts.
        fn new() -> World {
            World::of(&["Find it", "Copy it", "Send it"])
        }

        fn of(parts: &[&str]) -> World {
            let start = Instant::now();
            let plan = Plan::new(steps(parts), 0, Label::Working, false, start);
            World { plan, start }
        }

        fn at(&self, seconds: f64) -> Instant {
            self.start + Duration::from_secs_f64(seconds)
        }

        fn done(&mut self, done: usize, seconds: f64) {
            assert!(self.plan.is_same(done));
            self.plan.go_on(self.plan.steps.clone(), done, self.at(seconds));
        }

        /// Where it asks there is a question, too.
        fn label(&mut self, label: Label, seconds: f64) {
            self.plan.label(label, self.at(seconds));
            let wants = (label == Label::Asking).then_some(Wants::Yes);
            self.plan.asks(wants, self.at(seconds));
        }

        fn thinks(&mut self, thinks: bool, seconds: f64) {
            self.plan.thinks(thinks, self.at(seconds));
        }

        /// As it is while it is there.
        fn list(&self) -> List<'_> {
            self.plan.list(self.start).expect("one sees it")
        }

        /// Its parts, and how far each is.
        fn parts(&self) -> Vec<(&str, Part)> {
            let list = self.list();
            list.steps.iter().map(|step| (step.says, step.part)).collect()
        }

        fn go_on(&mut self, parts: &[&str], done: usize, seconds: f64) {
            assert!(self.plan.is_same(done));
            self.plan.go_on(steps(parts), done, self.at(seconds));
        }

        /// How much of it one sees then, from 0 to 1.
        fn seen(&self, seconds: f64) -> f64 {
            let now = self.at(seconds);
            self.plan.list(now).map_or(0.0, |list| list.life.opacity(now))
        }
    }

    /// `+`: they asked for that one while the agent was at something else. `-`: nobody
    /// does it. `!`: it did not work. After ": " is why.
    fn steps(steps: &[&str]) -> Arc<[ToDo]> {
        let step = |step: &&str| {
            let words = step.trim_start_matches(['+', '-', '!']);
            let (says, why) = words.split_once(": ").unwrap_or((words, ""));
            ToDo {
                says: says.into(),
                is_added: step.starts_with('+'),
                undone: match step.chars().next() {
                    Some('-') => Some(Part::Skipped),
                    Some('!') => Some(Part::Failed),
                    _ => None,
                },
                why: why.into(),
                to: None,
            }
        };
        steps.iter().map(step).collect()
    }

    const LATER: f64 = 3600.0;

    #[test]
    fn it_is_there_for_as_long_as_the_agent_works() {
        let mut world = World::new();
        assert_eq!([0.0, 0.075, 0.15, LATER].map(|at| world.seen(at)), [0.0, 0.5, 1.0, 1.0]);
        for label in [Label::Thinking, Label::Asking, Label::Working] {
            world.label(label, 1.0);
            assert_eq!(world.seen(LATER), 1.0, "{label:?}");
        }
        world.done(1, 2.0);
        assert_eq!(
            [2.0, LATER].map(|at| world.seen(at)),
            [1.0, 1.0],
            "it does not come anew"
        );
    }

    #[test]
    fn its_parts_are_done_one_after_the_other() {
        use Part::{Done, Now, ToCome};
        let mut world = World::new();
        for (done, parts) in [
            (0, [Now, ToCome, ToCome]),
            (1, [Done, Now, ToCome]),
            (3, [Done, Done, Done]),
        ] {
            world.done(done, 1.0);
            let seen: Vec<Part> = world.list().steps.iter().map(|step| step.part).collect();
            assert_eq!(seen, parts);
        }
    }

    #[test]
    fn what_nobody_did_has_no_tick() {
        use Part::{Done, Failed, Now, Skipped, ToCome};
        let mut world = World::new();
        world.go_on(&["Find it", "!Copy it", "Send it", "-Book it", "Close it"], 2, 1.0);
        let seen: Vec<Part> = world.parts().into_iter().map(|(_, part)| part).collect();
        assert_eq!(seen, [Done, Failed, Now, Skipped, ToCome]);
        assert_ne!(
            Skipped.heard(&ENGLISH.spoken),
            Failed.heard(&ENGLISH.spoken),
            "who cannot see it hears which"
        );
    }

    /// The bar is there for whoever looks at the screen with them.
    #[test]
    fn it_says_to_whom_a_message_goes_and_only_the_list_says_the_message() {
        let words = &dardo_language::texts(None).list;
        let to_ada = |undone: Option<Part>, why: &str| -> Arc<[ToDo]> {
            let mut all = steps(&["Find it", "I am late, start without me", "Close it"]).to_vec();
            all[1] = ToDo {
                to: Some("Ada".into()),
                undone,
                why: why.into(),
                ..all[1].clone()
            };
            all.into()
        };
        for (undone, why, over) in [
            (None, "", "Write to Ada"),
            (Some(Part::Skipped), "", "Write to Ada"),
            (Some(Part::Failed), "she is not there", "She is not there"),
        ] {
            let mut world = World::of(&["Find it"]);
            world.plan = Plan::new(to_ada(None, ""), 1, Label::Working, false, world.start);
            let says = |world: &World, seconds: f64| {
                let strip = world.plan.strip(words, world.at(seconds));
                strip.map(|strip| strip.says.into_owned())
            };
            assert_eq!(says(&world, 3.0).as_deref(), Some("Write to Ada"), "at its turn");
            world.plan.go_on(to_ada(undone, why), 2, world.at(4.0));
            assert_eq!(says(&world, 4.1).as_deref(), Some(over), "{undone:?}");
            assert_eq!(says(&world, 7.0).as_deref(), Some("Close it"));
            assert_eq!(world.list().steps[1].says, "I am late, start without me");
        }
    }

    /// On the strip it says "7 of 17", whatever they add or leave out.
    #[test]
    fn each_step_keeps_its_number() {
        let at = |steps: &[&str], done: usize| {
            let mut world = World::of(steps);
            world.done(done, 1.0);
            let strip = world.plan.strip(&dardo_language::texts(None).list, world.at(4.0));
            strip.map(|strip| (strip.says.into_owned(), strip.count))
        };
        let shop = [
            "1. Lock up",
            "-2. Count the till",
            "+Water the plants",
            "3. Lights off",
            "+Call Ana",
        ];
        for (done, says, count) in [
            (0, "Lock up", Some("1 of 3")),
            (2, "Water the plants", None),
            (3, "Lights off", Some("3 of 3")),
        ] {
            assert_eq!(
                at(&shop, done),
                Some((says.into(), count.map(Into::into))),
                "{done} are over"
            );
        }
        // They want only that of it, and one of its steps has two of its own.
        let some = ["5. Lock up", "6.1 Lights off", "6.2 Close the door", "7. Go home"];
        assert_eq!(at(&some, 2), Some(("Close the door".into(), Some("6 of 7".into()))));
        let own = ["Find it", "+Ask Ana", "Copy it", "Send it"];
        assert_eq!(at(&own, 2), Some(("Copy it".into(), Some("2 of 3".into()))));
    }

    #[test]
    fn it_knows_how_far_each_part_was_before() {
        use Part::{Done, Now, ToCome};
        let mut world = World::new();
        let was = |world: &World| world.list().steps.iter().map(|step| step.was).collect::<Vec<_>>();
        assert_eq!(was(&world), [None; 3]);
        world.done(1, 10.0);
        world.done(1, 11.0);
        let since = |part, at| Some((part, world.at(at)));
        assert_eq!(was(&world), [since(Now, 10.0), since(ToCome, 10.0), None]);
        let since = [since(Now, 20.0), since(ToCome, 20.0)];
        world.done(3, 20.0);
        assert_eq!(was(&world), [None, since[0], since[1]]);
        world.done(2, 21.0);
        assert_eq!(was(&world)[2], Some((Done, world.at(21.0))), "that did not work");
    }

    #[test]
    fn it_goes_on_while_the_agent_acts() {
        let mut world = World::new();
        for (label, goes_on) in [
            (Label::Thinking, true),
            (Label::Asking, false),
            (Label::Working, true),
            (Label::Listening, false),
        ] {
            world.label(label, 1.0);
            assert_eq!(world.list().is_going_on, goes_on, "{label:?}");
        }
        world.label(Label::Working, 2.0);
        world.done(3, 3.0);
        assert!(!world.list().is_going_on, "all of it is done");
    }

    /// Between two of its replies nothing acts, and the label rests.
    #[test]
    fn it_goes_on_while_the_model_thinks() {
        let mut world = World::new();
        world.label(Label::Listening, 1.0);
        world.thinks(true, 1.0);
        for (label, goes_on) in [(Label::Asking, false), (Label::Listening, true)] {
            world.label(label, 2.0);
            assert_eq!(world.list().is_going_on, goes_on, "{label:?}");
            assert_eq!(world.seen(LATER), 1.0, "{label:?}: for as long as that takes");
        }
        world.thinks(false, 10.0);
        assert!(!world.list().is_going_on);
        assert_eq!(
            [70.0, 70.4, 70.8].map(|at| world.seen(at)),
            [1.0, 0.5, 0.0],
            "it has left off since then"
        );
    }

    #[test]
    fn a_new_one_goes_on_when_the_model_thinks_already() {
        let mut world = World::new();
        for (thinks, seen) in [(true, 1.0), (false, 0.0)] {
            world.plan = Plan::new(steps(&["Find it", "Send it"]), 0, Label::Listening, thinks, world.start);
            assert_eq!(world.list().is_going_on, thinks);
            assert_eq!(world.seen(LATER), seen, "it thinks: {thinks}");
        }
    }

    #[test]
    fn what_the_model_thinks_about_after_the_last_part_keeps_nothing_there() {
        let mut world = World::new();
        world.done(3, 20.0);
        world.thinks(true, 21.0);
        assert!(!world.list().is_going_on, "all of it is done");
        world.thinks(false, 22.0);
        assert_eq!([24.0, 24.4, 24.8].map(|at| world.seen(at)), [1.0, 0.5, 0.0]);
    }

    #[test]
    fn it_goes_a_while_after_the_last_part() {
        let mut world = World::new();
        world.done(2, 10.0);
        world.done(3, 20.0);
        // The agent says goodbye meanwhile.
        world.label(Label::Thinking, 21.0);
        world.label(Label::Listening, 22.0);
        assert_eq!([24.0, 24.4, 24.8].map(|at| world.seen(at)), [1.0, 0.5, 0.0]);
    }

    #[test]
    fn it_stays_longer_when_the_agent_leaves_off_before() {
        for label in [Label::Listening, Label::Paused] {
            let mut world = World::new();
            world.done(1, 5.0);
            world.label(label, 10.0);
            assert_eq!(
                [70.0, 70.4, 70.8].map(|at| world.seen(at)),
                [1.0, 0.5, 0.0],
                "{label:?}"
            );
        }
    }

    #[test]
    fn a_rest_between_two_steps_does_not_end_it() {
        let mut world = World::new();
        world.label(Label::Listening, 1.0);
        world.label(Label::Working, 1.5);
        assert_eq!(world.seen(LATER), 1.0);
        world.label(Label::Listening, 10.0);
        world.label(Label::Working, 70.4);
        assert_eq!(
            [70.4, 70.475, LATER].map(|at| world.seen(at)),
            [0.5, 1.0, 1.0],
            "it comes back from there"
        );
        world.label(Label::Listening, 80.0);
        world.label(Label::Working, 150.0);
        assert_eq!(world.seen(150.0), 0.0, "what is gone does not come by itself");
    }

    #[test]
    fn who_asks_for_something_else_sees_no_more_of_what_is_through() {
        let mut world = World::new();
        world.done(3, 1.0);
        world.plan.user_begins();
        assert_eq!(world.seen(1.5), 0.0, "at once");
        world.label(Label::Working, 2.0);
        assert_eq!(world.seen(2.5), 0.0);
    }

    #[test]
    fn what_they_say_may_be_what_it_waits_for() {
        let mut world = World::new();
        world.done(1, 1.0);
        world.label(Label::Listening, 2.0);
        world.plan.user_begins();
        assert_eq!(world.seen(30.0), 1.0);
        world.label(Label::Thinking, 30.0);
        assert_eq!(world.seen(LATER), 1.0);
    }

    /// They add something before any of it is done.
    #[test]
    fn it_does_not_come_anew_with_what_they_add() {
        let mut world = World::new();
        world.plan.user_begins();
        assert!(world.plan.is_same(0));
        world.plan.go_on(
            steps(&["Find it", "Copy it", "Send it", "Make it dark"]),
            0,
            world.at(5.0),
        );
        assert_eq!((world.seen(5.0), world.list().steps.len()), (1.0, 4));
    }

    #[test]
    fn it_is_back_when_the_agent_goes_on_with_it() {
        let mut world = World::new();
        world.label(Label::Listening, 1.0);
        world.label(Label::Working, 70.0);
        world.done(1, 71.0);
        assert_eq!([71.0, 71.15, LATER].map(|at| world.seen(at)), [0.0, 1.0, 1.0]);
        world.label(Label::Listening, 80.0);
        world.plan.go_on(steps(&["Find it", "Ask for it"]), 1, world.at(150.0));
        assert_eq!(
            [150.15, 210.0].map(|at| world.seen(at)),
            [1.0, 1.0],
            "it was gone, and has other parts"
        );
        assert_eq!(world.seen(210.8), 0.0, "nobody works on it");
    }

    #[test]
    fn a_list_with_nothing_done_is_another_one() {
        let mut world = World::new();
        assert!(world.plan.is_same(0), "the agent thinks again about its parts");
        world.done(1, 1.0);
        assert!(!world.plan.is_same(0) && world.plan.is_same(1));
        let away: [fn(&mut World); 2] = [
            |world| world.plan.close(world.at(1.0)),
            |world| {
                world.label(Label::Listening, 1.0);
                world.plan.clear(world.at(2.0));
            },
        ];
        for put_away in away {
            let mut world = World::new();
            put_away(&mut world);
            assert!(world.plan.is_same(0), "the agent thinks again about it");
            world.plan.user_begins();
            assert!(!world.plan.is_same(0), "they asked for it once more");
            assert!(world.plan.is_same(1), "they said go on");
        }
    }

    #[test]
    fn who_has_closed_what_is_short_does_not_see_it_again() {
        let mut world = World::of(&["Write to Ana", "+Book the court"]);
        world.plan.close(world.at(0.5));
        for at in 1..=2 {
            world.done(at, at as f64);
            assert_eq!(world.seen(at as f64 + 0.5), 0.0);
        }
        world.label(Label::Listening, 4.0);
        world.label(Label::Working, 5.0);
        assert_eq!(world.seen(5.5), 0.0);
    }

    #[test]
    fn who_wants_to_see_it_again_does() {
        let mut world = World::of(&["Write to Ana", "+Book the court", "Close the page"]);
        world.plan.close(world.at(0.5));
        let small = |world: &World, at: f64| {
            let small = world.plan.small(&dardo_language::texts(None).list, world.at(at));
            small.map(|small| (small.says.to_owned(), small.count.unwrap()))
        };
        assert_eq!(small(&world, 1.5), Some(("Write to Ana".into(), "1 of 2".into())));
        world.plan.open(world.at(2.0));
        assert_eq!([2.0, 2.15, LATER].map(|at| world.seen(at)), [0.0, 1.0, 1.0]);
        assert_eq!(small(&world, 2.5), None, "they see all of it");
        world.done(2, 10.0);
        assert_eq!([14.0, 14.8].map(|at| world.seen(at)), [1.0, 0.0]);
        assert_eq!(small(&world, 15.0), None, "all that they asked for is done");
    }

    /// How much of the list of all steps is out then, and how much one sees of the strip.
    fn out(world: &World, seconds: f64) -> (f64, f64) {
        (world.plan.unfolding().share(world.at(seconds)), world.seen(seconds))
    }

    #[test]
    fn of_a_long_one_the_strip_stays_when_they_fold_the_list() {
        let mut world = World::new();
        assert_eq!(out(&world, 1.0), (1.0, 1.0), "it begins open");
        world.plan.close(world.at(1.0));
        assert_eq!(out(&world, 1.5), (0.0, 1.0));
        let words = &dardo_language::texts(None).list;
        assert_eq!(world.plan.small(words, world.at(1.5)), None, "the strip says it");
        world.done(1, 2.0);
        assert_eq!(out(&world, LATER), (0.0, 1.0));
        world.plan.open(world.at(LATER));
        assert_eq!(out(&world, LATER + 1000.0), (1.0, 1.0), "until they fold it");
    }

    #[test]
    fn who_clears_it_is_rid_of_the_strip_too_when_nothing_is_at_work_on_it() {
        let mut world = World::new();
        world.plan.clear(world.at(1.0));
        assert_eq!(out(&world, 1.5), (0.0, 1.0), "it is at work");
        let rests: [fn(&mut World); 4] = [
            |world| world.label(Label::Listening, 5.0),
            |world| world.label(Label::Paused, 5.0),
            |world| {
                world.plan.wait(true, false, world.at(5.0));
                world.label(Label::Listening, 5.0);
            },
            |world| world.done(3, 5.0),
        ];
        for (n, rest) in rests.iter().enumerate() {
            let mut world = World::new();
            rest(&mut world);
            assert_eq!(world.seen(6.0), 1.0, "{n}");
            world.plan.clear(world.at(6.0));
            world.label(Label::Working, 6.5);
            assert_eq!(world.seen(7.0), 0.0, "{n}: it does not come by itself");
            world.go_on(&["Find it", "Copy it", "Send it", "Lock up"], 1, 8.0);
            assert_eq!(world.seen(8.5), 1.0, "{n}: the agent goes on with it");
        }
    }

    /// They pressed Esc for something else.
    #[test]
    fn what_folded_by_itself_is_not_folded_by_them() {
        let mut world = World::new();
        world.plan.clear(world.at(5.0));
        world.go_on(&["Find it", "Copy it", "Send it", "+Call Ana"], 0, 6.0);
        assert_eq!(out(&world, 6.24), (1.0, 1.0));
    }

    #[test]
    fn what_did_not_work_comes_back_only_when_it_is_long() {
        for (parts, seen) in [
            (&["Find it", "Copy it", "Send it"][..], 1.0),
            (&["Write to Ana", "+Book the court"], 0.0),
        ] {
            let mut world = World::of(parts);
            world.plan.give_up();
            world.label(Label::Listening, 1.0);
            world.label(Label::Working, 2.0);
            assert_eq!(world.seen(2.5), 0.0, "nobody goes on with it");
            world.done(1, 3.0);
            assert_eq!(world.seen(3.5), seen, "{parts:?}");
        }
    }

    #[test]
    fn the_list_comes_out_when_there_is_more_to_see_than_that_it_goes_on() {
        for (what, parts, done, is_out) in [
            ("one is done", &["Find it", "Copy it", "Send it"][..], 1, false),
            (
                "nobody does it at its turn",
                &["-Find it", "Copy it", "Send it"],
                1,
                false,
            ),
            ("nor before that", &["Find it", "Copy it", "-Send it"], 0, true),
            ("one came", &["Find it", "Copy it", "Send it", "+Call Ana"], 0, true),
            ("one went", &["Find it", "Send it"], 0, true),
            ("one has other words", &["Find it", "Copy it twice", "Send it"], 0, true),
            (
                "one came, and all is over",
                &["Find it", "Copy it", "Send it", "+Call Ana"],
                4,
                false,
            ),
        ] {
            let mut world = World::new();
            world.go_on(parts, done, 60.0);
            let share = if is_out { 1.0 } else { 0.0 };
            assert_eq!(out(&world, 60.24), (share, 1.0), "{what}");
        }
        // There is more to do after all.
        let mut world = World::new();
        world.done(3, 60.0);
        world.go_on(&["Find it", "Copy it", "Send it", "+Call Ana"], 3, 61.0);
        assert_eq!(out(&world, 61.24), (1.0, 1.0));
    }

    #[test]
    fn a_short_one_that_becomes_long_begins_like_every_long_one() {
        let mut world = World::of(&["Write to Ana", "+Book the court"]);
        world.plan.close(world.at(0.5));
        world.go_on(&["Write to Ana", "Open the club", "Take the court", "Pay it"], 1, 100.0);
        assert_eq!(out(&world, 100.24), (1.0, 1.0), "whatever they did with its card");
        // Four steps take 1.98 seconds to read.
        assert_eq!(out(&world, 101.97), (1.0, 1.0));
        assert_eq!(out(&world, 102.2), (0.0, 1.0));
    }

    #[test]
    fn of_a_long_one_they_see_all_and_of_a_very_long_one_what_is_around_its_step() {
        let all: Vec<String> = (1..=30).map(|number| format!("Step {number}")).collect();
        let all: Vec<&str> = all.iter().map(String::as_str).collect();
        let mut world = World::of(&all);
        for (done, first, last) in [
            (0, "Step 1", "Step 24"),
            (15, "Step 4", "Step 27"),
            (30, "Step 7", "Step 30"),
        ] {
            world.done(done, 1.0);
            let list = world.list();
            let says: Vec<&str> = list.says().collect();
            assert_eq!(
                (says.len(), says[0], says[23], list.more),
                (24, first, last, 6),
                "{done} are done"
            );
        }
        let mut world = World::of(&all[..17]);
        world.done(6, 2.0);
        assert_eq!((world.list().steps.len(), world.list().more), (17, 0));
        let strip = world.plan.strip(&dardo_language::texts(None).list, world.at(3.0));
        let strip = strip.map(|strip| (strip.says, strip.count.unwrap(), strip.pieces.len()));
        assert_eq!(strip, Some(("Step 7".into(), "7 of 17".into(), 17)));
    }

    /// What the strip says then, with which sign, and how all of it is.
    fn strip(world: &World, seconds: f64) -> (String, Sign, State) {
        let words = &dardo_language::texts(None).list;
        let strip = world.plan.strip(words, world.at(seconds)).expect("one sees it");
        (strip.says.into_owned(), strip.sign, strip.state)
    }

    #[test]
    fn the_strip_shows_what_became_of_a_step_and_then_the_next_one() {
        let says = |says: &str, sign, state| (says.to_owned(), sign, state);
        let mut steps = ["1. Lock up", "2. Dim the lights", "3. Call Ana", "4. Go home"];
        let mut world = World::of(&steps);
        assert_eq!(strip(&world, 0.5), says("Lock up", Sign::Dart, State::Works));
        world.done(1, 1.0);
        assert_eq!(strip(&world, 1.6), says("Lock up", Sign::Check, State::Done));
        assert_eq!(strip(&world, 1.8), says("Dim the lights", Sign::Dart, State::Works));
        steps[1] = "-2. Dim the lights: it is dark";
        world.go_on(&steps, 2, 2.0);
        assert_eq!(strip(&world, 3.6), says("It is dark", Sign::Dash, State::Works));
        steps[2] = "!3. Call Ana: nobody answers";
        world.go_on(&steps, 3, 4.0);
        assert_eq!(strip(&world, 6.0), says("Nobody answers", Sign::Cross, State::Failed));
        assert_eq!(strip(&world, 6.2), says("Go home", Sign::Dart, State::Works));
        world.done(4, 7.0);
        assert_eq!(strip(&world, 7.6), says("Go home", Sign::Check, State::Done));
        let over = says("Finished: 2 of 4 done", Sign::Check, State::Done);
        assert_eq!(strip(&world, 7.8), over);
    }

    #[test]
    fn the_strip_does_not_tell_again_what_they_left_out_before_its_turn() {
        let mut world = World::of(&["Lock up", "-Dim the lights: you said so", "Go home"]);
        world.done(2, 1.0);
        assert_eq!([1.6, 1.8].map(|at| strip(&world, at).0), ["Lock up", "Go home"]);
    }

    #[test]
    fn steps_that_end_right_after_each_other_are_counted_on_the_strip() {
        let mut world = World::of(&["Lock up", "Lights off", "Call Ana", "Go home"]);
        for (done, at) in [(1, 1.0), (2, 1.4), (3, 1.8)] {
            world.done(done, at);
        }
        assert_eq!(strip(&world, 2.4), ("3 done".into(), Sign::Check, State::Done));
        assert_eq!(strip(&world, 2.6), ("Go home".into(), Sign::Dart, State::Works));
    }

    /// The first one that fits.
    #[test]
    fn the_strip_and_its_list_are_read_from_the_same_end() {
        let arabic = ["افتح الباب", "أغلق النافذة", "Open Mail"];
        let english = ["Open the door", "Close the window", "افتح البريد"];
        for (steps, is_from_right) in [(arabic, true), (english, false)] {
            let world = World::of(&steps);
            let words = &dardo_language::texts(None).list;
            let strip = world.plan.strip(words, world.start).expect("one sees it");
            let list = world.plan.list(world.start).expect("one sees it");
            assert_eq!(
                [strip.is_from_right, list.is_from_right()],
                [is_from_right; 2],
                "{steps:?}"
            );
        }
    }

    #[test]
    fn what_the_strip_says_line_by_line() {
        use Sign::{Check, Cross, Dart, Dash, Pause};
        use State::{Done, Failed, Stopped, Waits, Works};
        type Happens = fn(&mut World);
        // What happens after ten seconds, when somebody looks, and what they see then.
        type Case<'a> = (&'a str, Happens, f64, (&'a str, Sign, State, Option<&'a str>));
        const SECOND: Option<&str> = Some("2 of 5");
        let cases: [Case; 20] = [
            (
                "the list is out",
                |world| world.plan.open(world.at(10.0)),
                10.0,
                ("Closing the shop", Dart, Works, SECOND),
            ),
            (
                "and it waits for a yes",
                |world| {
                    world.plan.open(world.at(10.0));
                    world.label(Label::Asking, 10.0);
                },
                11.0,
                ("Closing the shop", Dart, Waits, SECOND),
            ),
            (
                "and all is over",
                |world| {
                    world.plan.open(world.at(10.0));
                    world.done(5, 10.0);
                },
                11.0,
                ("Finished: 5 of 5 done", Check, Done, None),
            ),
            (
                "a step was done",
                |world| world.done(2, 10.0),
                10.69,
                ("Copy it", Check, Done, SECOND),
            ),
            (
                "that was a while ago",
                |world| world.done(2, 10.0),
                10.7,
                ("Send it", Dart, Works, Some("3 of 5")),
            ),
            (
                "one was skipped",
                |world| world.second("-Copy it: it is there", 10.0),
                11.69,
                ("It is there", Dash, Works, SECOND),
            ),
            (
                "and nobody said why",
                |world| world.second("-Copy it", 10.0),
                11.69,
                ("Copy it", Dash, Works, SECOND),
            ),
            (
                "that was a while ago, too",
                |world| world.second("-Copy it: it is there", 10.0),
                11.7,
                ("Send it", Dart, Works, Some("3 of 5")),
            ),
            (
                "one failed",
                |world| world.second("!Copy it: the page is gone", 10.0),
                12.09,
                ("The page is gone", Cross, Failed, SECOND),
            ),
            (
                "and nobody said why it did",
                |world| world.second("!Copy it", 10.0),
                12.09,
                ("Copy it", Cross, Failed, SECOND),
            ),
            (
                "one failed a while ago",
                |world| world.second("!Copy it", 10.0),
                12.1,
                ("Send it", Dart, Works, Some("3 of 5")),
            ),
            (
                "several were done one after the other",
                |world| {
                    world.done(2, 10.0);
                    world.done(3, 10.6);
                },
                11.29,
                ("2 done", Check, Done, None),
            ),
            (
                "all are over",
                |world| world.done(5, 10.0),
                10.7,
                ("Finished: 5 of 5 done", Check, Done, None),
            ),
            (
                "a line waits for their yes",
                |world| world.label(Label::Asking, 10.0),
                11.0,
                ("Waits for your yes", Dart, Waits, SECOND),
            ),
            (
                "they stopped it",
                |world| world.label(Label::Paused, 10.0),
                11.0,
                ("Stopped: say “go on”", Pause, Stopped, SECOND),
            ),
            (
                "they stopped it, and it asks for something else",
                |world| {
                    world.label(Label::Paused, 10.0);
                    world.label(Label::Asking, 11.0);
                },
                12.0,
                ("Stopped: say “go on”", Pause, Stopped, SECOND),
            ),
            (
                "it waits for an answer",
                |world| {
                    world.plan.wait(true, false, world.at(10.0));
                    world.label(Label::Listening, 10.0);
                },
                11.0,
                ("Waits for your answer", Dart, Waits, SECOND),
            ),
            (
                "it waits for one, and something thinks",
                |world| {
                    world.plan.wait(true, false, world.at(10.0));
                    world.label(Label::Listening, 10.0);
                    world.plan.thinks(true, world.at(10.0));
                },
                11.0,
                ("Copy it", Dart, Works, SECOND),
            ),
            (
                "nothing acts",
                |world| world.label(Label::Listening, 10.0),
                69.0,
                ("Copy it", Dart, Works, SECOND),
            ),
            ("it is at work", |_| {}, 11.0, ("Copy it", Dart, Works, SECOND)),
        ];
        let words = &dardo_language::texts(None).list;
        for (what, happens, at, expected) in cases {
            let mut world = World::of(&FIVE);
            world.plan.name("Closing the shop");
            world.done(1, 1.0);
            happens(&mut world);
            let strip = world.plan.strip(words, world.at(at)).expect("one sees it");
            let seen = (&*strip.says, strip.sign, strip.state, strip.count.as_deref());
            assert_eq!(seen, expected, "{what}");
        }
    }

    const FIVE: [&str; 5] = ["Find it", "Copy it", "Send it", "Lock up", "Go home"];

    impl World {
        /// The second of five is over, and this is what became of it.
        fn second(&mut self, step: &str, seconds: f64) {
            let mut steps = FIVE;
            steps[1] = step;
            self.go_on(&steps, 2, seconds);
        }
    }

    #[test]
    fn a_step_that_waits_for_an_answer_looks_as_one_that_waits_for_a_yes() {
        let mut world = World::new();
        world.plan.wait(true, false, world.at(1.0));
        assert_eq!(world.parts()[0].1, Part::Now, "it is still at work");
        world.label(Label::Listening, 1.0);
        assert_eq!(world.parts()[0].1, Part::Waits);
        assert!(!world.list().is_going_on);
        assert_eq!([61.0, 61.8].map(|at| world.seen(at)), [1.0, 0.0]);
        // What is short is as it was.
        let mut world = World::of(&["+Book the court", "Write to Ana"]);
        world.plan.wait(true, false, world.at(1.0));
        world.label(Label::Listening, 1.0);
        assert_eq!(world.parts(), [("Book the court", Part::Now)]);
    }

    /// There the label rests, and only the thinking says that it goes on.
    #[test]
    fn between_two_lines_of_a_conversation_it_is_at_work() {
        let words = &dardo_language::texts(None).list;
        for parts in [
            &["Find it", "Copy it", "Send it"][..],
            &["Write to Ana", "+Book the court"],
        ] {
            let mut world = World::of(parts);
            for (label, thinks, at) in [
                (Label::Listening, true, 2.0),
                (Label::Working, false, 3.0),
                (Label::Listening, true, 4.0),
                (Label::Working, false, 5.0),
            ] {
                world.label(label, at);
                world.plan.thinks(thinks, world.at(at));
                assert!(world.list().is_going_on, "{parts:?}: its circle turns");
                assert_eq!(world.seen(LATER), 1.0, "{parts:?}");
                if let Some(strip) = world.plan.strip(words, world.at(at + 0.5)) {
                    let seen = (&*strip.says, strip.state, strip.since);
                    assert_eq!(seen, ("Find it", State::Works, world.start), "all the time");
                }
            }
            world.label(Label::Listening, 6.0);
            assert!(!world.list().is_going_on);
            assert_eq!([66.0, 66.8].map(|at| world.seen(at)), [1.0, 0.0], "{parts:?}");
        }
    }

    /// The messages of one step are a list of their own. The one from before is there again in the
    /// moment in which the last of them is out.
    #[test]
    fn nothing_of_the_list_from_before_ends_when_that_comes_back() {
        const MESSAGES: [&str; 5] = ["Nora: a", "Theo: b", "Ada: c", "Grace: d", "Ana: e"];
        let shop = [
            "Lock up",
            "Write to all",
            "Call Zoe",
            "Water",
            "Pay the rent",
            "Go home",
        ];
        for before in [&shop[..4], &shop[..]] {
            let mut world = World::of(&MESSAGES);
            world.done(4, 1.0);
            world.done(5, 10.0);
            world.go_on(before, 1, 10.0);
            assert_eq!(
                strip(&world, 10.1),
                ("Write to all".into(), Sign::Dart, State::Works),
                "{before:?}"
            );
            world.done(2, 20.0);
            assert_eq!(strip(&world, 20.1), ("Write to all".into(), Sign::Check, State::Done));
        }
    }

    #[test]
    fn what_is_short_goes_when_they_stop_it_until_somebody_goes_on_with_it() {
        let steps = ["+Book the court", "Write to Ana"];
        let mut world = World::of(&steps);
        world.label(Label::Paused, 1.0);
        world.label(Label::Working, 2.0);
        assert_eq!(world.seen(2.5), 0.0);
        let words = &dardo_language::texts(None).list;
        let small = |world: &World, seconds: f64| world.plan.small(words, world.at(seconds)).is_some();
        assert!(!small(&world, 2.5), "what is at work now is something else");
        world.go_on(&steps, 1, 3.0);
        assert_eq!(world.seen(4.0), 1.0);
    }

    #[test]
    fn what_they_have_stopped_says_so_until_it_comes_again() {
        let stopped = || ("Stopped: say “go on”".to_owned(), Sign::Pause, State::Stopped);
        let mut world = World::new();
        world.label(Label::Paused, 1.0);
        assert_eq!(strip(&world, 61.0), stopped());
        // They ask for something else.
        for (label, at) in [
            (Label::Working, 50.0),
            (Label::Asking, 52.0),
            (Label::Listening, 54.0),
            (Label::Working, 56.0),
        ] {
            world.label(label, at);
            assert_eq!(strip(&world, at + 1.0), stopped(), "{label:?}");
            assert!(!world.list().is_going_on, "{label:?}");
        }
        assert_eq!(
            [60.0, 60.4, 60.8].map(|at| world.seen(at)),
            [1.0, 0.5, 0.0],
            "ten seconds after that began"
        );
        world.done(1, 70.0);
        assert_eq!(strip(&world, 70.5), ("Find it".into(), Sign::Check, State::Done));

        let mut world = World::new();
        world.label(Label::Paused, 1.0);
        world.done(1, 5.0);
        assert_eq!(strip(&world, 5.5), ("Find it".into(), Sign::Check, State::Done));
        let next = ("Copy it".to_owned(), Sign::Dart, State::Works);
        assert_eq!(strip(&world, 6.0), next, "it goes on");
        world.label(Label::Paused, 7.0);
        assert_eq!(strip(&world, 7.5), next, "that is said once more, and is no news");
        world.label(Label::Working, 8.0);
        assert_eq!(world.seen(LATER), 1.0);
        world.label(Label::Paused, 9.0);
        assert_eq!(strip(&world, 9.5), stopped());
    }

    #[test]
    fn who_stops_it_while_it_thinks_has_as_long_to_say_go_on() {
        let mut world = World::new();
        world.label(Label::Listening, 1.0);
        world.plan.thinks(true, world.at(1.0));
        world.label(Label::Paused, 5.0);
        world.plan.thinks(false, world.at(5.0));
        assert_eq!([65.0, 65.8].map(|at| world.seen(at)), [1.0, 0.0]);
        world.label(Label::Paused, 5.0);
        world.plan.thinks(true, world.at(20.0));
        assert_eq!(
            [30.0, 30.8].map(|at| world.seen(at)),
            [1.0, 0.0],
            "that is something else"
        );
    }

    #[test]
    fn over_the_whole_list_the_strip_is_its_title() {
        let mut world = World::new();
        assert_eq!(strip(&world, 1.0).0, "Find it", "nobody has said what it is about");
        world.plan.name("Closing the shop");
        assert_eq!(
            strip(&world, 1.0),
            ("Closing the shop".into(), Sign::Dart, State::Works)
        );
        assert_eq!(strip(&world, 1.86).0, "Find it", "it folds by itself");
        world.plan.open(world.at(3.0));
        assert_eq!(strip(&world, LATER).0, "Closing the shop");
        world.plan.close(world.at(LATER));
        assert_eq!(strip(&world, LATER).0, "Find it");
        let words = &dardo_language::texts(None).list;
        let since = |at: f64| world.plan.strip(words, world.at(at)).unwrap().since;
        assert_eq!([LATER, LATER + 9.0].map(since), [world.at(LATER); 2]);
    }

    #[test]
    fn what_they_add_to_something_shorter_has_no_strip() {
        let world = World::of(&["Write to Ana", "+Book the court"]);
        let words = &dardo_language::texts(None).list;
        assert_eq!(world.plan.strip(words, world.at(1.0)), None);
    }

    #[test]
    fn it_waits_for_the_pointer() {
        let mut world = World::new();
        world.plan.point(true, world.at(1.0));
        world.done(3, 2.0);
        assert_eq!(world.seen(LATER), 1.0);
        world.plan.point(false, world.at(LATER));
        assert_eq!([3.0, 3.8].map(|at| world.seen(LATER + at)), [1.0, 0.0]);
    }

    #[test]
    fn what_they_add_to_a_list_waits_on_it() {
        use Part::{Added, Done, Now, ToCome};
        let mut world = World::new();
        world.done(1, 1.0);
        world.go_on(&["Find it", "Copy it", "Send it", "+Book the court"], 1, 2.0);
        assert!(!world.list().is_short());
        let court = "Book the court";
        assert_eq!(
            world.parts(),
            [("Find it", Done), ("Copy it", Now), ("Send it", ToCome), (court, Added)]
        );
        world.done(3, 3.0);
        assert_eq!(world.parts()[3], (court, Now), "it is its turn");
        assert_eq!(world.list().steps[3].was, Some((Added, world.at(3.0))));
    }

    #[test]
    fn what_they_add_to_something_shorter_is_all_one_sees() {
        use Part::{Added, Done, Now};
        let mut world = World::of(&["Write to Ana", "+Book the court"]);
        let (court, bill) = ("Book the court", "Find the invoice");
        assert!(world.list().is_short());
        assert_eq!(world.parts(), [(court, Added)]);
        world.go_on(&["Write to Ana", "+Book the court", "+Find the invoice"], 0, 1.0);
        assert_eq!(world.parts(), [(court, Added), (bill, Added)]);
        world.done(1, 2.0);
        assert_eq!(world.parts(), [(court, Now), (bill, Added)]);
        world.done(2, 3.0);
        assert_eq!(
            (world.parts(), world.seen(LATER)),
            (vec![(court, Done), (bill, Now)], 1.0)
        );
        world.done(3, 10.0);
        assert_eq!([14.0, 14.8].map(|at| world.seen(at)), [1.0, 0.0]);
    }

    /// The agent goes on with something that nobody sees on it.
    #[test]
    fn it_goes_once_all_that_one_sees_of_it_is_done() {
        let mut world = World::of(&["Write to Ana", "+Book the court"]);
        world.go_on(&["Write to Ana", "+Book the court", "Close the page"], 2, 10.0);
        assert_eq!(world.parts(), [("Book the court", Part::Done)]);
        assert_eq!([14.0, 14.8].map(|at| world.seen(at)), [1.0, 0.0]);
    }

    #[test]
    fn a_list_of_the_agent_is_never_short() {
        // It wrote down two parts by itself, and they saw them.
        let mut world = World::of(&["Open the cards", "Pay it"]);
        world.go_on(&["Open the cards", "Pay it", "+Make it dark"], 0, 1.0);
        assert_eq!((world.list().is_short(), world.parts().len()), (false, 3));
        // What they added turns out to be long.
        let mut world = World::of(&["Write to Ana", "+Book the court"]);
        world.go_on(&["Write to Ana", "Open the club", "Take the court", "Pay it"], 1, 1.0);
        assert_eq!((world.list().is_short(), world.parts().len()), (false, 4));
    }
}

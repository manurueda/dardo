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
use crate::list::{DONE, Kind, List, Part, Sign, Step, fold};
use crate::small::Small;
use crate::strip::{Ending, Piece, State, Strip, capital, unfolded};
use crate::touch::Touch;

/// How long it stays when the agent leaves off before all of it is done: it
/// waits for a word of the user. The brain takes away what nobody goes on with.
const LEFT_OFF: Duration = Duration::from_secs(60);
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
    /// Whether they see all of it under the strip, and since when.
    is_open: (bool, Instant),
    /// What the agent does now, and since when.
    label: Label,
    labelled: Instant,
    /// The user has said something since it was shown.
    has_asked: bool,
    /// `None`: there is nothing to see of it.
    life: Option<Life>,
    /// By the user, who does not want to see it again.
    is_closed: bool,
    /// Something of it did not work, and nobody goes on with it.
    is_given_up: bool,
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
}

impl Plan {
    pub fn new(steps: Arc<[ToDo]>, done: usize, label: Label, now: Instant) -> Plan {
        let mut plan = Plan {
            title: String::new(),
            is_short: is_short(&steps),
            steps,
            done,
            since: now,
            before: None,
            ending: None,
            is_open: (false, now),
            label,
            labelled: now,
            has_asked: false,
            life: Some(Life::open(now)),
            is_closed: false,
            is_given_up: false,
        };
        plan.stay(now);
        plan
    }

    /// Whether it is still this list when so many are done. A new one begins
    /// with none, and can be what they add to one that is there.
    pub fn is_same(&self, done: usize) -> bool {
        done > 0 || (self.done == 0 && (!self.has_asked || self.life.is_some()))
    }

    /// The agent goes on with it, and it is there again.
    pub fn go_on(&mut self, steps: Arc<[ToDo]>, done: usize, now: Instant) {
        if done != self.done {
            self.before = Some((self.done, now));
        }
        let ended = |place: &usize| self.steps.get(*place).is_none_or(|step| step.undone.is_none());
        let ended: Vec<usize> = (self.done..done).filter(ended).collect();
        if !ended.is_empty() {
            let is_done = |place: usize| steps.get(place).is_some_and(|step| step.undone.is_none());
            self.ending = Some(Ending::go_on(self.ending.take(), ended, is_done, now));
        }
        // What one has seen of a list stays.
        self.is_short &= is_short(&steps);
        (self.steps, self.done) = (steps, done);
        (self.has_asked, self.is_given_up) = (false, false);
        if !self.is_closed {
            self.life = self.life(now).or(Some(Life::open(now)));
        }
        self.stay(now);
    }

    /// In a few words, what it is about.
    pub fn name(&mut self, title: &str) {
        title.clone_into(&mut self.title);
    }

    /// Whether they see all of it under the strip.
    pub fn unfold(&mut self, is_open: bool, now: Instant) {
        if self.is_open.0 != is_open {
            self.is_open = (is_open, now);
        }
    }

    /// How much of that is out, from 0 to 1.
    pub fn unfolded(&self, now: Instant) -> f64 {
        let (is_open, since) = self.is_open;
        unfolded(is_open, since, now)
    }

    pub fn label(&mut self, label: Label, now: Instant) {
        let was_at_work = self.is_at_work();
        if self.label != label {
            self.labelled = now;
        }
        self.label = label;
        if self.is_at_work() == was_at_work {
            return;
        }
        if !was_at_work {
            self.life = self.life(now);
        }
        self.stay(now);
    }

    /// Who wants something new has no use for one that is through. What they say
    /// may be what another one waits for.
    pub fn user_begins(&mut self) {
        self.has_asked = true;
        if self.is_through() {
            self.life = None;
        }
    }

    pub fn close(&mut self) {
        (self.life, self.is_closed) = (None, true);
    }

    pub fn give_up(&mut self) {
        self.close();
        self.is_given_up = true;
    }

    /// The user wants to see it after all.
    pub fn open(&mut self, now: Instant) {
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
            Part::Now if self.label == Label::Asking => Part::Waits,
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
        let (is_open, opened) = self.is_open;
        let ends = ending.as_ref().filter(|(.., until)| now < *until);
        // Since when it is as it is, for all but what one sees end.
        let since = [Some(self.since), Some(self.labelled), Some(opened)];
        let since = since.into_iter().chain([ending.as_ref().map(|(.., until)| *until)]);
        let since = since.flatten().filter(|since| *since <= now).max().unwrap_or(now);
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
        };
        let state = match self.label {
            _ if self.is_through() => State::Done,
            Label::Asking => State::Waits,
            label if label.is_rest() => State::Stopped,
            _ => State::Works,
        };
        if is_open && !self.title.is_empty() && !self.is_through() {
            let title = Cow::Borrowed(self.title.as_str());
            return Some(strip(title, None, state, count(self.done)));
        }
        if let Some((ending, only, _)) = ends {
            let Some(only) = *only else {
                let done = ending.steps.iter().filter(|step| undone(**step).is_none()).count();
                let several = words.several(done as u64);
                let several = strip(several.into(), Some(Sign::Check), State::Done, None);
                return Some(Strip {
                    since: ending.last,
                    ..several
                });
            };
            let step = &self.steps[only];
            let why = if step.why.is_empty() {
                Cow::Borrowed(plain(step))
            } else {
                capital(&step.why).into()
            };
            let (says, sign, state) = match step.undone {
                None => (Cow::Borrowed(plain(step)), Sign::Check, State::Done),
                Some(Part::Failed) => (why, Sign::Cross, State::Failed),
                Some(_) => (why, Sign::Dash, State::Works),
            };
            return Some(Strip {
                is_crossed_off: step.undone.is_none(),
                since: ending.since,
                ..strip(says, Some(sign), state, count(only))
            });
        }
        Some(match (state, here) {
            (State::Done, _) | (_, None) => {
                let done = self.seen().filter(|(_, step)| step.undone.is_none()).count();
                let says = words.over(&self.seen().count().to_string(), &done.to_string());
                strip(says.into(), Some(Sign::Check), State::Done, None)
            }
            (State::Waits, _) => strip(words.waits.into(), Some(Sign::Dart), state, count(self.done)),
            (State::Stopped, _) => strip(words.stopped.into(), Some(Sign::Pause), state, count(self.done)),
            (_, Some(step)) => strip(plain(step).into(), Some(Sign::Dart), state, count(self.done)),
        })
    }

    /// The step that it is at, while they do not see all of them.
    pub fn small(&self, words: &Texts, now: Instant) -> Option<Small<'_>> {
        let is_seen = self.life(now).is_some();
        let step = self.steps.get(self.done).filter(|_| !is_seen && self.is_at_work())?;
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

    /// Whether the pointer is on it now.
    pub fn point(&mut self, is_on: bool, now: Instant) {
        if let Some(life) = &mut self.life {
            life.point(is_on, now);
        }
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

    fn is_at_work(&self) -> bool {
        !self.is_through() && !self.is_given_up && !self.label.is_rest()
    }

    /// It does not wait for the user.
    fn is_going_on(&self) -> bool {
        self.is_at_work() && self.label != Label::Asking
    }

    /// From now on, for as long as it is of use.
    fn stay(&mut self, now: Instant) {
        let lasts = match self.is_through() {
            true => Some(DONE),
            false => self.label.is_rest().then_some(LEFT_OFF),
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

/// Its words. The count says its number.
fn plain(step: &ToDo) -> &str {
    numbered(&step.says).map_or(&step.says, |(_, words)| words)
}

/// They asked for more, and what the agent is at is no list without that.
fn is_short(steps: &[ToDo]) -> bool {
    let added = steps.iter().filter(|step| step.is_added).count();
    added > 0 && steps.len() - added < LONG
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
            let plan = Plan::new(steps(parts), 0, Label::Working, start);
            World { plan, start }
        }

        fn at(&self, seconds: f64) -> Instant {
            self.start + Duration::from_secs_f64(seconds)
        }

        fn done(&mut self, done: usize, seconds: f64) {
            assert!(self.plan.is_same(done));
            self.plan.go_on(self.plan.steps.clone(), done, self.at(seconds));
        }

        fn label(&mut self, label: Label, seconds: f64) {
            self.plan.label(label, self.at(seconds));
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

    /// Small in the corner it says "7 of 17", whatever they add or leave out.
    #[test]
    fn each_step_keeps_its_number() {
        let small = |steps: &[&str], done: usize| {
            let mut world = World::of(steps);
            world.done(done, 1.0);
            world.plan.close();
            let small = world.plan.small(&dardo_language::texts(None).list, world.at(2.0));
            small.map(|small| (small.says.to_owned(), small.count))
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
                small(&shop, done),
                Some((says.into(), count.map(Into::into))),
                "{done} are over"
            );
        }
        // They want only that of it, and one of its steps has two of its own.
        let some = ["5. Lock up", "6.1 Lights off", "6.2 Close the door", "7. Go home"];
        assert_eq!(small(&some, 2), Some(("Close the door".into(), Some("6 of 7".into()))));
        let own = ["Find it", "+Ask Ana", "Copy it", "Send it"];
        assert_eq!(small(&own, 2), Some(("Copy it".into(), Some("2 of 3".into()))));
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
        let mut world = World::new();
        world.plan.close();
        world.plan.user_begins();
        assert!(!world.plan.is_same(0), "they asked for it once more");
        assert!(world.plan.is_same(1), "they said go on");
    }

    #[test]
    fn who_has_closed_it_does_not_see_it_again() {
        let mut world = World::new();
        world.plan.close();
        for at in 1..=3 {
            world.done(at, at as f64);
            assert_eq!(world.seen(at as f64 + 0.5), 0.0);
        }
        world.label(Label::Listening, 4.0);
        world.label(Label::Working, 5.0);
        assert_eq!(world.seen(5.5), 0.0);
    }

    #[test]
    fn who_wants_to_see_it_again_does() {
        let mut world = World::new();
        world.plan.close();
        world.done(1, 1.0);
        let small = |world: &World, at: f64| {
            let small = world.plan.small(&dardo_language::texts(None).list, world.at(at));
            small.map(|small| (small.says.to_owned(), small.count.unwrap()))
        };
        assert_eq!(small(&world, 1.5), Some(("Copy it".into(), "2 of 3".into())));
        world.plan.open(world.at(2.0));
        assert_eq!([2.0, 2.15, LATER].map(|at| world.seen(at)), [0.0, 1.0, 1.0]);
        assert_eq!(small(&world, 2.5), None, "they see all of it");
        world.done(3, 10.0);
        assert_eq!([14.0, 14.8].map(|at| world.seen(at)), [1.0, 0.0]);
        assert_eq!(small(&world, 15.0), None, "all of it is done");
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
        world.plan.close();
        let small = world.plan.small(&dardo_language::texts(None).list, world.at(3.0));
        let small = small.map(|small| (small.says, small.part, small.count.unwrap()));
        assert_eq!(small, Some(("Step 7", Part::Now, "7 of 17".into())));
    }

    /// What the strip says then, with which sign, and how all of it is.
    fn strip(world: &World, seconds: f64) -> (String, Option<Sign>, State) {
        let words = &dardo_language::texts(None).list;
        let strip = world.plan.strip(words, world.at(seconds)).expect("one sees it");
        (strip.says.into_owned(), strip.sign, strip.state)
    }

    #[test]
    fn the_strip_shows_what_became_of_a_step_and_then_the_next_one() {
        let says = |says: &str, sign, state| (says.to_owned(), Some(sign), state);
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
        assert_eq!(strip(&world, 2.4), ("3 done".into(), Some(Sign::Check), State::Done));
        assert_eq!(strip(&world, 2.6), ("Go home".into(), Some(Sign::Dart), State::Works));
    }

    #[test]
    fn the_strip_says_that_it_waits_and_that_they_have_stopped_it() {
        let mut world = World::new();
        for (label, says, sign, state) in [
            (Label::Asking, "Waits for your yes", Sign::Dart, State::Waits),
            (Label::Paused, "Stopped: say “go on”", Sign::Pause, State::Stopped),
            (Label::Working, "Find it", Sign::Dart, State::Works),
        ] {
            world.label(label, 1.0);
            assert_eq!(strip(&world, 2.0), (says.into(), Some(sign), state), "{label:?}");
        }
    }

    #[test]
    fn over_the_whole_list_the_strip_is_its_title() {
        let mut world = World::new();
        world.plan.unfold(true, world.at(1.0));
        assert_eq!(strip(&world, 2.0).0, "Find it", "nobody has said what it is about");
        world.plan.name("Closing the shop");
        assert_eq!(strip(&world, 2.0), ("Closing the shop".into(), None, State::Works));
        world.plan.unfold(false, world.at(3.0));
        assert_eq!(strip(&world, 4.0).0, "Find it");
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

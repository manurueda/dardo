//! What Dardo does again and again for its user: "every ten minutes, see whether Ada has written". Here is when each of
//! them is due, when it is over, and what is kept of it.
//!
//! There is no clock and no file in here. The time comes in, in seconds since 1970, and so does what came of a turn.

use std::fmt::{self, Display, Formatter};
use std::mem;

use dardo_lines::quote;
use dardo_lines::repeating::{Change, Every, Until};
use dardo_protocol::brain::{Repeat as Shown, RepeatKind, RepeatState, RepeatTo, RepeatUntil, RepeatsNow};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// In seconds. Nobody can follow anything quicker, and for what comes less than once a day there are calendars.
pub const SHORTEST: u32 = 10;
pub const LONGEST: u32 = 24 * 60 * 60;
/// So many at once.
pub const MOST: usize = 10;
/// Between the end of a turn and the next one of the same the user has so long for themselves, or half of the time
/// between two of them when that is less.
const REST: f64 = 10.0;
/// After so many turns in a row that came to nothing it ends by itself.
const IN_VAIN: u32 = 5;
/// So late something can still be said.
const LATE: f64 = 60.0;

/// What the user asked for.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Wish {
    /// What is looked at, done or said each time, in their language: "See whether Ada has written".
    pub what: String,
    /// The same in a word or two: "Looking".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    /// What they said when they asked for it: a turn may do what they have asked for, and nothing else.
    pub said: String,
    pub kind: RepeatKind,
    /// In seconds.
    pub every: u32,
    /// What is looked for: "Ada has written". Once that is so it is over, unless they want it `always`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<String>,
    #[serde(default)]
    pub always: bool,
    /// What is to be done once it is so. Without it they are told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then: Option<String>,
    /// A time, or so many times more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    until: Option<RepeatUntil>,
    /// The app that it is about, by its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
}

/// One of them, as it is kept.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Repeat {
    pub id: String,
    #[serde(flatten)]
    pub wish: Wish,
    /// When its last turn began, or when they asked for it.
    since: f64,
    next: f64,
    /// What it saw there last, when that is a number or a word or two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<String>,
    /// So many turns in a row came to nothing.
    #[serde(default)]
    in_vain: u32,
}

/// What came of a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Came {
    /// It looked, and it is not so. What stands there now, when that is short and new.
    NotYet(Option<String>),
    /// What it looks for is so.
    IsSo,
    /// It was done, or said.
    Done,
    /// The user stopped this one turn. The next one comes at its time.
    Stopped,
    /// Nobody could do it, or look.
    Nothing,
}

/// Why one has ended by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    IsSo,
    /// It has gone on for as long, or as many times, as they wanted.
    Enough,
    InVain,
}

/// Why it cannot be as they want it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    TooOften,
    TooSeldom,
    TooMany,
    /// It would be over before it begins.
    NoTimeLeft,
    /// There is none of that name any more.
    Gone,
}

#[derive(Debug, Default)]
pub struct Repeats {
    all: Vec<Repeat>,
    /// Whose turn goes on.
    turn: Option<String>,
    /// The number of the newest. It is given only once, or an app would take one for another.
    newest: u64,
}

impl Wish {
    /// What a line of a model asks for. `clock`: when it is that time next, in seconds since 1970.
    pub fn of(line: Every, said: &str, clock: impl FnOnce(u8, u8) -> f64) -> Wish {
        Wish {
            what: line.what,
            short: line.short,
            said: said.into(),
            kind: line.kind,
            every: line.seconds,
            is: line.is,
            always: line.always,
            then: line.then,
            until: line.until.map(|until| ends(until, clock)),
            app: line.app,
        }
    }

    /// When it ends by itself, for the user.
    pub fn until(&self) -> Option<RepeatUntil> {
        let once_it_is_so = || self.is.clone().filter(|_| !self.always).map(RepeatUntil::Is);
        self.until.clone().or_else(once_it_is_so)
    }
}

/// What a line of a model changes. `clock` as in [`Wish::of`].
pub fn change(to: Change, clock: impl FnOnce(u8, u8) -> f64) -> RepeatTo {
    match to {
        Change::Now => RepeatTo::Now,
        Change::Stop => RepeatTo::Stop,
        Change::Every(seconds) => RepeatTo::Every(seconds),
        Change::Until(until) => RepeatTo::Until(Some(ends(until, clock))),
        Change::UntilSo(is) => RepeatTo::Until(Some(RepeatUntil::Is(is))),
        Change::Always => RepeatTo::Until(None),
    }
}

fn ends(until: Until, clock: impl FnOnce(u8, u8) -> f64) -> RepeatUntil {
    match until {
        Until::Clock { hour, minute } => RepeatUntil::At(clock(hour, minute)),
        Until::Times(times) => RepeatUntil::Times(times),
    }
}

/// For the model, which tells the user.
impl Display for Refused {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Refused::TooOften => "every 10 seconds at most",
            Refused::TooSeldom => "every day at least",
            Refused::TooMany => "ten go on already: one of them has to stop first",
            Refused::NoTimeLeft => "that time is over already",
            Refused::Gone => "nothing of that id goes on",
        })
    }
}

impl Repeat {
    fn every(&self) -> f64 {
        f64::from(self.wish.every)
    }

    /// When it is due. The clock on the wall may have been put back since that was written down.
    fn due_at(&self, now: f64) -> f64 {
        self.next.min(now + self.every())
    }

    /// The time until which they want it.
    fn ends_at(&self) -> Option<f64> {
        match self.wish.until {
            Some(RepeatUntil::At(at)) => Some(at),
            _ => None,
        }
    }

    /// One turn more has been. Whether that was the last that they wanted.
    fn counts(&mut self) -> bool {
        let Some(RepeatUntil::Times(left)) = &mut self.wish.until else {
            return false;
        };
        *left = left.saturating_sub(1);
        *left == 0
    }

    fn number(&self) -> Option<u64> {
        self.id.strip_prefix("r_")?.parse().ok()
    }
}

impl Repeats {
    /// What was kept. What nobody can read is left out, and the others stay.
    pub fn read(kept: Vec<Value>) -> Repeats {
        let mut repeats = Repeats::default();
        for one in kept
            .into_iter()
            .filter_map(|one| serde_json::from_value::<Repeat>(one).ok())
        {
            let is_new = repeats.position(&one.id).is_none();
            if let (true, Ok(()), Some(number)) = (is_new, in_range(one.wish.every), one.number()) {
                repeats.newest = repeats.newest.max(number);
                repeats.all.push(one);
            }
        }
        repeats.all.truncate(MOST);
        repeats
    }

    /// What is to be kept: all of them.
    pub fn all(&self) -> &[Repeat] {
        &self.all
    }

    /// The same thing twice is one, as they want it now. A look or a deed begins at once, so that they see that it
    /// works. What is only said comes when its first time is over.
    pub fn begin(&mut self, wish: Wish, now: f64) -> Result<&Repeat, Refused> {
        in_range(wish.every)?;
        has_time(wish.until.as_ref(), now)?;
        let known = self.all.iter().position(|one| is_the_same(&one.wish, &wish));
        if known.is_none() && self.all.len() >= MOST {
            return Err(Refused::TooMany);
        }
        let next = match wish.kind {
            RepeatKind::Tells => now + f64::from(wish.every),
            RepeatKind::Looks | RepeatKind::Does => now,
        };
        let at = known.unwrap_or(self.all.len());
        let id = match self.all.get(at) {
            Some(known) => known.id.clone(),
            None => {
                self.newest += 1;
                format!("r_{}", self.newest)
            }
        };
        let one = Repeat {
            id,
            wish,
            since: now,
            next,
            seen: None,
            in_vain: 0,
        };
        self.all.splice(at..(at + 1).min(self.all.len()), [one]);
        Ok(&self.all[at])
    }

    /// Whose turn it is: of those that are due, the one that has waited longest. Nobody's while one goes on.
    pub fn due(&self, now: f64) -> Option<&Repeat> {
        self.due_of(now, |_| true)
    }

    /// The same of those that `can` begin now.
    pub fn due_of(&self, now: f64, can: impl Fn(&Repeat) -> bool) -> Option<&Repeat> {
        let due = self
            .all
            .iter()
            .filter(|one| self.turn.is_none() && one.due_at(now) <= now && can(one));
        due.min_by(|a, b| a.next.total_cmp(&b.next))
    }

    /// When somebody has to look here again: one is due, or over by its time.
    pub fn wakes(&self, now: f64) -> Option<f64> {
        let turns = self
            .all
            .iter()
            .filter(|_| self.turn.is_none())
            .map(|one| one.due_at(now));
        let ends = self
            .all
            .iter()
            .filter(|one| !self.is_at_it(one))
            .filter_map(Repeat::ends_at);
        turns.chain(ends).min_by(f64::total_cmp)
    }

    /// Its turn begins. `None`: they have stopped it.
    pub fn start(&mut self, id: &str, now: f64) -> Option<&Repeat> {
        let at = self.position(id)?;
        self.all[at].since = now;
        self.turn = Some(id.into());
        Some(&self.all[at])
    }

    /// Its turn has ended. What this answers is over, and the user hears of it.
    pub fn came(&mut self, id: &str, came: Came, now: f64) -> Option<(Repeat, Over)> {
        self.turn.take_if(|turn| turn == id);
        // They may have stopped it meanwhile.
        let at = self.position(id)?;
        let one = &mut self.all[at];
        one.next = (one.since + one.every()).max(now + REST.min(one.every() / 2.0));
        one.in_vain = match came {
            Came::Nothing => one.in_vain + 1,
            Came::Stopped => one.in_vain,
            Came::NotYet(_) | Came::IsSo | Came::Done => 0,
        };
        let over = match came {
            Came::Nothing => (one.in_vain >= IN_VAIN).then_some(Over::InVain),
            Came::Stopped => None,
            Came::IsSo if !one.wish.always => Some(Over::IsSo),
            Came::NotYet(seen) => {
                one.seen = seen.or(one.seen.take());
                one.counts().then_some(Over::Enough)
            }
            Came::IsSo | Came::Done => one.counts().then_some(Over::Enough),
        }?;
        Some((self.all.remove(at), over))
    }

    pub fn has(&self, id: &str) -> bool {
        self.position(id).is_some()
    }

    /// Whether [`Repeats::ended`] has any.
    pub fn has_ended(&self, now: f64) -> bool {
        let is_over = |one: &Repeat| !self.is_at_it(one) && one.ends_at().is_some_and(|at| at <= now);
        self.all.iter().any(is_over)
    }

    /// Those that were to go on until a time that has come. One whose turn goes on stays for that.
    pub fn ended(&mut self, now: f64) -> Vec<Repeat> {
        let is_over = |one: &Repeat| !self.is_at_it(one) && one.ends_at().is_some_and(|at| at <= now);
        let is_over: Vec<bool> = self.all.iter().map(is_over).collect();
        let (over, goes_on): (Vec<_>, Vec<_>) =
            mem::take(&mut self.all).into_iter().zip(is_over).partition(|one| one.1);
        self.all = goes_on.into_iter().map(|(one, _)| one).collect();
        over.into_iter().map(|(one, _)| one).collect()
    }

    /// What the user changes, by voice or with the mouse. What this answers is one that they stopped.
    pub fn change(&mut self, id: &str, to: &RepeatTo, now: f64) -> Result<Option<Repeat>, Refused> {
        let at = self.position(id).ok_or(Refused::Gone)?;
        let one = &mut self.all[at];
        match to {
            RepeatTo::Stop => return Ok(Some(self.all.remove(at))),
            RepeatTo::Now => one.next = now,
            RepeatTo::Every(every) => {
                in_range(*every)?;
                one.wish.every = *every;
                one.next = (one.since + one.every()).max(now);
            }
            RepeatTo::Until(None) => {
                one.wish.always = true;
                one.wish.until = None;
            }
            RepeatTo::Until(Some(RepeatUntil::Is(is))) => {
                // The app has a button for it, which does not know the words.
                if !is.is_empty() {
                    one.wish.is = Some(is.clone());
                }
                one.wish.always = false;
                one.wish.until = None;
            }
            RepeatTo::Until(until) => {
                has_time(until.as_ref(), now)?;
                one.wish.until.clone_from(until);
            }
        }
        Ok(None)
    }

    /// All that they had.
    pub fn stop_all(&mut self) -> Vec<Repeat> {
        mem::take(&mut self.all)
    }

    /// The computer slept, or Dardo was not there. What was to be done or looked at meanwhile comes once. What was to
    /// be said does not: nobody wants to hear all at once in the morning that they have sat for too long.
    pub fn woke(&mut self, now: f64) {
        // A turn that nobody ended comes again.
        self.turn = None;
        let is_late = |one: &&mut Repeat| one.wish.kind == RepeatKind::Tells && one.next + LATE < now;
        for one in self.all.iter_mut().filter(is_late) {
            one.since = now;
            one.next = now + one.every();
        }
    }

    /// As an app shows them, the next one first. `held`: something is in the way of all of them.
    pub fn shown(&self, held: bool, now: f64) -> RepeatsNow {
        let shown = |one: &Repeat| Shown {
            id: one.id.clone(),
            what: one.wish.what.clone(),
            short: one.wish.short.clone(),
            kind: one.wish.kind,
            every: one.wish.every,
            next: one.due_at(now),
            state: match held && one.due_at(now) <= now {
                _ if self.is_at_it(one) => RepeatState::Busy,
                true => RepeatState::Held,
                false => RepeatState::Waits,
            },
            until: one.wish.until(),
            app: one.wish.app.clone(),
            seen: one.seen.clone(),
        };
        let mut all: Vec<Shown> = self.all.iter().map(shown).collect();
        all.sort_by(|a, b| {
            let is_later = |one: &Shown| one.state != RepeatState::Busy;
            is_later(a).cmp(&is_later(b)).then(a.next.total_cmp(&b.next))
        });
        RepeatsNow { all }
    }

    /// For the model: what goes on, by the ids that it writes to change one.
    pub fn told(&self) -> Vec<String> {
        let told = |one: &Repeat| {
            let is = one.wish.is.iter().map(|is| format!(" until {}", quote(is)));
            let then = one.wish.then.iter().map(|then| format!(" then {}", quote(then)));
            let more: String = is.chain(then).collect();
            format!("{} every {} s: {}{more}", one.id, one.wish.every, quote(&one.wish.what))
        };
        self.all.iter().map(told).collect()
    }

    fn is_at_it(&self, one: &Repeat) -> bool {
        self.turn.as_ref() == Some(&one.id)
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.all.iter().position(|one| one.id == id)
    }
}

fn in_range(every: u32) -> Result<(), Refused> {
    match every {
        ..SHORTEST => Err(Refused::TooOften),
        SHORTEST..=LONGEST => Ok(()),
        _ => Err(Refused::TooSeldom),
    }
}

fn has_time(until: Option<&RepeatUntil>, now: f64) -> Result<(), Refused> {
    let has = match until {
        Some(RepeatUntil::At(at)) => *at > now,
        Some(RepeatUntil::Times(times)) => *times > 0,
        Some(RepeatUntil::Is(_)) | None => true,
    };
    has.then_some(()).ok_or(Refused::NoTimeLeft)
}

/// "See whether Ada has written" and "see whether Ada has written." are one.
fn is_the_same(one: &Wish, other: &Wish) -> bool {
    let words = |wish: &Wish| -> String {
        wish.what
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    };
    one.kind == other.kind && words(one) == words(other)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const NOW: f64 = 1_800_000_000.0;
    const MINUTE: f64 = 60.0;

    fn wish(kind: RepeatKind, what: &str, every: u32) -> Wish {
        Wish {
            what: what.into(),
            short: None,
            said: what.into(),
            kind,
            every,
            is: None,
            always: false,
            then: None,
            until: None,
            app: None,
        }
    }

    fn looks(every: u32) -> Wish {
        Wish {
            is: Some("Ada has written".into()),
            ..wish(RepeatKind::Looks, "see whether Ada has written", every)
        }
    }

    /// One turn of the one that is due, which takes so many seconds. When it began, and whether that ended it.
    fn turn(repeats: &mut Repeats, at: f64, took: f64, came: Came) -> Option<Over> {
        let id = repeats.due(at).expect("one is due").id.clone();
        repeats.start(&id, at);
        repeats.came(&id, came, at + took).map(|(_, over)| over)
    }

    fn next(repeats: &Repeats, now: f64) -> f64 {
        repeats.wakes(now).expect("one goes on") - now
    }

    #[test]
    fn a_look_begins_at_once_and_what_is_said_after_its_first_time() {
        for (kind, waits) in [
            (RepeatKind::Looks, 0.0),
            (RepeatKind::Does, 0.0),
            (RepeatKind::Tells, 600.0),
        ] {
            let mut repeats = Repeats::default();
            assert_eq!(repeats.begin(wish(kind, "it", 600), NOW).unwrap().id, "r_1");
            assert_eq!(next(&repeats, NOW), waits, "{kind:?}");
            assert_eq!(repeats.due(NOW).is_some(), waits == 0.0, "{kind:?}");
        }
    }

    /// The button "it happens" in the app has no words of its own: what they said counts.
    #[test]
    fn the_button_of_the_app_keeps_what_is_looked_for() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(600), NOW).unwrap();
        for until in [RepeatUntil::At(NOW + 3600.0), RepeatUntil::Is(String::new())] {
            repeats.change("r_1", &RepeatTo::Until(Some(until)), NOW).unwrap();
        }
        let ends = repeats.shown(false, NOW).all[0].until.clone();
        assert_eq!(ends, Some(RepeatUntil::Is("Ada has written".into())));
    }

    #[test]
    fn its_times_count_from_when_a_turn_began() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(600), NOW).unwrap();
        assert_eq!(turn(&mut repeats, NOW, 20.0, Came::NotYet(None)), None);
        assert_eq!(next(&repeats, NOW + 20.0), 580.0);
        assert!(repeats.due(NOW + 599.0).is_none());
        assert!(repeats.due(NOW + 600.0).is_some());
        // It took longer than the time between two of them.
        assert_eq!(turn(&mut repeats, NOW + 600.0, 900.0, Came::NotYet(None)), None);
        assert_eq!(next(&repeats, NOW + 1500.0), REST);
    }

    #[test]
    fn a_quick_one_leaves_them_half_of_the_time() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(SHORTEST), NOW).unwrap();
        assert_eq!(turn(&mut repeats, NOW, 1.0, Came::NotYet(None)), None);
        assert_eq!(next(&repeats, NOW + 1.0), 9.0);
        assert_eq!(turn(&mut repeats, NOW + 10.0, 9.0, Came::NotYet(None)), None);
        assert_eq!(next(&repeats, NOW + 19.0), 5.0);
    }

    #[test]
    fn only_one_at_a_time_and_the_one_that_waited_longest_first() {
        let mut repeats = Repeats::default();
        repeats.begin(wish(RepeatKind::Tells, "get up", 60), NOW).unwrap();
        repeats.begin(wish(RepeatKind::Tells, "drink", 30), NOW).unwrap();
        let later = NOW + 5.0 * MINUTE;
        assert_eq!(repeats.due(later).unwrap().id, "r_2");
        repeats.start("r_2", later);
        assert!(repeats.due(later).is_none());
        assert!(repeats.wakes(later).is_none(), "nothing to do until that has ended");
        repeats.came("r_2", Came::Done, later + 1.0);
        assert_eq!(repeats.due(later + 1.0).unwrap().id, "r_1");
    }

    #[test]
    fn one_that_cannot_begin_holds_up_no_other() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(600), NOW).unwrap();
        repeats.begin(wish(RepeatKind::Tells, "drink", 30), NOW).unwrap();
        let is_said = |one: &Repeat| one.wish.kind == RepeatKind::Tells;
        assert!(repeats.due_of(NOW + 1.0, is_said).is_none());
        assert_eq!(repeats.due_of(NOW + 30.0, is_said).unwrap().id, "r_2");
        assert_eq!(repeats.due(NOW + 30.0).unwrap().id, "r_1");
    }

    #[test]
    fn it_ends_once_it_is_so() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(600), NOW).unwrap();
        assert_eq!(turn(&mut repeats, NOW, 1.0, Came::IsSo), Some(Over::IsSo));
        assert!(repeats.all().is_empty());
        // They wanted to hear of it each time.
        let always = Wish {
            always: true,
            ..looks(600)
        };
        assert_eq!(repeats.begin(always, NOW).unwrap().id, "r_2");
        assert_eq!(turn(&mut repeats, NOW, 1.0, Came::IsSo), None);
        assert_eq!(repeats.all().len(), 1);
    }

    #[test]
    fn it_ends_after_so_many_times_or_at_a_time() {
        let mut repeats = Repeats::default();
        let twice = Wish {
            until: Some(RepeatUntil::Times(2)),
            ..wish(RepeatKind::Does, "reload the page", 60)
        };
        repeats.begin(twice, NOW).unwrap();
        assert_eq!(turn(&mut repeats, NOW, 1.0, Came::Done), None);
        // What came to nothing, or was stopped, is none of them.
        assert_eq!(turn(&mut repeats, NOW + 60.0, 1.0, Came::Nothing), None);
        assert_eq!(turn(&mut repeats, NOW + 120.0, 1.0, Came::Stopped), None);
        assert_eq!(turn(&mut repeats, NOW + 180.0, 1.0, Came::Done), Some(Over::Enough));

        let until_then = Wish {
            until: Some(RepeatUntil::At(NOW + 90.0)),
            ..wish(RepeatKind::Tells, "drink", 60)
        };
        repeats.begin(until_then, NOW).unwrap();
        assert_eq!(next(&repeats, NOW), 60.0);
        assert_eq!(turn(&mut repeats, NOW + 60.0, 1.0, Came::Done), None);
        assert_eq!(next(&repeats, NOW + 61.0), 29.0, "it ends before the next turn");
        assert!(repeats.ended(NOW + 89.0).is_empty());
        assert_eq!(repeats.ended(NOW + 90.0).len(), 1);
        assert!(repeats.all().is_empty());
    }

    #[test]
    fn a_turn_that_goes_on_is_not_taken_away() {
        let mut repeats = Repeats::default();
        let until_then = Wish {
            until: Some(RepeatUntil::At(NOW + 5.0)),
            ..wish(RepeatKind::Does, "reload the page", 60)
        };
        repeats.begin(until_then, NOW).unwrap();
        repeats.start("r_1", NOW);
        assert!(repeats.ended(NOW + 6.0).is_empty());
        assert!(repeats.wakes(NOW + 6.0).is_none());
        repeats.came("r_1", Came::Done, NOW + 7.0);
        assert_eq!(repeats.ended(NOW + 7.0).len(), 1);
    }

    #[test]
    fn it_gives_up_after_five_in_a_row() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(60), NOW).unwrap();
        let at = |minute: u32| NOW + f64::from(minute) * MINUTE;
        for minute in 0..4 {
            assert_eq!(turn(&mut repeats, at(minute), 1.0, Came::Nothing), None);
        }
        assert_eq!(
            turn(&mut repeats, at(4), 1.0, Came::NotYet(None)),
            None,
            "it is well again"
        );
        for minute in 5..9 {
            assert_eq!(turn(&mut repeats, at(minute), 1.0, Came::Nothing), None);
        }
        assert_eq!(turn(&mut repeats, at(9), 1.0, Came::Nothing), Some(Over::InVain));
    }

    #[test]
    fn the_same_thing_twice_is_one() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(600), NOW).unwrap();
        let again = Wish {
            what: "See whether Ada has written.".into(),
            ..looks(300)
        };
        assert_eq!(repeats.begin(again, NOW + 1.0).unwrap().id, "r_1");
        assert_eq!(repeats.all().len(), 1);
        assert_eq!(repeats.all()[0].wish.every, 300);
    }

    #[test]
    fn what_cannot_be_is_refused() {
        let mut repeats = Repeats::default();
        let until = |until| Wish {
            until: Some(until),
            ..looks(600)
        };
        for (wish, why) in [
            (looks(9), Refused::TooOften),
            (looks(LONGEST + 1), Refused::TooSeldom),
            (until(RepeatUntil::At(NOW)), Refused::NoTimeLeft),
            (until(RepeatUntil::Times(0)), Refused::NoTimeLeft),
        ] {
            assert_eq!(repeats.begin(wish, NOW), Err(why));
        }
        for number in 0..MOST {
            repeats
                .begin(wish(RepeatKind::Does, &format!("thing {number}"), 60), NOW)
                .unwrap();
        }
        assert_eq!(repeats.begin(looks(60), NOW), Err(Refused::TooMany));
        // One of those can still be changed.
        assert!(repeats.begin(wish(RepeatKind::Does, "thing 3", 90), NOW).is_ok());
    }

    #[test]
    fn they_change_it_and_stop_it() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(600), NOW).unwrap();
        turn(&mut repeats, NOW, 1.0, Came::NotYet(None));
        let mut change = |to: RepeatTo, now: f64| repeats.change("r_1", &to, now).map(|one| one.is_some());
        assert_eq!(change(RepeatTo::Every(300), NOW + 60.0), Ok(false));
        assert_eq!(change(RepeatTo::Every(5), NOW + 60.0), Err(Refused::TooOften));
        assert_eq!(
            change(RepeatTo::Until(Some(RepeatUntil::At(NOW))), NOW + 60.0),
            Err(Refused::NoTimeLeft)
        );
        assert_eq!(next(&repeats, NOW + 60.0), 240.0);
        for (to, until) in [
            (None, None),
            (Some(RepeatUntil::Times(3)), Some(RepeatUntil::Times(3))),
            (
                Some(RepeatUntil::Is("it is so".into())),
                Some(RepeatUntil::Is("it is so".into())),
            ),
        ] {
            repeats.change("r_1", &RepeatTo::Until(to), NOW + 60.0).unwrap();
            assert_eq!(repeats.shown(false, NOW + 60.0).all[0].until, until);
        }
        // Less than has gone by already: it is due at once, and not in the past.
        repeats.change("r_1", &RepeatTo::Every(30), NOW + 60.0).unwrap();
        assert_eq!(next(&repeats, NOW + 60.0), 0.0);
        repeats.change("r_1", &RepeatTo::Every(600), NOW + 60.0).unwrap();
        repeats.change("r_1", &RepeatTo::Now, NOW + 61.0).unwrap();
        assert!(repeats.due(NOW + 61.0).is_some());
        assert_eq!(repeats.change("r_1", &RepeatTo::Stop, NOW).unwrap().unwrap().id, "r_1");
        assert_eq!(repeats.change("r_1", &RepeatTo::Stop, NOW), Err(Refused::Gone));
    }

    #[test]
    fn one_that_is_stopped_in_its_turn_leaves_room_for_the_next() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(600), NOW).unwrap();
        repeats
            .begin(wish(RepeatKind::Does, "reload the page", 60), NOW)
            .unwrap();
        repeats.start("r_1", NOW);
        repeats.change("r_1", &RepeatTo::Stop, NOW + 1.0).unwrap();
        assert_eq!(
            repeats.came("r_1", Came::IsSo, NOW + 2.0),
            None,
            "nobody wants to hear of it"
        );
        assert_eq!(repeats.due(NOW + 2.0).unwrap().id, "r_2");
    }

    #[test]
    fn what_was_kept_goes_on_after_a_restart() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(600), NOW).unwrap();
        turn(&mut repeats, NOW, 1.0, Came::NotYet(Some("97 %".into())));
        repeats.begin(wish(RepeatKind::Tells, "get up", 3000), NOW).unwrap();
        let mut kept = match serde_json::to_value(repeats.all()).unwrap() {
            Value::Array(kept) => kept,
            other => panic!("{other}"),
        };
        kept.push(json!({"id": "r_9", "what": "of another version"}));
        kept.push(json!("nothing"));
        let again = Repeats::read(kept.clone());
        assert_eq!(again.all(), repeats.all());

        // A night later: one look, and a reminder that begins anew.
        let morning = NOW + 9.0 * 60.0 * MINUTE;
        let mut again = Repeats::read(kept);
        again.woke(morning);
        assert_eq!(again.due(morning).unwrap().id, "r_1");
        turn(&mut again, morning, 1.0, Came::NotYet(None));
        assert!(again.due(morning + 1.0).is_none());
        assert_eq!(again.all()[0].seen.as_deref(), Some("97 %"), "it stands there still");
        // The number of one that is over is not given again.
        assert_eq!(
            again
                .begin(wish(RepeatKind::Does, "reload the page", 60), morning)
                .unwrap()
                .id,
            "r_3"
        );
    }

    #[test]
    fn a_line_of_a_model_says_what_is_wanted() {
        let Some(Ok(line)) = dardo_lines::Grammar::default().read(
            "every 30 look \"See how much is used\" until \"It is 99 % or more\" then \"Change the account\" until 22:00",
        ) else {
            panic!("no line")
        };
        let dardo_lines::Verb::Repeat(dardo_lines::repeating::Repeating::Begins(line)) = line.verb else {
            panic!("{line:?}")
        };
        let wish = Wish::of(line, "every 30 seconds look at it", |hour, minute| {
            NOW + f64::from(hour) * 60.0 * MINUTE + f64::from(minute)
        });
        assert_eq!(wish.until(), Some(RepeatUntil::At(NOW + 22.0 * 60.0 * MINUTE)));
        let mut repeats = Repeats::default();
        repeats.begin(wish, NOW).unwrap();
        assert_eq!(
            repeats.told(),
            ["r_1 every 30 s: \"See how much is used\" until \"It is 99 % or more\" then \"Change the account\""]
        );
        assert_eq!(
            turn(&mut repeats, NOW, 1.0, Came::IsSo),
            Some(Over::IsSo),
            "that comes before the time does"
        );
        let clock = |_, _| NOW;
        assert_eq!(change(Change::Always, clock), RepeatTo::Until(None));
        assert_eq!(
            change(Change::Until(Until::Times(2)), clock),
            RepeatTo::Until(Some(RepeatUntil::Times(2)))
        );
    }

    #[test]
    fn a_clock_that_is_put_back_holds_nothing_up() {
        let mut repeats = Repeats::default();
        repeats.begin(wish(RepeatKind::Tells, "drink", 60), NOW).unwrap();
        let earlier = NOW - 24.0 * 60.0 * MINUTE;
        assert_eq!(next(&repeats, earlier), 60.0);
    }

    #[test]
    fn an_app_sees_the_next_one_first_and_what_is_in_the_way() {
        let mut repeats = Repeats::default();
        repeats.begin(wish(RepeatKind::Tells, "get up", 3000), NOW).unwrap();
        repeats.begin(looks(600), NOW).unwrap();
        let states = |repeats: &Repeats, held| -> Vec<(String, RepeatState)> {
            let shown = repeats.shown(held, NOW).all.into_iter();
            shown.map(|one| (one.id, one.state)).collect()
        };
        let (look, says) = ("r_2".to_owned(), "r_1".to_owned());
        let waits = (says, RepeatState::Waits);
        assert_eq!(
            states(&repeats, false),
            [(look.clone(), RepeatState::Waits), waits.clone()]
        );
        assert_eq!(
            states(&repeats, true),
            [(look.clone(), RepeatState::Held), waits.clone()]
        );
        repeats.start("r_2", NOW);
        assert_eq!(states(&repeats, true), [(look, RepeatState::Busy), waits]);
        assert_eq!(repeats.stop_all().len(), 2);
        assert!(repeats.shown(false, NOW).all.is_empty());
    }
}

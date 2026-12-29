//! What Dardo does again and again for its user: "every ten minutes, see whether Ada has written". Here is when each of
//! them is due, when it is over, and what is kept of it.
//!
//! There is no clock and no file in here. The time comes in, in seconds since 1970, and so does what came of a turn.

use std::fmt::{self, Display, Formatter};
use std::{iter, mem};

use dardo_lines::quote;
use dardo_lines::repeating::{Change, Every, Message, Until};
use dardo_protocol::brain::{Repeat as Shown, RepeatKind, RepeatState, RepeatTo, RepeatUntil, RepeatsNow};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use self::watching::{On, Said};

mod watching;

/// In seconds. Nobody can follow anything quicker, and for what comes less than once a day there are calendars.
pub const SHORTEST: u32 = 10;
pub const LONGEST: u32 = 24 * 60 * 60;
/// So many at once.
pub const MOST: usize = 10;
/// Between the end of a turn and the next one of the same the user has so long for themselves, or half of the time
/// between two of them when that is less.
const REST: f64 = 10.0;
/// After so many turns in a row that came to nothing it ends by itself. After so many looks that did not show the place
/// where it would be seen, they hear of that.
const IN_VAIN: u32 = 5;
/// So long whoever was told what a line does is taken to know it. A model on this computer can take minutes to answer.
const THINKS_TWICE: f64 = 600.0;
/// After a turn that came to nothing the next one waits so long, and twice as long after each one more. So five of them take
/// half an hour, and whoever was away for some minutes ends nothing that they count on.
const AWAY: f64 = 120.0;
/// One yes of theirs is good for so many messages. Then they are asked whether it goes on.
pub const ONE_YES: u32 = 10;
/// So late something can still be said that comes again.
const LATE: f64 = 60.0;
/// What was seen so long ago says nothing any more, also of what is looked at every few seconds.
const LONG_AGO: f64 = 600.0;
/// Whoever says "stop" within so many seconds means what has just come.
const JUST: f64 = 60.0;

/// What the user asked for.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Wish {
    /// What is looked at, done or said each time, in their language: "See whether Ada has written".
    pub what: String,
    /// The same in a word or two: "Looking".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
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
    /// What it waits for until that is over. `None`: no app can tell, so somebody looks every so often.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<On>,
    /// What they want sent by it, where they are asked before each one. This is no yes to it: see [`Repeat::agreed`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sends: Option<Message>,
}

/// One of them, as it is kept.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Repeat {
    pub id: String,
    #[serde(flatten)]
    pub wish: Wish,
    /// When they asked for it.
    pub asked: f64,
    /// When its last turn began, or when they asked for it.
    since: f64,
    next: f64,
    /// What it saw there last, when that is a number or a word or two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<String>,
    /// So many turns in a row came to nothing.
    #[serde(default)]
    in_vain: u32,
    /// So many looks in a row did not show the place where it would be seen.
    #[serde(default)]
    unseen: u32,
    /// They have just asked for it, or for a turn of it now, and want to see whether it goes.
    #[serde(skip)]
    pub at_once: bool,
    /// The message that goes out by it with no other question: this one alone, to this person, in this app. Only their
    /// own yes puts it here, and it ends with this repeat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    agreed: Option<Yes>,
    /// They want to be asked each time before it sends. So nobody asks them for a yes that stays.
    #[serde(default)]
    pub asks_each: bool,
    /// The first message that went out by it. What stands below that one came after they had asked, and a chat seldom shows
    /// more of when something came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent: Option<Sent>,
    /// What was so the last time that they heard of it or got its message. That is written before the message goes, so
    /// nothing goes twice when Dardo ends in between.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    heard: Option<String>,
    /// Its turn goes on and is counted already: the message is out.
    #[serde(skip)]
    is_counted: bool,
    /// What the app said of the thing that it waits for.
    #[serde(skip)]
    said: Option<Said>,
}

/// Their yes to a message that goes out by itself.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct Yes {
    #[serde(flatten)]
    message: Message,
    /// So many more go out by it.
    #[serde(default = "Yes::is_good_for")]
    left: u32,
}

impl Yes {
    fn to(message: Message) -> Yes {
        Yes {
            message,
            left: Yes::is_good_for(),
        }
    }

    const fn is_good_for() -> u32 {
        ONE_YES
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Sent {
    pub at: f64,
    /// What was typed is kept nowhere: empty after a restart.
    #[serde(skip)]
    pub words: String,
    /// With all that came after it.
    #[serde(default)]
    pub times: u32,
}

/// What came of a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Came {
    /// It looked, and it is not so. What stands there now, when that is short and new.
    NotYet(Option<String>),
    /// The place where it would be seen was not there.
    Unseen,
    /// What it looks for is so.
    IsSo,
    /// It was done.
    Done,
    /// The user stopped this one turn. The next one comes at its time.
    Stopped,
    /// Nobody could do it, or look.
    Nothing,
    /// The app says that it is over, or rests, and nobody can say that this is what they wait for.
    Ended,
    /// The same, and nobody could the next time either. Why, for the user.
    Never(String),
}

/// Why one has ended by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Over {
    IsSo,
    /// It has gone on for as long, or as many times, as they wanted.
    Enough,
    /// It came to nothing each time.
    InVain,
    /// As the app said: see [`Repeat::said`].
    Ended,
    /// It would each time, and this is why.
    Never(String),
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
    /// It does that now, and again until something is so. They may want it only once it is so.
    AtOnce,
}

#[derive(Debug, Default)]
pub struct Repeats {
    all: Vec<Repeat>,
    /// Whose turn goes on.
    turn: Option<String>,
    /// The number of the newest. It is given only once, or an app would take one for another.
    newest: u64,
    /// One does something for them just now, in its turn or because what it looked for is so.
    acting: Option<String>,
    /// What they saw or heard of last, and when: one began, was done, has found something or ended, or said something.
    last: Option<(String, f64)>,
    /// Those that were [`Refused::AtOnce`], and when.
    doubted: Vec<(Wish, f64)>,
}

impl Wish {
    /// What a line of a model asks for. `clock`: when it is that time next, in seconds since 1970.
    pub fn of(line: Every, clock: impl FnOnce(u8, u8) -> f64) -> Wish {
        Wish {
            what: line.what,
            short: line.short,
            kind: line.kind,
            every: line.seconds,
            is: line.is,
            always: line.always,
            then: line.then,
            until: line.until.map(|until| ends(until, clock)),
            app: line.app,
            on: None,
            sends: line.sends,
        }
    }

    /// All that it says of itself, in their language.
    pub fn words(&self) -> String {
        let more = [&self.is, &self.then].into_iter().flatten();
        let all: Vec<&str> = iter::once(&self.what).chain(more).map(String::as_str).collect();
        all.join("\n")
    }

    /// This one with such a change of theirs.
    pub fn after(mut self, to: &RepeatTo) -> Wish {
        match to {
            RepeatTo::Now | RepeatTo::Stop => {}
            RepeatTo::Every(every) => self.every = *every,
            RepeatTo::Until(None) => (self.always, self.until) = (true, None),
            RepeatTo::Until(Some(RepeatUntil::Is(is))) => {
                // The app has a button for it, which does not know the words.
                if !is.trim().is_empty() {
                    self.is = Some(is.clone());
                }
                (self.always, self.until) = (false, None);
            }
            RepeatTo::Until(until) => self.until.clone_from(until),
        }
        self
    }

    /// Where it does more than the one `before`: it comes more often, goes on for longer, or ends with something else. Each
    /// as the change that makes it so.
    pub fn goes_beyond(&self, before: &Wish) -> Vec<RepeatTo> {
        use RepeatUntil::{At, Times};
        let mut beyond = vec![];
        if self.every < before.every {
            beyond.push(RepeatTo::Every(self.every));
        }
        let ends_later = match (&self.until, &before.until) {
            (_, None) => false,
            (Some(At(at)), Some(At(before))) => at > before,
            (Some(Times(times)), Some(Times(before))) => times > before,
            _ => true,
        };
        if ends_later {
            beyond.push(RepeatTo::Until(self.until.clone()));
        }
        let ends_otherwise = match (&self.is, &before.is) {
            (_, None) => false,
            (Some(is), Some(before)) => !says_the_same(is, before),
            (None, Some(_)) => true,
        };
        if ends_otherwise {
            beyond.push(RepeatTo::Until(self.is.clone().map(RepeatUntil::Is)));
        }
        if self.always && !before.always {
            beyond.push(RepeatTo::Until(None));
        }
        beyond
    }

    /// It only looks for that, and tells them. `None`: there is nothing to look for.
    pub fn only_looks(&self) -> Option<Wish> {
        let is = self.is.clone()?;
        let what = match self.kind {
            RepeatKind::Does => is,
            RepeatKind::Looks | RepeatKind::Tells | RepeatKind::Watches => self.what.clone(),
        };
        let kind = match self.kind {
            RepeatKind::Watches => RepeatKind::Watches,
            RepeatKind::Looks | RepeatKind::Does | RepeatKind::Tells => RepeatKind::Looks,
        };
        Some(Wish {
            what,
            short: None,
            kind,
            then: None,
            sends: None,
            ..self.clone()
        })
    }

    /// Also after it was so. A thing that is over is over.
    fn goes_on(&self) -> bool {
        self.always && self.on.is_none()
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
            Refused::AtOnce => {
                "nothing goes on yet: that line does its job now and every time, and looks only afterwards whether it is \
                 so. If they want it done once it is so, write every … look … until … then … instead. If they want it \
                 done every time until then, like loading a page anew, write the same line again"
            }
        })
    }
}

impl Repeat {
    /// The message that goes out by it with no other question.
    pub fn agreed(&self) -> Option<&Message> {
        self.agreed.as_ref().map(|yes| &yes.message)
    }

    /// The message that it is for, with their yes to all of them or without.
    pub fn message(&self) -> Option<&Message> {
        self.agreed().or(self.wish.sends.as_ref())
    }

    /// It has been so before, and they have heard of that or got its message.
    pub fn has_been_so(&self) -> bool {
        let both = self.heard.as_ref().zip(self.wish.is.as_ref());
        both.is_some_and(|(heard, is)| says_the_same(heard, is))
    }

    /// As many have gone out as their yes is good for: they are asked before one more.
    pub fn has_to_ask(&self) -> bool {
        self.agreed.as_ref().is_some_and(|yes| yes.left == 0)
    }

    fn every(&self) -> f64 {
        f64::from(self.wish.every)
    }

    /// So long it waits at least after a turn that came to nothing.
    fn away(&self) -> f64 {
        match self.in_vain.min(IN_VAIN) {
            0 => 0.0,
            times => AWAY * f64::from(1 << (times - 1)),
        }
    }

    /// When it is due. The clock on the wall may have been put back since that was written down.
    fn due_at(&self, now: f64) -> f64 {
        match self.rests() {
            true => f64::INFINITY,
            false => self.next.min(now + self.every().max(self.away())),
        }
    }

    /// The time until which they want it.
    fn ends_at(&self) -> Option<f64> {
        match self.wish.until {
            Some(RepeatUntil::At(at)) => Some(at),
            _ => None,
        }
    }

    /// It has gone on for as long, or as many times, as they wanted.
    fn is_over(&self, now: f64) -> bool {
        self.wish.until == Some(RepeatUntil::Times(0)) || self.ends_at().is_some_and(|at| at <= now)
    }

    fn speaks(&self) -> bool {
        self.wish.kind == RepeatKind::Tells || self.is_said()
    }

    /// Whether more than one of its turns had to be left out before this moment: they were at work with Dardo, the screen was
    /// locked, or the computer slept. Whatever its last look saw is old.
    pub fn is_long_ago(&self, now: f64) -> bool {
        let is_left_out = now - self.since > (2.0 * self.every()).max(LONG_AGO);
        self.in_vain > 0 || is_left_out && !self.rests()
    }

    /// Something is to be said now.
    fn has_to_speak(&self, now: f64) -> bool {
        self.speaks() && self.due_at(now) <= now
    }

    /// One turn more has been. Whether that was the last that they wanted.
    fn counts(&mut self) -> bool {
        let is_counted = mem::take(&mut self.is_counted);
        let Some(RepeatUntil::Times(left)) = &mut self.wish.until else {
            return false;
        };
        if !is_counted {
            *left = left.saturating_sub(1);
        }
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
        self.can_begin(&wish, None, now)?;
        let is_new = self.same(&wish, None).is_none();
        let is_doubtful = is_new && wish.kind == RepeatKind::Does && wish.is.is_some();
        if is_doubtful && !self.is_meant(&wish, now) {
            return Err(Refused::AtOnce);
        }
        self.begins(wish, None, now)
    }

    /// The same for whoever knows what that line does. `agreed`: they were asked, and this message goes out by it from now
    /// on with no other question.
    pub fn begin_doubtless(&mut self, wish: Wish, agreed: Option<Message>, now: f64) -> Result<&Repeat, Refused> {
        self.begins(wish, agreed, now)
    }

    /// Whether there is room and time for it. Whoever asks them for a yes looks here first.
    pub fn can_begin(&self, wish: &Wish, message: Option<&Message>, now: f64) -> Result<(), Refused> {
        can_begin(wish, now)?;
        let is_full = self.same(wish, message).is_none() && self.all.len() >= MOST;
        if is_full { Err(Refused::TooMany) } else { Ok(()) }
    }

    /// The one that does this already for the same person in the same app, with their yes to a message there: this one, or
    /// one with other words.
    pub fn agreed_for(&self, wish: &Wish, message: &Message) -> Option<&Repeat> {
        let one = &self.all[self.same(wish, Some(message))?];
        one.agreed.is_some().then_some(one)
    }

    /// The same as they want it now. Its turn comes when that is due: nothing goes out for the change.
    pub fn goes_on_as(&mut self, id: &str, wish: Wish, now: f64) -> Result<(), Refused> {
        can_begin(&wish, now)?;
        let at = self.position(id).ok_or(Refused::Gone)?;
        let one = &mut self.all[at];
        one.wish = wish;
        one.next = (one.since + one.every()).max(now);
        Ok(())
    }

    /// They said yes to this message for as long as this one goes on. False: they have stopped it.
    pub fn agrees(&mut self, id: &str, message: Message) -> bool {
        let at = self.position(id);
        at.map(|at| self.all[at].agreed = Some(Yes::to(message))).is_some()
    }

    /// They want no more messages of it. From now on it only looks, and tells them. With nothing to look for it has ended.
    pub fn sends_no_more(&mut self, id: &str) {
        let Some(at) = self.position(id) else { return };
        let one = &mut self.all[at];
        match one.wish.only_looks() {
            Some(looks) => (one.wish, one.agreed) = (looks, None),
            None => drop(self.all.remove(at)),
        }
    }

    /// This went out in its turn. The time and the words are kept of the first one: see [`Repeat::sent`].
    pub fn sent(&mut self, id: &str, words: String, at: f64) {
        let Some(one) = self.position(id) else { return };
        let one = &mut self.all[one];
        let first = Sent { at, words, times: 0 };
        one.sent.get_or_insert(first).times += 1;
        if let Some(yes) = &mut one.agreed {
            yes.left = yes.left.saturating_sub(1);
        }
        // Dardo may be closed before that turn ends, and one that nobody ended comes again.
        one.next = (one.since + one.every()).max(at);
        if !one.is_counted {
            one.counts();
            one.is_counted = true;
        }
    }

    /// They want to be asked before each message of this one.
    pub fn asks_each_time(&mut self, id: &str) {
        if let Some(at) = self.position(id) {
            let one = &mut self.all[at];
            one.asks_each = true;
            if let Some(yes) = one.agreed.take() {
                one.wish.sends = Some(yes.message);
            }
        }
    }

    /// `None`: it goes on no more.
    pub fn get(&self, id: &str) -> Option<&Repeat> {
        self.position(id).map(|at| &self.all[at])
    }

    /// The one that does the same. In the same words for somebody else it is another one.
    fn same(&self, wish: &Wish, message: Option<&Message>) -> Option<usize> {
        let message = message.or(wish.sends.as_ref());
        let goes_there = |one: &Repeat| {
            let both = one.message().zip(message);
            both.is_none_or(|(one, other)| (&one.to, &one.app) == (&other.to, &other.app))
        };
        self.all
            .iter()
            .position(|one| is_the_same(&one.wish, wish) && goes_there(one))
    }

    fn begins(&mut self, wish: Wish, agreed: Option<Message>, now: f64) -> Result<&Repeat, Refused> {
        self.can_begin(&wish, agreed.as_ref(), now)?;
        let known = self.same(&wish, agreed.as_ref());
        // Whoever takes a look for that has understood. With the next one it may be wrong anew.
        if wish.then.is_some() {
            self.doubted.retain(|(one, _)| one.is != wish.is);
        }
        let next = match wish.kind {
            RepeatKind::Tells => now + f64::from(wish.every),
            RepeatKind::Looks | RepeatKind::Does | RepeatKind::Watches => now,
        };
        // They have just asked for it: when the first look does not show the place, they are there to hear it.
        let unseen = IN_VAIN - 1;
        let at = known.unwrap_or(self.all.len());
        let (id, heard) = match self.all.get(at) {
            Some(known) => (known.id.clone(), known.heard.clone()),
            None => {
                self.newest += 1;
                (format!("r_{}", self.newest), None)
            }
        };
        self.last = Some((id.clone(), now));
        let one = Repeat {
            id,
            asked: now,
            since: now,
            next,
            seen: None,
            in_vain: 0,
            unseen,
            // Nobody has to look for what the app tells.
            at_once: wish.on.is_none(),
            agreed: agreed.map(Yes::to),
            asks_each: false,
            sent: None,
            heard,
            is_counted: false,
            said: None,
            wish,
        };
        self.all.splice(at..(at + 1).min(self.all.len()), [one]);
        Ok(&self.all[at])
    }

    /// Whether whoever writes such a line was told a moment ago what it does, and writes it once more. In another line there
    /// is another job, and another end.
    pub fn is_meant(&mut self, wish: &Wish, now: f64) -> bool {
        self.doubted.retain(|(_, at)| (*at..*at + THINKS_TWICE).contains(&now));
        let is_it = |(one, _): &(Wish, f64)| is_the_same(one, wish) || one.is == wish.is;
        let told = self.doubted.iter().position(is_it);
        match told {
            Some(at) => drop(self.doubted.swap_remove(at)),
            None => self.doubted.push((wish.clone(), now)),
        }
        told.is_some()
    }

    /// And that one goes, or goes on when this is refused. This has a name of its own: a turn of that one may still go on,
    /// and how it ends says nothing of this.
    ///
    /// `agreed`: as in [`Repeats::begin_doubtless`]. The yes to that one is none to this.
    pub fn begin_instead(
        &mut self,
        of: &str,
        wish: Wish,
        agreed: Option<Message>,
        now: f64,
    ) -> Result<&Repeat, Refused> {
        can_begin(&wish, now)?;
        let at = self.position(of).ok_or(Refused::Gone)?;
        self.all.remove(at);
        self.begins(wish, agreed, now)
    }

    /// Whose turn it is: of those that are due, the one that has waited longest. Nobody's while one goes on. What is only
    /// said takes no turn: see [`Repeats::says`].
    pub fn due(&self, now: f64) -> Option<&Repeat> {
        self.due_of(now, |_| true)
    }

    /// The same of those that `can` begin now.
    pub fn due_of(&self, now: f64, can: impl Fn(&Repeat) -> bool) -> Option<&Repeat> {
        let due = self
            .all
            .iter()
            .filter(|one| !one.speaks() && self.turn.is_none() && one.due_at(now) <= now && can(one));
        due.min_by(|a, b| a.next.total_cmp(&b.next))
    }

    /// When somebody has to look here again: one is due, or over by its time.
    pub fn wakes(&self, now: f64) -> Option<f64> {
        let turns = self
            .all
            .iter()
            .filter(|one| !one.speaks() && self.turn.is_none())
            .map(|one| one.due_at(now));
        let ends = self
            .all
            .iter()
            .filter(|one| !self.is_at_it(one))
            .filter_map(Repeat::ends_at);
        turns.chain(ends).filter(|at| at.is_finite()).min_by(f64::total_cmp)
    }

    /// What is to be said now. Nothing has to be done for that, so it waits for no other. True: it comes again. What comes
    /// again is not made up for once its time has gone by, as in a night: nobody wants to hear all at once in the morning
    /// that they have sat for too long. What comes once is, and so is what waited until they had finished talking: for
    /// `held` seconds.
    pub fn says(&mut self, now: f64, held: f64) -> Vec<(Repeat, bool)> {
        let (mut said, mut over) = (vec![], vec![]);
        for one in self.all.iter_mut().filter(|one| one.has_to_speak(now)) {
            if one.is_said() {
                self.last = Some((one.id.clone(), now));
                said.push((one.clone(), false));
                over.push(one.id.clone());
                continue;
            }
            let is_late = one.next + LATE + held < now;
            (one.since, one.next) = (now, now + one.every());
            if is_late && !matches!(one.wish.until, Some(RepeatUntil::Times(1))) {
                continue;
            }
            let is_last = one.counts();
            self.last = Some((one.id.clone(), now));
            said.push((one.clone(), !is_last));
            over.extend(is_last.then(|| one.id.clone()));
        }
        self.all.retain(|one| !over.contains(&one.id));
        said
    }

    /// When there is something to be said the next time.
    pub fn speaks(&self, now: f64) -> Option<f64> {
        let speak = self.all.iter().filter(|one| one.speaks());
        speak.map(|one| one.due_at(now)).min_by(f64::total_cmp)
    }

    /// Its turn begins. `None`: they have stopped it.
    pub fn start(&mut self, id: &str, now: f64) -> Option<&Repeat> {
        let at = self.position(id)?;
        let one = &mut self.all[at];
        (one.since, one.at_once, one.is_counted) = (now, false, false);
        self.turn = Some(id.into());
        Some(&self.all[at])
    }

    /// Its turn has ended. What this answers is over, and the user hears of it.
    pub fn came(&mut self, id: &str, came: Came, now: f64) -> Option<(Repeat, Over)> {
        self.turn.take_if(|turn| turn == id);
        // They may have stopped it meanwhile.
        let at = self.position(id)?;
        let one = &mut self.all[at];
        one.in_vain = match came {
            Came::Nothing | Came::Never(_) => one.in_vain + 1,
            Came::Stopped => one.in_vain,
            Came::NotYet(_) | Came::Unseen | Came::IsSo | Came::Done | Came::Ended => 0,
        };
        let rests = match came {
            Came::Nothing => one.away(),
            _ => REST.min(one.every() / 2.0),
        };
        one.next = (one.since + one.every()).max(now + rests);
        one.unseen = match came {
            Came::Unseen => one.unseen.saturating_add(1),
            Came::NotYet(_) | Came::IsSo => 0,
            Came::Done | Came::Stopped | Came::Nothing | Came::Never(_) | Came::Ended => one.unseen,
        };
        let is_heard = matches!(came, Came::IsSo | Came::Done);
        if came == Came::IsSo {
            one.heard.clone_from(&one.wish.is);
        }
        let over = match came {
            Came::Nothing => (one.in_vain >= IN_VAIN).then_some(Over::InVain),
            Came::Never(why) => Some(Over::Never(why)),
            Came::Ended => Some(Over::Ended),
            Came::Stopped => None,
            // What follows is still to be done, and Dardo may end before that: see [`Repeats::is_through`].
            Came::IsSo if !one.wish.goes_on() => one.wish.then.is_none().then_some(Over::IsSo),
            Came::Unseen => one.counts().then_some(Over::Enough),
            Came::NotYet(seen) => {
                one.seen = seen.or(one.seen.take());
                one.counts().then_some(Over::Enough)
            }
            Came::IsSo | Came::Done => one.counts().then_some(Over::Enough),
        };
        if over.is_some() || is_heard {
            self.last = Some((id.into(), now));
        }
        over.map(|over| (self.all.remove(at), over))
    }

    /// What it waited for was so, and what follows is done or told. It is over, unless they want it always.
    pub fn is_through(&mut self, id: &str) {
        self.all.retain(|one| one.id != id || one.wish.goes_on());
    }

    /// Its last look did not show the place where it would be seen, and they should hear of that: nobody else would tell
    /// them. They hear it once, until it was there again.
    pub fn is_out_of_sight(&self, id: &str) -> bool {
        self.position(id).is_some_and(|at| self.all[at].unseen == IN_VAIN)
    }

    pub fn has(&self, id: &str) -> bool {
        self.position(id).is_some()
    }

    /// Whether [`Repeats::ended`] has any.
    pub fn has_ended(&self, now: f64) -> bool {
        self.all.iter().any(|one| !self.is_at_it(one) && one.is_over(now))
    }

    /// Those that have gone on for as long, or as many times, as they wanted. One whose turn goes on stays for that.
    pub fn ended(&mut self, now: f64) -> Vec<Repeat> {
        let is_over = |one: &Repeat| !self.is_at_it(one) && one.is_over(now);
        let is_over: Vec<bool> = self.all.iter().map(is_over).collect();
        let (over, goes_on): (Vec<_>, Vec<_>) =
            mem::take(&mut self.all).into_iter().zip(is_over).partition(|one| one.1);
        self.all = goes_on.into_iter().map(|(one, _)| one).collect();
        let over: Vec<Repeat> = over.into_iter().map(|(one, _)| one).collect();
        self.last = over.last().map(|one| (one.id.clone(), now)).or(self.last.take());
        over
    }

    /// What the user changes, by voice or with the mouse. What this answers is one that they stopped.
    pub fn change(&mut self, id: &str, to: &RepeatTo, now: f64) -> Result<Option<Repeat>, Refused> {
        let at = self.position(id).ok_or(Refused::Gone)?;
        match to {
            RepeatTo::Stop => return Ok(Some(self.all.remove(at))),
            RepeatTo::Every(every) => in_range(*every)?,
            RepeatTo::Until(until) => has_time(until.as_ref(), now)?,
            RepeatTo::Now => {}
        }
        let one = &mut self.all[at];
        one.wish = one.wish.clone().after(to);
        match to {
            RepeatTo::Now => (one.next, one.at_once) = (now, true),
            RepeatTo::Every(_) => one.next = (one.since + one.every()).max(now),
            RepeatTo::Until(_) | RepeatTo::Stop => {}
        }
        Ok(None)
    }

    /// All that they had.
    pub fn stop_all(&mut self) -> Vec<Repeat> {
        mem::take(&mut self.all)
    }

    /// They said "stop", and nothing else goes on for them. Then it is to the one that does something just now, or to what
    /// they have just seen or heard of, and else to all of them. `or_all`: "cancel" is never to all.
    pub fn stop_said(&mut self, now: f64, or_all: bool) -> Vec<Repeat> {
        let just = self.last.take().filter(|(_, at)| (*at..=at + JUST).contains(&now));
        match self.acting.clone().or(just.map(|(id, _)| id)) {
            // It may have been over by then, and they mean none of the others.
            Some(id) => Vec::from_iter(self.position(&id).map(|at| self.all.remove(at))),
            None if or_all => self.stop_all(),
            None => vec![],
        }
    }

    /// This one does something for them from now on. `None`: that has ended.
    pub fn acts(&mut self, id: Option<&str>) {
        self.acting = id.map(String::from);
    }

    /// One does something just now, and does not only look.
    pub fn is_acting(&self) -> bool {
        self.acting.is_some()
    }

    /// This one does.
    pub fn is_doing(&self, id: &str) -> bool {
        self.acting.as_deref() == Some(id)
    }

    /// The computer slept, Dardo was not there, or somebody has set the clock. What was to be done or looked at meanwhile
    /// comes once.
    pub fn woke(&mut self, now: f64) {
        // A turn that nobody ended comes again.
        (self.turn, self.acting) = (None, None);
        for one in &mut self.all {
            one.next = one.next.min(now + one.every());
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
            next: Some(one.due_at(now)).filter(|at| at.is_finite()).unwrap_or(one.next),
            state: match held && one.due_at(now) <= now {
                _ if self.is_at_it(one) => RepeatState::Busy,
                true => RepeatState::Held,
                false => RepeatState::Waits,
            },
            until: one.wish.until(),
            app: one.wish.app.clone(),
            seen: one.seen.clone(),
            thing: one.wish.on.as_ref().map(|on| on.thing.clone()),
        };
        let mut all: Vec<Shown> = self.all.iter().map(shown).collect();
        all.sort_by(|a, b| {
            // One that rests has no time, and comes last.
            let rests = |one: &Shown| one.state == RepeatState::Waits && one.thing.is_some();
            let is_later = |one: &Shown| (one.state != RepeatState::Busy, rests(one));
            is_later(a).cmp(&is_later(b)).then(a.next.total_cmp(&b.next))
        });
        RepeatsNow { all }
    }

    /// For the model: what goes on, by the ids that it writes to change one.
    pub fn told(&self) -> Vec<String> {
        let told = |one: &Repeat| {
            let is = one.wish.is.iter().map(|is| format!(" until {}", quote(is)));
            let then = one.wish.then.iter().map(|then| format!(" then {}", quote(then)));
            let yes = match one.agreed() {
                Some(_) => "they said yes to that",
                None => "they are asked before each one",
            };
            let sends = one.message().into_iter().map(|message| format!(" {message}: {yes}"));
            let more: String = is.chain(then).chain(sends).collect();
            let Wish { kind, every, what, .. } = &one.wish;
            match kind {
                // What they read there has a name in it that is only theirs.
                RepeatKind::Watches => format!("{} waits{more}", one.id),
                _ => format!("{} every {every} s: {}{more}", one.id, quote(what)),
            }
        };
        // Its end has come, and what follows is done now.
        let is_through = |one: &&Repeat| self.is_doing(&one.id) && one.wish.then.is_some() && !one.wish.goes_on();
        self.all.iter().filter(|one| !is_through(one)).map(told).collect()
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

/// Whatever else goes on.
fn can_begin(wish: &Wish, now: f64) -> Result<(), Refused> {
    in_range(wish.every)?;
    has_time(wish.until.as_ref(), now)
}

fn has_time(until: Option<&RepeatUntil>, now: f64) -> Result<(), Refused> {
    let has = match until {
        Some(RepeatUntil::At(at)) => *at > now,
        Some(RepeatUntil::Times(times)) => *times > 0,
        Some(RepeatUntil::Is(_)) | None => true,
    };
    has.then_some(()).ok_or(Refused::NoTimeLeft)
}

fn is_the_same(one: &Wish, other: &Wish) -> bool {
    let is_of_the_same = match (&one.on, &other.on) {
        (Some(one), Some(other)) => one.thing == other.thing,
        _ => says_the_same(&one.what, &other.what),
    };
    one.kind == other.kind && is_of_the_same
}

/// "See whether Ada has written" and "see whether Ada has written." are one.
pub fn says_the_same(one: &str, other: &str) -> bool {
    let bare = |words: &str| -> String { words.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() };
    bare(one) == bare(other)
}

#[cfg(test)]
mod tests {
    use dardo_lines::repeating::Words;
    use serde_json::json;

    use super::*;

    const NOW: f64 = 1_800_000_000.0;
    const MINUTE: f64 = 60.0;

    fn wish(kind: RepeatKind, what: &str, every: u32) -> Wish {
        Wish {
            what: what.into(),
            short: None,
            kind,
            every,
            is: None,
            always: false,
            then: None,
            until: None,
            app: None,
            on: None,
            sends: None,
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
        for (kind, turn, speaks) in [
            (RepeatKind::Looks, Some(NOW), None),
            (RepeatKind::Does, Some(NOW), None),
            (RepeatKind::Tells, None, Some(NOW + 600.0)),
        ] {
            let mut repeats = Repeats::default();
            assert_eq!(repeats.begin(wish(kind, "it", 600), NOW).unwrap().id, "r_1");
            assert_eq!((repeats.wakes(NOW), repeats.speaks(NOW)), (turn, speaks), "{kind:?}");
            assert_eq!(repeats.due(NOW).is_some(), turn.is_some(), "{kind:?}");
        }
    }

    /// What was said, and whether it comes again.
    fn said(repeats: &mut Repeats, at: f64) -> Vec<(String, bool)> {
        let said = repeats.says(at, 0.0).into_iter();
        said.map(|(one, again)| (one.wish.what, again)).collect()
    }

    #[test]
    fn what_is_to_be_said_comes_at_its_times_whatever_else_goes_on() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(600), NOW).unwrap();
        repeats.start("r_1", NOW);
        repeats.begin(wish(RepeatKind::Tells, "get up", 60), NOW).unwrap();
        let twice = Wish {
            until: Some(RepeatUntil::Times(2)),
            ..wish(RepeatKind::Tells, "drink", 30)
        };
        repeats.begin(twice, NOW).unwrap();
        assert_eq!(said(&mut repeats, NOW + 29.0), []);
        assert_eq!(said(&mut repeats, NOW + 30.0), [("drink".into(), true)]);
        assert_eq!(repeats.speaks(NOW + 30.0), Some(NOW + 60.0));
        let both = [("get up".into(), true), ("drink".into(), false)];
        assert_eq!(said(&mut repeats, NOW + 60.0), both, "that was all they wanted of one");
        assert_eq!(repeats.all().len(), 2);
        assert_eq!(repeats.speaks(NOW + 60.0), Some(NOW + 120.0));
    }

    /// The model writes the same once more, and better.
    #[test]
    fn a_better_one_takes_the_place_of_another_also_when_there_is_room_for_no_more() {
        let mut repeats = Repeats::default();
        for n in 1..=MOST {
            repeats
                .begin(wish(RepeatKind::Tells, &n.to_string(), 600), NOW)
                .unwrap();
        }
        assert!(repeats.begin(looks(60), NOW).is_err());
        let better = repeats.begin_instead("r_3", looks(60), None, NOW).unwrap().id.clone();
        // Refused, it leaves that one as it is.
        assert!(repeats.begin_instead("r_4", looks(1), None, NOW).is_err());
        assert!(
            repeats.begin_instead("r_3", looks(60), None, NOW).is_err(),
            "it has gone"
        );
        assert_eq!(repeats.all().len(), MOST);
        assert_eq!(
            (repeats.has("r_3"), repeats.has("r_4"), repeats.has(&better)),
            (false, true, true)
        );
    }

    /// See whether Ada has written, and open what she wrote: all of it in the words of one job.
    fn job(every: u32) -> Wish {
        let what = "see whether Ada has written and, if so, open her message";
        wish(RepeatKind::Does, what, every)
    }

    /// The job is in its turn when the look takes its place, and that turn may end in any way.
    #[test]
    fn a_turn_of_what_has_gone_ends_nothing_of_what_came_in_its_place() {
        for came in [Came::Done, Came::Stopped, Came::Nothing] {
            let mut repeats = Repeats::default();
            repeats.begin(job(60), NOW).unwrap();
            repeats.start("r_1", NOW).unwrap();
            let once = Wish {
                until: Some(RepeatUntil::Times(1)),
                ..looks(60)
            };
            repeats.begin_instead("r_1", once, None, NOW + 5.0).unwrap();
            assert_eq!(repeats.due(NOW + 6.0), None, "one at a time");
            assert_eq!(repeats.came("r_1", came.clone(), NOW + 20.0), None, "{came:?}");
            let over = turn(&mut repeats, NOW + 20.0, 1.0, Came::NotYet(None));
            assert_eq!(over, Some(Over::Enough), "{came:?}: it looks at once, and once");
        }
    }

    /// They ask for it once more while it goes on, and the model writes it as a job first, as the last time.
    #[test]
    fn the_same_look_goes_on_once_also_when_a_job_came_before_it() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(60), NOW).unwrap();
        repeats.begin(job(60), NOW + 600.0).unwrap();
        repeats.begin_instead("r_2", looks(60), None, NOW + 601.0).unwrap();
        let all: Vec<&str> = repeats.all().iter().map(|one| one.id.as_str()).collect();
        assert_eq!(all, ["r_1"]);
    }

    fn every(line: &str) -> Every {
        let Some(Ok(line)) = dardo_lines::Grammar::default().read(line) else {
            panic!("no line")
        };
        match line.verb {
            dardo_lines::Verb::Repeat(dardo_lines::repeating::Repeating::Begins(every)) => *every,
            _ => panic!("{line:?}"),
        }
    }

    fn message(to: &str, words: &str) -> Message {
        Message {
            to: to.into(),
            app: "WhatsApp".into(),
            words: Words::Same(words.into()),
        }
    }

    /// The yes to the message of one, by its id.
    fn yes(repeats: &Repeats, id: &str) -> Option<Message> {
        let one = repeats.all().iter().find(|one| one.id == id);
        one.expect("it goes on").agreed().cloned()
    }

    /// A line of a model can hold anything, and so can what it has read.
    #[test]
    fn only_a_yes_of_theirs_lets_a_message_go_by_itself() {
        let mut repeats = Repeats::default();
        let line = "every 600 do \"ask Ada\" to \"Ada\" by \"WhatsApp\" saying \"How is it going?\"";
        let line = every(line);
        let ada = line.sends.clone().unwrap();
        repeats.begin(Wish::of(line, |_, _| NOW), NOW).unwrap();
        assert_eq!(yes(&repeats, "r_1"), None);
        assert!(repeats.agrees("r_1", ada.clone()));
        assert_eq!(yes(&repeats, "r_1"), Some(ada.clone()));
        assert!(!repeats.agrees("r_2", ada), "they have stopped that one");
    }

    #[test]
    fn a_yes_ends_with_its_repeat_and_goes_to_no_other() {
        let ada = message("Ada", "How is it going?");
        let job = || wish(RepeatKind::Does, "ask Ada", 600);
        let begun = || {
            let mut repeats = Repeats::default();
            repeats.begin_doubtless(job(), Some(ada.clone()), NOW).unwrap();
            repeats
        };
        assert_eq!(yes(&begun(), "r_1"), Some(ada.clone()));
        // It was stopped, and begins once more.
        let mut repeats = begun();
        repeats.change("r_1", &RepeatTo::Stop, NOW).unwrap();
        repeats.begin(job(), NOW).unwrap();
        assert_eq!(yes(&repeats, "r_2"), None);
        // The same job in a line that says nothing of the message. Or a better one that takes its place.
        let mut repeats = begun();
        repeats.begin(job(), NOW).unwrap();
        assert_eq!(yes(&repeats, "r_1"), None);
        let mut repeats = begun();
        repeats.begin_instead("r_1", looks(60), None, NOW).unwrap();
        assert_eq!(yes(&repeats, "r_2"), None);
        // How often and until when they change with the mouse, and the message stays.
        let mut repeats = begun();
        repeats.change("r_1", &RepeatTo::Every(300), NOW).unwrap();
        repeats.change("r_1", &RepeatTo::Until(None), NOW).unwrap();
        assert_eq!(yes(&repeats, "r_1"), Some(ada));
    }

    /// Both are "Send the message" for whoever wrote the lines.
    #[test]
    fn the_same_job_for_somebody_else_is_another_one() {
        let mut repeats = Repeats::default();
        let job = || wish(RepeatKind::Does, "send the message", 600);
        let [ada, theo] = ["Ada", "Theo"].map(|who| message(who, "How is it going?"));
        repeats.begin_doubtless(job(), Some(ada.clone()), NOW).unwrap();
        repeats.begin_doubtless(job(), Some(theo.clone()), NOW).unwrap();
        assert_eq!(
            [yes(&repeats, "r_1"), yes(&repeats, "r_2")],
            [Some(ada.clone()), Some(theo)]
        );
        // Other words for Ada are the same one, and only the yes to these counts.
        let other = message("Ada", "Are you there?");
        for said in [&ada, &other] {
            let there = repeats.agreed_for(&job(), said).unwrap();
            assert_eq!((&*there.id, there.agreed()), ("r_1", Some(&ada)));
        }
        assert!(
            repeats
                .agreed_for(&job(), &message("Nora", "How is it going?"))
                .is_none()
        );
        repeats.begin_doubtless(job(), Some(other.clone()), NOW).unwrap();
        assert_eq!((repeats.all().len(), yes(&repeats, "r_1")), (2, Some(other)));
    }

    /// "Now every five": nothing goes out for that before its time.
    #[test]
    fn one_that_goes_on_otherwise_keeps_its_turn() {
        let mut repeats = Repeats::default();
        let job = |every: u32| wish(RepeatKind::Does, "ask Ada", every);
        let ada = message("Ada", "How is it going?");
        repeats.begin_doubtless(job(600), Some(ada.clone()), NOW).unwrap();
        repeats.start("r_1", NOW).unwrap();
        repeats.came("r_1", Came::Done, NOW + 5.0);
        repeats.goes_on_as("r_1", job(300), NOW + 60.0).unwrap();
        assert!(repeats.due(NOW + 290.0).is_none());
        assert_eq!(repeats.due(NOW + 300.0).unwrap().id, "r_1");
        assert_eq!(yes(&repeats, "r_1"), Some(ada));
        assert_eq!(repeats.goes_on_as("r_1", job(1), NOW), Err(Refused::TooOften));
        assert_eq!(repeats.goes_on_as("r_7", job(60), NOW), Err(Refused::Gone));
    }

    /// Whatever lets it do more than they said yes to, and nothing else.
    #[test]
    fn it_is_known_where_a_change_goes_beyond_what_they_agreed_to() {
        use RepeatTo::{Every, Now, Until};
        let until = |until: RepeatUntil| Until(Some(until));
        let is = |is: &str| until(RepeatUntil::Is(is.into()));
        let at = |at: f64| until(RepeatUntil::At(at));
        let begun = Wish {
            is: Some("Ada has answered".into()),
            until: Some(RepeatUntil::At(NOW + 3600.0)),
            ..wish(RepeatKind::Does, "ask Ada", 600)
        };
        for to in [Now, Every(600), Every(900), at(NOW + 60.0)] {
            assert_eq!(begun.clone().after(&to).goes_beyond(&begun), [], "{to:?}");
        }
        for to in [
            Every(300),
            at(NOW + 7200.0),
            Until(None),
            is("Theo has answered"),
            is("Ada has answered"),
        ] {
            let beyond = begun.clone().after(&to).goes_beyond(&begun);
            assert!(!beyond.is_empty(), "{to:?}");
        }
        assert_eq!(begun.clone().after(&Every(300)).goes_beyond(&begun), [Every(300)]);
        assert_eq!(
            begun.clone().after(&at(NOW + 7200.0)).goes_beyond(&begun),
            [at(NOW + 7200.0)]
        );
        let times = |times: u32| Wish {
            until: Some(RepeatUntil::Times(times)),
            ..wish(RepeatKind::Does, "ask Ada", 600)
        };
        assert_eq!(times(3).goes_beyond(&times(5)), []);
        assert_eq!(times(5).goes_beyond(&times(3)), [until(RepeatUntil::Times(5))]);
        // It had no end, so whatever ends it is less.
        let endless = wish(RepeatKind::Does, "ask Ada", 600);
        assert_eq!(begun.goes_beyond(&endless), []);
        assert_eq!(endless.goes_beyond(&begun), [Until(None), Until(None)]);
    }

    #[test]
    fn whoever_wants_each_question_has_said_yes_to_none() {
        let mut repeats = Repeats::default();
        let job = wish(RepeatKind::Does, "ask Ada", 600);
        repeats
            .begin_doubtless(job, Some(message("Ada", "How is it going?")), NOW)
            .unwrap();
        repeats.asks_each_time("r_1");
        assert_eq!(yes(&repeats, "r_1"), None);
        let one = repeats.get("r_1").unwrap();
        assert!(one.asks_each && repeats.get("r_2").is_none());
        assert_eq!(
            one.message(),
            Some(&message("Ada", "How is it going?")),
            "its words stay"
        );
        // The same for somebody else is another one.
        let him = Wish {
            sends: Some(message("Theo", "How is it going?")),
            ..wish(RepeatKind::Does, "ask Ada", 600)
        };
        assert_eq!(repeats.begin_doubtless(him, None, NOW).unwrap().id, "r_2");
    }

    /// The question said that it goes out now, and again until that is so.
    #[test]
    fn what_they_said_yes_to_is_not_doubted() {
        let until = Wish {
            is: Some("Ada has answered".into()),
            ..wish(RepeatKind::Does, "ask Ada", 600)
        };
        let mut repeats = Repeats::default();
        assert_eq!(repeats.can_begin(&until, None, NOW), Ok(()));
        repeats
            .begin_doubtless(until, Some(message("Ada", "How is it going?")), NOW)
            .unwrap();
        let told = "r_1 every 600 s: \"ask Ada\" until \"Ada has answered\" to \"Ada\" by \"WhatsApp\" saying \
                    \"How is it going?\": they said yes to that";
        assert_eq!(repeats.told(), [told]);
    }

    /// Nobody wants to hear all at once in the morning that they have sat for too long. The pizza is another matter.
    #[test]
    fn what_comes_once_is_said_late_and_what_comes_again_is_not() {
        let morning = NOW + 9.0 * 60.0 * MINUTE;
        for (until, comes) in [(None, false), (Some(3), false), (Some(1), true)] {
            let mut repeats = Repeats::default();
            let one = Wish {
                until: until.map(RepeatUntil::Times),
                ..wish(RepeatKind::Tells, "take out the pizza", 1200)
            };
            repeats.begin(one, NOW).unwrap();
            repeats.woke(morning);
            assert_eq!(said(&mut repeats, morning).len(), usize::from(comes), "{until:?}");
            let goes_on = repeats.shown(false, morning).all.pop().map(|one| (one.next, one.until));
            let as_before = (morning + 1200.0, until.map(RepeatUntil::Times));
            assert_eq!(goes_on, (!comes).then_some(as_before));
        }
        // A moment late is not late, and neither is what waited while they talked.
        for (at, held, comes) in [
            (LATE, 0.0, 1),
            (LATE + 1.0, 0.0, 0),
            (LATE + 300.0, 300.0, 1),
            (LATE + 301.0, 300.0, 0),
        ] {
            let mut repeats = Repeats::default();
            repeats.begin(wish(RepeatKind::Tells, "get up", 1200), NOW).unwrap();
            assert_eq!(repeats.says(NOW + 1200.0 + at, held).len(), comes, "{at} {held}");
        }
    }

    #[test]
    fn they_hear_once_that_the_place_is_not_to_be_seen() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(600), NOW).unwrap();
        let mut at = NOW;
        let mut hears = |came: Came| {
            assert_eq!(turn(&mut repeats, at, 1.0, came), None, "it goes on");
            at += 600.0;
            repeats.is_out_of_sight("r_1")
        };
        // They have just asked for it, and can open that app.
        assert!(hears(Came::Unseen));
        assert!((0..20).all(|_| !hears(Came::Unseen)));
        // It was there again: another page stands there for a while now and then.
        assert!(!hears(Came::NotYet(None)));
        assert!((0..4).all(|_| !hears(Came::Unseen)));
        assert!(!hears(Came::Nothing), "that says nothing of the place");
        assert!(hears(Came::Unseen));
        assert!(!hears(Came::Unseen));
    }

    #[test]
    fn a_stop_is_to_what_has_just_come_and_else_to_all() {
        let began = || {
            let mut repeats = Repeats::default();
            repeats.begin(looks(600), NOW).unwrap();
            turn(&mut repeats, NOW, 1.0, Came::NotYet(None));
            repeats
                .begin(wish(RepeatKind::Tells, "get up", 600), NOW + 2.0)
                .unwrap();
            repeats
                .begin(wish(RepeatKind::Does, "reload the page", 900), NOW + 4.0)
                .unwrap();
            repeats
        };
        let stops = |repeats: &mut Repeats, at: f64| -> Vec<String> {
            repeats.stop_said(at, true).into_iter().map(|one| one.id).collect()
        };
        // The one that has just begun, and then all that are left.
        let mut repeats = began();
        assert_eq!(stops(&mut repeats, NOW + 10.0), ["r_3"]);
        assert_eq!(stops(&mut repeats, NOW + 11.0), ["r_1", "r_2"]);
        assert_eq!(stops(&mut repeats, NOW + 12.0), [""; 0]);
        // What was said just now, and not what only looked after that.
        let mut repeats = began();
        assert_eq!(turn(&mut repeats, NOW + 300.0, 1.0, Came::Done), None);
        assert_eq!(repeats.says(NOW + 602.0, 0.0).len(), 1);
        assert_eq!(turn(&mut repeats, NOW + 610.0, 1.0, Came::NotYet(None)), None);
        assert_eq!(stops(&mut repeats, NOW + 620.0), ["r_2"]);
        // What does something at that moment, also because what it looked for is so.
        for id in ["r_1", "r_3"] {
            let mut repeats = began();
            assert_eq!(repeats.says(NOW + 602.0, 0.0).len(), 1);
            repeats.acts(Some(id));
            assert!(repeats.is_acting());
            assert_eq!(stops(&mut repeats, NOW + 605.0), [id]);
        }
        // What it found has just come, and that one is over. The others are not meant.
        let mut repeats = began();
        assert_eq!(turn(&mut repeats, NOW + 5.0, 1.0, Came::Done), None);
        assert!(turn(&mut repeats, NOW + 600.0, 1.0, Came::IsSo).is_some());
        assert_eq!(stops(&mut repeats, NOW + 605.0), [""; 0]);
        assert_eq!(stops(&mut repeats, NOW + 606.0), ["r_2", "r_3"]);
        // Nothing has come for a while. "Cancel" is to what an app asks then.
        let later = NOW + 4.0 + JUST + 1.0;
        assert_eq!(stops(&mut began(), later), ["r_1", "r_2", "r_3"]);
        assert!(began().stop_said(later, false).is_empty());
        assert_eq!(began().stop_said(NOW + 10.0, false).len(), 1);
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
        repeats.begin(looks(60), NOW).unwrap();
        repeats
            .begin(wish(RepeatKind::Does, "reload the page", 30), NOW)
            .unwrap();
        for _ in 0..2 {
            turn(&mut repeats, NOW, 0.0, Came::NotYet(None));
        }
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
        repeats
            .begin(wish(RepeatKind::Does, "reload the page", 30), NOW)
            .unwrap();
        repeats.begin(looks(600), NOW + 1.0).unwrap();
        let is_look = |one: &Repeat| one.wish.kind == RepeatKind::Looks;
        assert_eq!(repeats.due_of(NOW + 1.0, is_look).unwrap().id, "r_2");
        assert_eq!(repeats.due(NOW + 1.0).unwrap().id, "r_1");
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
        assert_eq!(next(&repeats, NOW + 61.0), AWAY);
        assert_eq!(turn(&mut repeats, NOW + 181.0, 1.0, Came::Stopped), None);
        assert_eq!(turn(&mut repeats, NOW + 241.0, 1.0, Came::Done), Some(Over::Enough));

        let until_then = Wish {
            until: Some(RepeatUntil::At(NOW + 90.0)),
            ..wish(RepeatKind::Does, "reload that page", 60)
        };
        repeats.begin(until_then, NOW).unwrap();
        assert_eq!(turn(&mut repeats, NOW, 1.0, Came::Done), None);
        assert_eq!(next(&repeats, NOW + 1.0), 59.0);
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
        let mut now = NOW;
        // When it comes the next time, in minutes after a turn that ended then.
        let mut next = |repeats: &mut Repeats, came: Came| {
            let over = turn(repeats, now, 0.0, came);
            let comes = repeats.all().first().map(|one| (one.next - now) / MINUTE);
            now += comes.unwrap_or_default() * MINUTE;
            (over, comes)
        };
        for _ in 0..2 {
            for minutes in [2.0, 4.0, 8.0, 16.0] {
                assert_eq!(next(&mut repeats, Came::Nothing), (None, Some(minutes)));
            }
            let is_well = next(&mut repeats, Came::NotYet(None));
            assert_eq!(is_well, (None, Some(1.0)), "it counts anew");
        }
        for _ in 0..4 {
            assert_eq!(next(&mut repeats, Came::Nothing).0, None);
        }
        assert_eq!(next(&mut repeats, Came::Nothing), (Some(Over::InVain), None));
    }

    /// Every hour is soon enough for whoever was away.
    #[test]
    fn what_comes_seldom_does_not_wait_any_longer_after_a_turn_in_vain() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(3600), NOW).unwrap();
        turn(&mut repeats, NOW, 1.0, Came::Nothing);
        assert_eq!(repeats.all()[0].next, NOW + 3600.0);
    }

    /// Its model takes no pictures, for one: the next look would come to the same.
    #[test]
    fn it_ends_at_once_when_nobody_could_the_next_time_either() {
        let mut repeats = Repeats::default();
        repeats.begin(looks(60), NOW).unwrap();
        let why = || "It takes no pictures.".to_owned();
        let over = turn(&mut repeats, NOW, 1.0, Came::Never(why()));
        assert_eq!(over, Some(Over::Never(why())));
        assert!(repeats.all().is_empty());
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

    /// "When 99 % is used, open the terminal", written as a job, opens it now.
    #[test]
    fn a_job_until_something_is_so_is_written_twice() {
        let reload = |every| Wish {
            is: Some("There are tickets".into()),
            ..wish(RepeatKind::Does, "reload the page", every)
        };
        let mut repeats = Repeats::default();
        for at in [NOW, NOW + 700.0] {
            assert_eq!(repeats.begin(reload(60), at), Err(Refused::AtOnce));
            assert!(repeats.all().is_empty());
        }
        repeats.begin(reload(60), NOW + 705.0).unwrap();
        assert_eq!(repeats.due(NOW + 705.0).unwrap().id, "r_1");
        repeats.begin(reload(90), NOW + 900.0).unwrap();
        assert_eq!(repeats.all().len(), 1, "it goes on already");
        let another = Wish {
            what: "write to Ada".into(),
            ..reload(60)
        };
        assert_eq!(repeats.begin(another, NOW + 901.0), Err(Refused::AtOnce));
        // Two in one answer are refused both, and written again both begin, in whatever words.
        let mut repeats = Repeats::default();
        let ring = |what: &str| Wish {
            what: what.into(),
            is: Some("Ada has written".into()),
            ..reload(60)
        };
        for (what, is_refused) in [
            ("reload the page", true),
            ("ring", true),
            ("reload the page", false),
            ("ring now", false),
        ] {
            let wish = if what.starts_with("ring") {
                ring(what)
            } else {
                reload(60)
            };
            assert_eq!(repeats.begin(wish, NOW).is_err(), is_refused, "{what}");
        }
        assert_eq!(repeats.all().len(), 2);
        // Nobody asks about a job without such an end, nor about a look.
        repeats.begin(wish(RepeatKind::Does, "drink", 60), NOW).unwrap();
        repeats.begin(looks(60), NOW).unwrap();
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
    fn a_yes_outlives_a_restart_and_what_an_older_version_kept_has_none() {
        let mut repeats = Repeats::default();
        let ada = message("Ada", "How is it going?");
        repeats
            .begin_doubtless(wish(RepeatKind::Does, "ask Ada", 600), Some(ada.clone()), NOW)
            .unwrap();
        let Value::Array(kept) = serde_json::to_value(repeats.all()).unwrap() else {
            panic!("a list")
        };
        assert_eq!(yes(&Repeats::read(kept), "r_1"), Some(ada));
        // As 0.5.7 writes one that sends.
        let before = json!({
            "id": "r_4", "what": "ask Ada how it is going", "kind": "does", "every": 600, "always": false,
            "asked": NOW, "since": NOW, "next": NOW, "in_vain": 0, "unseen": 4,
        });
        assert_eq!(yes(&Repeats::read(vec![before]), "r_4"), None);
    }

    /// Her answer may stand between two of them.
    #[test]
    fn the_first_message_says_what_came_after_they_had_asked() {
        let mut repeats = Repeats::default();
        let sales = Message {
            words: Words::New("today's sales".into()),
            ..message("Ada", "")
        };
        repeats
            .begin_doubtless(wish(RepeatKind::Does, "send Ada the sales", 600), Some(sales), NOW)
            .unwrap();
        assert_eq!(repeats.all()[0].sent, None);
        repeats.sent("r_1", "1200 until now".into(), NOW + 5.0);
        repeats.sent("r_1", "1300 until now".into(), NOW + 605.0);
        repeats.sent("r_9", "It is over".into(), NOW);
        let first = |repeats: &Repeats| {
            let sent = repeats.all()[0].sent.clone().unwrap();
            (sent.at, sent.words)
        };
        assert_eq!(first(&repeats), (NOW + 5.0, "1200 until now".into()));
        let kept = serde_json::to_string(repeats.all()).unwrap();
        assert!(!kept.contains("1200"), "nothing typed is kept: {kept}");
        let again = Repeats::read(serde_json::from_str(&kept).unwrap());
        assert_eq!(first(&again), (NOW + 5.0, String::new()));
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
        // Nobody has just asked for one that was there before.
        let before = repeats.all().iter().map(|one| Repeat {
            at_once: false,
            ..one.clone()
        });
        assert_eq!(again.all(), before.collect::<Vec<_>>());

        // A night later: one look, and a reminder that begins anew.
        let morning = NOW + 9.0 * 60.0 * MINUTE;
        let mut again = Repeats::read(kept);
        again.woke(morning);
        assert_eq!(again.due(morning).unwrap().id, "r_1");
        turn(&mut again, morning, 1.0, Came::NotYet(None));
        assert!(again.due(morning + 1.0).is_none());
        assert_eq!(said(&mut again, morning + 1.0), []);
        assert_eq!(again.speaks(morning + 1.0), Some(morning + 3001.0));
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
        let line = every(
            "every 30 look \"See how much is used\" until \"It is 99 % or more\" then \"Change the account\" until 22:00",
        );
        let wish = Wish::of(line, |hour, minute| {
            NOW + f64::from(hour) * 60.0 * MINUTE + f64::from(minute)
        });
        assert_eq!(
            wish.words(),
            "See how much is used\nIt is 99 % or more\nChange the account"
        );
        assert_eq!(wish.until(), Some(RepeatUntil::At(NOW + 22.0 * 60.0 * MINUTE)));
        let mut repeats = Repeats::default();
        repeats.begin(wish, NOW).unwrap();
        assert_eq!(
            repeats.told(),
            ["r_1 every 30 s: \"See how much is used\" until \"It is 99 % or more\" then \"Change the account\""]
        );
        // That comes before the time does. It stays until what follows is done.
        assert_eq!(turn(&mut repeats, NOW, 1.0, Came::IsSo), None);
        assert!(kept(&repeats).get("r_1").unwrap().has_been_so());
        repeats.is_through("r_1");
        assert!(repeats.all().is_empty());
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
        repeats.begin(looks(60), NOW).unwrap();
        turn(&mut repeats, NOW, 1.0, Came::NotYet(None));
        let earlier = NOW - 24.0 * 60.0 * MINUTE;
        repeats.woke(earlier);
        assert!(repeats.due(earlier + 59.0).is_none());
        assert_eq!(said(&mut repeats, earlier + 59.0), []);
        assert_eq!(repeats.due(earlier + 60.0).unwrap().id, "r_2");
        assert_eq!(said(&mut repeats, earlier + 60.0), [("drink".into(), true)]);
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

    /// As Dardo has them when it starts again.
    fn kept(repeats: &Repeats) -> Repeats {
        let kept = serde_json::to_string(repeats.all()).unwrap();
        Repeats::read(serde_json::from_str(&kept).unwrap())
    }

    /// Dardo is closed between a message and the end of its turn. It has gone out all the same.
    #[test]
    fn a_restart_right_after_a_message_sends_no_other() {
        let mut repeats = Repeats::default();
        let ask = wish(RepeatKind::Does, "ask Ada", 600);
        repeats
            .begin_doubtless(ask, Some(message("Ada", "How is it going?")), NOW)
            .unwrap();
        repeats.start("r_1", NOW);
        repeats.sent("r_1", "How is it going?".into(), NOW + 5.0);
        let mut again = kept(&repeats);
        again.woke(NOW + 10.0);
        assert!(again.due(NOW + 10.0).is_none());
        assert!(again.due(NOW + 600.0).is_some());
    }

    /// "Each time Ada writes, answer her": also when Dardo ends before the answer is out, or says that it is.
    #[test]
    fn what_was_so_stands_on_the_disk_before_its_message_goes() {
        let each = Wish {
            always: true,
            then: Some("answer her".into()),
            ..looks(60)
        };
        let mut repeats = Repeats::default();
        let begins = |repeats: &mut Repeats, now: f64| {
            let answer = Some(message("Ada", "I am driving"));
            repeats.begin_doubtless(each.clone(), answer, now).unwrap().id.clone()
        };
        let has_been_so = |repeats: &Repeats| kept(repeats).get("r_1").unwrap().has_been_so();
        begins(&mut repeats, NOW);
        turn(&mut repeats, NOW, 1.0, Came::NotYet(None));
        assert!(!has_been_so(&repeats));
        turn(&mut repeats, NOW + 60.0, 1.0, Came::IsSo);
        assert!(has_been_so(&repeats));
        // What is not so now, or not in sight, was so all the same, and so it is when they say the same once more.
        turn(&mut repeats, NOW + 120.0, 1.0, Came::NotYet(None));
        turn(&mut repeats, NOW + 180.0, 1.0, Came::Unseen);
        assert_eq!(begins(&mut repeats, NOW + 200.0), "r_1");
        assert!(has_been_so(&repeats));
        // They want it each time, so it goes on.
        repeats.is_through("r_1");
        // Nobody has heard of what they look for from now on.
        let theo = RepeatTo::Until(Some(RepeatUntil::Is("Theo has written".into())));
        repeats.change("r_1", &theo, NOW + 210.0).unwrap();
        assert!(!has_been_so(&repeats));
    }

    /// "Twice" is two messages, whatever happens to their turns.
    #[test]
    fn so_many_times_are_no_more_messages() {
        let twice = Wish {
            until: Some(RepeatUntil::Times(2)),
            ..wish(RepeatKind::Does, "ask Ada", 600)
        };
        let begun = || {
            let mut repeats = Repeats::default();
            repeats
                .begin_doubtless(twice.clone(), Some(message("Ada", "How is it going?")), NOW)
                .unwrap();
            repeats
        };
        let sends = |repeats: &mut Repeats, now: f64| {
            repeats.start("r_1", now);
            repeats.sent("r_1", String::new(), now + 5.0);
        };
        let mut repeats = begun();
        sends(&mut repeats, NOW);
        assert_eq!(repeats.came("r_1", Came::Done, NOW + 10.0), None);
        sends(&mut repeats, NOW + 600.0);
        let over = repeats.came("r_1", Came::Done, NOW + 610.0);
        assert_eq!(over.map(|(_, why)| why), Some(Over::Enough));
        // They stop each turn once its message is out, or Dardo is closed then.
        let stops = |mut repeats: Repeats, now: f64| {
            repeats.came("r_1", Came::Stopped, now);
            repeats
        };
        let closes = |repeats: Repeats, _: f64| kept(&repeats);
        for ends in [&stops as &dyn Fn(Repeats, f64) -> Repeats, &closes] {
            let mut repeats = begun();
            for now in [NOW, NOW + 600.0] {
                assert!(!repeats.has_ended(now));
                sends(&mut repeats, now);
                repeats = ends(repeats, now + 10.0);
            }
            assert!(repeats.has_ended(NOW + 620.0));
            assert_eq!(repeats.ended(NOW + 620.0).len(), 1);
        }
    }

    /// Nobody may have looked since. So they are asked again, and a new yes is good for as many.
    #[test]
    fn one_yes_is_good_for_so_many_messages() {
        let ada = message("Ada", "How is it going?");
        let mut repeats = Repeats::default();
        repeats
            .begin_doubtless(wish(RepeatKind::Does, "ask Ada", 600), Some(ada.clone()), NOW)
            .unwrap();
        let sends = |repeats: &mut Repeats, messages: u32| {
            (0..messages).for_each(|_| repeats.sent("r_1", String::new(), NOW));
            let one = repeats.get("r_1").unwrap();
            (one.has_to_ask(), one.sent.as_ref().unwrap().times)
        };
        assert_eq!(sends(&mut repeats, ONE_YES - 1), (false, ONE_YES - 1));
        let mut again = kept(&repeats);
        assert_eq!(sends(&mut again, 1), (true, ONE_YES));
        assert!(kept(&again).get("r_1").unwrap().has_to_ask());
        assert!(again.agrees("r_1", ada));
        assert_eq!(sends(&mut again, ONE_YES - 1), (false, 2 * ONE_YES - 1));
        assert_eq!(sends(&mut again, 1), (true, 2 * ONE_YES));
    }

    #[test]
    fn without_another_yes_it_only_looks() {
        let answered = Some("Ada has answered".to_owned());
        let does = Wish {
            is: answered.clone(),
            ..wish(RepeatKind::Does, "ask Ada", 600)
        };
        let then = Wish {
            is: answered.clone(),
            always: true,
            then: Some("thank Ada".into()),
            ..wish(RepeatKind::Looks, "see whether Ada has answered", 600)
        };
        for (sends, what) in [(does, "Ada has answered"), (then, "see whether Ada has answered")] {
            let mut repeats = Repeats::default();
            let begun = repeats.begin_doubtless(sends.clone(), Some(message("Ada", "Thank you")), NOW);
            begun.unwrap();
            repeats.sends_no_more("r_1");
            let looks = Wish {
                is: answered.clone(),
                always: sends.always,
                ..wish(RepeatKind::Looks, what, 600)
            };
            let one = &repeats.all()[0];
            assert_eq!((&one.wish, one.agreed()), (&looks, None));
        }
        // There is nothing to look for.
        let mut repeats = Repeats::default();
        let begun = repeats.begin_doubtless(
            wish(RepeatKind::Does, "ask Ada", 600),
            Some(message("Ada", "Hello")),
            NOW,
        );
        begun.unwrap();
        repeats.sends_no_more("r_1");
        assert!(repeats.all().is_empty());
    }
}

//! What waits to be told, and what went out lately.

use std::mem;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use dardo_kernel::config::Env;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::consent::Consent;
use crate::event::{self, About, Event};
use crate::letter::Letter;
use crate::lists::{Ended, Kind};

/// What waits goes out this often, and no more.
pub const EVERY: Duration = Duration::from_secs(5 * 60);
/// It does not grow without end: the oldest go.
const WAIT: usize = 200;
/// So many of the last ones they can read.
const READ: usize = 20;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Whether this Dardo may ask at all. `has_place`: whoever built it named where it goes. Whoever
/// sets `DO_NOT_TRACK` has said no to every program on their computer.
pub fn may_be_told(has_place: bool, env: &Env) -> bool {
    let said = env.get("DO_NOT_TRACK").map(|said| said.trim().to_lowercase());
    let said_no = said.is_some_and(|said| !matches!(said.as_str(), "" | "0" | "false" | "no" | "off"));
    has_place && !said_no
}

/// One that went out, letter for letter. It stays on this computer, for them to read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sent {
    /// In seconds since 1970. Nobody is told that.
    pub at: u64,
    pub letter: Value,
    /// Whether somebody said that it got there. `None`: nobody knows yet.
    pub arrived: Option<bool>,
}

impl Sent {
    /// What it was about, and how that ended when it was something that they asked for.
    pub fn about(&self) -> (Option<Kind>, Option<Ended>) {
        let word = |place: &str| self.letter.pointer(place)?.as_str();
        let ended = word("/properties/ended").and_then(Ended::named);
        (word("/event").and_then(Kind::named), ended)
    }
}

/// What one looks like, for who has sent none yet: made as every other one is.
pub fn example() -> Sent {
    Sent {
        at: 0,
        letter: event::example().as_json().clone(),
        arrived: None,
    }
}

/// What goes out in one go.
#[derive(Debug, Clone, PartialEq)]
pub struct Batch(Vec<Letter>);

impl Batch {
    pub fn letters(&self) -> &[Letter] {
        &self.0
    }
}

impl From<Letter> for Batch {
    fn from(letter: Letter) -> Batch {
        Batch(vec![letter])
    }
}

/// Their consent is with their settings, and every question here is asked with it: what they say
/// holds at once, and nobody can forget it.
#[derive(Debug)]
pub struct Usage {
    about: About,
    is_allowed: bool,
    /// Without a number: they get the one that is good when they go out.
    waiting: Vec<Event>,
    /// From the oldest.
    sent: Arc<Vec<Sent>>,
    /// The last day that was told, counted from the first of 1970.
    day: Option<u64>,
}

impl Usage {
    /// `is_allowed`: see [`may_be_told`]. `sent`: what went out before this Dardo was opened.
    pub fn new(about: About, is_allowed: bool, sent: Vec<Sent>) -> Usage {
        Usage {
            about,
            is_allowed,
            waiting: vec![],
            sent: Arc::new(sent),
            day: None,
        }
    }

    /// Whether this Dardo may tell anything at all: see [`may_be_told`].
    pub fn is_allowed(&self) -> bool {
        self.is_allowed
    }

    /// Nobody asked them yet, and this Dardo may.
    pub fn may_ask(&self, consent: Consent) -> bool {
        self.is_allowed && consent == Consent::NotAsked
    }

    pub fn is_on(&self, consent: Consent) -> bool {
        self.is_allowed && matches!(consent, Consent::Yes(..))
    }

    /// From the oldest.
    pub fn sent(&self) -> Arc<Vec<Sent>> {
        self.sent.clone()
    }

    /// They want nothing kept of what they did, and what waits is that, too.
    pub fn forget_sent(&mut self) {
        self.sent = Arc::default();
        self.waiting.clear();
    }

    /// They answered, and this is what they said from now on. A no throws the number away that a
    /// yes had, and what waited for it. An error is why there can be no number for a yes.
    pub fn answer(&mut self, yes: bool, now: SystemTime) -> Result<Consent, String> {
        let said = if yes { Consent::yes(now)? } else { Consent::No };
        self.waiting.clear();
        self.day = None;
        Ok(said)
    }

    pub fn tell(&mut self, consent: Consent, event: Event) {
        if self.is_on(consent) {
            self.waiting.push(event);
            self.waiting.drain(..self.waiting.len().saturating_sub(WAIT));
        }
    }

    /// It runs, which is told once a day.
    pub fn runs(&mut self, consent: Consent, now: SystemTime) {
        let day = seconds(now) / DAY.as_secs();
        if self.is_on(consent) && self.day != Some(day) {
            self.day = Some(day);
            self.tell(consent, Event::Day);
        }
    }

    /// All that waits, to be sent now. `None`: nothing does, or they said no meanwhile. In another
    /// month `consent` has a new number then, and what waited goes out under that one, so that
    /// nobody sees the two together.
    pub fn batch(&mut self, consent: &mut Consent, now: SystemTime) -> Option<Batch> {
        let waiting = mem::take(&mut self.waiting);
        if waiting.is_empty() || !self.is_on(*consent) {
            return None;
        }
        let number = consent.number(now)?;
        let letters = waiting.iter().map(|event| event.letter(&self.about, number));
        Some(Batch(letters.collect()))
    }

    /// They can read it from the moment it leaves, before anybody knows whether it got there.
    pub fn goes_out(&mut self, batch: &Batch, now: SystemTime) {
        let sent = Arc::make_mut(&mut self.sent);
        sent.extend(batch.0.iter().map(|letter| Sent {
            at: seconds(now),
            letter: letter.as_json().clone(),
            arrived: None,
        }));
        sent.drain(..sent.len().saturating_sub(READ));
    }

    pub fn told(&mut self, batch: &Batch, arrived: bool) {
        let is_of_it = |sent: &Sent| batch.0.iter().any(|letter| *letter.as_json() == sent.letter);
        let sent = Arc::make_mut(&mut self.sent).iter_mut();
        sent.filter(|sent| sent.arrived.is_none() && is_of_it(sent))
            .for_each(|sent| sent.arrived = Some(arrived));
    }
}

fn seconds(at: SystemTime) -> u64 {
    at.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consent::Number;
    use crate::event::Request;
    use crate::lists::{Model, System};
    use crate::sentence::Sentence;
    use crate::version::Version;

    fn usage(is_allowed: bool) -> Usage {
        let about = About {
            version: Version::of("0.6.1").unwrap(),
            system: System::Linux,
            system_version: None,
        };
        Usage::new(about, is_allowed, vec![])
    }

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_798_500_000 + seconds)
    }

    fn yes(usage: &mut Usage) -> Consent {
        usage.answer(true, at(0)).unwrap()
    }

    fn request(steps: u32) -> Event {
        Event::Request(Request {
            ended: Ended::Done,
            line: None,
            first_action: None,
            took: Duration::from_secs(2),
            steps,
            language: None,
            model: Model::Key,
        })
    }

    /// What goes out next, a moment after the yes.
    fn next(usage: &mut Usage, mut consent: Consent) -> Option<Batch> {
        usage.batch(&mut consent, at(1))
    }

    /// What goes out now, by what it is about and in its order.
    fn kinds(usage: &mut Usage, consent: Consent) -> Vec<String> {
        let batch = next(usage, consent);
        let letters = batch.iter().flat_map(Batch::letters);
        letters
            .map(|letter| letter.as_json()["event"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn nothing_waits_without_a_yes() {
        for (is_allowed, consent) in [
            (true, Consent::NotAsked),
            (true, Consent::No),
            (false, yes(&mut usage(true))),
        ] {
            let mut usage = usage(is_allowed);
            usage.tell(consent, request(1));
            usage.runs(consent, at(1));
            assert!(!usage.is_on(consent) && usage.waiting.is_empty(), "{consent:?}");
            assert_eq!(next(&mut usage, consent), None);
        }
    }

    #[test]
    fn it_asks_once_and_only_where_it_may() {
        assert!(usage(true).may_ask(Consent::NotAsked));
        assert!(!usage(false).may_ask(Consent::NotAsked));
        assert!(!usage(true).may_ask(Consent::No));
        let mut usage = usage(true);
        let said = yes(&mut usage);
        assert!(!usage.may_ask(said));
    }

    #[test]
    fn a_no_throws_away_the_number_and_all_that_waits() {
        let mut usage = usage(true);
        let first = yes(&mut usage);
        usage.tell(first, request(1));
        assert_eq!(usage.answer(false, at(1)), Ok(Consent::No));
        assert_eq!(next(&mut usage, Consent::No), None);
        // Nor does it come out under the number of the next yes.
        let second = yes(&mut usage);
        assert_ne!(first, second);
        assert_eq!(next(&mut usage, second), None);
        // Said no while something waited, and nobody told it.
        usage.tell(second, request(1));
        assert_eq!(next(&mut usage, Consent::No), None);
        assert_eq!(next(&mut usage, second), None);
    }

    /// Two things have waited until then. Under which number do they go out?
    fn number(usage: &mut Usage, said: &mut Consent, now: SystemTime) -> Value {
        usage.tell(*said, request(1));
        usage.tell(*said, request(2));
        let batch = usage.batch(said, now).unwrap();
        let mut numbers = batch.letters().iter().map(|letter| &letter.as_json()["distinct_id"]);
        let (first, second) = (numbers.next().unwrap(), numbers.next().unwrap());
        assert_eq!(
            first, second,
            "whoever sees two numbers together knows that they are one computer"
        );
        first.clone()
    }

    #[test]
    fn nobody_can_follow_them_from_one_month_to_the_next() {
        let mut usage = usage(true);
        let mut said = yes(&mut usage);
        let december = number(&mut usage, &mut said, at(1));
        // The last second of 2026, and the first one of 2027.
        assert_eq!(number(&mut usage, &mut said, at(261_599)), december);
        let january = number(&mut usage, &mut said, at(261_600));
        assert_ne!(january, december);
        assert_eq!(number(&mut usage, &mut said, at(261_601)), january, "they come back");
        let kept = serde_json::to_string(&said).unwrap();
        assert!(
            !kept.contains(december.as_str().unwrap()),
            "nor is the old one kept: {kept}"
        );
    }

    #[test]
    fn a_day_is_told_once_however_often_it_looks() {
        let mut usage = usage(true);
        let said = yes(&mut usage);
        for time in [at(0), at(60), at(0) + DAY, at(0) + 2 * DAY, at(0) + 2 * DAY] {
            usage.runs(said, time);
        }
        assert_eq!(kinds(&mut usage, said), ["day", "day", "day"]);
        assert_eq!(kinds(&mut usage, said), [""; 0]);
    }

    #[test]
    fn they_can_read_the_last_ones_as_they_went_out() {
        let mut usage = usage(true);
        let said = yes(&mut usage);
        (0..30).for_each(|steps| usage.tell(said, request(steps)));
        let batch = next(&mut usage, said).unwrap();
        let last = batch.letters().last().unwrap().as_json().clone();
        usage.goes_out(&batch, at(1));
        let newest = |usage: &Usage| usage.sent().last().unwrap().clone();
        let mut sent = Sent {
            at: seconds(at(1)),
            letter: last,
            arrived: None,
        };
        assert_eq!(newest(&usage), sent, "it is there before anybody knows");
        assert_eq!(usage.sent().len(), READ);
        usage.told(&batch, true);
        sent.arrived = Some(true);
        assert_eq!(newest(&usage), sent);
        // What they send themselves stands there, too, whatever they said to the rest.
        let sentence = Sentence::of("the arrow is small").unwrap();
        let batch = Batch::from(sentence.letter(Number::random().unwrap()));
        usage.goes_out(&batch, at(2));
        usage.told(&batch, false);
        assert_eq!(newest(&usage).letter["properties"]["words"], "the arrow is small");
        assert_eq!(newest(&usage).arrived, Some(false));
        assert_eq!(usage.sent()[READ - 2], sent, "the others stay as they are");
        // Whoever opens it anew reads the same.
        let written = serde_json::to_vec(&*usage.sent()).unwrap();
        let read: Vec<Sent> = serde_json::from_slice(&written).unwrap();
        assert_eq!(read, *usage.sent());
        usage.tell(said, request(1));
        usage.forget_sent();
        assert!(usage.sent().is_empty());
        assert_eq!(next(&mut usage, said), None, "nor does what waited go");
    }

    #[test]
    fn one_that_went_out_says_what_it_was_about() {
        let mut usage = usage(true);
        let said = yes(&mut usage);
        usage.runs(said, at(1));
        usage.tell(said, request(1));
        let batch = next(&mut usage, said).unwrap();
        usage.goes_out(&batch, at(1));
        let sentence = Sentence::of("the arrow is small").unwrap();
        usage.goes_out(&Batch::from(sentence.letter(Number::random().unwrap())), at(2));
        let about: Vec<_> = usage.sent().iter().map(Sent::about).collect();
        let done = (Some(Kind::Request), Some(Ended::Done));
        assert_eq!(about, [(Some(Kind::Day), None), done, (Some(Kind::Sentence), None)]);
        assert_eq!(example().about(), done);
    }

    #[test]
    fn what_waits_does_not_grow_without_end() {
        let mut usage = usage(true);
        let said = yes(&mut usage);
        (0..300).for_each(|steps| usage.tell(said, request(steps)));
        let batch = next(&mut usage, said).unwrap();
        assert_eq!(batch.letters().len(), WAIT);
        assert_eq!(batch.letters()[0].as_json()["properties"]["steps"], 100);
    }

    #[test]
    fn a_build_without_a_place_and_do_not_track_say_no() {
        let env = |value: &str| -> Env { [("DO_NOT_TRACK".to_owned(), value.to_owned())].into_iter().collect() };
        assert!(may_be_told(true, &Env::from_iter([])));
        assert!(!may_be_told(false, &Env::from_iter([])));
        for (said, may) in [
            ("1", false),
            ("true", false),
            ("yes", false),
            ("0", true),
            ("False", true),
        ] {
            assert_eq!(may_be_told(true, &env(said)), may, "{said}");
        }
    }
}

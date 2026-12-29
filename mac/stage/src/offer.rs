//! Whether to keep what they said: one line beside the companion with one button, once. It comes when nothing else is
//! there, and goes by itself.

use std::time::{Duration, Instant};

use crate::wait::Wait;

/// From when they can see it. It stands still while they talk, since that may be their yes.
const STAYS: Duration = Duration::from_secs(8);
/// No press counts before that: it was on its way to something else.
const SETTLES: Duration = Duration::from_millis(500);
/// Something else is there still. So soon somebody looks again.
const LOOKS: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Offer {
    /// "Is Marta your partner?"
    pub question: String,
    /// What its button says.
    pub yes: &'static str,
    /// `None`: it has not come yet.
    wait: Option<Wait>,
    is_pointed: bool,
    they_talk: bool,
}

impl Offer {
    pub fn new(question: &str, yes: &'static str) -> Offer {
        Offer {
            question: question.to_owned(),
            yes,
            wait: None,
            is_pointed: false,
            they_talk: false,
        }
    }

    /// It is there from now on.
    pub fn comes(&mut self, now: Instant) {
        self.wait = Some(Wait::new(STAYS, now));
        self.hold(now);
    }

    /// Since when it is.
    pub fn since(&self) -> Option<Instant> {
        self.wait.as_ref().map(|wait| wait.since)
    }

    /// Until it comes, when nothing else is there, or until it goes. `None`: its time stands still.
    pub fn left(&self, is_free: bool, now: Instant) -> Option<Duration> {
        match &self.wait {
            Some(wait) => wait.left(now).filter(|_| !wait.is_held()),
            None => Some(if self.may_come(is_free) { Duration::ZERO } else { LOOKS }),
        }
    }

    pub fn may_come(&self, is_free: bool) -> bool {
        self.wait.is_none() && is_free && !self.they_talk
    }

    pub fn takes_yes(&self, now: Instant) -> bool {
        let passed = self.since().map(|since| now.saturating_duration_since(since));
        passed >= Some(SETTLES)
    }

    pub fn point(&mut self, is_on: bool, now: Instant) {
        self.is_pointed = is_on;
        self.hold(now);
    }

    pub fn talk(&mut self, talks: bool, now: Instant) {
        self.they_talk = talks;
        self.hold(now);
    }

    fn hold(&mut self, now: Instant) {
        let is_held = self.is_pointed || self.they_talk;
        if let Some(wait) = &mut self.wait {
            wait.hold(is_held, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn it_waits_for_its_place_and_stays_for_eight_seconds() {
        let start = Instant::now();
        let mut offer = Offer::new("Is Marta your partner?", "Remember it");
        assert_eq!(offer.left(false, start), Some(LOOKS));
        assert_eq!(offer.left(true, start), Some(Duration::ZERO));
        assert!(!offer.takes_yes(start + 9 * SECOND), "nobody sees it");
        offer.comes(start);
        assert_eq!(offer.left(false, start + 3 * SECOND), Some(5 * SECOND));
        assert_eq!(offer.left(true, start + 8 * SECOND), Some(Duration::ZERO));
        assert!(!offer.takes_yes(start + SETTLES - Duration::from_millis(1)));
        assert!(offer.takes_yes(start + SETTLES));
    }

    #[test]
    fn its_time_stands_still_while_they_may_be_answering() {
        let start = Instant::now();
        let mut offer = Offer::new("Is Marta your partner?", "Remember it");
        offer.talk(true, start);
        assert_eq!(offer.left(true, start), Some(LOOKS), "it does not come while they talk");
        offer.talk(false, start);
        offer.comes(start);
        offer.talk(true, start + 2 * SECOND);
        offer.point(true, start + 3 * SECOND);
        offer.talk(false, start + 4 * SECOND);
        assert_eq!(offer.left(true, start + 60 * SECOND), None);
        offer.point(false, start + 62 * SECOND);
        assert_eq!(offer.left(true, start + 62 * SECOND), Some(6 * SECOND));
    }
}

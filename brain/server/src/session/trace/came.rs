//! When something was said, and how long each part took from then on.

use std::rc::Rc;

use dardo_data::Times;
use dardo_kernel::job::off_thread;
use dardo_kernel::{Frame, SessionClock};
use dardo_picture::{Gray, VISIBLY};

/// When something was said or typed, and how long each part took from then on.
#[derive(Debug, Clone)]
pub struct Came {
    /// On the clock of the session.
    pub(super) at: f64,
    pub(super) ms: Times,
    pub(super) talk: Option<Talk>,
}

/// From when they began to talk until a model got their words.
#[derive(Debug, Clone)]
pub struct Talk {
    /// On the clock of the session.
    began: f64,
    pub(super) ms: Option<i64>,
    /// What a model could see when they began, and what it saw with their
    /// words, until somebody compares the two.
    before: Option<Rc<Frame>>,
    after: Option<Rc<Frame>>,
    /// In millionths of the screen.
    pub(super) changed: Option<i64>,
}

/// One of the [`Times`]. The first time counts.
pub type Part = fn(&mut Times) -> &mut Option<i64>;
pub const WORDS: Part = |ms| &mut ms.words;
pub const REQUEST: Part = |ms| &mut ms.request;
pub const LETTERS: Part = |ms| &mut ms.letters;
pub(super) const ACTION: Part = |ms| &mut ms.action;

impl Came {
    pub fn at(at: f64) -> Came {
        Came {
            at,
            ms: Times::default(),
            talk: None,
        }
    }

    pub fn now(clock: SessionClock) -> Came {
        Came::at(clock.now())
    }

    /// They talked, and fell silent `at` this time.
    pub fn said(at: f64, talk: Option<Talk>) -> Came {
        Came { talk, ..Came::at(at) }
    }

    pub fn marks(&mut self, part: Part, now: f64) {
        let ms = self.until(now);
        part(&mut self.ms).get_or_insert(ms);
    }

    /// A model gets this now, and sees `shown`.
    pub fn asks(&mut self, shown: Option<&Rc<Frame>>, now: f64) {
        if let (Some(talk), None) = (&mut self.talk, self.ms.request) {
            (talk.ms, talk.after) = (Some(whole(now - talk.began)), shown.cloned());
        }
        self.marks(REQUEST, now);
    }

    /// They were asked about a line, for so many seconds. Only what comes before the first
    /// one that does something counts.
    pub(super) fn waited(&mut self, time: f64) {
        if self.ms.action.is_none() {
            *self.ms.waited.get_or_insert(0) += whole(time);
        }
    }

    /// To be compared, but not before the model replies: until then its request
    /// may not be out.
    pub(super) fn screens(&mut self) -> Option<(Rc<Frame>, Rc<Frame>)> {
        self.ms.letters?;
        let talk = self.talk.as_mut()?;
        talk.before.take().zip(talk.after.take())
    }

    pub(super) fn until(&self, now: f64) -> i64 {
        whole(now - self.at)
    }

    /// The milliseconds from it until then. Below 0: that was before it.
    pub(super) fn after(&self, then: f64) -> i64 {
        ((then - self.at) * 1000.0).round() as i64
    }

    /// It was only `at` this time, if that is later, and what is known counts from
    /// there. The answer is how many milliseconds later that is.
    pub(super) fn moves(&mut self, at: f64) -> i64 {
        let later = self.until(at);
        // By whole ones, so that nothing is rounded a second time.
        self.at += later as f64 / 1000.0;
        // How long they were asked is the same from wherever one counts.
        let Times {
            words,
            request,
            letters,
            action,
            waited: _,
            end,
        } = &mut self.ms;
        for part in [words, request, letters, action].into_iter().flatten() {
            *part -= later;
        }
        *end -= later;
        later
    }
}

impl Talk {
    /// `before`: what a model could see `at` that time.
    pub fn begins(at: f64, before: Option<Rc<Frame>>) -> Talk {
        Talk {
            began: at,
            ms: None,
            before,
            after: None,
            changed: None,
        }
    }
}

/// In milliseconds.
fn whole(seconds: f64) -> i64 {
    (seconds * 1000.0).round().max(0.0) as i64
}

/// How much of the screen is another one, in millionths.
pub(in crate::session) async fn changed(before: &Frame, after: &Frame) -> Option<i64> {
    if !before.same_size(after) {
        return None;
    }
    let (before, after) = (before.jpeg.clone(), after.jpeg.clone());
    off_thread(move || {
        // The app says so when nothing changed.
        if before == after {
            return Some(0);
        }
        let (before, after) = (Gray::from_jpeg(&before).ok()?, Gray::from_jpeg(&after).ok()?);
        let share = before.changed(&after, before.whole(), VISIBLY);
        Some((share * 1e6).round() as i64)
    })
    .await
}

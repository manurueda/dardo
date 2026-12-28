//! What was in front before a question is there again before anything else is
//! done, however the question ended.
//!
//! The brain takes a spoken yes by itself, and the line that it was about is here
//! at once. The terminal is still in front then, and would get the click and the
//! keys. So all lines wait until that window is back, and the brain has seen it.
//! It judged the place of a click by a picture from before the question, so that is
//! looked at once more here.

use std::mem;
use std::time::{Duration, Instant};

use dardo_lines::Command;
use dardo_picture::{Area, Picture};
use dardo_protocol::brain::AxElement;
use dardo_protocol::{AxPlace, AxQuery, NackScope, WireCommand};

use super::Client;

/// How long the window that it works in may take to come back.
pub(super) const COMES_BACK: Duration = Duration::from_secs(1);

/// How long until the screen shows it, once it is in front again.
pub(super) const SHOWN: Duration = Duration::from_millis(150);

/// So far around a click nothing may have changed: as far as the brain looks
/// (`brain/planner/src/sight.rs`).
const AROUND: i64 = 8;

pub(super) struct ComingBack {
    /// `None`: nothing lay over it, or nobody can tell.
    pub window: Option<u64>,
    /// Since when it is in front.
    since: Option<Instant>,
    /// How long it may take.
    until: Instant,
    /// The name of the question, and what they typed. `None`: the brain knows by
    /// itself what they want.
    pub reply: Option<(String, bool)>,
    about: Option<About>,
    /// What the brain asks about a place meanwhile. The terminal may lie there.
    queries: Vec<AxQuery>,
}

/// The line that a question is about.
pub(super) struct About {
    pub cmd_id: String,
    /// What the brain was told that it would press.
    pub on: Option<(AxPlace, AxElement)>,
}

/// What they said yes to, and how the screen looked when they were asked.
pub(super) struct Agreed {
    about: About,
    looked: Picture,
}

impl Client {
    pub(super) fn comes_back(&mut self, window: Option<u64>, about: Option<About>, reply: Option<(String, bool)>) {
        if let Some(window) = window {
            self.backends.desk.bring(window);
        }
        self.back = Some(ComingBack {
            window,
            since: None,
            until: self.link.now() + COMES_BACK,
            reply,
            about,
            queries: vec![],
        });
    }

    /// Whether that window is there by now.
    pub(super) fn heed_the_return(&mut self) -> Result<(), String> {
        let Some(mut back) = self.back.take() else {
            return Ok(());
        };
        let now = self.link.now();
        let is_there = back.window.is_none() || self.in_front() == back.window;
        back.since = is_there.then(|| back.since.unwrap_or(now));
        let shows_in = back.window.map_or(Duration::ZERO, |_| SHOWN);
        let is_shown = back.since.is_some_and(|since| since + shows_in <= now);
        let is_over = is_shown || !is_there && back.until <= now;
        if is_there || is_over {
            for query in mem::take(&mut back.queries) {
                self.list(&query)?;
            }
        }
        if !is_over {
            self.back = Some(back);
            return Ok(());
        }
        let (looked, last) = (self.seen.clone(), self.shown.last_number());
        if let Err(why) = self.show_at_once() {
            return self.sees_nothing(why);
        }
        if !is_shown {
            // Whatever is in front now is in this picture, and in none before it.
            self.unknown = last;
        }
        match back.reply {
            Some((name, approved)) => {
                if approved && !is_shown {
                    self.words.push(self.tongue.texts().terminal.did_not_go_back.into());
                }
                self.reply(name, approved && is_shown);
            }
            None => {
                let agreed = back.about.zip(looked);
                self.agreed = agreed.map(|(about, looked)| Agreed { about, looked });
            }
        }
        Ok(())
    }

    /// They have typed an answer that is still on its way, and the brain goes on
    /// without it: they have said one, too.
    pub(super) fn leave_the_reply(&mut self) {
        let typed = self.back.as_mut().and_then(|back| back.reply.take());
        if typed.is_some_and(|(_, approved)| !approved) {
            self.stop(NackScope::UserInput);
        }
    }

    /// What the brain asks about a place, while the terminal may lie there.
    pub(super) fn waits_for_the_window(&mut self, query: &AxQuery) -> bool {
        match &mut self.back {
            Some(back) if query.at.is_some() && back.since.is_none() => {
                back.queries.push(query.clone());
                true
            }
            _ => false,
        }
    }

    /// Where the line that they said yes to acts, there is something else by now.
    pub(super) fn is_something_else(&mut self, line: &Command, order: &WireCommand) -> bool {
        let is_it = |agreed: &mut Agreed| agreed.about.cmd_id == order.cmd_id;
        let Some(Agreed { about, looked }) = self.agreed.take_if(is_it) else {
            return false;
        };
        let (Some((x, y)), Some((u, v)), Some(now)) = (line.point(), line.end_point(), &self.seen) else {
            return false;
        };
        let (left, top) = (x.min(u) - AROUND, y.min(v) - AROUND);
        let (w, h) = (x.max(u) + AROUND + 1 - left, y.max(v) + AROUND + 1 - top);
        let is_as_large = (looked.width, looked.height) == (now.width, now.height);
        let area = Area::within(left, top, w, h, looked.width, looked.height).filter(|_| is_as_large);
        if area.is_some_and(|area| looked.same_in(now, area)) {
            return false;
        }
        // Next to a video it looks different each time. Then its app can say that it is
        // there still.
        let is_there = |place: &AxPlace| {
            let is_its_place = (place.x, place.y) == (x, y) && order.frame_seq == Some(place.frame_seq);
            is_its_place && line.end_point() == line.point()
        };
        let on = about.on.filter(|(place, _)| is_there(place));
        !on.is_some_and(|(place, on)| self.alone(Some(place)).is_some_and(|now| now == on))
    }
}

//! All that it needs is there and allowed, and it cannot begin. The first page is
//! gone by then, and nobody would know why nothing happens: so they are told, and
//! can report it.

use std::time::Duration;

use dardo_text::text::without_stop;

use super::{App, Errand};
use crate::notice::Notice;

/// It has tried again a few times by then.
const TOO_LONG: Duration = Duration::from_secs(10);

impl App {
    pub(super) fn look_if_stuck(&mut self) {
        let is_stuck = self.what_stops_it().is_some();
        if !is_stuck && let Some(what) = self.stuck.take() {
            self.show.stage.works_after_all(&what);
        }
        let is_news = is_stuck && self.stuck.is_none();
        self.look_while(is_news, Errand::Stuck, TOO_LONG, App::tell_stuck);
    }

    /// `None`: nothing does, or something is theirs to do first.
    fn what_stops_it(&self) -> Option<Notice> {
        let shown = self.shown();
        let is_theirs = !self.agreed(false) || self.needs_them(shown).is_some();
        let fails = self.fails(shown).filter(|_| !is_theirs)?;
        Some(fails.notice)
    }

    fn tell_stuck(&mut self) {
        // They look at what macOS asks them first.
        let why = self.what_stops_it().filter(|_| !self.ports.mac.asks());
        let Some(why) = why else { return };
        let texts = &self.shown().notices;
        let what = texts.open_it_again(without_stop(&why.whole(texts)));
        // A brain that does not start is tried again only while Live is on.
        let is_tried = self.broken.is_some();
        let tried = is_tried.then(|| texts.tried_for(TOO_LONG.as_secs()));
        self.stuck = Some(what.clone());
        self.show_failure(what, tried.into_iter().collect(), vec![], false);
    }
}

//! While something goes on by itself, its ring fills and its time gets shorter.

use block2::RcBlock;
use dardo_protocol::brain::{Repeat, RepeatState};
use objc2::rc::Retained;
use objc2_foundation::NSTimer;

use super::App;
use crate::page::Round;
use crate::shown::Shown;

/// Between two looks at the clock, in seconds.
const USUAL: f64 = 1.0;
const TURNS: f64 = 1.0 / Round::TURN as f64;

impl App {
    /// There is a timer while something goes on, and a quick one while it is its turn.
    pub(super) fn keep_time(&self) {
        let pace = pace(&self.view.borrow().repeats);
        let mut time = self.time.borrow_mut();
        if time.as_ref().map(|(pace, _)| *pace) == pace {
            return;
        }
        if let Some((_, over)) = time.take() {
            over.invalidate();
        }
        *time = pace.map(|pace| (pace, self.each(pace, App::time_goes_on)));
    }

    fn time_goes_on(&self) {
        if let Some(icon) = &self.icon {
            icon.look_for_room(&self.host.displays());
        }
        self.show_icon();
        if self.shown().contains(&Shown::Repeats) {
            self.draw(Shown::Repeats, false);
        }
    }

    /// So many seconds after each other, until somebody ends it.
    pub(super) fn each(&self, seconds: f64, does: fn(&App)) -> Retained<NSTimer> {
        let me = self.me.clone();
        let does = RcBlock::new(move |_| {
            if let Some(app) = me.upgrade() {
                does(&app);
            }
        });
        // SAFETY: the timer runs on this thread, the main one.
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(seconds, true, &does) }
    }
}

/// `None`: there is nothing to wait for.
fn pace(all: &[Repeat]) -> Option<f64> {
    let first = all.first()?;
    Some(if first.state == RepeatState::Busy { TURNS } else { USUAL })
}

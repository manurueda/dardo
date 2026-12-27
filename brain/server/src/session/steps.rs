//! "Show me the list": all the steps of what Dardo is at come out under their bar, or go back. Whoever works goes on, and
//! so does what waits for a yes.

use std::cell::Cell;
use std::time::Duration;

use dardo_data::End;
use dardo_instant::{Steps, steps};
use dardo_kernel::Platform;
use dardo_live::Ordered;
use dardo_protocol::brain::{PlanShow, PlanUpdated};
use dardo_protocol::ev;
use tokio::time::Instant;

use super::board::Ending;
use super::trace::Trace;
use super::workplace::Workplace;

/// From so many steps on, the app has a bar for them.
const LONG: usize = 3;
/// After a stop the bar stays there for so long.
const STAYS: Duration = Duration::from_secs(60);
/// For so long "close it" is to what they have opened with their words.
const JUST: Duration = Duration::from_secs(15);

/// What a session knows of the steps that its app shows.
#[derive(Default)]
pub struct Shown {
    /// They are enough for a bar, and not all of them are over.
    has_a_bar: Cell<bool>,
    opened: Cell<Option<Instant>>,
}

impl Shown {
    pub fn tell(&self, list: &PlanUpdated) {
        let all = list.steps.len();
        self.has_a_bar.set(all >= LONG && list.done < all);
    }
}

/// They want to see all of them, or no longer.
pub struct StepsOrder(Steps);

impl StepsOrder {
    /// `None`: they want something else. Without a bar such words are about what they look at.
    pub fn read(words: &str, place: &Workplace) -> Option<StepsOrder> {
        let is_there = || place.client.wire.rests_for().is_none_or(|rests| rests < STAYS);
        if place.terms.platform != Platform::Macos || !place.steps.has_a_bar.get() || !is_there() {
            return None;
        }
        // Whatever they say holds that back, and "dismiss it" is to that.
        if place.client.question().is_some_and(|line| line.by_itself) {
            return None;
        }
        let just_opened = place.steps.opened.get().is_some_and(|at| at.elapsed() < JUST);
        steps(words, just_opened).map(StepsOrder)
    }

    /// It takes no turn, and nobody waits for the app.
    pub fn run(self, place: &Workplace, trace: &Trace) -> Ordered {
        let open = self.0 == Steps::Open;
        place.steps.opened.set(open.then(Instant::now));
        place.client.wire.tell(ev::PLAN_SHOW, &PlanShow { open });
        // As a model would write it.
        let line = if open { "open \"Dardo steps\"" } else { "clear" };
        trace.did_itself(line);
        Ordered::Done(line.into())
    }

    /// The same, of what they typed or said with the talk keys. The app hears of its end as of any other request.
    /// `said`: in their words.
    pub fn begin(self, said: &str, place: &Workplace, trace: &Trace) {
        self.run(place, trace);
        trace.ends(End::Done);
        place.board.did(said, Ending::Done);
    }
}

#[cfg(test)]
mod tests;

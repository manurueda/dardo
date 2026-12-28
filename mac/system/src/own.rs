//! What is in Dardo's own windows. Of those that are over the screen, the
//! pictures for the model may show the ones that hold what the agent drew, and
//! none of the others. In any of them there can be a place for the user alone.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::place::Rect;

/// A window that closes is still on the screen for a moment.
const FADES: Duration = Duration::from_secs(1);

/// Shared by whoever shows the windows and whoever captures the screen.
#[derive(Clone, Default)]
pub struct OwnWindows(Arc<Mutex<Known>>);

#[derive(Default)]
struct Known {
    drawings: BTreeSet<u32>,
    private: Vec<Private>,
}

struct Private {
    window: u32,
    place: Rect,
    /// `None`: it still is.
    until: Option<Instant>,
}

impl OwnWindows {
    pub fn drawings(&self) -> BTreeSet<u32> {
        self.change(|known| known.drawings.clone())
    }

    /// On these, and on no other.
    pub fn draw_on(&self, windows: impl IntoIterator<Item = u32>) {
        self.change(|known| known.drawings = windows.into_iter().collect());
    }

    /// Where on the screen that window has something for the user alone, and
    /// nowhere else from now on. To be told before one sees it there.
    pub fn keep_private(&self, window: u32, places: &[Rect], now: Instant) {
        self.change(|known| {
            known
                .private
                .retain(|one| one.until.is_none_or(|until| now < until + FADES * 60));
            let was = known.private.iter_mut().filter(|one| one.window == window);
            was.for_each(|one| one.until = one.until.or(Some(now)));
            let places = places.iter().map(|place| Private {
                window,
                place: *place,
                until: None,
            });
            known.private.extend(places);
        });
    }

    /// Where a picture that was taken then can show what is for the user alone.
    pub fn private_in(&self, taken: Instant) -> Vec<Rect> {
        let is_there = |one: &&Private| one.until.is_none_or(|until| taken < until + FADES);
        self.change(|known| known.private.iter().filter(is_there).map(|one| one.place).collect())
    }

    /// It is closed, and its number may go to another window.
    pub fn forget(&self, window: u32) {
        self.change(|known| known.drawings.remove(&window));
        self.keep_private(window, &[], Instant::now());
    }

    fn change<T>(&self, change: impl FnOnce(&mut Known) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_knows_where_there_are_drawings_now() {
        let own = OwnWindows::default();
        own.clone().draw_on([1, 2]);
        own.forget(2);
        assert_eq!(own.drawings(), BTreeSet::from([1]));
        own.draw_on([3]);
        assert_eq!(own.drawings(), BTreeSet::from([3]));
    }

    /// A picture is looked at some time after it was taken.
    #[test]
    fn what_was_private_when_a_picture_was_taken_stays_private_in_it() {
        let (own, start) = (OwnWindows::default(), Instant::now());
        let at = |seconds: f64| start + Duration::from_secs_f64(seconds);
        let [first, second, other] = [0.0, 100.0, 200.0].map(|y| Rect::new(0.0, y, 80.0, 20.0));
        own.keep_private(1, &[first], at(1.0));
        own.keep_private(2, &[other], at(1.0));
        assert_eq!(own.private_in(at(1.0)), [first, other]);
        // The window is elsewhere, and then it closes.
        own.keep_private(1, &[second], at(5.0));
        for (taken, places) in [
            (at(4.9), vec![first, other, second]),
            (at(5.9), vec![first, other, second]),
            (at(6.0), vec![other, second]),
        ] {
            assert_eq!(own.private_in(taken), places);
        }
        own.keep_private(1, &[], at(8.0));
        own.keep_private(1, &[], at(20.0));
        assert_eq!(own.private_in(at(8.9)), [other, second], "it closed only once");
        assert_eq!(own.private_in(at(9.0)), [other]);
        own.forget(2);
        assert_eq!(own.private_in(at(60.0)), []);
    }
}

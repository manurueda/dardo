//! What is in Dardo's own windows. Of those that are over the screen, the
//! pictures for the model may show the ones that hold what the agent drew, and
//! none of the others. In any of them there can be a place for the user alone.

use std::collections::BTreeSet;
use std::mem;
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
    private: Vec<Rect>,
    /// What was private too, up to that moment.
    before: Vec<(Rect, Instant)>,
    /// The user wants nobody else to find them in a picture of the screen.
    is_hidden: bool,
    /// Nobody does for now: somebody takes one of what is under them.
    is_aside: bool,
}

impl OwnWindows {
    pub fn drawings(&self) -> BTreeSet<u32> {
        self.change(|known| known.drawings.clone())
    }

    /// On these, and on no other.
    pub fn draw_on(&self, windows: impl IntoIterator<Item = u32>) {
        self.change(|known| known.drawings = windows.into_iter().collect());
    }

    /// Where on the screen they have something for the user alone, and nowhere else from now on.
    /// To be told before one sees it there.
    pub fn keep_private(&self, places: Vec<Rect>, now: Instant) {
        self.change(|known| {
            let before = mem::replace(&mut known.private, places);
            let gone = before.into_iter().filter(|place| !known.private.contains(place));
            // A picture is looked at much sooner than that.
            known.before.retain(|(_, until)| now < *until + FADES * 60);
            known.before.extend(gone.map(|place| (place, now)));
        });
    }

    /// Where a picture that was taken then can show what is for the user alone.
    pub fn private_in(&self, taken: Instant) -> Vec<Rect> {
        self.change(|known| {
            let before = known.before.iter().filter(|(_, until)| taken < *until + FADES);
            known
                .private
                .iter()
                .chain(before.map(|(place, _)| place))
                .copied()
                .collect()
        })
    }

    /// As the user wants it: whether anybody else finds them in a picture of the screen.
    pub fn show_to_others(&self, on: bool) {
        self.change(|known| known.is_hidden = !on);
    }

    pub fn are_for_others(&self) -> bool {
        self.change(|known| !known.is_hidden)
    }

    /// Out of the pictures of others for now, or as the user wants it again.
    pub fn step_aside(&self, is_aside: bool) {
        self.change(|known| known.is_aside = is_aside);
    }

    /// Whether one that somebody else takes now is to have them.
    pub fn are_in_pictures(&self) -> bool {
        self.change(|known| !known.is_hidden && !known.is_aside)
    }

    /// It is closed, and its number may go to another window.
    pub fn forget(&self, window: u32) {
        self.change(|known| known.drawings.remove(&window));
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
        own.keep_private(vec![first, other], at(1.0));
        assert_eq!(own.private_in(at(1.0)), [first, other]);
        // One of them is elsewhere now, and the other is where it was.
        own.keep_private(vec![second, other], at(5.0));
        for (taken, places) in [
            (at(4.9), vec![second, other, first]),
            (at(5.9), vec![second, other, first]),
            (at(6.0), vec![second, other]),
        ] {
            assert_eq!(own.private_in(taken), places);
        }
        own.keep_private(vec![], at(8.0));
        own.keep_private(vec![], at(20.0));
        assert_eq!(own.private_in(at(8.9)), [second, other], "they closed only once");
        assert_eq!(own.private_in(at(9.0)), []);
    }
}

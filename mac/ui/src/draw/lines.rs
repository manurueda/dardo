//! The lines of a row with several controls. They stand beside its words, and below these when a language has no room
//! for them there.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSLayoutAttribute, NSStackView, NSUserInterfaceLayoutOrientation, NSView};

use super::control::{ControlView, hug};
use super::faces::GAP;

/// From one line to the next.
const APART: f64 = 4.0;
/// So much of their line the words have, or all that they need when that is less: a sentence goes on below, and a
/// single word cannot.
const WORDS: f64 = 72.0;

type Line = Retained<NSStackView>;

pub struct Lines {
    /// All of the row.
    pub all: Line,
    /// The one with the words.
    first: Line,
    below: RefCell<Vec<Line>>,
    /// In which line each control is: the first one is 0.
    places: RefCell<Vec<usize>>,
    /// One more, with nothing in it.
    more: Box<dyn Fn() -> Line>,
}

impl Lines {
    /// `first`: with the words, and with so many controls.
    pub fn new(first: Line, controls: usize, more: impl Fn() -> Line + 'static, mtm: MainThreadMarker) -> Lines {
        let all = NSStackView::new(mtm);
        all.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        // As the rows of a page.
        all.setAlignment(NSLayoutAttribute::CenterX);
        all.setSpacing(APART);
        all.addArrangedSubview(&first);
        Lines {
            all,
            first,
            below: RefCell::default(),
            places: RefCell::new(vec![0; controls]),
            more: Box::new(more),
        }
    }

    /// `room`: of a line. `words`: so much they need to be on one.
    pub fn lay(&self, room: f64, words: f64, controls: &[ControlView]) {
        let wide: Vec<f64> = controls.iter().map(ControlView::width).collect();
        let places = places(room, words.min(WORDS), &wide);
        if *self.places.borrow() == places {
            return;
        }
        let below: Vec<Line> = (0..places.last().copied().unwrap_or(0))
            .map(|_| self.one_more())
            .collect();
        for (control, place) in controls.iter().zip(&places) {
            let line = place.checked_sub(1).map_or(&self.first, |place| &below[place]);
            line.addArrangedSubview(&control.view);
        }
        for line in self.below.replace(below) {
            line.removeFromSuperview();
        }
        self.places.replace(places);
    }

    /// Its controls stand at the end.
    fn one_more(&self) -> Line {
        let line = (self.more)();
        let free = NSView::new(self.all.mtm());
        hug(&free, 1.0);
        line.addArrangedSubview(&free);
        self.all.addArrangedSubview(&line);
        line
    }

    /// The words have their line for themselves.
    pub fn are_below(&self) -> bool {
        !self.below.borrow().is_empty()
    }
}

/// In which line each of them stands: all of them in the first one, beside the words, or none. What is free in a line
/// stands before them.
fn places(room: f64, words: f64, wide: &[f64]) -> Vec<usize> {
    if words + wide.iter().map(|wide| GAP + wide).sum::<f64>() <= room {
        return vec![0; wide.len()];
    }
    let (mut place, mut used) = (1, 0.0);
    let places = wide.iter().map(|wide| {
        if used > 0.0 && used + GAP + wide > room {
            (place, used) = (place + 1, 0.0);
        }
        used += GAP + wide;
        place
    });
    places.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_go_below_the_words_when_these_have_no_room_beside_them() {
        // The controls have 10 between them, and before them.
        for (words, wide, expected) in [
            (40.0, vec![80.0, 60.0, 80.0], vec![0, 0, 0]),
            (41.0, vec![80.0, 60.0, 90.0], vec![1, 1, 1]),
            (40.0, vec![120.0, 60.0, 130.0], vec![1, 1, 2]),
            (40.0, vec![200.0, 200.0, 40.0], vec![1, 2, 2]),
            (40.0, vec![400.0, 400.0], vec![1, 2]),
            (0.0, vec![130.0, 150.0], vec![0, 0]),
            (40.0, vec![130.0, 150.0], vec![1, 1]),
            (40.0, vec![131.0, 150.0], vec![1, 2]),
        ] {
            assert_eq!(places(300.0, words, &wide), expected, "{words} {wide:?}");
        }
    }
}

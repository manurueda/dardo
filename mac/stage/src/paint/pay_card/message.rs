//! What is written on the card of a message that goes out again and again: who gets it, in which app, all of it, and
//! how often. The card is as high as that needs.

use dardo_protocol::ToSend;
use dardo_system::Point;
use objc2::rc::Retained;
use objc2_quartz_core::CALayer;

use super::front::Below;
use super::inks::pale;
use super::written::{NAME_LINES, SIDE, SMALL_LINES, TOP, WIDE};
use super::{SIZE, Sheet};
use crate::geometry::Size;
use crate::paint::canvas::Canvas;
use crate::paint::lines::Lines;
use crate::paint::outline::Outline;
use crate::paint::words::Style;
use crate::signs::signs;
use crate::theme::{Look, WHITE};

/// The middle of its arrow: beside who gets it, for the message has all of the width.
const ARROW: Point = Point::new(284.0, 46.0);
/// From here to there down the echo gets as faint as it is behind words.
const FAINT: (f64, f64) = (72.0, 92.0);
/// With what there is to say to it below it, no more has room on a small display with the largest letters.
const HIGHEST: f64 = 356.0;
/// From the edge of the message to its words, and how round that is.
const INSIDE: Size = Size::new(14.0, 9.0);
const ROUND: f64 = 15.0;
/// From the message to what is over it and below it.
const GAP: f64 = 18.0;

/// Whether a card of its own shows all of it: nobody can say yes to what is cut off there.
pub fn shows_message(message: &ToSend) -> bool {
    let set = Set::new(message, Look::default());
    set.all().all(|lines| lines.is_whole) && set.high() <= HIGHEST
}

pub(super) fn sheet(message: &ToSend) -> Sheet {
    Sheet {
        size: Size::new(SIZE.w, Set::new(message, Look::default()).high()),
        arrow: ARROW,
    }
}

pub(super) fn below(sheet: Sheet) -> Below {
    [(FAINT.0 / sheet.size.h, 1.0), (FAINT.1 / sheet.size.h, 0.24)]
}

pub(super) fn written(canvas: Canvas, message: &ToSend) -> Vec<Retained<CALayer>> {
    let look = canvas.look;
    let Set { over, words, below } = Set::new(message, look);
    let mut top = TOP;
    let put = |lines: &Lines, by: f64, top: &mut f64| {
        let area = lines.size.at(SIDE + by, *top);
        *top += lines.size.h;
        lines.paint(canvas, area)
    };
    let mut all: Vec<_> = over.iter().map(|lines| put(lines, 0.0, &mut top)).collect();
    let ground = Size::new(
        canvas.whole(words.size.w) + 2.0 * INSIDE.w,
        words.size.h + 2.0 * INSIDE.h,
    );
    let ground = canvas.sharp(ground.at(SIDE, top + GAP));
    // On the ground of the word that says no.
    let shape = |by: f64| Outline::new().rounded(ground.grown(-by), ROUND - by);
    let (fill, rim) = match look.is_dark {
        true => (look.ink().faded(0.14), WHITE.faded(0.20)),
        false => (look.ink().faded(0.09), look.ink().faded(0.12)),
    };
    all.push(canvas.fill(shape(0.0).path(), fill).into_super());
    all.push(canvas.stroke(shape(0.5).path(), rim, 1.0).into_super());
    top += GAP + INSIDE.h;
    all.push(put(&words, INSIDE.w, &mut top));
    top += INSIDE.h + GAP;
    all.extend(below.iter().map(|lines| put(lines, 0.0, &mut top)));
    all
}

/// All of its lines, before they have a place.
struct Set {
    /// Who gets it, and in which app.
    over: [Lines; 2],
    words: Lines,
    /// Each sentence begins a line of its own.
    below: Vec<Lines>,
}

impl Set {
    fn new(message: &ToSend, look: Look) -> Set {
        let (ink, pale) = (look.ink(), pale(look));
        let room = SIZE.w - 2.0 * SIDE;
        let small = |text: &String| Lines::new(&signs(text), Style::Body, pale, room, usize::MAX);
        Set {
            over: [
                Lines::new(&signs(&message.to), Style::Heading, ink, WIDE, NAME_LINES),
                Lines::new(&signs(&message.app), Style::Body, pale, WIDE, SMALL_LINES),
            ],
            words: Lines::new(
                &signs(&message.text),
                Style::Large,
                ink,
                room - 2.0 * INSIDE.w,
                usize::MAX,
            ),
            below: message.how.iter().map(small).collect(),
        }
    }

    fn all(&self) -> impl Iterator<Item = &Lines> {
        self.over.iter().chain([&self.words]).chain(&self.below)
    }

    /// Of the whole card.
    fn high(&self) -> f64 {
        let lines: f64 = self.all().map(|lines| lines.size.h).sum();
        (lines + 2.0 * (TOP + GAP + INSIDE.h)).ceil()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use dardo_system::Rect;

    use super::*;
    use crate::layout::{self, LINE};
    use crate::paint::covered;
    use crate::payment::tests::moving;

    fn says(text: &str) -> ToSend {
        ToSend {
            text: text.into(),
            ..moving()
        }
    }

    #[test]
    fn two_or_four_sentences_have_room_and_a_letter_has_none() {
        let (two, more) = (
            moving().text,
            "If you would rather leave it for Sunday, tell me and I let the others know.",
        );
        assert!(shows_message(&says("Hello")) && shows_message(&says(&two)));
        assert!(shows_message(&says(&format!("Hello, Marta. {two} {more}"))));
        assert!(!shows_message(&says(&[more; 6].join(" "))));
        // Each of its lines takes as much room as a line of the letter does.
        assert!(!shows_message(&says(&["Hello"; 16].join("\n"))));
        let long = "a very long name of somebody ".repeat(6);
        assert!(
            !shows_message(&ToSend { to: long, ..moving() }),
            "nor is it cut off who gets it"
        );
    }

    /// The smallest display that a Mac has, and the largest letters that there are.
    #[test]
    fn the_highest_one_is_on_every_display() {
        let (display, zoom) = (Rect::new(0.0, 0.0, 1024.0, 640.0), 1.5);
        for y in [20.0, 320.0, 620.0] {
            let highest = Size::new(SIZE.w, HIGHEST).times(zoom);
            let card = layout::pay_card(highest, Point::new(300.0, y), display, zoom);
            let below = layout::below(Size::new(300.0, LINE).times(zoom), card, display, zoom);
            assert!(
                card.y >= 0.0 && card.bottom() < below.y && below.bottom() <= display.h,
                "{card:?} {below:?}"
            );
        }
    }

    #[test]
    fn no_word_of_it_touches_the_edge() {
        let canvas = Canvas {
            look: Look::default(),
            scale: 1.0,
            still_at: Some(Duration::ZERO),
        };
        for text in [
            "Hello",
            &moving().text,
            "https://example.com/a-link-that-is-longer-than-a-line-of-the-card-can-be",
        ] {
            let message = says(text);
            let size = sheet(&message).size;
            let all = canvas.group();
            for layer in written(canvas, &message) {
                all.addSublayer(&layer);
            }
            let (ink, wide) = covered(&all, size, 1.0);
            let there = ink
                .iter()
                .enumerate()
                .filter(|(_, ink)| **ink > 40)
                .map(|(at, _)| (at % wide, at / wide));
            let (xs, ys): (Vec<_>, Vec<_>) = there.unzip();
            let ends = |all: &[usize]| [all.iter().min(), all.iter().max()].map(|at| *at.unwrap() as f64);
            let ([left, right], [top, bottom]) = (ends(&xs), ends(&ys));
            assert!(
                left >= SIDE - 2.0 && right <= size.w - SIDE + 1.0,
                "{text}: {left} to {right}"
            );
            assert!(
                top >= TOP && bottom <= size.h - TOP,
                "{text}: {top} to {bottom} of {}",
                size.h
            );
        }
    }
}

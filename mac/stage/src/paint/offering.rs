//! Whether to keep something: one line, with its button at the end.

use dardo_system::Rect;
use objc2::rc::Retained;
use objc2_quartz_core::CALayer;

use super::canvas::Canvas;
use super::lines::Lines;
use super::outline::Outline;
use super::place::rect;
use super::spot::{Button, Spot};
use super::words::{Style, Words};
use crate::geometry::{Size, side};
use crate::layout::{Row, SIDE};
use crate::offer::Offer;
use crate::signs::signs;

/// How high it is with a single line, and its button. That is as far from the end of the glass as from its sides.
const HIGH: f64 = 46.0;
const BUTTON: f64 = 34.0;
/// From the words to the button, and what is on each side of its word.
const APART: f64 = 12.0;
const INSIDE: f64 = 15.0;
/// Of the question. What is longer goes on below, and nothing of it is ever cut off: they say yes to all of it.
const WIDEST: f64 = 300.0;
const MOST_LINES: usize = 5;

/// Its places are from its own top left corner.
pub(crate) struct Offering {
    /// The words and the button, which end where the glass does.
    pub layer: Retained<CALayer>,
    pub size: Size,
    pub buttons: [Spot; 1],
}

impl Offering {
    pub fn new(canvas: Canvas, offer: &Offer) -> Offering {
        let ink = canvas.look.ink();
        let question = lines(canvas, offer);
        let yes = Words::new(offer.yes, Style::Strong, ink);
        let word = yes.line(WIDEST);
        let mut row = Row::new(SIDE, question.size.h + HIGH - question.pitch);
        let text = row.put(question.size);
        row.skip(APART);
        let button = row.put(Size::new(word.w + 2.0 * INSIDE, BUTTON));
        row.skip((HIGH - BUTTON) / 2.0);
        let size = row.size();
        // The button comes after the question, wherever one begins to read.
        let is_from_right = question.are_from_right() || yes.stand_right();
        let [text, button] = [text, button].map(|area| canvas.sharp(side(area, size.w, is_from_right)));
        let layer = canvas.group();
        layer.setMasksToBounds(true);
        layer.addSublayer(&question.paint(canvas, text));
        let ground = Outline::new().rounded(button, BUTTON / 2.0);
        layer.addSublayer(&canvas.fill(ground.path(), ink.faded(0.12)));
        layer.addSublayer(&canvas.line(&yes, word.around(button.center())));
        let spot = Spot::new(canvas, Button::Keep, button, BUTTON / 2.0, ink);
        layer.addSublayer(&spot.veil);
        Offering {
            layer,
            size,
            buttons: [spot],
        }
    }

    pub fn fit(&self, size: Size, round: f64) {
        let area: Rect = size.at(0.0, 0.0);
        self.layer.setFrame(rect(area));
        self.layer.setCornerRadius(round);
    }
}

fn lines(canvas: Canvas, offer: &Offer) -> Lines {
    Lines::new(
        &signs(&offer.question),
        Style::Large,
        canvas.look.ink(),
        WIDEST,
        MOST_LINES,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Look;

    /// The brain asks nothing that has more letters than these.
    const LONGEST: usize = 60;

    fn painted(question: &str, yes: &'static str) -> (Offering, bool) {
        let canvas = Canvas {
            look: Look::default(),
            scale: 2.0,
            still_at: None,
        };
        let offer = Offer::new(question, yes);
        (Offering::new(canvas, &offer), lines(canvas, &offer).is_whole)
    }

    #[test]
    fn the_button_is_at_the_end_of_the_line() {
        let (it, _) = painted("¿Marta es tu socia?", "Apúntalo");
        let button = it.buttons[0].area;
        assert_eq!((it.size.h, button.h), (HIGH, BUTTON));
        assert!(
            (it.size.w - button.right() - 6.0).abs() < 1.0,
            "{:?} {button:?}",
            it.size
        );
        assert!(button.x > SIDE + 100.0 && it.size.w < 340.0, "{:?}", it.size);
        // Who reads from the right has it at the left.
        let (it, _) = painted("هل مارتا شريكتك؟", "تذكّر ذلك");
        assert!(it.buttons[0].area.x < 7.0, "{:?}", it.buttons[0].area);
    }

    /// With the widest letters there are, and with words that leave much of a line empty.
    #[test]
    fn they_read_all_of_the_longest_question() {
        let long_words = "Incomprehensibilities internationalization responsibilities?";
        for question in ["語".repeat(LONGEST), "W".repeat(LONGEST), long_words.to_owned()] {
            assert_eq!(question.chars().count(), LONGEST);
            let (it, is_whole) = painted(&question, "Apúntalo");
            assert!(is_whole, "{question}");
            // There is so much room beside the companion on either side: see `layout::capsule`.
            assert!(it.size.w <= 450.0 && it.size.h <= 172.0, "{question}: {:?}", it.size);
        }
    }
}

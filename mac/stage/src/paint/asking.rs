//! A question with its two answers, and a light around them that runs out.

use std::time::Instant;

use dardo_system::Rect;
use objc2::rc::Retained;
use objc2_quartz_core::CALayer;

use super::button::{self, HIGH, ground};
use super::canvas::Canvas;
use super::fuse::Fuse;
use super::lines::Lines;
use super::place::rect;
use super::spot::{Button, Spot};
use super::words::{Style, Words};
use crate::colour::Colour;
use crate::geometry::{Size, side};
use crate::layout::{LINE, Row, SIDE};
use crate::mood::Mood;
use crate::question::{Asks, Question};
use crate::signs::signs;
use crate::theme::WHITE;

/// The answers take some of the room.
const WIDEST: f64 = 340.0;
/// More lines than that end in dots.
const MOST_LINES: usize = 3;

/// Whether its card shows all of a question. To what it cuts off nobody can say yes.
pub fn shows_all(about: &str) -> bool {
    lines(about, WHITE).is_whole
}

fn lines(about: &str, ink: Colour) -> Lines {
    Lines::new(&signs(about), Style::Large, ink, WIDEST, MOST_LINES)
}

/// Its places are from its own top left corner.
pub(crate) struct Asking {
    pub layer: Retained<CALayer>,
    /// The words and the answers, which end where the glass does.
    inside: Retained<CALayer>,
    pub size: Size,
    pub buttons: [Spot; 2],
    fuse: Fuse,
}

impl Asking {
    pub fn new(canvas: Canvas, question: &Question, is_right: bool) -> Asking {
        let look = canvas.look;
        let Asks { about, no, yes, .. } = &question.asks;
        let no = Words::new(no, Style::Strong, look.ink());
        let yes = Words::new(yes, Style::Strong, look.surface());
        let set = |text: &str| lines(text, look.ink());
        // Without room for both it says what it is about, and to whom.
        let both = (!question.unheard.is_empty()).then(|| set(&format!("{}\n{about}", question.unheard)));
        let about = both.filter(|both| both.is_whole).unwrap_or_else(|| set(about));
        let mut row = Row::new(SIDE, about.size.h + LINE - about.pitch);
        let text = row.put(about.size);
        row.skip(SIDE);
        let on_no = row.put(button::size(&no));
        row.skip(6.0);
        let on_yes = row.put(button::size(&yes));
        row.skip((LINE - HIGH) / 2.0);

        let size = row.size();
        // The answers come after the question, wherever one begins to read. What it is about can be a few words of a page
        // in another language: then the answers say where that is.
        let is_from_right = about.are_from_right() || no.stand_right() || yes.stand_right();
        let place = |area: Rect| canvas.sharp(side(area, size.w, is_from_right));
        let [text, on_no, on_yes] = [text, on_no, on_yes].map(place);
        let inside = canvas.group();
        inside.setMasksToBounds(true);
        inside.addSublayer(&about.paint(canvas, text));
        inside.addSublayer(&ground(canvas, on_no, look.ink().faded(0.12)));
        inside.addSublayer(&ground(canvas, on_yes, look.ink()));
        let buttons = [
            Spot::new(canvas, Button::No, on_no, HIGH / 2.0, look.ink()),
            Spot::new(canvas, Button::Yes, on_yes, HIGH / 2.0, look.surface()),
        ];
        for (words, spot) in [no, yes].iter().zip(&buttons) {
            inside.addSublayer(&canvas.line(words, words.line(WIDEST).around(spot.area.center())));
            inside.addSublayer(&spot.veil);
        }
        let layer = canvas.group();
        let fuse = Fuse::new(canvas, Mood::Asking, is_right);
        layer.addSublayer(&inside);
        layer.addSublayer(&fuse.layer);
        Asking {
            layer,
            inside,
            size,
            buttons,
            fuse,
        }
    }

    pub fn fit(&self, size: Size, round: f64) {
        self.inside.setFrame(rect(size.at(0.0, 0.0)));
        self.inside.setCornerRadius(round);
        self.fuse.fit(size, round);
    }

    pub fn show(&mut self, question: &Question, now: Instant) {
        self.fuse.show(&question.wait, now);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::theme::Look;

    #[test]
    fn it_is_read_from_the_side_of_its_answers_also_about_words_of_another_language() {
        let canvas = Canvas {
            look: Look::default(),
            scale: 1.0,
            still_at: None,
        };
        for (about, answers, is_from_right) in [
            ("“I’m not a robot”", ["Leave it", "Done"], false),
            ("«I’m not a robot»", ["اتركه", "تم"], true),
            ("“أنا لست روبوت”", ["Leave it", "Done"], true),
        ] {
            let mut question = Question::new(about, Duration::from_secs(5), Instant::now());
            [question.asks.no, question.asks.yes] = answers.map(Into::into);
            let asking = Asking::new(canvas, &question, true);
            let [no, yes] = asking.buttons.map(|spot| spot.area);
            let to_the_end = if is_from_right {
                yes.x
            } else {
                asking.size.w - yes.right()
            };
            assert_eq!((yes.x < no.x, to_the_end), (is_from_right, 7.0), "{about} {answers:?}");
        }
    }

    #[test]
    fn nothing_on_it_is_cut_or_touches_the_next_thing() {
        let canvas = Canvas {
            look: Look::default(),
            scale: 1.0,
            still_at: None,
        };
        for about in ["Press Send?", "Move 214 messages from last year to the bin?", "Go?"] {
            let question = Question::new(about, Duration::from_secs(5), Instant::now());
            let asking = Asking::new(canvas, &question, true);
            let [no, yes] = asking.buttons.map(|spot| spot.area);
            for (says, area) in [("No", no), ("Yes", yes)] {
                let wide = Words::new(says, Style::Strong, WHITE).line(WIDEST).w;
                assert!(area.w - wide >= 24.0, "{says} has room at its sides");
                assert_eq!(
                    [area.x, area.y, area.w, area.h].map(f64::fract),
                    [0.0; 4],
                    "{about}: it is sharp"
                );
            }
            assert!(
                no.right() + 6.0 == yes.x && yes.right() + 7.0 == asking.size.w,
                "{about}"
            );
            assert!(no.x >= SIDE + SIDE);
        }
    }

    /// One yes to these is good for many messages, and the brain asks for it only where all of it can be read. A larger
    /// card has room for more: then these are longer.
    #[test]
    fn it_says_whether_all_of_a_question_can_be_read() {
        for about in [
            "¿Envío «¿Cómo vas?» a Marta Fernández de Córdoba en Microsoft Teams cada 10 min sin preguntar, hasta ver «Marta \
             ha contestado»?",
            "Send “How is it going?” to Marta in WhatsApp every 10 min without asking, until “Marta has answered”?",
            "¿Envío algo sobre «las ventas de hoy» a Ana en Slack cada 60 min sin preguntar, hasta que lo pares?",
            "¿Envío «Hola, ¿has podido mirar lo que te mandé?» a Marta en WhatsApp cada 10 min sin preguntar, hasta que \
             lo pares?",
            "¿Envío «Hola\nAdiós» a Ana en Slack cada 60 min sin preguntar, hasta que lo pares?",
        ] {
            assert!(shows_all(about), "{about}");
        }
        for about in [
            "¿Envío «Hola, ¿has podido mirar lo que te mandé ayer por la tarde?» a Marta en WhatsApp cada 10 min sin \
             preguntar, hasta que lo pares?",
            // No more letters than those above, but wide ones.
            "¿Envío «MMMMMMMMMM» a WWWWW WWWWW en WWWWWWWWWW cada 10 min sin preguntar, hasta ver «WWWWWW WW WWWWWWWWW»?",
            // Three lines would do for the letters. It has five of its own.
            "¿Envío «Hola\nAdiós\nHola\nAdiós» a Ana en Slack cada 60 min, hasta que lo pares?",
        ] {
            assert!(!shows_all(about), "{about}");
        }
    }

    #[test]
    fn who_and_what_is_never_cut_to_say_that_nobody_heard_them() {
        let canvas = Canvas {
            look: Look::default(),
            scale: 1.0,
            still_at: None,
        };
        let size = |about: &str, why: &str| {
            let mut question = Question::new(about, Duration::from_secs(5), Instant::now());
            question.not_heard(why, Instant::now());
            Asking::new(canvas, &question, true).size
        };
        let why = "No speech heard";
        for about in ["Press Send?", "Move 214 messages from last year to the bin?"] {
            assert!(size(about, why).h > size(about, "").h, "{about}");
        }
        // This one takes all the lines that there are.
        let long = "Send “I will be there at four, and the others a little later, once the last train is in” to Ana, Grace, Theo, Nora and Marta?";
        let all = size("Press Send?", "").h + (MOST_LINES - 1) as f64 * Style::Large.letters().pitch;
        assert_eq!(size(long, "").h, all);
        assert_eq!(size(long, why), size(long, ""));
    }

    #[test]
    fn the_answers_are_at_the_left_of_a_question_that_is_read_from_the_right() {
        let canvas = Canvas {
            look: Look::default(),
            scale: 1.0,
            still_at: None,
        };
        let question = Question::new("ללחוץ על Send?", Duration::from_secs(5), Instant::now());
        let asking = Asking::new(canvas, &question, true);
        let [no, yes] = asking.buttons.map(|spot| spot.area);
        assert!(yes.x == 7.0 && yes.right() + 6.0 == no.x, "{yes:?} {no:?}");
        assert!(no.right() + SIDE + SIDE <= asking.size.w);
    }
}

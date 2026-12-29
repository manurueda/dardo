//! A question with its two answers, or what they can send with its button, and a light around
//! them that runs out.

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
/// From one answer to the next.
const BETWEEN: f64 = 6.0;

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
    pub buttons: Vec<Spot>,
    fuse: Fuse,
}

impl Asking {
    pub fn new(canvas: Canvas, question: &Question, is_right: bool) -> Asking {
        let Asks { about, no, yes, .. } = &question.asks;
        let set = |text: &str| lines(text, canvas.look.ink());
        // Without room for both it says what it is about, and to whom.
        let both = (!question.unheard.is_empty()).then(|| set(&format!("{}\n{about}", question.unheard)));
        let about = both.filter(|both| both.is_whole).unwrap_or_else(|| set(about));
        Asking::with(canvas, &about, &[(Button::No, no), (Button::Yes, yes)], is_right)
    }

    /// What goes out when they press the one button that it has, letter for letter.
    pub fn to_send(canvas: Canvas, letter: &Question, is_right: bool) -> Asking {
        let Asks { about, yes, .. } = &letter.asks;
        let about = Lines::new(about, Style::Large, canvas.look.ink(), WIDEST, usize::MAX);
        Asking::with(canvas, &about, &[(Button::Send, yes)], is_right)
    }

    fn with(canvas: Canvas, about: &Lines, answers: &[(Button, &str)], is_right: bool) -> Asking {
        let look = canvas.look;
        let mut row = Row::new(SIDE, about.size.h + LINE - about.pitch);
        let text = row.put(about.size);
        row.skip(SIDE - BETWEEN);
        let answers = answers.iter().map(|&(button, says)| {
            // What a no is on, and what it says. The other ones stand out.
            let (under, ink) = match button {
                Button::No => (look.ink().faded(0.12), look.ink()),
                _ => (look.ink(), look.surface()),
            };
            let says = Words::new(says, Style::Strong, ink);
            row.skip(BETWEEN);
            let area = row.put(button::size(&says));
            (button, says, area, under, ink)
        });
        let answers: Vec<_> = answers.collect();
        row.skip((LINE - HIGH) / 2.0);

        let size = row.size();
        // The answers come after the question, wherever one begins to read. What it is about can be a few words of a page
        // in another language: then the answers say where that is.
        let is_from_right = about.are_from_right() || answers.iter().any(|(_, says, ..)| says.stand_right());
        let place = |area: Rect| canvas.sharp(side(area, size.w, is_from_right));
        let inside = canvas.group();
        inside.setMasksToBounds(true);
        inside.addSublayer(&about.paint(canvas, place(text)));
        let buttons = answers.into_iter().map(|(button, says, area, under, ink)| {
            let spot = Spot::new(canvas, button, place(area), HIGH / 2.0, ink);
            inside.addSublayer(&ground(canvas, spot.area, under));
            inside.addSublayer(&canvas.line(&says, says.line(WIDEST).around(spot.area.center())));
            inside.addSublayer(&spot.veil);
            spot
        });
        let buttons = buttons.collect();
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

    /// Of a no and of a yes.
    fn areas(asking: &Asking) -> [Rect; 2] {
        let areas: Vec<Rect> = asking.buttons.iter().map(|spot| spot.area).collect();
        areas.try_into().expect("it has two answers")
    }

    /// There is no dot in it that they did not say, and no other mark.
    #[test]
    fn all_there_is_to_send_can_be_read_and_has_one_button() {
        let canvas = Canvas {
            look: Look::default(),
            scale: 1.0,
            still_at: None,
        };
        let pitch = Style::Large.letters().pitch;
        let at = Instant::now();
        let says = |words: &str| {
            let asks = Asks {
                about: words.to_owned(),
                no: "",
                yes: "Send to Dardo",
                is_theirs: false,
            };
            Asking::to_send(canvas, &Question::new(asks, None, at), true)
        };
        let short = says("The arrow is too small");
        let [Spot { button, area, .. }] = &short.buttons[..] else {
            panic!("it has one button");
        };
        assert_eq!(
            (*button, short.size.h, area.right() + 7.0),
            (Button::Send, LINE, short.size.w)
        );
        let words = Words::new("The arrow is too small", Style::Large, WHITE).line(WIDEST).w;
        assert!((area.x - (SIDE + words + SIDE)).abs() < 1.0, "{area:?} after {words}");
        // As many letters as it can have, and a word that is no longer than a line.
        let long = says(&"The \"list\" of what I have to do ".repeat(13));
        let lines = (long.size.h - LINE) / pitch + 1.0;
        assert!(
            lines.fract() == 0.0 && lines > 8.0 && long.size.w <= short.size.w + WIDEST,
            "{lines}"
        );
        let is_whole = |words: &str| Lines::new(words, Style::Large, WHITE, WIDEST, usize::MAX).is_whole;
        assert!(is_whole(&"The \"list\" of what I have to do ".repeat(13)));
    }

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
            let [no, yes] = areas(&asking);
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
            let [no, yes] = areas(&asking);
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
        let [no, yes] = areas(&asking);
        assert!(yes.x == 7.0 && yes.right() + 6.0 == no.x, "{yes:?} {no:?}");
        assert!(no.right() + SIDE + SIDE <= asking.size.w);
    }
}

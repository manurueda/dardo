//! A check with a sentence beside it and a button, on one sheet of glass: whether those who make
//! Dardo may know how it is used. The thanks for a yes are the same, without the button.

use std::cell::Cell;

use dardo_system::{Point, Rect};
use objc2::rc::Retained;
use objc2_quartz_core::CALayer;

use super::button::{self, HIGH, ground};
use super::canvas::Canvas;
use super::hanging::hanging;
use super::lines::Lines;
use super::outline::Outline;
use super::words::{Style, Words};
use crate::answer::runs;
use crate::geometry::{Size, side};
use crate::layout::{CARD, LINE, ROUND, SIDE, WIDE};
use crate::theme::Look;

/// The check.
const SIGN: f64 = 18.0;
/// From there to its words, and from these to the button.
const GAP: f64 = 10.0;
const APART: f64 = 20.0;
/// No line of the words is longer beside a button.
const ROOM: f64 = 210.0;

pub(crate) struct Consenting {
    canvas: Canvas,
    /// All that lies on the glass.
    on: Retained<CALayer>,
    check: Retained<CALayer>,
    is_on: Cell<Option<bool>>,
    /// Of the check alone.
    sign: Rect,
    pub size: Size,
    pub round: f64,
    /// The check with its words: one can press both.
    pub ticks: Rect,
    pub button: Option<Rect>,
}

impl Consenting {
    pub fn new(canvas: Canvas, says: &str, done: Option<&str>) -> Consenting {
        let (look, style) = (canvas.look, Style::Strong);
        let ink = look.ink();
        let lines = match done {
            Some(_) => Lines::new(says, style, ink, ROOM, 3),
            None => Lines::one(thanks(says, look), WIDE),
        };
        let done = done.map(|word| Words::new(word, style, ink));
        let is_line = lines.size.h < 1.5 * lines.pitch;
        // What one sees of a line are its capitals: so much over them is empty.
        let empty = (lines.pitch - style.letters().capitals()) / 2.0;
        let (round, high) = match is_line {
            true => (ROUND, LINE),
            false => (CARD, (lines.size.h + 2.0 * (SIDE - empty)).round()),
        };
        // As far from the end of the glass as from its edge.
        let from_the_end = |its: f64| if is_line { (LINE - its) / 2.0 } else { SIDE };
        let left = from_the_end(SIGN) + SIGN + GAP;
        let after = done
            .as_ref()
            .map_or(SIDE, |word| APART + button::size(word).w + from_the_end(HIGH));
        let size = Size::new(even(left + lines.size.w + after), high);
        let is_from_right = lines.are_from_right();
        let in_the_middle = |its: Size, x: f64| {
            let area = its.at(x, (high - its.h) / 2.0);
            canvas.sharp(side(area, size.w, is_from_right))
        };
        let on = canvas.group();
        let sign = in_the_middle(Size::new(SIGN, SIGN), from_the_end(SIGN));
        let said = in_the_middle(lines.size, left);
        on.addSublayer(&lines.paint(canvas, said));
        let button = done.map(|word| {
            let its = button::size(&word);
            let area = in_the_middle(its, size.w - from_the_end(HIGH) - its.w);
            on.addSublayer(&ground(canvas, area, ink.faded(0.12)));
            on.addSublayer(&canvas.line(&word, canvas.sharp(word.line(WIDE).around(area.center()))));
            area
        });
        let check = canvas.group();
        on.addSublayer(&check);
        Consenting {
            canvas,
            on,
            check,
            is_on: Cell::new(None),
            sign,
            size,
            round,
            ticks: sign.with(said).grown(GAP / 2.0),
            button,
        }
    }

    pub fn tick(&self, is_on: bool) {
        if self.is_on.replace(Some(is_on)) == Some(is_on) {
            return;
        }
        // SAFETY: only the main thread changes these layers.
        unsafe { self.check.setSublayers(None) };
        self.check.addSublayer(&check(self.canvas, self.sign, is_on));
    }

    /// All of it, from the top left corner of its sheet. `tip`: see [`hanging`].
    pub fn layer(&self, tip: Option<f64>) -> Retained<CALayer> {
        let layer = hanging(self.canvas, self.size, self.round, tip);
        layer.addSublayer(&self.on);
        layer
    }
}

/// In the ink of all that Dardo says.
fn thanks(says: &str, look: Look) -> Words {
    Words::marked(&runs(says), Style::Large, look.answer(), look.stressed())
}

/// Its middle is on a whole point, and so is the tip.
fn even(wide: f64) -> f64 {
    2.0 * (wide / 2.0).ceil()
}

/// Empty, or ticked in Dardo's own light.
fn check(canvas: Canvas, area: Rect, is_on: bool) -> Retained<CALayer> {
    const ROUND: f64 = 5.5;
    const EDGE: f64 = 1.5;
    let layer = canvas.group();
    if !is_on {
        let ring = Outline::new().rounded(area.grown(-EDGE / 2.0), ROUND - EDGE / 2.0);
        layer.addSublayer(&canvas.fill(ring.path(), canvas.look.ink().faded(0.06)));
        layer.addSublayer(&canvas.stroke(ring.path(), canvas.look.pale(), EDGE));
        return layer;
    }
    let (fill, ink) = canvas.look.fill(None);
    let face = canvas.gradient(area, &fill, (0.0, 0.0), (1.0, 1.0));
    face.setCornerRadius(ROUND);
    layer.addSublayer(&face);
    let at = |x: f64, y: f64| Point::new(area.x + x, area.y + y);
    let tick = Outline::new()
        .start(at(5.1, 9.4))
        .line(at(7.9, 12.2))
        .line(at(12.9, 6.2));
    layer.addSublayer(&canvas.stroke(tick.path(), ink, 2.0));
    layer
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

    use super::*;

    fn card(says: &str, done: Option<&str>) -> Consenting {
        let canvas = Canvas {
            look: Look::default(),
            scale: 2.0,
            still_at: None,
        };
        Consenting::new(canvas, says, done)
    }

    const ASKS: &str = "Enviar datos de uso anónimos, sin voz, pantalla ni texto";

    #[test]
    fn it_is_as_large_as_it_was_drawn() {
        let asks = card(ASKS, Some("Listo"));
        assert_eq!((asks.size, asks.round), (Size::new(342.0, 67.0), CARD));
        let thanks = card("Gracias. Lo cambias en **Ajustes**.", None);
        assert_eq!((thanks.size, thanks.round), (Size::new(298.0, LINE), ROUND));
        assert_eq!(thanks.button, None);
    }

    #[test]
    fn the_thanks_are_whole_in_every_language() {
        let is_cut = |says| !Lines::one(thanks(says, Look::default()), WIDE).is_whole;
        let all = Written::all().map(|language| (language.code(), language.texts().usage.thanks));
        assert_eq!(all.filter(|(_, says)| is_cut(says)).collect::<Vec<_>>(), []);
    }

    #[test]
    fn all_that_can_be_pressed_is_on_the_glass_and_apart() {
        for says in [ASKS, "أرسل بيانات استخدام مجهولة، بلا صوت ولا شاشة ولا نص", "Send it"]
        {
            let card = card(says, Some("Done"));
            let button = card.button.expect("it has one");
            let sheet = card.size.at(0.0, 0.0);
            for area in [card.ticks, button] {
                assert_eq!(area.common(sheet), Some(area), "{says}");
            }
            assert_eq!(card.ticks.common(button), None, "{says}");
            let is_turned = says != ASKS && says != "Send it";
            assert_eq!(card.sign.x > button.x, is_turned, "{says}");
        }
    }
}

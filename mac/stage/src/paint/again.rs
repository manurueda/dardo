//! What goes on by itself, as wide as its words: a ring with the icon of its app in it, and what it does there. What it
//! has found shines, and has two buttons at its end: one puts it away, and one opens the app.

use std::time::Instant;

use dardo_system::{Point, Rect, icon_of};

use super::band::{Band, TOP, words};
use super::button::{self, HIGH, ground};
use super::canvas::Canvas;
use super::kept::Kept;
use super::parts::{cross, sign};
use super::words::{Style, Words};
use crate::again::Again as Says;
use crate::geometry::{Size, larger, moved, side};
use crate::layout::{LINE, Row, WIDE, WIDEST};
use crate::list::Part;
use crate::strip::{Piece, State};
use crate::theme::Look;

/// The middle of the ring, and from there to the middle of its line.
const RING: Point = Point::new(28.0, LINE / 2.0);
pub(super) const AROUND: f64 = 12.5;
/// Of the app in it, and of the dart when there is none.
const APP: f64 = 15.0;
pub(super) const DART: f64 = 13.0;
/// The words begin there. So much is after them, or before the buttons.
const FROM: f64 = 51.0;
pub(super) const AFTER: f64 = 19.0;
const BEFORE: f64 = 18.0;
/// From one button to the other, and from there to the end.
const APART: f64 = 6.0;
const END: f64 = 7.0;
/// Of the cross: so far it goes to each side, and how thick it is.
const CROSS: f64 = 4.0;
const THICK: f64 = 1.7;

/// All of it, which a ring that is full says.
const ALL: Piece = Piece {
    part: Part::Done,
    was: None,
};

/// On the glass of the cards.
pub(crate) struct Again {
    pub band: Band,
    /// Where one puts it away, and where one opens its app, from its top left corner. What begins has neither.
    pub away: Option<Rect>,
    pub see: Option<Rect>,
    /// Not all of its words fit.
    pub is_cut: bool,
    /// Dardo keeps something for them, and the glass grows with what that is.
    kept: Option<Kept>,
}

impl Again {
    /// `see`: what the button for the app says.
    pub fn new(canvas: Canvas, says: &Says, see: &str) -> Again {
        if let Some(first) = &says.keeps {
            let (band, kept) = Kept::new(canvas, [first, &says.words], says.since);
            return Again {
                band,
                away: None,
                see: None,
                is_cut: kept.is_cut,
                kept: Some(kept),
            };
        }
        let (large, zoom, look) = (canvas.zoomed(), canvas.zoom(), canvas.look);
        let words = words(&says.words, look.stressed());
        let has_app = says.is_found && says.app.is_some();
        let see = has_app.then(|| Words::new(see, Style::Strong, look.surface()));

        let (end, away, on_see) = buttons(says.is_found, see.as_ref());
        let line = words.line(WIDE - FROM - end.size().w);
        // Its window is on whole points, also when they want it larger.
        let wide = ((FROM + line.w + end.size().w) * zoom).ceil() / zoom;

        let is_from_right = words.stand_right() || see.as_ref().is_some_and(Words::stand_right);
        let place = |area: Rect| side(area, wide, is_from_right);
        let at_the_end = |area: Rect| place(moved(area, wide - end.size().w, 0.0));
        let [away, on_see] = [away, on_see].map(|area| area.map(at_the_end));
        let ring = place(Rect::at(RING)).center();

        let band = Band::new(canvas, Size::new(wide, LINE));
        let mark = match says.app.as_deref().and_then(icon_of) {
            Some(app) => large.icon(&app, Size::new(APP, APP).around(ring)),
            None => sign(large, Size::new(DART, DART).around(ring), look.pen(None)),
        };
        band.held.addSublayer(&mark);
        band.held.addSublayer(&large.line(&words, place(line.at(FROM, TOP))));
        if let Some(area) = away {
            band.held.addSublayer(&ground(large, area, look.ink().faded(0.12)));
            band.held.addSublayer(&cross(large, area.center(), CROSS, THICK));
        }
        if let Some((see, area)) = see.zip(on_see) {
            band.held.addSublayer(&ground(large, area, look.ink()));
            let word = see.line(WIDEST).around(area.center());
            band.held.addSublayer(&large.line(&see, word));
        }
        let far: &[Piece] = if says.is_found { &[ALL] } else { &[] };
        band.light((ring, AROUND), is_from_right)
            .show(far, State::Done, says.since);
        Again {
            band,
            away: away.map(|area| larger(area, zoom)),
            see: on_see.map(|area| larger(area, zoom)),
            is_cut: words.line(f64::MAX).w > line.w,
            kept: None,
        }
    }

    /// As large as it gets.
    pub fn size(&self) -> Size {
        self.kept.as_ref().map_or_else(|| self.band.size(), Kept::size)
    }

    /// There, so much of it. `area` is as large as it gets. Returns whether it looks different in a moment.
    pub fn show(&mut self, area: Rect, seen: f64, now: Instant) -> bool {
        match &self.kept {
            Some(kept) => kept.show(&mut self.band, area, seen, now),
            None => {
                self.band.show(area, seen);
                false
            }
        }
    }
}

/// What stands behind the words, and its buttons in there. The words have the room that is left before it.
fn buttons(is_found: bool, see: Option<&Words>) -> (Row, Option<Rect>, Option<Rect>) {
    let (before, after) = if is_found { (BEFORE, END) } else { (0.0, AFTER) };
    let mut end = Row::new(before, LINE);
    let away = is_found.then(|| end.put(Size::new(HIGH, HIGH)));
    let on_see = see.map(|see| {
        end.skip(APART);
        end.put(button::size(see))
    });
    end.skip(after);
    (end, away, on_see)
}

/// Whether one reads all of these words on what it has found, before both buttons. `see`: what the second one says.
pub(crate) fn fits(found: &str, see: &str) -> bool {
    let look = Look::default();
    let see = Words::new(see, Style::Strong, look.surface());
    let (end, ..) = buttons(true, Some(&see));
    words(found, look.stressed()).line(f64::MAX).w <= WIDE - FROM - end.size().w
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::again::Moment;
    use crate::choices::TextSize;

    /// No Mac has it. An icon is for the main thread alone, and these tests run on others.
    const BOAT: Option<&str> = Some("The boat of Ada");

    fn canvas(text_size: TextSize) -> Canvas {
        Canvas {
            look: Look {
                text_size,
                ..Look::default()
            },
            scale: 2.0,
            still_at: None,
        }
    }

    fn painted(words: &str, app: Option<&str>, is_found: bool, see: &str, text_size: TextSize) -> Again {
        let moment = if is_found { Moment::Found } else { Moment::Begins };
        let says = Says::new(words.into(), app, moment, None, Instant::now());
        Again::new(canvas(text_size), &says, see)
    }

    #[test]
    fn it_is_as_wide_as_its_words_until_those_are_too_long() {
        let begins = |words: &str| painted(words, BOAT, false, "See it", TextSize::Standard);
        let short = begins("Every 10 min: Get up");
        let wide = words("Every 10 min: Get up", Look::default().ink()).line(WIDE).w;
        assert_eq!((short.band.size(), short.is_cut), (Size::new(wide + 70.0, 44.0), false));
        assert_eq!((short.away, short.see), (None, None), "nothing is to be pressed there");
        let long = begins("Every 10 min: See whether Ada has written about the boat, and what she says of it");
        assert_eq!((long.band.size(), long.is_cut), (Size::new(380.0, 44.0), true));
    }

    #[test]
    fn it_is_known_before_whether_its_words_fit() {
        for see in ["See it", "Ansehen"] {
            for count in 1..60 {
                let words = "Ada ".repeat(count);
                let is_cut = painted(words.trim(), BOAT, true, see, TextSize::Standard).is_cut;
                assert_eq!(fits(words.trim(), see), !is_cut, "{count} times, {see}");
            }
        }
    }

    #[test]
    fn what_it_has_found_can_be_put_away_and_seen_in_its_app() {
        let found = |app| painted("Ada has written", app, true, "See it", TextSize::Standard);
        let [with, without] = [found(BOAT), found(None)];
        let (away, see) = (with.away.unwrap(), with.see.unwrap());
        assert!(away.right() + 6.0 == see.x && see.right() + 7.0 == with.band.size().w);
        assert_eq!((away.w, away.h, see.y, see.h), (30.0, 30.0, 7.0, 30.0));
        assert_eq!(without.see, None, "nobody knows where that is");
        assert_eq!(without.away.unwrap().right() + 7.0, without.band.size().w);
    }

    #[test]
    fn it_is_read_from_the_right_where_its_words_or_its_button_are() {
        for (words, see, is_from_right) in [
            ("Ada has written", "See it", false),
            ("עדה כתבה", "הצגה", true),
            ("Ada has written", "הצגה", true),
        ] {
            let found = painted(words, BOAT, true, see, TextSize::Standard);
            let (away, see) = (found.away.unwrap(), found.see.unwrap());
            let to_the_end = if is_from_right {
                see.x
            } else {
                found.band.size().w - see.right()
            };
            assert_eq!((see.x < away.x, to_the_end), (is_from_right, 7.0), "{words}");
        }
    }

    #[test]
    fn it_grows_with_what_they_read_and_stays_on_whole_points() {
        for (text_size, by) in [(TextSize::Large, 1.25), (TextSize::ExtraLarge, 1.5)] {
            for words in ["Ada has written", "Get up", "The train has a new time"] {
                let found = painted(words, BOAT, true, "See it", text_size);
                let (size, see) = (found.band.size(), found.see.unwrap());
                assert_eq!((size.w.fract(), size.h, see.h), (0.0, 44.0 * by, 30.0 * by), "{words}");
                assert!(
                    (see.right() + 7.0 * by - size.w).abs() < 1e-9,
                    "{words}: {see:?} {size:?}"
                );
            }
        }
    }
}

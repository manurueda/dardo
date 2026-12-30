//! What did not work, on a card of its own: a red sign, what is the matter, and
//! in the row under that how to go on. All of it is there at once: nobody looks
//! for a way out with the pointer.

use std::rc::Rc;

use dardo_language::Texts;
use dardo_system::Rect;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_foundation::NSSize;

use super::button::Button;
use super::buttons::Buttons;
use super::card::{Card, SIDE, WHOLE};
use super::plate::Plate;
use crate::colour::Colour;
use crate::drawing::Drawing;
use crate::failure::{Way, with_their_units};
use crate::foot::{self, Report, foot, needs};
use crate::geometry::{Size, larger, side};
use crate::layout::{CARD, WIDE, room};
use crate::paint::{Canvas, Inks, Outline, Pictogram, Style, Words, is_from_right, rect};
use crate::reading::Reading;
use crate::sheet::Sheet;
use crate::theme::WHITE;
use crate::touch::Touch;

/// The red sign, as high as the first line.
const SIGN: Rect = Rect::new(SIDE, 15.0, 22.0, 22.0);
/// The cross on it reaches so far from its middle.
const CROSS: f64 = 3.6;
/// Where the words begin.
const WORDS: f64 = SIGN.x + SIGN.w + 10.0;
/// What the text has over it on the card. The rest is its own.
const OVER: f64 = 2.0;
const AROUND: f64 = 12.0;
/// Under the row of buttons.
const UNDER: f64 = 14.0;
/// So wide the card gets for that row, and no wider.
const WIDEST: f64 = 430.0;
/// Before the picture on a button, from there to its words, and after them.
const BEFORE: f64 = 11.0;
const ICON: f64 = 16.0;
const TO_WORDS: f64 = 7.0;
const AFTER: f64 = 14.0;
/// The same of what reports it, which looks like words and no button.
const FLAG: f64 = 15.0;
const TO_REPORT: f64 = 6.0;
/// One sees that it is one while the pointer is there: so much of it is around them.
const AROUND_REPORT: f64 = 8.0;

/// So much ink is on what they can press, and so much while the pointer is.
const GROUND: [f64; 2] = [0.12, 0.20];
const FILLED: [f64; 2] = [1.0, 0.86];
const REPORT: [f64; 2] = [0.0, 0.09];
/// Of the red under the cross.
const RED: [f64; 2] = [1.0, 0.8];

/// How wide the card has to be, so that its row has room. It stays inside a small display.
pub(super) fn wide(canvas: Canvas, words: &Texts, failure: &Drawing, display: Rect) -> f64 {
    let most = (room(display).w / canvas.zoom()).clamp(WIDE, WIDEST);
    let (report, ways) = labels(canvas.zoomed(), words, failure);
    let row = needs(most - 2.0 * SIDE, report.alone(), &on_buttons(&ways));
    // In each size of the letters so many points are a whole number of them.
    let wide = ((row + 2.0 * SIDE) / WHOLE).ceil() * WHOLE;
    wide.clamp(WIDE, most)
}

/// As large as `most`. `tell` hears what the user does with it.
pub(super) fn failed(
    main: MainThreadMarker,
    canvas: Canvas,
    words: &Texts,
    number: u64,
    failure: &Drawing,
    most: Size,
    tell: Rc<dyn Fn(Touch)>,
) -> Card {
    let (whole, zoom) = (canvas, canvas.zoom());
    let canvas = canvas.zoomed();
    let look = canvas.look;
    let is_from_right = is_from_right(&failure.words);

    let (report, ways) = labels(canvas, words, failure);
    let foot = foot(most.w - 2.0 * SIDE, report.alone(), &on_buttons(&ways));

    let mut text = Reading::new(most.w - WORDS + SIDE, NSSize::new(SIDE, AROUND), main);
    let inks = Inks {
        words: look.ink(),
        stressed: look.ink(),
        names: look.ink(),
        signs: look.fails(),
        sign: "•",
        is_short: true,
    };
    let high = text.show(&with_their_units(&failure.words), canvas, inks);
    let over = canvas.pixel(OVER);
    // What scrolls comes to rest where its letters are sharp.
    let highest = ((most.h - over - foot.high - UNDER) / WHOLE).floor() * WHOLE;
    let high = high.min(highest);

    let on = Sheet::new(main, Size::new(most.w, over + high + foot.high + UNDER));
    let area = Rect::new(WORDS - SIDE, over, most.w - WORDS + SIDE, high);
    let area = side(area, most.w, is_from_right);
    text.fit(Rect {
        x: canvas.pixel(area.x),
        ..area
    });
    on.addSubview(&text.view);

    let put = |button: &Button, area: Rect| {
        button.setFrame(rect(canvas.sharp(side(area, most.w, is_from_right))));
        on.addSubview(button);
    };
    let in_row = |place: Rect| Rect {
        x: SIDE + place.x,
        y: over + high + place.y,
        ..place
    };
    let ways = failure.ways.iter().zip(&ways);
    for (n, ((way, says), place)) in ways.zip(&foot.ways).enumerate() {
        let shades = if n == 0 { FILLED } else { GROUND }.map(|share| look.ink().faded(share));
        let row = Row {
            before: BEFORE,
            icon: Some((Pictogram::Of(way.icon), ICON)),
            gap: TO_WORDS,
            is_from_right,
        };
        let (tell, press) = (tell.clone(), way.press.clone());
        let names = [&*way.says, does(way, words)];
        let button = Button::painted(main, canvas, size(*place), shades, names, move |_| tell(press.clone()));
        row.put(canvas, &button, says);
        put(&button, in_row(*place));
    }

    let area = in_row(foot.report);
    let area = Rect::new(area.x - AROUND_REPORT, area.y, area.w + 2.0 * AROUND_REPORT, area.h);
    let row = Row {
        before: AROUND_REPORT,
        icon: foot.has_flag.then_some((Pictogram::Flag, FLAG)),
        gap: TO_REPORT,
        is_from_right,
    };
    let names = [words.notices.report_it, words.on_screen.opens_github];
    let shades = REPORT.map(|share| look.ink().faded(share));
    let (hears, says) = (tell.clone(), failure.words.clone());
    let button = Button::painted(main, canvas, size(area), shades, names, move |_| {
        hears(Touch::Report(says.clone()));
    });
    row.put(canvas, &button, &report);
    put(&button, area);

    let sign = close(main, canvas, words.on_screen.dismiss_failure, number, tell);
    put(&sign, SIGN);
    let plate = Plate::new(main, whole, &on, CARD);
    plate.say(words.spoken.failure);
    let cross = larger(canvas.sharp(side(SIGN, most.w, is_from_right)), zoom);
    Card::with(plate, Buttons::new(Vec::new()), cross, text)
}

/// What is written in that row: on what reports it, and on each button.
fn labels(canvas: Canvas, words: &Texts, failure: &Drawing) -> (Label, Vec<Label>) {
    let look = canvas.look;
    let report = Label::new(canvas, words.notices.report_it, look.pale());
    // The likelier one is filled.
    let ink = |n: usize| if n == 0 { look.surface() } else { look.ink() };
    let ways = failure.ways.iter().enumerate();
    let ways = ways.map(|(n, way)| Label::new(canvas, &way.says, ink(n)));
    (report, ways.collect())
}

/// How wide the buttons with these words are.
fn on_buttons(ways: &[Label]) -> Vec<f64> {
    let wide = |says: &Label| BEFORE + ICON + TO_WORDS + says.wide + AFTER;
    ways.iter().map(wide).collect()
}

fn size(area: Rect) -> Size {
    Size::new(area.w, area.h)
}

/// What comes of it, to who wonders before they press: the order as the agent gets it.
fn does<'a>(way: &'a Way, words: &'a Texts) -> &'a str {
    match &way.press {
        Touch::GoesOn(order) => order,
        Touch::SignIn => words.on_screen.opens_sign_in,
        _ => &way.says,
    }
}

/// The red sign with a white cross. It is what takes the card away, too, and so
/// no other button lies beside the words.
fn close(main: MainThreadMarker, canvas: Canvas, says: &str, number: u64, tell: Rc<dyn Fn(Touch)>) -> Retained<Button> {
    let shades = RED.map(|share| canvas.look.fails().faded(share));
    let sign = Button::painted(main, canvas, size(SIGN), shades, [says; 2], move |_| {
        tell(Touch::Dismiss(number));
    });
    let middle = size(SIGN).at(0.0, 0.0).center();
    let to = |x: f64, y: f64| middle.moved(x * CROSS, y * CROSS);
    let cross = Outline::new().start(to(-1.0, -1.0)).line(to(1.0, 1.0));
    let cross = cross.start(to(1.0, -1.0)).line(to(-1.0, 1.0));
    sign.put(&canvas.stroke(cross.path(), WHITE, 2.0));
    sign
}

/// The words on something that they can press.
struct Label {
    words: Words,
    ink: Colour,
    wide: f64,
}

impl Label {
    fn new(canvas: Canvas, says: &str, ink: Colour) -> Label {
        let words = Words::new(says, Style::Strong, ink);
        let wide = canvas.whole(words.line(f64::MAX).w);
        Label { words, ink, wide }
    }

    /// Of what reports it, which is on no button.
    fn alone(&self) -> Report {
        Report {
            flagged: FLAG + TO_REPORT + self.wide,
            bare: self.wide,
        }
    }
}

/// What is on a button, from where one begins to read.
struct Row {
    before: f64,
    /// And how large that is.
    icon: Option<(Pictogram, f64)>,
    /// From there to the words.
    gap: f64,
    is_from_right: bool,
}

impl Row {
    fn put(&self, canvas: Canvas, on: &Button, says: &Label) {
        let Size { w, h } = on.size();
        let mut begins = self.before;
        if let Some((picture, large)) = self.icon {
            let area = side(
                Rect::new(begins, (h - large) / 2.0, large, large),
                w,
                self.is_from_right,
            );
            on.put(&picture.layer(canvas, canvas.sharp(area), says.ink, self.is_from_right));
            begins += large + self.gap;
        }
        // Longer ones end in dots.
        let room = says.wide.min(w - begins - self.before.min(AFTER));
        let area = Rect::new(begins, (h - foot::HIGH) / 2.0, room, foot::HIGH);
        on.put(&canvas.line(&says.words, side(area, w, self.is_from_right)));
    }
}

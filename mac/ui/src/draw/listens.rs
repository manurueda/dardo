//! When it listens: a card with a picture for each way, of which one holds. That one has the ring and the light of the
//! key of who thinks. The keyboard goes from one to the next with the arrows.

use std::cell::Cell;

use dardo_stage::keys::{Keys, SIGN};
use dardo_stage::lettering::Weight;
use dardo_stage::upright;
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityRadioGroupRole, NSBezierPath, NSCompositingOperation, NSEvent, NSGraphicsContext,
    NSImage, NSView, NSWindingRule,
};
use objc2_foundation::{NSEdgeInsets, NSPoint, NSRect, NSSize, NSString};

use super::arrows::{Arrow, arrow};
use super::button::Button;
use super::faces::{Face, On, State};
use super::included::{self, read};
use super::look::{BLACK, INK, PALE, PLATE, lit};
use super::mirror::{draw_as_read, right, seen};
use super::plates::edged;
use super::shapes::{area, blend, blurred, clipped, faded, plate, rim, within};
use super::target::Target;
use super::words::Setting;
use super::{dart, drawn, moving, ways};
use crate::page::{Listen, Scene, Style};

/// Of a card. Its picture is as wide, and the words have what is under that.
pub const CARD: NSSize = NSSize::new(308.0, 242.0);
const PICTURE: f64 = 200.0;
const ROUND: f64 = 19.0;
/// From one to the next.
const APART: f64 = 16.0;
/// Before the words and after them, what that leaves them, and between them and a key.
const PAD: f64 = 16.0;
const ROOM: f64 = CARD.width - 2.0 * PAD;
const GAP: f64 = 4.0;
/// The dart on the laptop, which is at the same place in both pictures: how large, and where its middle is.
const DART: f64 = 54.0;
const LID: [f64; 2] = [146.0, 153.7];
/// How much one sees of the picture that does not hold, and of that with the pointer over it.
const RESTS: f64 = 0.62;
const NEAR: f64 = 0.85;
/// Around the one that holds: how wide the ring is, how far out its light begins, how soft that is and how much of it
/// there is, and the room for it.
const RING: f64 = 2.5;
const OUT: f64 = 2.0;
const SOFT: f64 = 14.0;
const GLOW: f64 = 0.62;
pub const LIGHT: f64 = 18.0;
/// The keyboard has a ring of its own, so far from that one.
const BESIDE: f64 = 2.0;

thread_local! {
    static ALWAYS: Option<Retained<NSImage>> = read(include_bytes!("../../pictures/hears-always.webp"));
    static HELD: Option<Retained<NSImage>> = read(include_bytes!("../../pictures/hears-held.webp"));
}

pub struct Ivars {
    /// Of the row. The cards are in its middle.
    width: f64,
    chosen: Cell<Option<usize>>,
}

define_class!(
    // SAFETY: a view that draws itself under the buttons in it, and leaves to the
    // original the keys that it does not know.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct Listens;

    impl Listens {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            if let Some(place) = self.ivars().chosen.get() {
                draw_as_read(self, || draw_light(self.card(place)));
            }
        }

        #[unsafe(method(intrinsicContentSize))]
        fn size(&self) -> NSSize {
            NSSize::new(self.ivars().width, CARD.height)
        }

        #[unsafe(method(alignmentRectInsets))]
        fn insets(&self) -> NSEdgeInsets {
            drawn::around(LIGHT)
        }

        /// One of the cards has the keyboard, and does not know the key.
        #[unsafe(method(keyDown:))]
        fn key_goes_down(&self, event: &NSEvent) {
            match arrow(event) {
                Some(Arrow::Down(by)) => ways::step(self, by.into()),
                Some(Arrow::Across(by)) => ways::step(self, (by * right(self)).into()),
                // SAFETY: with what it was called with.
                None => unsafe { msg_send![super(self), keyDown: event] },
            }
        }
    }
);

impl Listens {
    pub fn new(many: usize, width: f64, target: &Target, mtm: MainThreadMarker) -> Retained<Listens> {
        let listens = Listens::alloc(mtm).set_ivars(Ivars {
            width,
            chosen: Cell::new(None),
        });
        // SAFETY: `init` of an NSView.
        let listens: Retained<Listens> = unsafe { msg_send![super(listens), init] };
        listens.setAccessibilityElement(true);
        // SAFETY: a constant of AppKit.
        listens.setAccessibilityRole(Some(unsafe { NSAccessibilityRadioGroupRole }));
        for place in 0..many {
            let card = Button::new(Face::Listen, target, mtm);
            card.setTag(place as isize);
            listens.addSubview(&card);
        }
        listens
    }

    pub fn show(&self, all: &[Listen], chosen: Option<usize>) {
        for (place, (card, listen)) in ways::all(self).iter().zip(all).enumerate() {
            card.show(On {
                listen: Some(listen.clone()),
                ..On::default()
            });
            let heard = NSString::from_str(&listen.heard);
            card.setToolTip(is_cut(listen).then_some(&*heard));
            card.setAccessibilityLabel(Some(&heard));
            card.turn(chosen == Some(place));
        }
        self.place();
        self.holds(chosen);
    }

    /// What is around the one that holds goes there: the app says so, or they
    /// have just pressed that one.
    pub fn holds(&self, chosen: Option<usize>) {
        let before = self.ivars().chosen.replace(chosen);
        if before == chosen {
            return;
        }
        if before.is_some() && self.window().is_some() && !moving::is_still() {
            moving::pass(self);
        }
        self.setNeedsDisplay(true);
    }

    /// The first one stands where one begins to read.
    pub fn place(&self) {
        let wide = self.ivars().width + 2.0 * LIGHT;
        for (place, card) in ways::all(self).iter().enumerate() {
            card.setFrame(seen(self, wide, self.card(place)));
        }
    }

    /// Where it is, as if one read from the left.
    fn card(&self, place: usize) -> NSRect {
        let (each, many) = (CARD.width + APART, ways::all(self).len());
        let first = LIGHT + (self.ivars().width + APART - many as f64 * each) / 2.0;
        area(first + place as f64 * each, LIGHT, CARD.width, CARD.height)
    }
}

/// Of a card, and of what goes around one.
fn shape(whole: NSRect) -> Retained<NSBezierPath> {
    plate(whole, ROUND + (whole.size.width - CARD.width) / 2.0)
}

/// What the keyboard rings: more than the card, or its ring would lie over that of the one that holds.
pub fn ringed(whole: NSRect) -> NSRect {
    within(whole, -RING - BESIDE)
}

pub fn outline(whole: NSRect) -> Retained<NSBezierPath> {
    shape(whole)
}

/// Around the one that holds. One sees through a card, so there is nothing of it under that.
fn draw_light(card: NSRect) {
    let room = NSBezierPath::bezierPathWithRect(within(card, -LIGHT));
    let outside = NSBezierPath::bezierPathWithRect(within(card, -LIGHT));
    outside.appendBezierPath(&shape(card));
    outside.setWindingRule(NSWindingRule::EvenOdd);
    clipped(&outside, || {
        faded(GLOW, || {
            blurred(within(card, -OUT), shape, BLACK, SOFT);
            // It stays as thick as it is, in these colours.
            clipped(&room, || {
                if let Some(here) = NSGraphicsContext::currentContext() {
                    here.setCompositingOperation(NSCompositingOperation::SourceIn);
                }
                blend(&room, &lit(), 0.0);
            });
        });
    });
    rim(within(card, -RING), shape, &lit(), 0.0, RING);
}

/// The card. What is around it is drawn under it.
pub fn draw(listen: &Listen, whole: NSRect, state: State) {
    blend(&shape(whole), &PLATE, 90.0);
    let NSPoint { x, y } = whole.origin;
    let picture = area(x, y, whole.size.width, PICTURE);
    clipped(&shape(whole), || {
        let scene = match listen.scene {
            Scene::Home => &ALWAYS,
            Scene::People => &HELD,
        };
        let share = match state {
            State { is_on: true, .. } => 1.0,
            State { is_near: true, .. } | State { is_down: true, .. } => NEAR,
            _ => RESTS,
        };
        faded(share, || included::draw(scene, picture));
        upright(picture, || {
            let [across, down] = LID;
            let around = area(x + across - DART / 2.0, y + down - DART / 2.0, DART, DART);
            dart::draw_on_a_picture(around, DART);
        });
    });
    if state.theme.is_strong && !state.is_on {
        edged(whole, shape);
    }
    let room = area(x + PAD, y + PICTURE, ROOM, CARD.height - PICTURE);
    draw_does(listen, room, state);
}

fn draw_does(listen: &Listen, room: NSRect, state: State) {
    let (style, lines) = laid(listen);
    let (weight, ink) = match state.is_on {
        true => (Weight::Medium, INK),
        false => (Weight::Regular, PALE),
    };
    let setting = Setting::of(style).weighing(weight).inked(ink);
    let pitch = setting.pitch();
    let mut top = room.min().y + (room.size.height - lines.len() as f64 * pitch) / 2.0;
    for line in lines {
        let mut left = room.min().x;
        for piece in line {
            match &piece {
                Piece::Words(words) => setting.write(words, area(left, top, room.max().x - left, pitch), state.theme),
                Piece::Keys(keys) => {
                    let there = area(left, top + (pitch - SIGN.high) / 2.0, SIGN.width(keys), SIGN.high);
                    upright(there, || {
                        SIGN.draw(keys, there.origin, state.theme.is_dark, state.theme.is_strong)
                    });
                }
            }
            left += piece.width(setting) + GAP;
        }
        top += pitch;
    }
}

/// Some of what stands under a picture.
#[derive(Debug, Clone, PartialEq)]
enum Piece<'a> {
    Words(String),
    Keys(&'a Keys),
}

impl Piece<'_> {
    fn width(&self, setting: Setting) -> f64 {
        match self {
            Piece::Words(words) => setting.width(words),
            Piece::Keys(keys) => SIGN.width(keys),
        }
    }
}

/// Its lines, and how large they are. What has no room on one is smaller, and what has none then goes on in a second.
fn laid(listen: &Listen) -> (Style, Vec<Vec<Piece<'_>>>) {
    let [before, after] = &listen.does;
    let words = |part: &str| {
        let words = part.split(' ').filter(|word| !word.is_empty());
        words.map(|word| Piece::Words(word.into())).collect::<Vec<_>>()
    };
    let mut all = words(before);
    all.extend(listen.keys.as_ref().map(Piece::Keys));
    all.extend(words(after));
    let line = joined(&all);
    let fits = |style: &Style| wide(&line, *style) <= ROOM;
    if let Some(style) = [Style::Body, Style::Label].into_iter().find(fits) {
        return (style, vec![line]);
    }
    let lines = |at: usize| {
        let (first, then) = all.split_at(at);
        [joined(first), joined(then)]
    };
    let widest = |at: &usize| {
        let [first, then] = lines(*at).map(|line| wide(&line, Style::Label));
        first.max(then)
    };
    let best = (1..all.len()).min_by(|one, other| widest(one).total_cmp(&widest(other)));
    (Style::Label, best.map_or_else(|| vec![line], |at| lines(at).into()))
}

/// The one that holds is a little wider, and its words break where those of the other do.
fn wide(line: &[Piece], style: Style) -> f64 {
    let setting = Setting::of(style).weighing(Weight::Medium);
    line.iter().map(|piece| piece.width(setting) + GAP).sum::<f64>() - GAP
}

/// Words that stand beside each other are written as one.
fn joined<'a>(pieces: &[Piece<'a>]) -> Vec<Piece<'a>> {
    let mut line: Vec<Piece> = vec![];
    for piece in pieces {
        match (line.last_mut(), piece) {
            (Some(Piece::Words(words)), Piece::Words(word)) => *words += &format!(" {word}"),
            _ => line.push(piece.clone()),
        }
    }
    line
}

/// Whether there is no room for all of its words.
fn is_cut(listen: &Listen) -> bool {
    let (style, lines) = laid(listen);
    lines.iter().any(|line| wide(line, style) > ROOM)
}

#[cfg(test)]
mod tests {
    use dardo_app::View;
    use dardo_language::Written;

    use super::*;
    use crate::own::Own;
    use crate::page::Kind;
    use crate::pages::voice;
    use crate::testing::samples::{ready, with_keys};

    /// Both, as the page has them.
    fn cards(view: &View, language: Written) -> Vec<Listen> {
        let view = View {
            shown_in: Some(language),
            ..view.clone()
        };
        let page = voice::page(&view, &Own::default());
        let Kind::Listens { ways, .. } = &page.0[0].controls[0].kind else {
            panic!("no cards");
        };
        ways.clone()
    }

    #[test]
    fn with_control_alone_one_line_is_enough_in_every_language() {
        for language in Written::all() {
            for listen in cards(&ready(), language) {
                let (style, lines) = laid(&listen);
                assert_eq!(
                    (style, lines.len()),
                    (Style::Body, 1),
                    "{}: {listen:?}",
                    language.code()
                );
            }
        }
    }

    #[test]
    fn with_more_keys_the_words_are_smaller_or_go_on_and_all_of_them_are_there() {
        let mut sizes = [0; 3];
        for language in Written::all() {
            for keys in [
                "control+option+space",
                "control+option+shift+cmd+space",
                "control+option+shift+cmd+pagedown",
                "control+option+shift+cmd+forwarddelete",
            ] {
                for listen in cards(&with_keys(keys), language) {
                    let (style, lines) = laid(&listen);
                    let says = format!("{} {keys}: {lines:?}", language.code());
                    assert!(lines.len() < 3 && !is_cut(&listen), "{says}");
                    let has_keys = |line: &&Vec<Piece>| line.iter().any(|piece| matches!(piece, Piece::Keys(_)));
                    assert_eq!(
                        lines.iter().filter(has_keys).count(),
                        usize::from(listen.keys.is_some()),
                        "{says}"
                    );
                    let said = lines.iter().flatten().filter_map(|piece| match piece {
                        Piece::Words(words) => Some(&**words),
                        Piece::Keys(_) => None,
                    });
                    let does: Vec<_> = listen.does.iter().flat_map(|part| part.split_whitespace()).collect();
                    let said: Vec<_> = said.flat_map(str::split_whitespace).collect();
                    assert_eq!(said, does, "{says}");
                    sizes[if style == Style::Body { 0 } else { lines.len() }] += 1;
                }
            }
        }
        assert!(
            sizes.iter().all(|size| *size > 0),
            "each of the three is needed: {sizes:?}"
        );
    }
}

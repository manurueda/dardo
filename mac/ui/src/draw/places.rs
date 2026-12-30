//! Where they use Dardo: two cards with a picture, of which a click chooses one.

use dardo_stage::keys::SIGN;
use dardo_stage::lettering::Weight;
use dardo_stage::upright;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSAccessibility, NSAccessibilityGroupRole, NSBezierPath, NSEvent, NSImage, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use super::arrows::{Arrow, arrow};
use super::button::{Button, has_keyboard};
use super::dart;
use super::faces::{Face, On, State};
use super::included::{self, read};
use super::look::{CHOSEN, TOUCHED};
use super::mirror::{right, seen};
use super::plates::{draw_plate, edged};
use super::shapes::{area, clipped, fill, plate};
use super::target::Target;
use super::words::Setting;
use crate::page::{Place, Scene, Style};

/// Of a card. Its picture is a square, as wide as the card.
pub const CARD: NSSize = NSSize::new(248.0, 317.0);
const ROUND: f64 = 19.0;
/// From one to the other, and over both and under them.
const APART: f64 = 12.0;
const AROUND: f64 = 2.0;
/// Where the words begin and end, and how far down each line of them is.
const PAD: f64 = 16.0;
const NAME: f64 = 258.0;
const DOES: f64 = 281.0;
/// Between a word and the key after it.
const GAP: f64 = 4.0;
/// The dart on the laptop, which is at the same place in both pictures: how large, and where its middle is.
const DART: f64 = 46.3;
const LID: [f64; 2] = [117.6, 175.6];

thread_local! {
    static HOME: Option<Retained<NSImage>> = read(include_bytes!("../../pictures/at-home.webp"));
    static PEOPLE: Option<Retained<NSImage>> = read(include_bytes!("../../pictures/around-people.webp"));
}

define_class!(
    // SAFETY: a view that only holds buttons. It calls the originals of the methods that do more.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    pub struct Places;

    impl Places {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(intrinsicContentSize))]
        fn size(&self) -> NSSize {
            NSSize::new(2.0 * CARD.width + APART, CARD.height + 2.0 * AROUND)
        }

        /// The arrows go to the cards from here, also for whoever never goes through a window with Tab.
        #[unsafe(method(acceptsFirstResponder))]
        fn takes_the_keyboard(&self) -> bool {
            true
        }

        /// Tab goes to the cards themselves.
        #[unsafe(method(canBecomeKeyView))]
        fn is_on_the_way(&self) -> bool {
            false
        }

        #[unsafe(method(viewDidMoveToWindow))]
        fn has_another_window(&self) {
            // SAFETY: with what it was called with.
            let () = unsafe { msg_send![super(self), viewDidMoveToWindow] };
            if let Some(window) = self.window() {
                window.makeFirstResponder(Some(self));
            }
        }

        /// Also from a card, which does not know the key.
        #[unsafe(method(keyDown:))]
        fn key_goes_down(&self, event: &NSEvent) {
            let letters = event.charactersIgnoringModifiers();
            if letters.is_some_and(|letters| letters.to_string() == "\r") {
                return self.press();
            }
            match arrow(event) {
                Some(Arrow::Down(by)) => self.step(by),
                Some(Arrow::Across(by)) => self.step(by * right(self)),
                // SAFETY: with what it was called with.
                None => unsafe { msg_send![super(self), keyDown: event] },
            }
        }
    }
);

impl Places {
    pub fn new(many: usize, target: &Target, mtm: MainThreadMarker) -> Retained<Places> {
        let places = Places::alloc(mtm).set_ivars(());
        // SAFETY: `init` of an NSView.
        let places: Retained<Places> = unsafe { msg_send![super(places), init] };
        places.setAccessibilityElement(true);
        // SAFETY: a constant of AppKit.
        places.setAccessibilityRole(Some(unsafe { NSAccessibilityGroupRole }));
        for place in 0..many {
            let card = Button::new(Face::Place, target, mtm);
            card.setTag(place as isize);
            places.addSubview(&card);
        }
        places
    }

    pub fn show(&self, places: &[Place]) {
        for (card, place) in self.all().iter().zip(places) {
            card.show(On {
                place: Some(place.clone()),
                ..On::default()
            });
            let heard = NSString::from_str(&place.heard);
            card.setToolTip(is_cut(place).then_some(&*heard));
            card.setAccessibilityLabel(Some(&heard));
        }
        self.place();
    }

    /// The first one stands where one begins to read.
    pub fn place(&self) {
        let wide = self.intrinsicContentSize().width;
        for (place, card) in self.all().iter().enumerate() {
            let left = place as f64 * (CARD.width + APART);
            card.setFrame(seen(self, wide, area(left, AROUND, CARD.width, CARD.height)));
        }
    }

    fn all(&self) -> Vec<Retained<Button>> {
        let inside = self.subviews();
        inside.iter().filter_map(|view| view.downcast().ok()).collect()
    }

    /// To the first one or to the last one, while none has the keyboard.
    fn step(&self, by: i8) {
        let all = self.all();
        let next = match all.iter().position(|card| has_keyboard(card)) {
            Some(now) => now.checked_add_signed(by.into()),
            None if by > 0 => Some(0),
            None => all.len().checked_sub(1),
        };
        if let (Some(next), Some(window)) = (next.and_then(|next| all.get(next)), self.window()) {
            window.makeFirstResponder(Some(next));
        }
    }

    /// The one that has the keyboard.
    fn press(&self) {
        if let Some(card) = self.all().iter().find(|card| has_keyboard(card)) {
            // SAFETY: a button asks nothing of who presses it.
            unsafe { card.performClick(None) };
        }
    }
}

/// What the keyboard rings.
pub fn outline(whole: NSRect) -> Retained<NSBezierPath> {
    plate(whole, ROUND)
}

pub fn draw(place: &Place, whole: NSRect, state: State) {
    draw_plate(whole, ROUND, state.theme.is_strong);
    let NSPoint { x, y } = whole.origin;
    let picture = area(x, y, whole.size.width, whole.size.width);
    clipped(&outline(whole), || {
        let scene = match place.scene {
            Scene::Home => &HOME,
            Scene::People => &PEOPLE,
        };
        included::draw(scene, picture);
        upright(picture, || {
            let [across, down] = LID;
            let around = area(x + across - DART / 2.0, y + down - DART / 2.0, DART, DART);
            dart::draw_on_dark(around, DART, 1.0);
        });
    });
    let touched = match state {
        State { is_down: true, .. } => Some(CHOSEN),
        State { is_near: true, .. } => Some(TOUCHED),
        _ => None,
    };
    if let Some(shade) = touched {
        fill(&outline(whole), shade);
    }
    if state.theme.is_strong {
        edged(whole, outline);
    }
    let line = |down: f64, setting: Setting| area(x + PAD, y + down, whole.size.width - 2.0 * PAD, setting.pitch());
    named().write(&place.name, line(NAME, named()), state.theme);
    draw_does(place, line(DOES, Setting::of(Style::Pale)), state);
}

/// A key among them is as high as a line.
fn draw_does(place: &Place, line: NSRect, state: State) {
    let words = Setting::of(Style::Pale);
    let from = |left: f64| {
        area(
            line.min().x + left,
            line.min().y,
            line.size.width - left,
            line.size.height,
        )
    };
    let [before, after] = &place.does;
    words.write(before, line, state.theme);
    let Some(keys) = &place.key else { return };
    let [key, then, _] = laid(place);
    let above = (line.size.height - SIGN.high) / 2.0;
    let there = area(from(key).min().x, line.min().y + above, SIGN.width(keys), SIGN.high);
    upright(there, || {
        SIGN.draw(keys, there.origin, state.theme.is_dark, state.theme.is_strong)
    });
    words.write(after, from(then), state.theme);
}

/// Of the second line, from its beginning: where the key stands, where the words after it do, and where all of it ends.
fn laid(place: &Place) -> [f64; 3] {
    let words = Setting::of(Style::Pale);
    let [before, after] = &place.does;
    let key = if before.is_empty() {
        0.0
    } else {
        words.width(before) + GAP
    };
    let Some(keys) = &place.key else { return [key; 3] };
    let then = key + SIGN.width(keys) + GAP;
    [key, then, then + words.width(after)]
}

fn named() -> Setting {
    Setting::of(Style::Body).weighing(Weight::Medium)
}

/// Whether there is no room for all of its words.
fn is_cut(place: &Place) -> bool {
    let [.., end] = laid(place);
    named().width(&place.name).max(end) > CARD.width - 2.0 * PAD
}

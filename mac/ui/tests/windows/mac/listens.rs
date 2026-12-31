//! When it listens, on the page of the voice: two cards, of which one holds.

use dardo_app::View;
use dardo_language::Written;
use dardo_ui::testing::samples::{holds, ready, with, with_keys};
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAccessibility, NSButton, NSControlStateValueOn, NSEvent, NSEventModifierFlags, NSEventType, NSView,
};
use objc2_foundation::{NSNumber, NSPoint, NSRect};

use super::look;
use super::pages::{DOWN, LEFT, RIGHT, UP, has_the_keyboard, open, place, press};
use super::place::{is_done, role};
use super::stage::{Stage, rect};

const WHEN: &str = "When it listens";
const ALWAYS: &str = "Always listening";
const HELD: &str = "Hold Control to talk";
/// So far it goes out of a card.
const LIGHT: f64 = 18.0;

/// The settings are open, at that page.
fn voice(view: View, mtm: MainThreadMarker) -> Stage {
    let stage = open(view, mtm);
    stage.press("Voice");
    stage.window().layoutIfNeeded();
    stage
}

/// Whether this one holds, and the other does not.
fn only(stage: &Stage, card: &str) -> bool {
    let is_on = |card: &str| stage.named::<NSButton>(card).state() == NSControlStateValueOn;
    let other = if card == ALWAYS { HELD } else { ALWAYS };
    is_on(card) && !is_on(other)
}

/// How much of the ring there is around a card, from 0 to 1.
fn ring(stage: &Stage, card: &str) -> f64 {
    let NSRect { origin, size } = stage.named::<NSButton>(card).frame();
    let part = rect(origin.x - 2.0, origin.y + size.height / 2.0, 1.0, 1.0);
    look::ink(&stage.named::<NSView>(WHEN), part)
}

/// Whether it is around this one, and not around the other.
fn is_ringed(stage: &Stage, card: &str) -> bool {
    let other = if card == ALWAYS { HELD } else { ALWAYS };
    ring(stage, card) > 0.9 && ring(stage, other) < 0.1
}

pub fn a_press_on_a_card_chooses_it(mtm: MainThreadMarker) {
    let mut view = ready();
    let mut stage = voice(view.clone(), mtm);
    assert!(only(&stage, ALWAYS) && is_ringed(&stage, ALWAYS));
    for (card, holds_to_talk) in [(HELD, true), (ALWAYS, false)] {
        stage.press(card);
        assert!(
            only(&stage, card) && is_ringed(&stage, card),
            "{card}: before the app says so"
        );
        view = is_done(&mut stage, view);
        let settings = &view.settings;
        assert_eq!((settings.holds_to_talk, settings.live), (holds_to_talk, !holds_to_talk));
        assert!(only(&stage, card) && is_ringed(&stage, card), "{card}");
    }
}

pub fn the_arrows_go_from_card_to_card_and_choose(mtm: MainThreadMarker) {
    let mut view = ready();
    let mut stage = voice(view.clone(), mtm);
    let first = stage.named::<NSButton>(ALWAYS);
    stage.window().makeFirstResponder(Some(&first));
    for (writes, card) in [
        (RIGHT, HELD),
        (RIGHT, HELD),
        (LEFT, ALWAYS),
        (LEFT, ALWAYS),
        (DOWN, HELD),
        (UP, ALWAYS),
    ] {
        press(&stage, writes);
        view = is_done(&mut stage, view);
        let lit = has_the_keyboard::<NSButton>(&stage).expect("a card has it");
        assert!(lit == stage.named::<NSButton>(card) && only(&stage, card), "{card}");
        assert_eq!(view.settings.holds_to_talk, card == HELD);
    }
    // The ring of the keyboard is blue as well: it goes around the one of the card.
    let (card, ring) = (first.bounds(), first.focusRingMaskBounds());
    assert!(ring.origin.x < card.origin.x - 2.5 && ring.max().x > card.max().x + 2.5);
    assert!(ring.origin.y < card.origin.y - 2.5 && ring.max().y > card.max().y + 2.5);
}

pub fn who_hears_them_hears_one_choice_of_two(mtm: MainThreadMarker) {
    let stage = voice(holds(), mtm);
    let all = stage.named::<NSView>(WHEN);
    assert!(all.isAccessibilityElement());
    assert_eq!(role(&*all).as_deref(), Some("AXRadioGroup"));
    for (card, holds) in [(ALWAYS, false), (HELD, true)] {
        let card = stage.named::<NSButton>(card).cell().expect("a button has one");
        assert_eq!(role(&*card).as_deref(), Some("AXRadioButton"));
        let value = card
            .accessibilityValue()
            .and_then(|value| value.downcast::<NSNumber>().ok());
        assert_eq!(value.map(|value| value.as_bool()), Some(holds));
    }
}

/// The app could not do it. All of the other card is as it was.
pub fn a_card_that_the_app_does_not_take_holds_no_more(mtm: MainThreadMarker) {
    let stage = voice(ready(), mtm);
    stage.press(HELD);
    stage.app.hear(ready());
    assert!(only(&stage, ALWAYS) && is_ringed(&stage, ALWAYS));
}

/// "Only listen while I hold the keys": the agent sets it, and they have the page open.
pub fn the_ring_follows_what_they_say(mtm: MainThreadMarker) {
    let stage = voice(ready(), mtm);
    for (view, card) in [(holds(), HELD), (ready(), ALWAYS)] {
        stage.app.hear(view);
        assert!(only(&stage, card) && is_ringed(&stage, card), "{card}");
    }
}

pub fn a_card_has_the_keys_that_they_chose(mtm: MainThreadMarker) {
    let stage = voice(holds(), mtm);
    stage.app.hear(with(with_keys("control+shift+space"), |settings| {
        settings.hold_to_talk(true)
    }));
    assert!(!stage.has(HELD));
    let card = stage.named::<NSButton>("Hold Control, Shift and Space to talk");
    assert_eq!(card.state(), NSControlStateValueOn);
    assert!(card.toolTip().is_none(), "there is room for all of it");
}

/// One sees that the other one could be chosen, and more so with the pointer over it.
pub fn the_picture_of_the_other_one_is_pale(mtm: MainThreadMarker) {
    let stage = voice(ready(), mtm);
    let [always, held] = [ALWAYS, HELD].map(|card| stage.named::<NSButton>(card));
    let seen = |card: &NSButton| look::ink(card, rect(150.0, 60.0, 1.0, 1.0));
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::MouseMoved, NSPoint::ZERO, NSEventModifierFlags(0), 0.0, 0, None, 0, 0, 0.0,
    );
    let event = event.expect("an event");
    assert!(seen(&always) > 0.99);
    let rests = seen(&held);
    held.mouseEntered(&event);
    let near = seen(&held);
    held.mouseExited(&event);
    assert!(rests < near && near < 0.99, "{rests} {near}");
    assert_eq!(seen(&held), rests);
}

/// Its light is blue where one begins to read, and nothing cuts it.
pub fn the_ring_stands_as_one_reads(mtm: MainThreadMarker) {
    let stage = voice(ready(), mtm);
    for (code, [first, then]) in [("en", [258.0, 582.0]), ("ar", [374.0, 50.0])] {
        let shown_in = Written::of(code);
        stage.app.hear(View { shown_in, ..ready() });
        stage.window().layoutIfNeeded();
        let texts = shown_in.expect("there are texts in it").texts();
        let all = stage.named::<NSView>(texts.window.when_it_listens);
        let control = texts.keys.names.control;
        let [always, held] = [
            texts.first_steps.hears_always.into(),
            texts.first_steps.hold_to_talk(control),
        ]
        .map(|card: String| stage.named::<NSButton>(&card));
        assert_eq!(place(&always), [first, 80.0, 308.0, 242.0], "{code}");
        assert_eq!(place(&held), [then, 80.0, 308.0, 242.0], "{code}");
        let seen = all.visibleRect();
        for card in [&always, &held].map(|card| card.frame()) {
            let (min, max) = (card.min(), card.max());
            let across = min.x - LIGHT >= seen.min().x && max.x + LIGHT <= seen.max().x;
            let down = min.y - LIGHT >= seen.min().y && max.y + LIGHT <= seen.max().y;
            assert!(across && down, "{code}: there is room for the light");
        }
        let (NSRect { origin, size }, whole) = (always.frame(), all.bounds().size);
        let red = |x: f64| {
            let there = [x / whole.width, (origin.y + size.height / 2.0) / whole.height];
            look::colour(&all, there)[0]
        };
        let [left, right] = [red(origin.x - 1.25), red(origin.x + size.width + 1.25)];
        let [blue, pink] = if code == "en" { [left, right] } else { [right, left] };
        assert!(blue < 0.4 && pink > 0.7, "{code}: {blue} {pink}");
    }
}

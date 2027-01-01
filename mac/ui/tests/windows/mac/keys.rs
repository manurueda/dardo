//! Where Tab leads, for whoever goes through a window without a mouse. Most go from field to
//! field with it, and to all controls with "Keyboard navigation" of System Settings.

use dardo_ui::testing::samples;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSButton, NSEvent, NSEventModifierFlags, NSEventType, NSScroller, NSTextField, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use super::look;
use super::pages::{open, place};
use super::place::is_done;
use super::stage::Stage;

const ON: NSEventModifierFlags = NSEventModifierFlags(0);
const BACK: NSEventModifierFlags = NSEventModifierFlags::Shift;

/// As the keyboard sends it.
fn tab(stage: &Stage, with: NSEventModifierFlags) {
    let window = stage.window();
    let writes = NSString::from_str(if with == BACK { "\u{19}" } else { "\t" });
    let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        NSEventType::KeyDown,
        NSPoint::ZERO,
        with,
        0.0,
        window.windowNumber(),
        None,
        &writes,
        &writes,
        false,
        48,
    );
    window.sendEvent(&event.expect("an event"));
    window.layoutIfNeeded();
}

fn all(stage: &Stage) -> Vec<Retained<NSView>> {
    look::all(&stage.window().contentView().expect("a window has one"))
}

/// The field that they write in.
fn at(stage: &Stage) -> Option<Retained<NSTextField>> {
    let fields = all(stage)
        .into_iter()
        .filter_map(|view| view.downcast::<NSTextField>().ok());
    fields.into_iter().find(|field| field.currentEditor().is_some())
}

/// The lowest window that they can make shows this control only once they go down. With the usual
/// keyboard Tab stays there, and else it comes to the last one, further down.
pub fn the_page_goes_with_tab(mtm: MainThreadMarker) {
    let stage = open(samples::ready(), mtm);
    let window = stage.window();
    let low = NSSize::new(window.frame().size.width, 476.0);
    window.setFrame_display(NSRect::new(window.frame().origin, low), false);
    window.layoutIfNeeded();
    let is_seen = |view: &NSView| {
        let [_, top, _, high] = place(view);
        top >= 0.0 && top + high <= low.height
    };
    let from = stage.named::<NSButton>("Show my list in the corner");
    assert!(window.makeFirstResponder(Some(&from)) && !is_seen(&from));
    tab(&stage, ON);
    let writer = window.firstResponder().expect("at least the window");
    let there = writer.downcast::<NSView>().expect("one of the controls");
    assert!(is_seen(&there), "{:?}", place(&there));
}

/// It has no name, and whoever is there does not know where.
pub fn tab_never_stops_at_a_bar(mtm: MainThreadMarker) {
    let stage = open(samples::ready(), mtm);
    let bars = all(&stage)
        .into_iter()
        .filter_map(|view| view.downcast::<NSScroller>().ok());
    let bars: Vec<_> = bars.collect();
    assert!(!bars.is_empty() && bars.iter().all(|bar| bar.refusesFirstResponder()));
}

/// Whoever had the keyboard is gone with the page before.
pub fn tab_finds_its_way_into_the_next_page(mtm: MainThreadMarker) {
    for with in [ON, BACK] {
        let mut stage = Stage::new(samples::new_here(), mtm);
        stage.press("At home, Always listening");
        is_done(&mut stage, samples::new_here());
        stage.press("Gemini");
        let window = stage.window();
        assert!(at(&stage).is_some() && window.makeFirstResponder(None));
        assert!(at(&stage).is_none(), "nobody has it");
        tab(&stage, with);
        let writer = window.firstResponder().expect("at least the window");
        assert!(writer.downcast_ref::<NSView>().is_some(), "{with:?}");
    }
}

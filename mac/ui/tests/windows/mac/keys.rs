//! Where Tab leads, for whoever goes through a window without a mouse. Most go from field to
//! field with it, and to all controls with "Keyboard navigation" of System Settings.

use dardo_ui::testing::samples;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSScroller, NSTextField, NSView};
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

/// The window is lower than the card that they write on.
pub fn the_page_goes_with_tab(mtm: MainThreadMarker) {
    let stage = open(samples::with_cards(&[["Marta", "", "", ""]], 0), mtm);
    stage.press("What it knows");
    stage.press("New");
    let window = stage.window();
    let size = NSSize::new(window.frame().size.width, 200.0);
    window.setFrame_display(NSRect::new(window.frame().origin, size), false);
    window.layoutIfNeeded();
    let ends = window.frame().size.height;
    let first = at(&stage).expect("they can write at once");
    let mut fields = 0;
    loop {
        let field = at(&stage).expect("the next field");
        let [_, top, _, high] = place(&field);
        assert!(
            top >= 0.0 && top + high <= ends,
            "{fields}: from {top}, {high} high, of {ends}"
        );
        fields += 1;
        tab(&stage, ON);
        if at(&stage).as_ref() == Some(&first) {
            break;
        }
    }
    assert!(fields > 3, "{fields} fields");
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

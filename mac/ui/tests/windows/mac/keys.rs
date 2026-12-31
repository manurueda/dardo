//! Where Tab leads, for whoever goes through a window without a mouse.

use std::env;
use std::process::Command;

use dardo_app::View;
use dardo_ui::testing::samples;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{NSAccessibility, NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSTextView, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use super::pages::{open, place};
use super::place::is_done;
use super::stage::Stage;

/// As low as they can make it.
const LOW: f64 = 476.0;

/// Whether Tab goes to all controls here: "Keyboard navigation" of System Settings. A program
/// reads that once, so where it is off the test runs in another one, for which it is on.
fn is_on(test: &str, mtm: MainThreadMarker) -> bool {
    if NSApplication::sharedApplication(mtm).isFullKeyboardAccessEnabled() {
        return true;
    }
    let on = ["-AppleKeyboardUIMode", "3"];
    assert!(!env::args().any(|word| word == on[0]), "it cannot be turned on");
    let mut other = Command::new(env::current_exe().expect("the tests are a program"));
    let end = other.arg(test).args(on).output().expect("it runs");
    assert!(end.status.success(), "{}", String::from_utf8_lossy(&end.stderr));
    false
}

/// As the keyboard sends it.
fn tab(stage: &Stage, with: NSEventModifierFlags) {
    let window = stage.window();
    let is_back = with.contains(NSEventModifierFlags::Shift);
    let writes = NSString::from_str(if is_back { "\u{19}" } else { "\t" });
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

/// Who has the keyboard. Of a field, not what writes in it.
fn who(stage: &Stage) -> Option<Retained<NSView>> {
    let writer = stage.window().firstResponder()?;
    if let Some(editor) = writer.downcast_ref::<NSTextView>() {
        let of = editor.delegate()?;
        let of: &AnyObject = (*of).as_ref();
        return of.downcast_ref::<NSView>().map(|view| view.retain());
    }
    writer.downcast::<NSView>().ok()
}

fn name(view: &NSView) -> String {
    let label = view.accessibilityLabel().map(|label| label.to_string());
    label.unwrap_or_default()
}

/// The names of all that Tab comes to, until it is where it came first. All of it can be seen.
fn leads_to(stage: &Stage) -> Vec<String> {
    let mut all: Vec<Retained<NSView>> = vec![];
    for _ in 0..90 {
        tab(stage, NSEventModifierFlags(0));
        let view = who(stage).expect("somebody has the keyboard");
        if all.first() == Some(&view) {
            return all.iter().map(|view| name(view)).collect();
        }
        let ([_, top, _, high], name) = (place(&view), name(&view));
        assert!(!name.is_empty(), "a stop without a name: {view:?}");
        let ends = stage.window().frame().size.height;
        let is_seen = top >= 0.0 && top + high <= ends;
        assert!(is_seen, "{name}: from {top}, {high} high, of {ends}");
        all.push(view);
    }
    panic!("it never comes back");
}

pub fn what_tab_leads_to_is_in_sight(mtm: MainThreadMarker) {
    if !is_on("what_tab_leads_to_is_in_sight", mtm) {
        return;
    }
    let names: Vec<String> = (0..40).map(|card| format!("Card {card}")).collect();
    let cards = names.iter().map(|name| [name.as_str(), "", "", ""]);
    let cards: Vec<[&str; 4]> = cards.collect();
    let pages: [(&str, &str, View); 4] = [
        ("General", "Show my list in the corner", samples::ready()),
        ("Privacy", "Let other programs use Dardo", samples::recorded()),
        ("What it knows", "Card 39", samples::with_cards(&cards, 0)),
        ("What’s new", "Older", samples::ready()),
    ];
    for (page, last, view) in pages {
        let stage = open(view, mtm);
        stage.press(page);
        let window = stage.window();
        let low = NSRect::new(window.frame().origin, NSSize::new(940.0, LOW));
        window.setFrame_display(low, false);
        window.layoutIfNeeded();
        let all = leads_to(&stage);
        assert!(all.iter().any(|name| name == last), "{page}: {all:?}");
    }
}

/// Whoever had the keyboard is gone with the page before, and nobody has it.
pub fn tab_leads_into_each_page_of_the_first_window(mtm: MainThreadMarker) {
    if !is_on("tab_leads_into_each_page_of_the_first_window", mtm) {
        return;
    }
    let next_page = || {
        let mut stage = Stage::new(samples::new_here(), mtm);
        let cards = ["At home, Always listening", "Around people, Hold Control to talk"];
        assert_eq!(leads_to(&stage), cards);
        stage.press(cards[0]);
        is_done(&mut stage, samples::new_here());
        assert_eq!(who(&stage), None);
        stage
    };
    let all = leads_to(&next_page());
    assert!(all.iter().any(|name| name == "Allow"), "{all:?}");
    let stage = next_page();
    tab(&stage, NSEventModifierFlags::Shift);
    assert_eq!(who(&stage).map(|view| name(&view)).as_ref(), all.last());
}

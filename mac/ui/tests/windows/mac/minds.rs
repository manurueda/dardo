//! The keys of who thinks, for whoever clicks, uses the keyboard or listens.

use std::rc::Rc;

use dardo_app::{View, Wish};
use dardo_language::Written;
use dardo_ui::testing::choosing::states;
use dardo_ui::testing::{Shown, Window, Windows, samples};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAccessibility, NSButton, NSPopUpButton, NSTextAlignment, NSTextField, NSTextView, NSView, NSWorkspace,
};
use objc2_foundation::{NSNumber, NSRange, NSSize, NSString};

use super::look;
use super::pages::{LEFT, RETURN, RIGHT, has_the_keyboard, open, press};
use super::stage::Stage;
use super::whole::{each_seen, is_cut, unsaid};

const KEYS: [&str; 6] = ["Claude Code", "ChatGPT", "Gemini", "This Mac", "Your server", "Others"];
const FIELD: &str = "Paste your Gemini key";

/// Those that VoiceOver calls chosen.
fn chosen(stage: &Stage) -> Vec<&'static str> {
    let is_on = |name: &&str| {
        let value = stage.named::<NSButton>(name).accessibilityValue();
        let value = value.and_then(|value| value.downcast::<NSNumber>().ok());
        value.expect("a radio button has a value").as_bool()
    };
    KEYS.into_iter().filter(is_on).collect()
}

fn row(stage: &Stage) -> Retained<NSView> {
    let content = stage.window().contentView().expect("a window has one");
    let mut all = look::all(&content).into_iter();
    all.find(|view| look::is_named(view, "Who thinks"))
        .expect("the row has a name")
}

/// The keys that have the light around them.
fn lit(stage: &Stage) -> Vec<&'static str> {
    let row = row(stage);
    let NSSize { width, height } = row.bounds().size;
    // The room around the row, how far the first one is from its end, and the edge over it.
    let [around, first, edge] = [28.0, 30.0, 10.75];
    let pitch = (width - 2.0 * (around + first)) / 5.0;
    let has_light = |place: usize| {
        let there = around + first + place as f64 * pitch;
        let colour = look::colour(&row, [there / width, (around + edge) / height]);
        colour.into_iter().fold(0.0, f64::max) > 0.3
    };
    let places = (0..KEYS.len()).filter(|place| has_light(*place));
    places.map(|place| KEYS[place]).collect()
}

/// Which of the keys has the keyboard.
fn at(stage: &Stage) -> Option<String> {
    let name = has_the_keyboard::<NSButton>(stage)?.accessibilityLabel()?;
    Some(name.to_string())
}

fn go_to(stage: &Stage, name: &str) {
    stage.window().makeFirstResponder(Some(&stage.named::<NSButton>(name)));
}

pub fn who_thinks_is_heard_as_one_of_a_few(mtm: MainThreadMarker) {
    let mut stage = open(samples::ready(), mtm);
    stage.wishes();
    let role = row(&stage).accessibilityRole();
    assert_eq!(role.map(|role| role.to_string()).as_deref(), Some("AXRadioGroup"));
    for name in KEYS {
        let role = stage.named::<NSButton>(name).accessibilityRole();
        assert_eq!(
            role.map(|role| role.to_string()).as_deref(),
            Some("AXRadioButton"),
            "{name}"
        );
    }
    assert_eq!(chosen(&stage), ["Claude Code"]);
    // Whom they want has not answered yet, and the other one goes on.
    stage.press("Gemini");
    assert_eq!(chosen(&stage), ["Claude Code"]);
    assert!(stage.wishes().is_empty(), "something is missing first");
    stage.app.hear(samples::with_thinker("gemini", "", samples::ready()));
    assert_eq!(chosen(&stage), ["Gemini"]);
}

pub fn the_light_goes_to_whoever_thinks_now(mtm: MainThreadMarker) {
    let stage = open(samples::ready(), mtm);
    assert_eq!(lit(&stage), ["Claude Code"]);
    stage.app.hear(samples::with_thinker("gemini", "", samples::ready()));
    // Whoever wants less to move sees it there at once.
    if !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() {
        assert_eq!(lit(&stage), ["Claude Code"], "it is on its way");
    }
    stage.wait_until(|| lit(&stage) == ["Gemini"]);
}

pub fn the_arrows_go_from_key_to_key_and_choose_none(mtm: MainThreadMarker) {
    let mut stage = open(samples::with_server("ollama", "gemma3:4b", samples::ready()), mtm);
    go_to(&stage, "Claude Code");
    stage.wishes();
    for (writes, there) in [
        (LEFT, "Claude Code"),
        (RIGHT, "ChatGPT"),
        (RIGHT, "Gemini"),
        (RIGHT, "This Mac"),
        (LEFT, "Gemini"),
        (RIGHT, "This Mac"),
    ] {
        press(&stage, writes);
        assert_eq!(at(&stage).as_deref(), Some(there));
    }
    assert!(stage.wishes().is_empty() && !stage.has(FIELD), "nobody is asked");
    // Return is a press, as Space is for macOS.
    press(&stage, RETURN);
    assert!(matches!(&stage.wishes()[..], [Wish::Take(pick)] if pick.provider.id == "ollama"));
}

pub fn a_key_that_they_paste_is_tried_and_nobody_reads_it(mtm: MainThreadMarker) {
    let mut stage = open(samples::ready(), mtm);
    go_to(&stage, "Gemini");
    press(&stage, RETURN);
    let field = stage.named::<NSTextField>(FIELD);
    assert!(field.currentEditor().is_some(), "they can paste it at once");
    let kind = field.cell().and_then(|cell| cell.accessibilitySubrole());
    assert_eq!(kind.map(|kind| kind.to_string()).as_deref(), Some("AXSecureTextField"));
    stage.wishes();
    stage.enter(FIELD, "an-invented-key");
    let wishes = stage.wishes();
    let [Wish::Take(pick)] = &wishes[..] else {
        panic!("it is taken once: {}", wishes.len());
    };
    assert_eq!((pick.provider.id, &*pick.key), ("gemini", "an-invented-key"));
    assert!(!stage.has(FIELD), "there is nothing more to do");
}

/// A field gets its side once it is there, and AppKit ends the writing with that.
pub fn whoever_reads_from_the_right_can_write_at_once_too(mtm: MainThreadMarker) {
    let within = |code| View {
        shown_in: Written::of(code),
        ..samples::ready()
    };
    let writes = |stage: &Stage| {
        let editor = has_the_keyboard::<NSTextView>(stage)?;
        let is_at_the_right = editor.alignment() == NSTextAlignment::Right;
        let is_whole = editor.selectedRange() == NSRange::new(0, editor.string().length());
        Some((is_at_the_right, is_whole, editor.string().to_string()))
    };
    for code in ["ar", "he", "en"] {
        let stage = open(samples::ready(), mtm);
        stage.app.hear(within(code));
        stage.press("Gemini");
        assert_eq!(writes(&stage), Some((code != "en", true, String::new())), "{code}");
    }
    // They choose another language with half of it written: as in any new field, the next letter
    // takes the place of all that stands there.
    let stage = open(samples::ready(), mtm);
    stage.press("Your server");
    let editor = has_the_keyboard::<NSTextView>(&stage).expect("they can write");
    editor.setAccessibilitySelectedText(Some(&NSString::from_str("lo")));
    for code in ["ar", "en"] {
        stage.app.hear(within(code));
        assert_eq!(writes(&stage), Some((code != "en", true, "lo".into())), "{code}");
    }
}

pub fn a_page_that_no_browser_opens_is_named_there(mtm: MainThreadMarker) {
    let stage = open(samples::ready(), mtm);
    let (page, says) = (
        "https://aistudio.google.com/apikey",
        "Your browser did not open. The page is aistudio.google.com/apikey",
    );
    let words = |stage: &Stage| {
        let content = stage.window().contentView().expect("a window has one");
        look::all(&content)
            .iter()
            .any(|view| look::words(view).as_deref() == Some(says))
    };
    stage.press("Gemini");
    stage.press("Create one");
    assert_eq!(*stage.mac.pages.borrow(), [page]);
    assert!(!words(&stage), "they see it");
    stage.mac.has_browser.set(false);
    stage.press("Create one");
    assert!(words(&stage) && stage.has(FIELD));
    // Now there is one.
    stage.mac.has_browser.set(true);
    stage.press("Create one");
    assert!(!words(&stage));
}

pub fn a_model_and_an_effort_are_chosen_from_menus(mtm: MainThreadMarker) {
    let mut stage = open(samples::ready(), mtm);
    stage.wishes();
    let menu = stage.named::<NSPopUpButton>("Model");
    let models: Vec<_> = menu.itemTitles().iter().map(|title| title.to_string()).collect();
    assert_eq!(models, ["Sonnet 5.6", "Opus 5.6", "Haiku 5.5"]);
    // Only once it is open does it say which one is recommended, to whoever listens as well.
    let first = menu.itemAtIndex(0).expect("it has some");
    let reads = first.attributedTitle().map(|title| title.string().to_string());
    let hears = first.accessibilityLabel().map(|label| label.to_string());
    let says = Some("Sonnet 5.6 (recommended)");
    assert_eq!((reads.as_deref(), hears.as_deref()), (says, says));
    // VoiceOver stops at the cell of a menu: "Model, Sonnet 5.6".
    let value = || {
        let value = menu.cell().and_then(|cell| cell.accessibilityValue());
        value
            .and_then(|value| value.downcast::<NSString>().ok())
            .map(|value| value.to_string())
    };
    assert_eq!(value().as_deref(), Some("Sonnet 5.6"));
    stage.choose("Model", "Opus 5.6");
    assert_eq!(value().as_deref(), Some("Opus 5.6"));
    assert!(matches!(&stage.wishes()[..], [Wish::Choose(wanted)] if wanted.model == "claude-opus-5-6"));
    stage.choose("Effort", "High");
    assert!(matches!(&stage.wishes()[..], [Wish::Choose(wanted)] if wanted.effort.as_deref() == Some("high")));
}

/// In General and in the first window, whatever is asked under the keys.
pub fn each_state_fits_in_every_language_and_is_heard(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let mut wrong = vec![];
    for language in Written::all() {
        for (name, view, mut own) in states() {
            own.clock.language = Some(language);
            let view = View {
                shown_in: Some(language),
                ..view
            };
            for shown in [Window::General, Window::FirstSteps] {
                let window = &windows.frame(shown).window;
                windows.show(Shown::Window(shown).content(&view, &own), true);
                each_seen(window, &mut |part| {
                    let is_cut = is_cut(window, part).then_some("room");
                    for what in is_cut.into_iter().chain(unsaid(part)) {
                        let label = part.accessibilityLabel();
                        wrong.push(format!(
                            "{} {shown:?} {name}: no {what} for {label:?} {part:?}",
                            language.code()
                        ));
                    }
                });
            }
        }
    }
    assert!(wrong.is_empty(), "{} {wrong:#?}", wrong.len());
}

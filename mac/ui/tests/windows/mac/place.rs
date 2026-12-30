//! What somebody new sees first: where they use Dardo, and how the key to talk goes.

use std::rc::Rc;

use dardo_app::{TalkKey, View, Wish};
use dardo_language::Written;
use dardo_ui::testing::samples::{allowing, new_here, own, with};
use dardo_ui::testing::{At, LessonView, Own, Shown, Window, Windows};
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSAccessibility, NSButton, NSEventModifierFlags, NSEventType, NSView, NSWindowDidResignKeyNotification,
};
use objc2_foundation::{NSNotificationCenter, NSPoint, NSRect, NSSize};

use super::app::{ESC, event, key};
use super::look;
use super::pages::{DOWN, LEFT, RETURN, RIGHT, UP, has_the_keyboard, place, press};
use super::stage::Stage;

const HOME: &str = "At home, Always listening";
const PEOPLE: &str = "Around people, Hold Control to talk";
/// What the drawing says to who does not see it.
const KEY: &str = "Hold Control, speak, let go";
const SAYS: &str = "“Open Notes”";
/// The place of its key, as macOS numbers them, and that of a letter.
const CONTROL: u16 = 59;
const C: u16 = 8;
const NOTHING: NSEventModifierFlags = NSEventModifierFlags(0);

/// The app has done what they want.
fn is_done(stage: &mut Stage, view: View) -> View {
    let wishes = stage.wishes().into_iter();
    let view = wishes.fold(view, |view, wish| match wish {
        Wish::Change(change) => with(view, change),
        _ => view,
    });
    stage.app.hear(view.clone());
    // The windows say so when that makes others the keys to talk.
    stage.wishes();
    view
}

fn role<Part: NSAccessibility + Message>(part: &Part) -> Option<String> {
    Some(part.accessibilityRole()?.to_string())
}

pub fn somebody_new_says_where_they_use_it(mtm: MainThreadMarker) {
    let mut stage = Stage::new(new_here(), mtm);
    assert_eq!(stage.app.shown(), [Shown::Window(Window::FirstSteps)]);
    for card in [HOME, PEOPLE] {
        let part = stage.named::<NSButton>(card).cell().expect("a button has one");
        assert_eq!(role(&*part).as_deref(), Some("AXButton"));
    }
    assert!(!stage.has("Allow") && !stage.has("Back"));
    stage.press(HOME);
    let view = is_done(&mut stage, new_here());
    assert!(view.settings.said_where && view.settings.live && !view.settings.holds_to_talk);
    assert!(stage.has("Allow") && !stage.has(HOME));
    stage.press("Back");
    stage.press(PEOPLE);
    let view = is_done(&mut stage, view);
    assert!(view.settings.holds_to_talk && !view.settings.live);
    assert_eq!(
        role::<NSView>(&stage.named::<LessonView>(KEY)).as_deref(),
        Some("AXImage")
    );
    // The key that it shows is the one to talk with from now on.
    assert!(matches!(stage.wishes()[..], [Wish::TalkKeys(Ok(TalkKey::ControlHeld))]));
    stage.press("Continue");
    assert!(!stage.has(KEY));
    stage.press("Allow");
    assert!(matches!(stage.wishes()[..], [Wish::Agree(true), Wish::Allow]));
}

/// Also for whoever never goes through a window with Tab.
pub fn the_arrows_go_from_card_to_card_and_return_takes_one(mtm: MainThreadMarker) {
    let mut stage = Stage::new(new_here(), mtm);
    stage.wishes();
    let at = |stage: &Stage| {
        let name = has_the_keyboard::<NSButton>(stage)?.accessibilityLabel()?;
        Some(name.to_string())
    };
    press(&stage, RETURN);
    assert!(at(&stage).is_none() && stage.has(HOME), "it takes none by itself");
    for (writes, there) in [
        (RIGHT, HOME),
        (RIGHT, PEOPLE),
        (RIGHT, PEOPLE),
        (LEFT, HOME),
        (LEFT, HOME),
        (DOWN, PEOPLE),
        (UP, HOME),
        (RIGHT, PEOPLE),
    ] {
        press(&stage, writes);
        assert_eq!(at(&stage).as_deref(), Some(there));
    }
    assert!(stage.wishes().is_empty(), "nobody has chosen");
    press(&stage, RETURN);
    assert!(stage.has(KEY));
    // Return is what goes on from there.
    assert!(stage.window().performKeyEquivalent(&super::pages::key(RETURN, NOTHING)));
    assert!(stage.has("Allow"));
}

pub fn esc_goes_back_to_the_question(mtm: MainThreadMarker) {
    let stage = Stage::new(new_here(), mtm);
    let esc = || stage.app.key_down(&key(ESC, NOTHING));
    assert!(!esc(), "they are there");
    for (card, there) in [(PEOPLE, KEY), (HOME, "Allow")] {
        stage.press(card);
        assert!(stage.has(there) && !stage.has(card));
        assert!(esc() && stage.has(card));
    }
    stage.app.hear(allowing());
    assert!(!esc() && !stage.has(HOME), "they have agreed");
}

/// Whatever this Mac has for Reduce Motion.
const MOVES: bool = false;

/// So many seconds go by, without anybody waiting for them.
fn pass(lesson: &LessonView, seconds: f64) {
    for _ in 0..(60.0 * seconds) as usize {
        lesson.pass(1.0 / 60.0);
    }
}

pub fn the_drawing_follows_their_own_key(mtm: MainThreadMarker) {
    let mut stage = Stage::new(new_here(), mtm);
    stage.press(PEOPLE);
    stage.wishes();
    let lesson = stage.named::<LessonView>(KEY);
    lesson.begin(MOVES);
    let holds = |held: NSEventModifierFlags| {
        let is_ours = stage.app.key_down(&event(NSEventType::FlagsChanged, CONTROL, held));
        assert!(!is_ours, "AppKit wants to know it too");
    };
    let control = NSEventModifierFlags::Control;
    let sees = |seconds: f64| {
        pass(&lesson, seconds);
        let shows = lesson.shows();
        (shows.down, shows.letters, shows.opened)
    };
    let all = SAYS.chars().count();
    holds(control);
    assert_eq!(sees(0.25), (1.0, 0, 0.0));
    assert_eq!(sees(9.0), (1.0, all, 0.0), "for as long as they hold it");
    holds(NOTHING);
    assert_eq!(sees(1.0), (0.0, all, 1.0));
    // With another key it is something else.
    holds(control);
    assert!(!stage.app.key_down(&key(C, control)));
    let (_, letters, opened) = sees(0.6);
    holds(NOTHING);
    assert_eq!((letters, opened), (0, 0.0));
    // The key goes up in another window.
    holds(control);
    sees(1.0);
    // SAFETY: the notification as AppKit sends it.
    unsafe {
        let center = NSNotificationCenter::defaultCenter();
        center.postNotificationName_object(NSWindowDidResignKeyNotification, Some(&stage.window()));
    }
    assert_eq!(sees(1.0), (0.0, all, 1.0));
    assert!(stage.wishes().is_empty(), "nobody hears anything");
}

/// The cards stand as one reads. A keyboard is the same everywhere, and so is what lies on it.
pub fn the_cards_change_places_and_the_keyboard_does_not(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let window = &windows.frame(Window::FirstSteps).window;
    let show = |code: &str, at: At| {
        let view = View {
            shown_in: Written::of(code),
            ..new_here()
        };
        let own = Own { at: Some(at), ..own() };
        windows.show(Shown::Window(Window::FirstSteps).content(&view, &own), true);
        let all = window.contentView().expect("a window has one");
        all.layoutSubtreeIfNeeded();
        all
    };
    let cards = |code: &str| {
        let all = look::all(&show(code, At::Where)).into_iter();
        let cards = all.filter(|view| view.downcast_ref::<NSButton>().is_some());
        cards.map(|card| place(&card)).collect::<Vec<_>>()
    };
    let question = place(&look::saying(&show("en", At::Where), "Where are you using Dardo?"));
    assert!((49.0..=50.0).contains(&question[1]), "{question:?}");
    let there = |left: f64| [left, 98.0, 248.0, 317.0];
    assert_eq!(cards("en"), [there(20.0), there(280.0)]);
    assert_eq!(cards("ar"), [there(280.0), there(20.0)]);
    for code in ["en", "ar"] {
        let lesson = look::first::<LessonView>(&show(code, At::Key));
        assert_eq!(place(&lesson), [20.0, 96.0, 508.0, 297.0]);
        let blue = |across: f64| look::colour(&lesson, [across / 508.0, 130.0 / 297.0])[2];
        lesson.begin(MOVES);
        pass(&lesson, 3.0);
        assert!(blue(125.0) > 0.8 && blue(508.0 - 125.0) < 0.6, "{code}");
    }
}

/// Whoever goes on from one page to the next sees the same window.
pub fn both_pages_are_as_high_in_every_language(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let window = &windows.frame(Window::FirstSteps).window;
    let mut wrong = vec![];
    for language in Written::all() {
        for at in [At::Where, At::Key] {
            let view = View {
                shown_in: Some(language),
                ..new_here()
            };
            let own = Own { at: Some(at), ..own() };
            windows.show(Shown::Window(Window::FirstSteps).content(&view, &own), true);
            let size = window.frame().size;
            if (size.width, size.height) != (548.0, 435.0) {
                wrong.push(format!("{} {at:?}: {size:?}", language.code()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The longest words are written smaller, and never go as far as the edge of the drawing.
pub fn what_somebody_says_has_room_in_every_language(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let window = &windows.frame(Window::FirstSteps).window;
    let edge = NSRect::new(NSPoint::new(497.0, 152.0), NSSize::new(8.0, 24.0));
    let mut wrong = vec![];
    for language in Written::all() {
        let view = View {
            shown_in: Some(language),
            ..new_here()
        };
        let own = Own {
            at: Some(At::Key),
            ..own()
        };
        windows.show(Shown::Window(Window::FirstSteps).content(&view, &own), true);
        let all = window.contentView().expect("a window has one");
        all.layoutSubtreeIfNeeded();
        let lesson = look::first::<LessonView>(&all);
        lesson.begin(MOVES);
        pass(&lesson, 3.3);
        if look::lightest(&lesson, edge) > 0.2 {
            wrong.push(language.code());
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

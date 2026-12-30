//! What one can say, on its tiles: with the keyboard, for who hears it, and how one of them becomes
//! the sheet that it opens.

use std::mem;

use dardo_stage::{Act, Shown, Still};
use dardo_ui::testing::host::Key;
use dardo_ui::testing::samples;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, Imp, Sel};
use objc2::{ClassType, MainThreadMarker, sel};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSButton, NSControlStateValueOn, NSEventMask, NSEventModifierFlags, NSView,
    NSWorkspace,
};
use objc2_foundation::{NSDefaultRunLoopMode, ns_string};

use super::corners::{beside_the_displays, where_one_puts_them};
use super::look;
use super::pages::{DOWN, ESC, LEFT, RETURN, RIGHT, UP, clicked, has_the_keyboard, key, middle, place};
use super::stage::{Mac, Stage};

const PAGE: &str = "What you can say";

/// The page with all of them.
fn open(mac: Mac, mtm: MainThreadMarker) -> Stage {
    let stage = Stage::on(mac, samples::ready(), mtm);
    stage.hot_key(Key::Open);
    stage.press("See options");
    stage.press(PAGE);
    stage.window().layoutIfNeeded();
    stage
}

fn all(stage: &Stage) -> Vec<Retained<NSView>> {
    let mut all = vec![];
    let page = stage.window().contentView().expect("a window has one");
    look::each(&page, &mut |view| all.push(view.into()));
    all
}

fn heard(view: &NSView) -> String {
    view.accessibilityLabel()
        .map(|label| label.to_string())
        .unwrap_or_default()
}

fn is_seen(view: &NSView) -> bool {
    !view.isHiddenOrHasHiddenAncestor()
}

/// One hears the name of a tile, and then what one can say. In the list there is only the name.
fn tile(stage: &Stage, name: &str) -> Retained<NSButton> {
    let begins = format!("{name}, ");
    let buttons = all(stage)
        .into_iter()
        .filter_map(|view| view.downcast::<NSButton>().ok());
    let mut tiles = buttons.filter(|button| heard(button).starts_with(&begins));
    tiles.next().unwrap_or_else(|| panic!("no tile {name:?}"))
}

/// As a click does it.
fn press(button: &NSButton) {
    // SAFETY: nobody else is told.
    unsafe { button.performClick(None) };
}

fn has_it(stage: &Stage) -> String {
    has_the_keyboard::<NSButton>(stage).map_or_else(String::new, |button| heard(&button))
}

/// AppKit knows of the key, as when somebody presses it.
fn types(stage: &Stage, writes: &str, mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    app.postEvent_atStart(&key(writes, NSEventModifierFlags(0)), true);
    // SAFETY: a constant of Foundation.
    let mode = unsafe { NSDefaultRunLoopMode };
    let event = app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::KeyDown, None, mode, true);
    let writer = stage.window().firstResponder().expect("somebody has the keyboard");
    writer.keyDown(&event.expect("it is the next one"));
}

/// The one of the list that is open.
fn is_open(stage: &Stage) -> Option<String> {
    let lists = all(stage).into_iter().filter(|view| {
        let role = view.accessibilityRole().map(|role| role.to_string());
        role.as_deref() == Some("AXRadioGroup") && heard(view) == PAGE && is_seen(view)
    });
    let mut open = lists.flat_map(|list| {
        let buttons = list.subviews().into_iter();
        let buttons = buttons.filter_map(|view| view.downcast::<NSButton>().ok());
        buttons.filter(|button| button.state() == NSControlStateValueOn)
    });
    let first = open.next().map(|button| heard(&button));
    assert!(open.next().is_none(), "one at a time");
    first
}

pub fn the_arrows_go_from_tile_to_tile_and_then_from_kind_to_kind(mtm: MainThreadMarker) {
    let stage = open(Mac::default(), mtm);
    stage.window().makeFirstResponder(Some(&tile(&stage, "Talk and stop")));
    // The first one is as wide as three.
    for (arrow, name) in [
        (DOWN, "Apps and tabs"),
        (RIGHT, "Messages"),
        (DOWN, "Your Mac"),
        (LEFT, "Read and find"),
        (UP, "Apps and tabs"),
        (UP, "Talk and stop"),
        (UP, "Talk and stop"),
        (RIGHT, "Apps and tabs"),
    ] {
        types(&stage, arrow, mtm);
        assert_eq!(has_it(&stage), heard(&tile(&stage, name)), "after {arrow:?}");
    }
    types(&stage, RETURN, mtm);
    assert_eq!(is_open(&stage).as_deref(), Some("Apps and tabs"));
    for (arrow, name) in [
        (DOWN, "Messages"),
        (UP, "Apps and tabs"),
        (UP, "Talk and stop"),
        (UP, "Talk and stop"),
    ] {
        types(&stage, arrow, mtm);
        assert_eq!(has_it(&stage), name, "after {arrow:?}");
        assert_eq!(is_open(&stage).as_deref(), Some(name));
    }
    types(&stage, ESC, mtm);
    assert_eq!(is_open(&stage), None);
    assert_eq!(
        has_it(&stage),
        heard(&tile(&stage, "Talk and stop")),
        "it comes back there"
    );
    types(&stage, ESC, mtm);
    assert_eq!(stage.app.shown(), []);
}

pub fn one_hears_only_what_is_there(mtm: MainThreadMarker) {
    let stage = open(Mac::default(), mtm);
    let (on_its_tile, in_the_list) = (tile(&stage, "Files"), stage.named::<NSButton>("Files"));
    let heard = || [is_seen(&on_its_tile), is_seen(&in_the_list), stage.has("Back")];
    assert_eq!(heard(), [true, false, false]);
    press(&on_its_tile);
    assert_eq!(heard(), [false, true, true]);
    assert_eq!(is_open(&stage).as_deref(), Some("Files"));
    stage.press("Back");
    assert_eq!(heard(), [true, false, false]);
}

/// Whether macOS says that they want less to move, which is up to the user of this Mac.
fn moves(does: bool, test: impl FnOnce()) {
    extern "C-unwind" fn yes(_: &AnyObject, _: Sel) -> Bool {
        Bool::YES
    }
    extern "C-unwind" fn no(_: &AnyObject, _: Sel) -> Bool {
        Bool::NO
    }
    let asked = NSWorkspace::class().instance_method(sel!(accessibilityDisplayShouldReduceMotion));
    let asked = asked.expect("a Mac can be asked");
    let answers = if does { no } else { yes };
    // SAFETY: it takes nothing and answers with a BOOL, as both do.
    let own = unsafe {
        let answers: Imp = mem::transmute(answers as extern "C-unwind" fn(&AnyObject, Sel) -> Bool);
        asked.set_implementation(answers)
    };
    where_one_puts_them(test);
    // SAFETY: it is what was there.
    unsafe { asked.set_implementation(own) };
}

/// Where nobody sees it, but on a screen: only then something moves.
fn shown(mtm: MainThreadMarker) -> Stage {
    let mac = beside_the_displays(mtm);
    let there = mac.display.frame.origin;
    let stage = open(mac, mtm);
    let window = stage.window();
    window.setFrameOrigin(there);
    window.orderFrontRegardless();
    assert_eq!(window.frame().origin, there, "nobody sees it");
    stage
}

/// So many passages are on their way.
fn on_their_way(stage: &Stage) -> usize {
    let is_one = |view: &NSView| view.class().name().to_string_lossy().contains("passage::Over");
    // SAFETY: nobody takes it away meanwhile.
    let around = |view: &NSView| unsafe { view.superview() };
    let views = all(stage).into_iter();
    views
        .filter(|view| is_one(view) && !around(view).is_some_and(|around| is_one(&around)))
        .count()
}

/// A graphics card has so many ways to it for one program, and no more. Whoever draws all pages in one go took one more
/// with each picture, and that program ended.
pub fn a_picture_gives_back_what_painted_it(_: MainThreadMarker) {
    let on = Shown {
        width: 476.0,
        height: 144.0,
        beyond: 62.0,
        is_dark: false,
        is_strong: false,
        scale: 1.0,
    };
    for n in 0..200 {
        let still = Still {
            act: Act::Says(format!("{n} letters")),
            shown_in: None,
        };
        // What it gives is not asked: the graphics card that GitHub's Macs have paints nothing.
        let _ = still.paint(on);
    }
}

/// Whether something still makes one see less of a view than there is.
fn hidden(stage: &Stage) -> Vec<Retained<NSView>> {
    let is_hidden = |view: &Retained<NSView>| {
        let layer = view.layer();
        // SAFETY: it is only looked for.
        layer.is_some_and(|layer| unsafe { layer.animationForKey(ns_string!("opacity")) }.is_some())
    };
    all(stage).into_iter().filter(is_hidden).collect()
}

/// All of it has its place, and whoever clicks there gets it.
fn is_there(stage: &Stage, name: &str) {
    let line = stage.named::<NSButton>(name);
    stage.window().layoutIfNeeded();
    let gets_it = clicked(&stage.window(), middle(place(&line)));
    assert_eq!(gets_it, line.clone().into_super().into_super(), "{name:?}");
    assert_eq!(is_open(stage).as_deref(), Some(name));
}

pub fn what_one_opens_is_there_before_one_sees_it(mtm: MainThreadMarker) {
    moves(true, || {
        let stage = shown(mtm);
        assert_eq!(on_their_way(&stage), 0);
        press(&tile(&stage, "Files"));
        assert_eq!(on_their_way(&stage), 1);
        is_there(&stage, "Files");
        assert_eq!(has_it(&stage), "Files");
        stage.wait_until(|| on_their_way(&stage) == 0);
        stage.wait_until(|| hidden(&stage).is_empty());
        is_there(&stage, "Files");
        // The next one takes no way.
        stage.press("Payments");
        assert_eq!(on_their_way(&stage), 0);
        is_there(&stage, "Payments");
        stage.wait_until(|| hidden(&stage).is_empty());
        stage.window().orderOut(None);
    });
}

pub fn who_turns_back_in_the_middle_gets_there_too(mtm: MainThreadMarker) {
    moves(true, || {
        let stage = shown(mtm);
        press(&tile(&stage, "Files"));
        stage.wait(0.1);
        stage.press("Back");
        assert_eq!(on_their_way(&stage), 1, "only the last one");
        assert_eq!(is_open(&stage), None);
        stage.wait(0.1);
        press(&tile(&stage, "Your Mac"));
        assert_eq!(on_their_way(&stage), 1);
        is_there(&stage, "Your Mac");
        stage.wait_until(|| on_their_way(&stage) == 0);
        stage.wait_until(|| hidden(&stage).is_empty());
        is_there(&stage, "Your Mac");
        // On to another one in the middle: one sees no more of the one before.
        stage.press("Back");
        press(&tile(&stage, "Files"));
        stage.wait(0.1);
        stage.press("Payments");
        assert_eq!(on_their_way(&stage), 0);
        is_there(&stage, "Payments");
        stage.wait_until(|| hidden(&stage).is_empty());
        stage.window().orderOut(None);
    });
}

pub fn nothing_takes_a_way_for_who_wants_less_to_move(mtm: MainThreadMarker) {
    moves(false, || {
        let stage = shown(mtm);
        press(&tile(&stage, "Files"));
        assert_eq!(on_their_way(&stage), 0);
        is_there(&stage, "Files");
        stage.press("Back");
        assert_eq!(on_their_way(&stage), 0);
        assert_eq!(is_open(&stage), None);
        stage.window().orderOut(None);
    });
}

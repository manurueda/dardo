//! The windows together: what opens, what closes, and what the app hears.

use std::sync::Arc;

use dardo_app::usage::example;
use dardo_app::{Settings, Shortcut, View, Wish};
use dardo_lines::itself::Part;
use dardo_protocol::brain::{End, Order};
use dardo_system::Rect;
use dardo_ui::testing::host::*;
use dardo_ui::testing::samples::with;
use dardo_ui::testing::{Shown, Window, samples};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSButton, NSControlStateValueOff, NSControlStateValueOn, NSEvent, NSEventModifierFlags,
    NSEventType, NSPopUpButton, NSTextField, NSView, NSWindowSharingType,
};
use objc2_foundation::{NSPoint, NSSize, NSString, ns_string};
use tokio::sync::mpsc::error::TryRecvError;

use super::sheet::pointer;
use super::stage::{Mac, Stage};

pub const ESC: u16 = 53;
const RETURN: u16 = 36;
const SPACE: u16 = 49;
const DOWN: u16 = 125;
const UP: u16 = 126;

pub fn key(code: u16, modifiers: NSEventModifierFlags) -> Retained<NSEvent> {
    event(NSEventType::KeyDown, code, modifiers)
}

pub fn event(kind: NSEventType, code: u16, modifiers: NSEventModifierFlags) -> Retained<NSEvent> {
    let writes = NSString::from_str(match code {
        RETURN => "\r",
        SPACE => " ",
        _ => "",
    });
    let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        kind, NSPoint::ZERO, modifiers, 0.0, 0, None, &writes, &writes, false, code,
    );
    event.expect("an event")
}

pub fn the_shortcut_opens_the_box_under_the_menu_bar_and_closes_it(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    assert_eq!(stage.app.shown(), []);
    stage.hot_key(Key::Open);
    assert_eq!(stage.app.shown(), [Shown::Box]);
    let frame = stage.window().frame();
    assert_eq!((frame.mid().x, frame.max().y, frame.size.width), (960.0, 1047.0, 380.0));
    stage.hot_key(Key::Open);
    assert_eq!(stage.app.shown(), []);
    assert!(matches!(stage.wishes()[..], [Wish::SeeAccount]), "that is all of it");
    stage.hot_key(Key::Open);
    assert!(
        matches!(stage.wishes()[..], [Wish::SeeAccount]),
        "it may be another one by now"
    );
}

pub fn the_box_grows_downwards_for_what_is_wrong(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::ready(), mtm);
    stage.hot_key(Key::Open);
    let small = stage.window().frame();
    stage.app.hear(samples::broken());
    let tall = stage.window().frame();
    assert!(small.size.height < tall.size.height);
    assert_eq!((tall.min().x, tall.max().y), (small.min().x, small.max().y));
    stage.app.hear(samples::ready());
    assert_eq!(stage.window().frame(), small);
}

pub fn the_arrows_and_return_do_what_they_do_in_a_menu(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    let press = |stage: &Stage, code: u16| stage.app.key_down(&key(code, NSEventModifierFlags(0)));
    assert!(!press(&stage, DOWN), "it is for somebody else");
    stage.hot_key(Key::Open);
    let lit = |stage: &Stage| {
        let lit = stage
            .window()
            .firstResponder()
            .and_then(|lit| lit.downcast::<NSButton>().ok());
        lit.and_then(|lit| lit.accessibilityLabel())
            .map(|name| name.to_string())
    };
    assert_eq!(lit(&stage), None);
    assert!(!press(&stage, RETURN), "there is nothing to press");
    for (code, name) in [
        (UP, "Quit Dardo"),
        (DOWN, "Quit Dardo"),
        (UP, "See options"),
        (UP, "Live"),
        (UP, "Mute and unmute"),
        (UP, "Mute and unmute"),
        (DOWN, "Live"),
    ] {
        assert!(press(&stage, code));
        assert_eq!(lit(&stage).as_deref(), Some(name));
    }
    assert!(press(&stage, RETURN));
    assert!(matches!(stage.wishes()[..], [Wish::SeeAccount, Wish::Live(false)]));
    assert_eq!(stage.app.shown(), [Shown::Box], "one sees that it is off");
    stage.hot_key(Key::Open);
    stage.hot_key(Key::Open);
    assert_eq!(lit(&stage), None, "it begins again");
}

/// It is as wide as the plates, and every place of it is pressed: by the pointer, by Return and by VoiceOver.
pub fn the_blue_key_opens_the_settings(mtm: MainThreadMarker) {
    let return_does = |stage: &Stage| {
        for code in [UP, UP, RETURN] {
            assert!(stage.app.key_down(&key(code, NSEventModifierFlags(0))));
        }
    };
    let voice_over_does = |stage: &Stage| {
        let blue = stage.named::<NSButton>("See options");
        // AppKit answers for the button or for its cell, and what opens tells whether one did.
        if !blue.accessibilityPerformPress() {
            let cell = blue.cell().expect("a button has one");
            // SAFETY: every cell has it, and it gives nothing back.
            let () = unsafe { msg_send![&*cell, accessibilityPerformAction: ns_string!("AXPress")] };
        }
    };
    let ways: [&dyn Fn(&Stage); 3] = [&|stage| stage.press("See options"), &return_does, &voice_over_does];
    for open in ways {
        let stage = Stage::new(
            samples::paid_by("ana@example.com", samples::worked(samples::used_up(17))),
            mtm,
        );
        stage.hot_key(Key::Open);
        let blue = stage.named::<NSButton>("See options");
        let NSSize { width, height } = blue.bounds().size;
        assert_eq!((width, height), (340.0, 49.0));
        let all = stage.window().contentView().expect("a window has one");
        for (across, down) in [(0.5, 0.5), (0.02, 0.5), (0.98, 0.5), (0.5, 0.05), (0.5, 0.97)] {
            let there = blue.convertPoint_toView(NSPoint::new(across * width, down * height), None);
            let gets_it = all.hitTest(there).and_then(|view| view.downcast::<NSButton>().ok());
            assert!(gets_it.is_some_and(|view| view == blue), "{across} {down}");
        }
        open(&stage);
        assert_eq!(stage.app.shown(), [Shown::Window(Window::General)]);
    }
}

/// As on every row of a menu, also with something wrong over it.
pub fn return_and_space_are_for_the_blue_key_under_the_pointer(mtm: MainThreadMarker) {
    let views = [samples::ready(), samples::broken()];
    for (view, code) in views.iter().flat_map(|view| [(view, RETURN), (view, SPACE)]) {
        let stage = Stage::new(view.clone(), mtm);
        let press = || stage.app.key_down(&key(code, NSEventModifierFlags(0)));
        stage.hot_key(Key::Open);
        let blue = stage.named::<NSButton>("See options");
        blue.mouseEntered(&pointer());
        blue.mouseExited(&pointer());
        assert!(!press(), "{code}: the pointer is elsewhere");
        blue.mouseEntered(&pointer());
        assert!(press(), "{code}");
        assert_eq!(stage.app.shown(), [Shown::Window(Window::General)]);
    }
}

/// The arrows have gone to a row since, and AppKit gives it the space bar.
pub fn space_is_for_the_row_that_is_lit(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    stage.hot_key(Key::Open);
    stage.named::<NSButton>("See options").mouseEntered(&pointer());
    let press = |stage: &Stage, code| stage.app.key_down(&key(code, NSEventModifierFlags(0)));
    for code in [UP, UP, UP] {
        assert!(press(&stage, code));
    }
    stage.wishes();
    assert!(!press(&stage, SPACE), "it is for the row");
    let row = stage.window().firstResponder().expect("a row has the keyboard");
    row.keyDown(&key(SPACE, NSEventModifierFlags(0)));
    assert!(matches!(stage.wishes()[..], [Wish::Live(false)]));
    assert_eq!(stage.app.shown(), [Shown::Box]);
}

pub fn the_box_closes_with_esc_and_when_they_go_elsewhere(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::ready(), mtm);
    let esc = key(ESC, NSEventModifierFlags(0));
    stage.hot_key(Key::Open);
    assert!(
        !stage.app.key_down(&key(0, NSEventModifierFlags(0))),
        "an a means nothing"
    );
    assert!(stage.app.key_down(&esc));
    assert_eq!(stage.app.shown(), []);
    assert!(!stage.app.key_down(&esc), "it is for somebody else now");

    stage.hot_key(Key::Open);
    let window = stage.window();
    // What AppKit does when another window gets the keyboard.
    window.resignKeyWindow();
    assert_eq!(stage.app.shown(), []);
}

pub fn the_click_that_closes_the_box_does_not_open_it_again(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::ready(), mtm);
    stage.app.clicked();
    assert_eq!(stage.app.shown(), [Shown::Box]);
    // The mouse goes down on the icon, and AppKit closes the box.
    stage.window().resignKeyWindow();
    // It goes up again.
    stage.app.clicked();
    assert_eq!(stage.app.shown(), []);
}

pub fn the_app_behind_gets_the_keyboard_after_the_last_of_ours(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::ready(), mtm);
    let left = || {
        stage.settle();
        stage.mac.left.get()
    };
    stage.hot_key(Key::Open);
    stage.press("See options");
    assert_eq!(left(), 0, "the settings open as the box closes");
    stage.press("Privacy");
    stage.press("Read what is sent");
    stage.close();
    assert_eq!(left(), 0, "the settings are still there");
    stage.app.open_again();
    stage.close();
    assert_eq!(left(), 1);
    stage.hot_key(Key::Open);
    stage.hot_key(Key::Open);
    assert_eq!(left(), 2, "the box, too");
}

pub fn the_menus_have_the_keys_that_one_expects_in_a_field(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::ready(), mtm);
    let menus = stage.app.menu().itemArray();
    let items = menus
        .iter()
        .flat_map(|menu| menu.submenu().expect("a menu").itemArray());
    let keys: Vec<String> = items.map(|item| item.keyEquivalent().to_string()).collect();
    assert_eq!(keys, [",", "q", "z", "Z", "x", "c", "v", "a", "w"]);
}

pub fn a_window_shows_what_is_new_only_while_it_is_open(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::ready(), mtm);
    stage.hot_key(Key::Open);
    stage.app.hear(samples::broken());
    assert!(stage.has("Choose"));
    stage.hot_key(Key::Open);
    stage.app.hear(samples::ready());
    assert!(stage.has("Choose"), "nobody sees it");
    stage.hot_key(Key::Open);
    assert!(!stage.has("Choose"));
}

/// Where a view is, from the top of the display, and a little around it.
fn on_the_screen(stage: &Stage, view: &NSView) -> Rect {
    let area = view.convertRect_toView(view.bounds(), None);
    let area = stage.window().convertRectToScreen(area);
    let top = stage.mac.display.frame.max().y - area.max().y;
    let NSSize { width, height } = area.size;
    Rect::new(area.min().x - 8.0, top - 8.0, width + 16.0, height + 16.0)
}

/// Whose account pays: no picture for a model shows it.
pub fn what_is_for_the_user_alone_is_told_before_they_see_it(mtm: MainThreadMarker) {
    const WHO: &str = "ana@example.com";
    let paid = |view| samples::paid_by(WHO, view);
    let stage = Stage::new(paid(samples::recorded()), mtm);
    let private = || stage.mac.private.borrow().clone();
    let there = || on_the_screen(&stage, &stage.saying(WHO));
    assert_eq!(private(), [], "nobody sees it yet");
    stage.hot_key(Key::Open);
    let first = there();
    assert!(first.w > 100.0 && first.h > 20.0, "{first:?}");
    assert_eq!(
        (private(), stage.mac.private_in_front.borrow().clone()),
        (vec![first], vec![first])
    );
    // Something above it pushes it down.
    stage.app.hear(paid(samples::broken()));
    assert_ne!(there(), first);
    assert_eq!(private(), [there()]);
    // They have signed out, and in again.
    stage.app.hear(samples::ready());
    assert_eq!(private(), []);
    stage.app.hear(paid(samples::ready()));
    assert_eq!(private(), [there()]);
    stage.hot_key(Key::Open);
    assert_eq!((stage.app.shown(), private()), (vec![], vec![]));
}

/// On a small display. Nobody hears how far the user has scrolled.
pub fn what_scrolls_can_have_it_anywhere(mtm: MainThreadMarker) {
    let mut mac = Mac::default();
    mac.display.visible.size.height = 300.0;
    let stage = Stage::on(mac, samples::paid_by("ana@example.com", samples::recorded()), mtm);
    stage.hot_key(Key::Open);
    let all = stage.window().contentView().expect("a window has one");
    assert_eq!(*stage.mac.private.borrow(), [on_the_screen(&stage, &all)]);
}

/// In a screenshot, a recording or a screen that is shared.
pub fn others_see_all_of_them_until_the_user_turns_that_off(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::ready(), mtm);
    stage.hot_key(Key::Open);
    let menu_box = stage.window();
    stage.press("See options");
    let settings = stage.window();
    let sharing = || [&menu_box, &settings].map(|window| window.sharingType());
    assert_eq!(sharing(), [NSWindowSharingType::ReadOnly; 2]);
    stage
        .app
        .hear(with(samples::ready(), |settings| settings.in_screenshots = false));
    assert_eq!(sharing(), [NSWindowSharingType::None; 2]);
    stage.press("Privacy");
    stage.press("Read what is sent");
    assert!(stage.window() != settings, "it is another window");
    assert_eq!(stage.window().sharingType(), NSWindowSharingType::None);
}

pub fn the_settings_find_out_what_they_show(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    stage.hot_key(Key::Open);
    stage.press("See options");
    assert_eq!(stage.app.shown(), [Shown::Window(Window::General)]);
    assert!(matches!(
        stage.wishes()[..],
        [Wish::SeeAccount, Wish::SeeVersion, Wish::SeeOffers]
    ));
    stage.press("Voice");
    let microphone = stage.named::<NSPopUpButton>("Microphone");
    let names = microphone.itemTitles();
    assert!(names.iter().any(|name| name.to_string() == "Studio Display Microphone"));
    stage.press("1.2.3");
    assert_eq!(*stage.mac.pages.borrow(), ["https://github.com/manurueda/dardo"]);
}

pub fn what_takes_a_moment_comes_later(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::ready(), mtm);
    stage.hot_key(Key::Open);
    stage.press("See options");
    let opens = stage.named::<NSButton>("Open at login");
    assert_eq!(opens.state(), NSControlStateValueOff);
    stage.wait_until(|| opens.state() == NSControlStateValueOn);
    stage.press("Open at login");
    stage.wait_until(|| opens.state() == NSControlStateValueOff);
}

pub fn permissions_are_looked_at_for_as_long_as_they_show(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    stage.wishes();
    stage.app.came_to_the_front();
    assert!(stage.wishes().is_empty(), "nobody looks");
    stage.app.hear(samples::installed());
    assert_eq!(stage.app.shown(), [Shown::Window(Window::FirstSteps)]);
    stage.wishes();
    stage.app.came_to_the_front();
    // They may come from where they got what somebody lacks who could think.
    assert!(matches!(stage.wishes()[..], [Wish::SeePermissions, Wish::SeeOffers]));
    stage.wait(1.1);
    assert!(matches!(stage.wishes()[..], [Wish::SeePermissions]));
    stage.close();
    stage.wait(1.1);
    assert!(stage.wishes().is_empty());
}

pub fn the_first_steps_open_by_themselves_and_go(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::installed(), mtm);
    assert_eq!(stage.app.shown(), [Shown::Window(Window::FirstSteps)]);
    stage.wishes();
    stage.press("Allow");
    assert!(matches!(stage.wishes()[..], [Wish::Agree(true), Wish::Allow]));
    stage.app.hear(samples::allowing());
    assert!(!stage.has("Allow"), "macOS has the word");
    stage.app.hear(samples::refused());
    stage.press("Open System Settings");
    assert!(matches!(stage.wishes()[..], [Wish::OpenSystemSettings]));
    stage.app.hear(samples::stale());
    stage.press("Restart Dardo");
    assert!(stage.mac.comes_back.get() && stage.mac.has_quit.get());

    // Dardo is opened again, before all of it is there and after that.
    stage.close();
    assert_eq!(stage.app.shown(), []);
    stage.app.open_again();
    assert_eq!(stage.app.shown(), [Shown::Window(Window::FirstSteps)]);
    stage.app.hear(samples::ready());
    assert_eq!(stage.app.shown(), [], "they are done");
    for _ in 0..2 {
        stage.app.open_again();
        assert_eq!(stage.app.shown(), [Shown::Window(Window::General)]);
    }
}

pub fn the_agent_opens_a_window_and_hears_its_number(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    let parts = [
        (Part::Settings, Shown::Window(Window::General)),
        (Part::History, Shown::Window(Window::History)),
        (Part::Knows(Some("Marta".into())), Shown::Window(Window::Knows)),
        (Part::MyWords, Shown::Window(Window::Knows)),
        (Part::Shortcuts, Shown::Window(Window::Knows)),
        (Part::Menu, Shown::Box),
        // Its window is there already.
        (Part::Settings, Shown::Window(Window::General)),
    ];
    for (part, shown) in &parts {
        let number = stage.ask(part.clone(), true);
        assert!(stage.app.shown().contains(shown), "{part:?}");
        assert_eq!(number, stage.mac.number(&stage.window()), "{part:?}");
    }
    assert_eq!(stage.mac.front.borrow().len(), parts.len());
    assert!(!stage.app.shown().contains(&Shown::Box), "it goes with the next one");
    let finds_out = |wish: &Wish| matches!(wish, Wish::SeeVersion);
    assert!(stage.wishes().iter().any(finds_out), "as when the user opens it");
}

pub fn a_window_behind_takes_nothing_from_the_user(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::ready(), mtm);
    stage.hot_key(Key::Open);
    assert_eq!(stage.ask(Part::History, false), Some(2));
    assert_eq!(stage.app.shown(), [Shown::Box, Shown::Window(Window::History)]);
    assert_eq!(stage.mac.front.borrow().len(), 1, "theirs");
    stage.hot_key(Key::Open);
    assert_eq!(stage.ask(Part::Menu, false), None, "it would be gone at once");
    assert_eq!(stage.app.shown(), [Shown::Window(Window::History)]);
}

pub fn what_a_window_asks_goes_away_when_they_cancel(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    stage.ask(Part::History, true);
    assert!(!stage.cancel(), "it asks nothing");
    stage.press("Delete all");
    assert!(stage.has("Delete"));
    assert!(stage.cancel());
    assert!(stage.has("Delete all") && !stage.has("Delete"));

    stage.ask(Part::Menu, true);
    let ours = stage.mac.ours.borrow().clone();
    stage.choose("Mute and unmute", "Other keys…");
    assert!(stage.has("Cancel") && stage.mac.ours.borrow().is_empty());
    assert!(stage.cancel());
    assert_eq!(*stage.mac.ours.borrow(), ours, "the keys are what they were");
    assert!(!stage.has("Cancel") && !stage.cancel(), "once");
    let changes = |wish: &Wish| matches!(wish, Wish::Forget | Wish::Change(_));
    assert!(!stage.wishes().iter().any(changes));
}

/// As in every question of a Mac, and Return says yes to none of them.
pub fn esc_keeps_what_a_window_asks_about(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::with_shortcuts(&[("agenda", "abre Calendar")]), mtm);
    let press = |stage: &Stage, code: u16| stage.app.key_down(&key(code, NSEventModifierFlags(0)));
    // Also through a button that has the key.
    let does = |stage: &Stage, code: u16| {
        press(stage, code) || stage.window().performKeyEquivalent(&key(code, NSEventModifierFlags(0)))
    };
    stage.ask(Part::History, true);
    assert!(!press(&stage, ESC), "it asks nothing");
    stage.press("Delete all");
    assert!(!does(&stage, RETURN));
    assert!(!stage.app.key_down(&key(ESC, NSEventModifierFlags::Command)));
    assert!(stage.has("Delete"));
    assert!(press(&stage, ESC));
    assert!(stage.has("Delete all") && !stage.has("Delete"));
    assert!(!press(&stage, ESC), "it is for somebody else now");

    stage.ask(Part::MyWords, true);
    let words = "Names and words that it hears wrong";
    stage.enter(words, "My PIN is 4417");
    assert!(stage.has("Leave it as it was"));
    assert!(!does(&stage, RETURN));
    assert!(press(&stage, ESC));
    assert!(!stage.has("Leave it as it was"));
    let written = stage.named::<NSTextField>(words).stringValue();
    assert_eq!(written.to_string(), "My PIN is 4417", "they can go on with it");
    let changes = |wish: &Wish| matches!(wish, Wish::Forget | Wish::Change(_));
    assert!(!stage.wishes().iter().any(changes));
}

pub fn what_is_missing_leads_to_them_again(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::installed(), mtm);
    stage.close();
    stage.hot_key(Key::Open);
    assert_eq!(stage.app.shown(), [Shown::Box]);
    stage.press("Read, What is sent");
    assert_eq!(stage.app.shown(), [Shown::Window(Window::FirstSteps)]);
}

pub fn the_app_hears_that_there_is_no_icon(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    stage.wishes();
    let view = View {
        seeks_icon: true,
        ..samples::ready()
    };
    stage.app.hear(view);
    assert!(matches!(stage.wishes()[..], [Wish::Icon(None)]));
}

/// The box opens over what hangs there.
pub fn what_hangs_from_the_icon_makes_room_for_the_box(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    let opens = |stage: &mut Stage| {
        stage.hot_key(Key::Open);
        let wishes = stage.wishes();
        stage.hot_key(Key::Open);
        wishes.iter().filter(|wish| matches!(wish, Wish::BoxOpens)).count()
    };
    assert_eq!(opens(&mut stage), 0, "nothing hangs there");
    stage.app.hear(View {
        seeks_icon: true,
        ..samples::ready()
    });
    assert_eq!(opens(&mut stage), 1);
}

pub fn the_next_keys_are_the_new_shortcut(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    let ours = stage.mac.ours.borrow().clone();
    assert_eq!(ours, [(Key::Open, Shortcut::open())]);
    let begin = |stage: &Stage| {
        stage.hot_key(Key::Open);
        stage.choose("Mute and unmute", "Other keys…");
    };
    begin(&stage);
    assert_eq!(*stage.mac.ours.borrow(), [], "they can press the old ones too");
    stage.app.clicked();
    assert_eq!(*stage.mac.ours.borrow(), ours, "they closed the box");

    let hold = |stage: &Stage, all: &[NSEventModifierFlags]| {
        for held in all {
            // Caps Lock is on all the while, and nobody presses it.
            let held = *held | NSEventModifierFlags::CapsLock;
            assert!(!stage.app.key_down(&event(NSEventType::FlagsChanged, 55, held)));
        }
    };
    let (nothing, one) = (NSEventModifierFlags(0), NSEventModifierFlags::Command);
    let modifiers = one | NSEventModifierFlags::Option;
    begin(&stage);
    hold(&stage, &[one, nothing]);
    stage.saying("Press another key with them");
    assert!(stage.app.key_down(&key(40, modifiers)), "nobody else gets them");
    assert_eq!(*stage.mac.ours.borrow(), ours, "until the app has answered");
    let Some(Wish::Change(change)) = stage.wishes().pop() else {
        panic!("no other shortcut");
    };
    stage.app.hear(with(samples::ready(), change));
    let talk: Shortcut = "option+cmd+k".parse().expect("a shortcut");
    assert_eq!(stage.mac.ours.borrow()[0], (Key::Talk, talk));

    stage.choose("Mute and unmute", "Other keys…");
    hold(&stage, &[one, modifiers, one, nothing]);
    let Some(Wish::Change(change)) = stage.wishes().pop() else {
        panic!("modifiers alone are no shortcut");
    };
    stage.app.hear(with(samples::ready(), change));
    assert_eq!(*stage.mac.ours.borrow(), ours, "macOS does not hear those for us");
}

/// macOS says nothing of a key that goes up when it is not ours any more.
pub fn it_does_not_go_on_listening_when_the_keys_they_hold_change(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    let talks = |wishes: Vec<Wish>| -> Vec<bool> {
        let talks = wishes.into_iter().filter_map(|wish| match wish {
            Wish::Talk(on) => Some(on),
            _ => None,
        });
        talks.collect()
    };
    stage.hot_key(Key::Talk);
    let another = |settings: &mut Settings| settings.stop = "option+cmd+k".parse().ok();
    stage.app.hear(with(samples::ready(), another));
    assert_eq!(talks(stage.wishes()), [true, false]);
    stage.app.hear(samples::ready());
    assert!(talks(stage.wishes()).is_empty(), "once is enough");
}

pub fn the_app_hears_that_macos_dictates_with_the_same_keys(mtm: MainThreadMarker) {
    let mac = Mac {
        dictates: true,
        ..Mac::default()
    };
    let mut stage = Stage::on(mac, samples::ready(), mtm);
    assert!(matches!(&stage.wishes()[..], [Wish::TalkKeys(Err(_))]));
}

pub fn the_app_hears_that_somebody_else_has_our_keys(mtm: MainThreadMarker) {
    let theirs = || "option+cmd+k".parse::<Shortcut>().expect("a shortcut");
    let talk = |settings: &mut Settings| settings.talk = Some(theirs());
    let mac = Mac {
        taken: vec![theirs()],
        ..Mac::default()
    };
    let mut stage = Stage::on(mac, with(samples::ready(), talk), mtm);
    assert!(matches!(&stage.wishes()[..], [Wish::TalkKeys(Err(_))]));
    stage.app.hear(with(samples::working(), talk));
    assert!(stage.wishes().is_empty(), "it knows");
}

pub fn what_is_sent_is_there_to_read_again(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::ready(), mtm);
    stage.hot_key(Key::Open);
    stage.press("See options");
    stage.press("Privacy");
    stage.press("Read what is sent");
    assert_eq!(
        stage.app.shown(),
        [Shown::Window(Window::Privacy), Shown::Window(Window::FirstSteps)]
    );
    assert!(!stage.has("Allow"), "they did that");
    stage.app.hear(samples::working());
    stage.close();
    assert_eq!(
        stage.app.shown(),
        [Shown::Window(Window::Privacy)],
        "it stays for as long as they read"
    );
}

pub fn what_went_out_is_read_in_the_settings(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::told(), mtm);
    stage.hot_key(Key::Open);
    stage.press("See options");
    stage.press("Privacy");
    stage.wishes();
    stage.press("Send anonymous usage data");
    assert!(matches!(stage.wishes()[..], [Wish::Usage(false)]));
    stage.press("See the data that was sent");
    stage.saying("Data sent");
    stage.saying(&example().letter.to_string());
    assert!(!stage.has("Send anonymous usage data"));
    assert_eq!(stage.window().title().to_string(), "Data sent");
    stage.press("Back");
    assert!(stage.has("Send anonymous usage data") && !stage.has("Back"));
}

pub fn the_history_opens_at_what_they_click(mtm: MainThreadMarker) {
    let ready = samples::ready();
    let failed = |order: &&Order| order.ended != End::Failed;
    let orders: Vec<_> = ready.orders.iter().skip_while(failed).cloned().collect();
    let asked = orders[0].said.clone();
    let row = format!("{asked}, Not done, 12:34");
    let last = View {
        orders: Arc::new(orders),
        ..ready
    };
    let stage = Stage::new(last, mtm);
    stage.hot_key(Key::Open);
    stage.press(&row);
    assert_eq!(
        stage.app.shown(),
        [Shown::Window(Window::History)],
        "the box makes room"
    );
    assert_eq!(stage.window().title().to_string(), "History");
    stage.saying(&asked);
    assert!(stage.has("Back") && !stage.has(&row));
    stage.press("Back");
    stage.window().layoutIfNeeded();
    assert!(stage.has(&row) && !stage.has("Back"), "all of them are there again");
}

pub fn nobody_wishes_for_anything_after_they_quit(mtm: MainThreadMarker) {
    let mut stage = Stage::new(samples::ready(), mtm);
    stage.hot_key(Key::Open);
    stage.press("Quit Dardo");
    assert!(stage.mac.has_quit.get());
    stage.wishes();
    stage.app.end();
    assert!(matches!(stage.wishes.try_recv(), Err(TryRecvError::Disconnected)));
    stage.hot_key(Key::Stop);
}

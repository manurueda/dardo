//! The page with all that they told it to remember: the tiles, and the card that they write on.

use std::rc::Rc;
use std::sync::Arc;

use dardo_app::{View, Wish};
use dardo_knows::Wrong;
use dardo_language::Written;
use dardo_ui::testing::host::Key;
use dardo_ui::testing::{Own, Refused, Shown, Which, Window, Windows, samples};
use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSButton, NSEventModifierFlags, NSTextField, NSTextView, NSView};
use objc2_foundation::NSString;

use super::app::key;
use super::look;
use super::stage::Stage;

const MARTA: &str = "Marta, By WhatsApp";
const NAME: &str = "Name";
const TEXT: &str = "Who it is, or what it is";
const DOWN: u16 = 125;
const ESC: u16 = 53;

fn knowing(asleep: usize) -> View {
    samples::with_cards(
        &[
            ["Marta", "Martita", "", "By WhatsApp"],
            ["The shop", "", "~/work/shop", "The website"],
            ["Theo", "", "", "The accountant"],
            ["The move", "", "", "The lorries"],
        ],
        asleep,
    )
}

/// The page is open.
fn open(view: View, mtm: MainThreadMarker) -> Stage {
    let stage = Stage::new(view, mtm);
    stage.hot_key(Key::Open);
    stage.press("Open the settings");
    press(&stage, "What it knows");
    stage
}

fn press(stage: &Stage, name: &str) {
    stage.press(name);
    stage.window().layoutIfNeeded();
}

fn editor(stage: &Stage) -> Option<Retained<NSTextView>> {
    stage.window().firstResponder()?.downcast::<NSTextView>().ok()
}

fn write(stage: &Stage, name: &str, text: &str) {
    let field = stage.named::<NSTextField>(name);
    stage.window().makeFirstResponder(Some(&field));
    let editor = editor(stage).expect("it has the keyboard");
    editor.setAccessibilityValue(Some(&NSString::from_str(text)));
    stage.window().layoutIfNeeded();
}

fn command(stage: &Stage, what: Sel) {
    let editor = editor(stage).expect("they write");
    // SAFETY: what a key does.
    unsafe { editor.doCommandBySelector(what) };
    stage.window().layoutIfNeeded();
}

fn text(stage: &Stage, name: &str) -> String {
    stage.named::<NSTextField>(name).stringValue().to_string()
}

fn keeps(stage: &mut Stage) -> bool {
    stage.wishes().iter().any(|wish| matches!(wish, Wish::Know(_)))
}

pub fn a_card_opens_from_its_tile_and_esc_leads_back(mtm: MainThreadMarker) {
    let mut stage = open(knowing(0), mtm);
    press(&stage, MARTA);
    assert_eq!([NAME, TEXT].map(|part| text(&stage, part)), ["Marta", "By WhatsApp"]);
    assert!(stage.has("Delete Marta?") && !stage.has(MARTA));
    write(&stage, TEXT, "By mail");
    assert!(stage.has("Save"));
    let esc = || stage.app.key_down(&key(ESC, NSEventModifierFlags(0)));
    assert!(esc());
    assert_eq!(text(&stage, TEXT), "By WhatsApp", "what they wrote goes first");
    assert!(esc());
    assert!(stage.has(MARTA));
    assert!(!keeps(&mut stage), "nobody wanted that");
}

pub fn return_keeps_a_card_and_with_shift_it_is_another_line(mtm: MainThreadMarker) {
    let mut stage = open(knowing(0), mtm);
    press(&stage, MARTA);
    write(&stage, TEXT, "By mail");
    let high = |stage: &Stage| stage.named::<NSTextField>(TEXT).frame().size.height;
    let one_line = high(&stage);
    command(&stage, sel!(insertLineBreak:));
    // Nobody holds Shift here, so it is a Return like any other.
    assert!(keeps(&mut stage));
    press(&stage, "About me");
    let how = "How you like things done";
    write(&stage, how, "I go by train");
    command(&stage, sel!(insertNewline:));
    assert_eq!(text(&stage, how), "I go by train\n", "there each line is a sentence");
    assert!(!keeps(&mut stage));
    press(&stage, "Save");
    assert!(keeps(&mut stage));
    press(&stage, "Marta");
    write(&stage, TEXT, &"By mail, and not on Fridays. ".repeat(8));
    assert!(high(&stage) > 2.0 * one_line, "it is as high as its lines");
}

pub fn a_new_card_begins_with_its_name(mtm: MainThreadMarker) {
    let stage = open(knowing(0), mtm);
    press(&stage, "New");
    let name = stage.named::<NSTextField>(NAME);
    let writer = editor(&stage).expect("the keyboard is there");
    // SAFETY: the editor of a field has the field for its delegate, and that lives as long as the page.
    let of = unsafe { writer.delegate() }.expect("it writes for somebody");
    assert!(std::ptr::eq(
        Retained::as_ptr(&of).cast::<u8>(),
        Retained::as_ptr(&name).cast::<u8>()
    ));
    assert!(!stage.has("Delete"), "there is nothing yet");
}

pub fn another_card_does_not_take_what_they_type(mtm: MainThreadMarker) {
    let stage = open(knowing(0), mtm);
    press(&stage, MARTA);
    write(&stage, TEXT, "By mail");
    press(&stage, "The shop");
    assert!(editor(&stage).is_none(), "the keyboard is in the list");
    assert_eq!(text(&stage, TEXT), "The website");
    press(&stage, "Marta");
    assert_eq!(text(&stage, TEXT), "By mail", "what they wrote is still there");
}

pub fn those_that_nobody_needed_lie_under_their_heading(mtm: MainThreadMarker) {
    let stage = open(knowing(1), mtm);
    let [me, move_] =
        ["About me, How you like things done", "The move, The lorries"].map(|name| stage.named::<NSButton>(name));
    let heading = stage.saying("Not used for three months");
    let top = |view: &NSView| view.convertRect_toView(view.bounds(), None).origin.y;
    assert!(top(&me) > top(&heading) && top(&heading) > top(&move_));
    assert!(me.alphaValue() > 0.99 && move_.alphaValue() < 0.7);
    // The arrow goes over the heading.
    let last = stage.named::<NSButton>("Theo, The accountant");
    stage.window().makeFirstResponder(Some(&last));
    assert!(stage.app.key_down(&key(DOWN, NSEventModifierFlags(0))));
    let next = stage.window().firstResponder().expect("somebody has it");
    assert_eq!(next.downcast_ref::<NSButton>(), Some(&*move_));
}

pub fn a_secret_on_a_card_is_for_their_eyes_alone(mtm: MainThreadMarker) {
    let mut view = knowing(0);
    let known = Arc::make_mut(&mut view.known);
    known.book.cards[0].text = "Her password is cloud-7431".into();
    let stage = open(view, mtm);
    let private = || stage.mac.private.borrow().len();
    assert_eq!(private(), 0, "no tile says it");
    press(&stage, "Marta");
    stage.settle();
    assert_eq!(private(), 1);
    press(&stage, "The shop");
    stage.settle();
    assert_eq!(private(), 0);
}

/// What is ours, whatever they do with a card and whichever language it is in.
pub fn nothing_of_ours_is_cut_off_on_a_card(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let at = |which: Which, change: fn(&mut Own)| {
        let mut own = samples::own();
        own.knows.look_at(Some(which));
        change(&mut own);
        own
    };
    let marta = || Which::Card("Marta".into());
    let wrong = [
        Wrong::Missing,
        Wrong::Secret,
        Wrong::Taken("Ada".into()),
        Wrong::Day,
        Wrong::TooLong,
        Wrong::TooMany,
    ];
    let wrong = wrong.map(|wrong| {
        let mut own = at(marta(), |_| {});
        own.knows.wrong = Some(Refused::Card(wrong));
        own
    });
    let asks = at(marta(), |own| own.knows.asks = true);
    let cases = [Which::Me, Which::Words, Which::New, marta()].map(|which| at(which, |_| {}));
    let mut cut = vec![];
    for own in cases.iter().chain(&wrong).chain([&asks]) {
        for language in Written::all() {
            let view = View {
                shown_in: Some(language),
                ..knowing(1)
            };
            windows.show(Shown::Window(Window::Knows).content(&view, own), true);
            let window = &windows.frame(Window::Knows).window;
            super::whole::each_seen(window, &mut |part| {
                if super::whole::is_cut(window, part) {
                    cut.push(format!("{} {:?}", language.code(), part.accessibilityLabel()));
                }
            });
        }
    }
    assert!(cut.is_empty(), "{cut:#?}");
}

/// All that one sees there can be heard.
pub fn every_part_of_a_card_has_its_name(mtm: MainThreadMarker) {
    let stage = open(knowing(0), mtm);
    press(&stage, MARTA);
    let page = stage.window().contentView().expect("a window has one");
    for name in [NAME, TEXT, "Other names"] {
        assert!(look::has(&page, name), "{name}");
    }
}

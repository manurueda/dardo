//! The page with all that they told it to remember: the tiles, and the card that they write on.

use std::rc::Rc;
use std::sync::Arc;

use dardo_app::{View, Wish};
use dardo_kernel::config::Book;
use dardo_knows::{Wrong, sentences};
use dardo_language::Written;
use dardo_ui::testing::host::Key;
use dardo_ui::testing::{Content, Refused, Shown, Which, Window, Windows, samples};
use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{
    NSAccessibility, NSButton, NSEventModifierFlags, NSStandardKeyBindingResponding, NSTextAlignment, NSTextField,
    NSTextView, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use super::pages::{self, DOWN, ESC, place};
use super::stage::Stage;
use super::{look, mirror};

const MARTA: &str = "Marta, By WhatsApp";
const NAME: &str = "Name";
const TEXT: &str = "Who it is, or what it is";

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
    stage.press("See options");
    press(&stage, "What it knows");
    stage
}

fn press(stage: &Stage, name: &str) {
    stage.press(name);
    stage.window().layoutIfNeeded();
}

/// On the keyboard. It is for the window when nothing asks them anything.
fn hit(stage: &Stage, writes: &str) {
    let event = pages::key(writes, NSEventModifierFlags(0));
    assert!(!stage.app.key_down(&event));
    pages::press(stage, writes);
    stage.window().layoutIfNeeded();
}

fn editor(stage: &Stage) -> Option<Retained<NSTextView>> {
    stage.window().firstResponder()?.downcast::<NSTextView>().ok()
}

/// What they type goes there.
fn writes_in(stage: &Stage, name: &str) -> bool {
    let field = stage.named::<NSTextField>(name);
    editor(stage).is_some_and(|writer| {
        // SAFETY: the editor of a field has the field for its delegate, and that lives as long as the page.
        let of = writer.delegate().expect("it writes for somebody");
        std::ptr::eq(
            Retained::as_ptr(&of).cast::<u8>(),
            Retained::as_ptr(&field).cast::<u8>(),
        )
    })
}

fn write(stage: &Stage, name: &str, text: &str) {
    let field = stage.named::<NSTextField>(name);
    stage.window().makeFirstResponder(Some(&field));
    let editor = editor(stage).expect("it has the keyboard");
    // SAFETY: words are what a text has.
    unsafe { editor.setAccessibilityValue(Some(&NSString::from_str(text))) };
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
    let has_tiles = |stage: &Stage| !stage.named::<NSButton>(MARTA).isHiddenOrHasHiddenAncestor();
    press(&stage, MARTA);
    assert_eq!([NAME, TEXT].map(|part| text(&stage, part)), ["Marta", "By WhatsApp"]);
    assert!(stage.has("Delete Marta?") && !has_tiles(&stage));
    write(&stage, TEXT, "By mail");
    assert!(stage.has("Save"));
    hit(&stage, ESC);
    assert_eq!(text(&stage, TEXT), "By WhatsApp", "what they wrote goes first");
    assert!(!has_tiles(&stage));
    hit(&stage, ESC);
    assert!(has_tiles(&stage));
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
    assert!(writes_in(&stage, NAME));
    assert!(!stage.has("Delete"), "there is nothing yet");
}

pub fn tab_goes_from_field_to_field(mtm: MainThreadMarker) {
    let stage = open(knowing(0), mtm);
    press(&stage, "New");
    for field in [NAME, TEXT, "Other names", "Opens"] {
        assert!(writes_in(&stage, field), "{field}");
        command(&stage, sel!(insertTab:));
    }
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
    hit(&stage, DOWN);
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

/// A notice shows only how it begins, and here is all of it.
pub fn a_sentence_is_whole_on_its_card_however_long_it_is(mtm: MainThreadMarker) {
    let how = "How you like things done";
    let mut view = knowing(0);
    let mut says = |sentence: &str| {
        Arc::make_mut(&mut view.known).book.sentences = vec![sentence.into()];
        view.clone()
    };
    let stage = open(says("Short answers"), mtm);
    press(&stage, "About me, Short answers");
    let one_line = stage.named::<NSTextField>(how).frame().size.height;
    // As much as can be kept.
    let longest = "I go by train and not by air. ".repeat(133);
    let longest = longest.trim_end();
    assert!((3980..=4000).contains(&longest.len()));
    let put = sentences(longest, &[]).expect("there is room for it");
    let mut book = Book::default();
    put(&mut book);
    assert_eq!(book.sentences, [longest]);
    stage.app.hear(says(longest));
    stage.window().layoutIfNeeded();
    let field = stage.named::<NSTextField>(how);
    assert_eq!(field.stringValue().to_string(), longest);
    let NSSize { width, height } = field.frame().size;
    // A letter is narrower than that, so nothing less has room for all of them.
    let lines = longest.len() as f64 * 5.0 / width;
    assert!(height > lines * one_line, "{height} for {lines} lines");
    let part = |top: f64| NSRect::new(NSPoint::new(0.0, top), NSSize::new(60.0, one_line));
    for top in [0.0, height / 2.0, height - one_line] {
        assert!(look::ink(&field, part(top)) > 0.5, "no words at {top} of {height}");
    }
    // One gets there.
    field.scrollRectToVisible(part(height - one_line));
    let seen = field.visibleRect();
    assert!(seen.origin.y + seen.size.height > height - 1.0, "{seen:?} of {height}");
}

/// What is ours, whatever they do with a card and whichever language it is in.
pub fn nothing_of_ours_is_cut_off_on_a_card(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let marta = || Which::Card("Marta".into());
    let mut cut = vec![];
    for language in Written::all() {
        let view = View {
            shown_in: Some(language),
            ..knowing(1)
        };
        let texts = &language.texts().window;
        let wrong = [
            (Wrong::Missing, texts.card_lacks.to_owned()),
            (Wrong::Secret, texts.no_secrets.to_owned()),
            (Wrong::Taken("Ada".into()), texts.card_taken("Ada")),
            (Wrong::Day, texts.card_day("2027-01-02")),
            (Wrong::TooLong, texts.card_long.to_owned()),
            (Wrong::TooMany, texts.cards_full.to_owned()),
        ];
        // What fits the longest of them fits all.
        let longest = wrong.into_iter().max_by_key(|(_, says)| says.chars().count());
        let wrong = longest.map(|(wrong, _)| Refused::Card(wrong));
        for (which, asks, wrong) in [
            (Which::Me, false, None),
            (Which::Words, false, None),
            (Which::New, false, None),
            (marta(), true, None),
            (marta(), false, wrong),
        ] {
            let mut own = samples::own();
            own.knows.look_at(Some(which));
            own.knows.asks = asks;
            own.knows.wrong = wrong;
            windows.show(Shown::Window(Window::Knows).content(&view, &own), true);
            let window = &windows.frame(Window::Knows).window;
            super::whole::each_seen(window, &mut |part| {
                let name = part.accessibilityLabel().map(|name| name.to_string());
                // That is an arrow in a ring, without words.
                let is_back = name.as_deref() == Some(texts.back);
                if !is_back && super::whole::is_cut(window, part) {
                    cut.push(format!("{} {name:?}", language.code()));
                }
            });
        }
    }
    assert!(cut.is_empty(), "{cut:#?}");
}

/// Who reads from the right finds all of it on the other side.
pub fn a_card_stands_as_in_a_mirror(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let window = &windows.frame(Window::Knows).window;
    let view = knowing(1);
    let mut wrong = vec![];
    for which in [Which::Me, Which::Words, Which::New, Which::Card("Marta".into())] {
        let mut own = samples::own();
        own.knows.look_at(Some(which.clone()));
        let places = |is_from_right: bool| {
            let content = Shown::Window(Window::Knows).content(&view, &own);
            let content = Content {
                is_from_right,
                ..content
            };
            windows.show(content, true);
            let page = window.contentView().expect("a window has one");
            page.layoutSubtreeIfNeeded();
            let parts = mirror::parts(&page);
            parts.iter().map(|part| place(part)).collect::<Vec<_>>()
        };
        let [usual, turned, again] = [false, true, false].map(places);
        assert_eq!(usual, again, "{which:?}: it is as it was");
        assert_eq!(usual.len(), turned.len(), "{which:?}");
        let wide = window.frame().size.width;
        for ([left, top, width, height], now) in usual.iter().zip(&turned) {
            let there = [wide - left - width, *top, *width, *height];
            if there.iter().zip(now).any(|(there, now)| (there - now).abs() > 0.5) {
                wrong.push(format!("{which:?}: at {now:?} and not at {there:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// AppKit ends the writing when a field gets its side then, and leaves the side as it was.
pub fn who_reads_from_the_right_begins_a_card_there(mtm: MainThreadMarker) {
    let stage = open(knowing(0), mtm);
    for code in ["ar", "he", "en"] {
        let shown_in = Written::of(code);
        stage.app.hear(View { shown_in, ..knowing(0) });
        let texts = &shown_in.expect("there are texts in it").texts().window;
        press(&stage, texts.new_card);
        let writer = editor(&stage).expect("the keyboard is there");
        let is_at_the_right = writer.alignment() == NSTextAlignment::Right;
        assert_eq!(is_at_the_right, code != "en", "{code}");
        hit(&stage, ESC);
    }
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

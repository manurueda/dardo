//! A text for a page of Notes, in front and behind the windows of others.

use super::*;

const SHIFT_RETURN: [Input; 4] = [
    Input::KeyDown("shift"),
    Input::KeyDown("return"),
    Input::KeyUp("return"),
    Input::KeyUp("shift"),
];

fn letters(text: &str) -> Vec<Input> {
    text.encode_utf16().map(Input::Letter).collect()
}

/// In a page, with the caret at its start.
fn in_page(element: Arc<FakeElement>) -> [Arc<FakeElement>; 2] {
    let area = Rect::new(140.0, 140.0, 100.0, 20.0);
    let element = element.of(NOTES).placed(area);
    let page = FakeElement::new("AXWebArea").of(NOTES).placed(area);
    [element.clone(), page.around(&[element])]
}

/// Where a message is written.
fn message_box() -> Arc<FakeElement> {
    let field = FakeElement::new("AXTextArea").holding("");
    field.with("AXSelectedTextRange", Attribute::Range(0, 0))
}

impl World {
    /// The keys of Notes go to that element of its page.
    fn show_in_page(&self, element: Arc<FakeElement>) -> Arc<FakeElement> {
        let [element, page] = in_page(element);
        let app = FakeElement::new("AXApplication").of(NOTES).around(&[page]);
        let focused = Attribute::Element(element.clone());
        self.desk.describe(NOTES, app.with("AXFocusedUIElement", focused));
        element
    }

    fn typed(&self) -> Vec<Input> {
        let sent = self.sent.sent().into_iter();
        sent.map(|(input, to)| {
            assert_eq!(to, To::Process(NOTES), "{input:?}");
            input
        })
        .collect()
    }
}

/// Of a text of more letters than one a page behind the windows took none, and Dardo said that it had typed it.
#[test]
fn a_page_behind_the_windows_gets_one_letter_at_a_time() {
    let mut world = world();
    let field = world.show_in_page(message_box().taking(&["AXFocused"]));
    let behind = only_notes(Mode::Background);
    // Half of a sign goes for itself, too.
    for said in ["Ana", "¿Sí? 👍🏽", "a"] {
        world.act(text(said), &behind).unwrap();
        assert_eq!(world.typed(), letters(said));
    }
    world
        .run(using(use_of(&field, Deed::Type("Ana".into()))), &behind)
        .unwrap();
    assert_eq!(world.typed(), letters("Ana"), "also when the line names it");
    assert!(field.done().contains(&"AXFocused = true".into()));
}

#[test]
fn what_is_no_page_gets_a_text_as_before() {
    let mut world = world();
    let app = FakeElement::new("AXApplication").of(NOTES);
    let canvas = Attribute::Element(canvas());
    world.desk.describe(NOTES, app.with("AXFocusedUIElement", canvas));
    world.act(text("Ana"), &only_notes(Mode::Background)).unwrap();
    assert_eq!(world.typed(), [Input::Text("Ana".into())]);
}

/// The first letter of a text stood behind all others.
#[test]
fn an_editor_that_leaves_its_caret_gets_the_whole_text_before_the_first_letter() {
    let forward = [Input::KeyDown("forwarddelete"), Input::KeyUp("forwarddelete")];
    for (caret, then) in [(1, letters("na")), (0, [letters("Ana"), forward.to_vec()].concat())] {
        let mut world = world();
        let field = world.show_in_page(message_box());
        world.sent.after(1, move || {
            let field = field.clone().holding("A");
            let _ = field.with("AXSelectedTextRange", Attribute::Range(caret, 0));
        });
        world.act(text("Ana"), &only_notes(Mode::Background)).unwrap();
        assert_eq!(world.typed(), [letters("A"), then].concat(), "the caret is at {caret}");
    }
}

/// Nobody sees it, so it says that the box is empty until something is asked of it.
#[test]
fn a_page_that_tells_nothing_new_is_asked_to_show_its_box() {
    let mut world = world();
    let field = world.show_in_page(message_box().doing(&["AXScrollToVisible"]));
    let me = Arc::downgrade(&field);
    let _ = field.clone().meanwhile(move || {
        let Some(field) = me.upgrade() else { return };
        if field.done().iter().any(|done| done == "AXScrollToVisible") {
            field.holding("A");
        }
    });
    world.act(text("Ana"), &only_notes(Mode::Background)).unwrap();
    assert!(field.done().contains(&"AXScrollToVisible".into()));
    assert_eq!(world.typed().len(), 1 + 3 + 2, "its caret stayed where it was");
}

#[test]
fn a_new_line_is_what_it_is_in_that_field_of_a_page() {
    let enter = [Input::KeyDown("return"), Input::KeyUp("return")];
    let class = |name: &str| message_box().with("AXDOMClassList", Attribute::Text(name.into()));
    let named = |name: &str| message_box().with("AXDescription", Attribute::Text(name.into()));
    let line = FakeElement::new("AXTextField").holding("");
    let cases = [
        (message_box(), SHIFT_RETURN.to_vec(), "a message"),
        (class("composer rich"), SHIFT_RETURN.to_vec(), "of no known kind"),
        (
            class("cm-content cm-lineWrapping"),
            enter.to_vec(),
            "a cell of a notebook",
        ),
        (
            class("inputarea monaco-mouse-cursor-text"),
            enter.to_vec(),
            "an editor of code",
        ),
        (named("Document content"), enter.to_vec(), "a document"),
        (line, letters(" "), "one line"),
    ];
    for (element, between, what) in cases {
        let mut world = world();
        world.show_in_page(element);
        for breaks in ["\n", "\r\n", "\r", "\u{2028}"] {
            let said = format!("One{breaks}two");
            world.act(text(&said), &only_notes(Mode::Background)).unwrap();
            let wanted = [letters("One"), between.clone(), letters("two")].concat();
            assert_eq!(world.typed(), wanted, "{what}, {breaks:?}");
        }
    }
}

/// Every letter would be a shortcut of the page there, and the blank press the button.
#[test]
fn a_page_without_a_field_for_it_gets_no_letter() {
    let said = "Yes, send it";
    for (role, is_written_in, answer) in [
        ("AXButton", false, Err("not_in_background")),
        ("AXGroup", false, Err("not_in_background")),
        ("AXPopUpButton", false, Ok(letters(said))),
        // Some pages are written in as a whole.
        ("AXWebArea", true, Ok(letters(said))),
        ("AXWebArea", false, Err("not_in_background")),
    ] {
        let mut world = world();
        let mut element = FakeElement::new(role).titled("Send");
        if is_written_in {
            let itself = Attribute::Element(FakeElement::new(role));
            element = element.with("AXEditableAncestor", itself);
        }
        world.show_in_page(element);
        let done = world.act(text(said), &only_notes(Mode::Background));
        let typed = world.typed();
        match answer {
            Ok(wanted) => assert_eq!((done.map(drop), typed), (Ok(()), wanted), "{role}"),
            Err(why) => assert_eq!((done.map(drop), typed), (Err(why), vec![]), "{role}"),
        }
    }
}

#[test]
fn a_box_has_the_keys_a_moment_after_the_click() {
    // Before that they are the button's, and then those of another field.
    let mut world = world();
    let app = FakeElement::new("AXApplication").of(NOTES);
    let has_the_keys = |element| {
        let [element, _] = in_page(element);
        Attribute::Element(element)
    };
    let button = has_the_keys(FakeElement::new("AXButton"));
    world
        .desk
        .describe(NOTES, app.clone().with("AXFocusedUIElement", button));
    let field = has_the_keys(message_box());
    let comes = later(&world, move |_| drop(app.with("AXFocusedUIElement", field)));
    world.act(text("Ana"), &only_notes(Mode::Background)).unwrap();
    comes.join().unwrap();
    assert_eq!(world.typed(), letters("Ana"));
}

#[test]
fn a_stop_after_the_first_letter_leaves_the_rest() {
    let mut world = world();
    world.show_in_page(message_box());
    let brake = world.brake.clone();
    world.sent.after(1, move || brake.pull());
    assert_eq!(
        world.act(text("Ana"), &only_notes(Mode::Background)),
        Err("interrupted")
    );
    assert_eq!(world.typed(), letters("A"));
}

/// Two editors lost the end of the first line, and wrote the second in the middle of it.
#[test]
fn the_lines_of_a_text_go_apart_into_the_box_of_a_page() {
    let first = "Hello Ada, the boat leaves at noon";
    let said = format!("{first}\nBring the tickets");
    let pieces = |text: &str| -> Vec<_> {
        let units: Vec<_> = text.encode_utf16().collect();
        let pieces = units.chunks(20).map(String::from_utf16_lossy);
        pieces.map(Input::Text).collect()
    };
    let apart = [pieces(first), SHIFT_RETURN.to_vec(), pieces("Bring the tickets")].concat();
    let class = Attribute::Text("cm-content".into());
    for (element, wanted, what) in [
        (message_box(), apart, "a message"),
        (message_box().with("AXDOMClassList", class), pieces(&said), "code"),
        (FakeElement::new("AXTextField"), pieces(&said), "one line"),
    ] {
        let mut world = world();
        world.show_in_page(element);
        world.act(text(&said), &only_notes(Mode::Drive)).unwrap();
        assert_eq!(world.typed(), wanted, "{what}");
        // One line is typed as in any field, and nobody looks at what it is.
        world.act(text(first), &only_notes(Mode::Drive)).unwrap();
        assert_eq!(world.typed(), pieces(first), "{what}");
    }
    // A field of the Mac.
    let mut world = world();
    world.show(&[long_field()]);
    world.act(text(&said), &only_notes(Mode::Drive)).unwrap();
    assert_eq!(world.typed(), pieces(&said));
}

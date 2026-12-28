//! A text for a page of Notes, in front and behind the windows of others.

use dardo_system::Handle;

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

fn pieces(text: &str) -> Vec<Input> {
    let units: Vec<_> = text.encode_utf16().collect();
    let pieces = units.chunks(20).map(String::from_utf16_lossy);
    pieces.map(Input::Text).collect()
}

/// Where a message is written, with the caret at its start.
fn message_box() -> Arc<FakeElement> {
    let field = FakeElement::new("AXTextArea").holding("");
    let field = field.placed(Rect::new(140.0, 140.0, 100.0, 20.0));
    field.with("AXSelectedTextRange", Attribute::Range(0, 0))
}

/// As Chrome shows it, and an app that is made with it.
fn of_chrome(element: Arc<FakeElement>) -> Arc<FakeElement> {
    element.with("ChromeAXNodeId", Attribute::Text("7".into()))
}

impl World {
    /// Notes shows this in a page. The app that does not say that it has the keys.
    fn show_in_page(&self, element: Arc<FakeElement>) -> [Arc<FakeElement>; 2] {
        let element = element.of(NOTES);
        let page = FakeElement::new("AXWebArea").of(NOTES);
        let is_of_chrome = (element.clone() as Handle).get("ChromeAXNodeId").is_some();
        let page = if is_of_chrome { of_chrome(page) } else { page };
        let page = page.around(std::slice::from_ref(&element));
        let app = FakeElement::new("AXApplication").of(NOTES).around(&[page]);
        self.desk.describe(NOTES, app.clone());
        [element, app]
    }

    /// And it has the keys.
    fn show_with_keys(&self, element: Arc<FakeElement>) -> Arc<FakeElement> {
        let [element, app] = self.show_in_page(element);
        let _ = app.with("AXFocusedUIElement", Attribute::Element(element.clone()));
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

/// Of a text of more letters than one it took none there, and Dardo said that it had typed it.
#[test]
fn a_page_of_chrome_behind_the_windows_gets_one_letter_at_a_time() {
    let mut world = world();
    let field = world.show_with_keys(of_chrome(message_box().taking(&["AXFocused"])));
    let behind = only_notes(Mode::Background);
    // Half of a sign goes for itself, too.
    for said in ["Ana", "¿Sí? 👍🏽", "a"] {
        world.act(text(said), &behind).unwrap();
        assert_eq!(world.typed(), letters(said));
    }
    let named = using(use_of(&field, Deed::Type("Ana".into())));
    world.run(named, &behind).unwrap();
    assert_eq!(world.typed(), letters("Ana"), "also when the line names it");
}

/// A page of Safari takes the pieces, and is slow with letters.
#[test]
fn whatever_is_no_page_of_chrome_gets_a_text_as_ever() {
    let mut world = world();
    let said = "Hello Ada, the boat leaves at noon";
    let behind = only_notes(Mode::Background);
    let button = FakeElement::new("AXButton");
    for element in [message_box(), FakeElement::new("AXTextField"), button] {
        world.show_with_keys(element);
        world.act(text(said), &behind).unwrap();
        assert_eq!(world.typed(), pieces(said));
    }
    // It is Chrome's, and no page.
    let app = FakeElement::new("AXApplication").of(NOTES);
    let bar = Attribute::Element(of_chrome(canvas()));
    world.desk.describe(NOTES, app.with("AXFocusedUIElement", bar));
    world.act(text(said), &behind).unwrap();
    assert_eq!(world.typed(), pieces(said));
}

/// The first letter of a text stood behind all others.
#[test]
fn an_editor_that_leaves_its_caret_gets_the_whole_text_before_the_first_letter() {
    let forward = [Input::KeyDown("forwarddelete"), Input::KeyUp("forwarddelete")];
    for (caret, then) in [(1, letters("na")), (0, [letters("Ana"), forward.to_vec()].concat())] {
        let mut world = world();
        let field = world.show_with_keys(of_chrome(message_box()));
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
    let field = message_box().doing(&["AXScrollToVisible"]);
    let field = world.show_with_keys(of_chrome(field));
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

/// The picture that came next showed half of it, and the model typed it once more.
#[test]
fn nothing_comes_next_until_the_page_has_taken_the_text() {
    let mut world = world();
    let field = world.show_with_keys(of_chrome(message_box()));
    let takes = field.clone();
    world.later(1, Duration::ZERO, move |_| {
        for (after, text) in [(0, "O"), (100, "On my"), (150, "On my way")] {
            thread::sleep(Duration::from_millis(after));
            let caret = Attribute::Range(text.len(), 0);
            let _ = takes.clone().holding(text).with("AXSelectedTextRange", caret);
        }
    });
    world.act(text("On my way"), &only_notes(Mode::Background)).unwrap();
    assert_eq!((field as Handle).value().as_deref(), Some("On my way"));
    assert_eq!(world.typed(), letters("On my way"));
}

#[test]
fn nobody_reads_what_is_in_a_field_for_a_password() {
    let mut world = world();
    let password = FakeElement::new("AXTextField").holding("••••");
    let password = password.with("AXSubrole", Attribute::Text("AXSecureTextField".into()));
    let field = world.show_with_keys(of_chrome(password));
    world.act(text("Ana"), &only_notes(Mode::Background)).unwrap();
    assert_eq!(world.typed(), letters("Ana"));
    assert!(!field.was_asked("AXValue") && !field.was_asked("AXSelectedText"));
}

#[test]
fn a_new_line_is_what_it_is_in_that_field_of_a_page() {
    let enter = [Input::KeyDown("return"), Input::KeyUp("return")];
    let class = |name: &str| message_box().with("AXDOMClassList", Attribute::Text(name.into()));
    let named = |name: &str| message_box().with("AXDescription", Attribute::Text(name.into()));
    let sized = |w, h| message_box().placed(Rect::new(140.0, 140.0, w, h));
    let line = FakeElement::new("AXTextField").holding("");
    let terminal = FakeElement::new("AXTextField").placed(Rect::new(140.0, 140.0, 1.0, 0.0));
    let cases = [
        (message_box(), SHIFT_RETURN.to_vec(), "a message"),
        (class("composer rich"), SHIFT_RETURN.to_vec(), "of no known kind"),
        (
            class("cm-content cm-lineWrapping"),
            enter.to_vec(),
            "a cell of a notebook",
        ),
        (sized(0.0, 0.0), enter.to_vec(), "an older one"),
        (sized(1.0, 18.0), enter.to_vec(), "an editor of code"),
        (named("Document content"), enter.to_vec(), "a document"),
        (terminal, enter.to_vec(), "a terminal"),
        (line, letters(" "), "one line"),
    ];
    for (element, between, what) in cases {
        let mut world = world();
        world.show_with_keys(of_chrome(element));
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
fn a_page_of_chrome_without_a_field_for_it_gets_no_letter() {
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
        world.show_with_keys(of_chrome(element));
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
    let mut world = world();
    let [field, app] = world.show_in_page(of_chrome(message_box()));
    let page = (field.clone() as Handle).element("AXParent").unwrap();
    let app = app.with("AXFocusedUIElement", Attribute::Element(page));
    let comes = later(&world, move |_| {
        drop(app.with("AXFocusedUIElement", Attribute::Element(field)));
    });
    world.act(text("Ana"), &only_notes(Mode::Background)).unwrap();
    comes.join().unwrap();
    assert_eq!(world.typed(), letters("Ana"));
}

#[test]
fn a_stop_after_the_first_letter_leaves_the_rest() {
    let mut world = world();
    world.show_with_keys(of_chrome(message_box()));
    let brake = world.brake.clone();
    world.sent.after(1, move || brake.pull());
    assert_eq!(
        world.act(text("Ana"), &only_notes(Mode::Background)),
        Err("interrupted")
    );
    assert_eq!(world.typed(), letters("A"));
}

/// Some editors lost the end of the first line, and wrote the second in the middle of it.
#[test]
fn the_lines_of_a_text_go_apart_into_the_box_of_a_page() {
    let first = "Hello Ada, the boat leaves at noon";
    let said = format!("{first}\nBring the tickets");
    let apart = [pieces(first), SHIFT_RETURN.to_vec(), pieces("Bring the tickets")].concat();
    let class = Attribute::Text("cm-content".into());
    for (element, wanted, what) in [
        (of_chrome(message_box()), &apart, "a message"),
        (message_box(), &apart, "in any browser"),
        (message_box().with("AXDOMClassList", class), &pieces(&said), "code"),
        (FakeElement::new("AXTextField"), &pieces(&said), "one line"),
    ] {
        let mut world = world();
        world.show_with_keys(element);
        world.act(text(&said), &only_notes(Mode::Drive)).unwrap();
        assert_eq!(&world.typed(), wanted, "{what}");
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

/// Safari does not say behind the windows what has its keys.
#[test]
fn the_lines_go_apart_into_the_box_that_was_clicked_last() {
    let mut world = world();
    let [field, _] = world.show_in_page(message_box().taking(&["AXFocused"]));
    let named = using(use_of(&field, Deed::Type("One\ntwo".into())));
    world.run(named, &only_notes(Mode::Background)).unwrap();
    assert_eq!(
        world.typed(),
        [pieces("One"), SHIFT_RETURN.to_vec(), pieces("two")].concat()
    );
}

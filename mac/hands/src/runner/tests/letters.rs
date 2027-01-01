//! A text for a page of Notes, in front and behind the windows of others.

use std::sync::{OnceLock, mpsc};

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

/// What looks at each key gets every letter by itself.
fn keys(text: &str) -> Vec<Input> {
    text.chars().map(Input::Sign).collect()
}

/// Its page gives it no class, and says so.
fn of_a_page(role: &str) -> Arc<FakeElement> {
    let element = FakeElement::new(role).placed(Rect::new(140.0, 140.0, 100.0, 20.0));
    element.with("AXDOMClassList", Attribute::Elements(vec![]))
}

/// Where a message is written, with the caret at its start.
fn message_box() -> Arc<FakeElement> {
    let field = of_a_page("AXTextArea").holding("");
    field.with("AXSelectedTextRange", Attribute::Range(0, 0))
}

const DRAFT: &str = "notranslate public-DraftEditor-content";

fn of_class(element: Arc<FakeElement>, classes: &str) -> Arc<FakeElement> {
    element.with("AXDOMClassList", Attribute::Text(classes.into()))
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

    /// The page writes what is typed there, and its caret goes along.
    fn writes_in(&self, field: &Arc<FakeElement>) {
        self.makes_in(field, |typed, _| (typed.into(), typed.encode_utf16().count()));
    }

    /// What its page `makes` of the letters so far, and whether an arrow went there: a text, and where the caret is.
    fn makes_in(
        &self,
        field: &Arc<FakeElement>,
        makes: impl Fn(&str, bool) -> (String, usize) + Send + Sync + 'static,
    ) {
        let (sent, me) = (self.sent.clone(), Arc::downgrade(field));
        let _ = field.clone().meanwhile(move || {
            let Some(field) = me.upgrade() else { return };
            let sign = |input: &Input| match input {
                Input::Letter(unit) => Some(*unit),
                Input::KeyDown("return") => Some(u16::from(b'\n')),
                _ => None,
            };
            let sent = sent.so_far();
            let mut units: Vec<u16> = sent.iter().filter_map(sign).collect();
            // A field tells nothing of half a sign.
            units.pop_if(|unit| (0xD800..0xDC00).contains(unit));
            let has_arrow = sent
                .iter()
                .any(|input| matches!(input, Input::KeyDown("left" | "right")));
            let (holds, caret) = makes(&String::from_utf16_lossy(&units), has_arrow);
            let _ = field
                .holding(&holds)
                .with("AXSelectedTextRange", Attribute::Range(caret, 0));
        });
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
    world.writes_in(&field);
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
    let address = of_chrome(FakeElement::new("AXTextField").of(NOTES));
    let app = FakeElement::new("AXApplication").of(NOTES);
    world
        .desk
        .describe(NOTES, app.with("AXFocusedUIElement", Attribute::Element(address)));
    world.act(text(said), &behind).unwrap();
    assert_eq!(world.typed(), pieces(said));
}

/// Of "12+30=" the Calculator took the 1, and Dardo said that it had typed all of it.
#[test]
fn what_takes_no_text_gets_every_figure_by_itself() {
    let mut world = world();
    let said = "12 + 30.5 =";
    let behind = ["AXUnknown", "AXScrollArea", "AXList", "AXOutline"].map(|role| (role, Mode::Background, true));
    let in_front = behind.map(|(role, ..)| (role, Mode::Drive, true));
    let as_ever = ["AXTextArea", "AXTextField", "AXButton", "AXWindow", "AXApplication"];
    let as_ever = as_ever.map(|role| (role, Mode::Drive, false));
    for (role, mode, reads) in in_front.into_iter().chain(behind).chain(as_ever) {
        let app = FakeElement::new("AXApplication").of(NOTES);
        let there = FakeElement::new(role).of(NOTES);
        world
            .desk
            .describe(NOTES, app.with("AXFocusedUIElement", Attribute::Element(there.clone())));
        world.act(text(said), &only_notes(mode)).unwrap();
        let wanted = if reads { keys(said) } else { pieces(said) };
        assert_eq!(world.typed(), wanted, "{role} {mode:?}");
        // It says where its caret is, so it writes.
        let _ = there.with("AXSelectedTextRange", Attribute::Range(0, 0));
        world.act(text(said), &only_notes(mode)).unwrap();
        assert_eq!(world.typed(), pieces(said), "{role} with a caret");
    }
}

/// In many apps one letter runs something. A reader of news heard each of a text that had missed its
/// field, and marked 400 articles as read. With one key for all of it, it gave one a star.
#[test]
fn a_text_with_a_letter_in_it_goes_out_as_ever() {
    let mut world = world();
    for role in ["AXUnknown", "AXScrollArea", "AXGroup", "AXList", "AXOutline", "AXTable"] {
        let app = FakeElement::new("AXApplication").of(NOTES);
        let there = Attribute::Element(FakeElement::new(role).of(NOTES));
        world.desk.describe(NOTES, app.with("AXFocusedUIElement", there));
        for said in [
            "see you tomorrow #1",
            "Theo",
            "e",
            "#1",
            "4 pm",
            "600 123 456",
            " 4",
            " - ",
            "12×30=",
        ] {
            for mode in [Mode::Drive, Mode::Background] {
                world.act(text(said), &only_notes(mode)).unwrap();
                assert_eq!(world.typed(), pieces(said), "{role} {said:?} {mode:?}");
            }
        }
    }
}

/// "Theo" chose Tea.txt by its first letter, and the next line opened that one.
#[test]
fn the_finder_gets_every_letter_of_a_name() {
    const FINDER: i32 = 700;
    let mut world = world();
    world.desk.open_app(FINDER, "Finder", "com.apple.finder");
    world.desk.open_window(13, FINDER, WINDOW);
    for (role, said, reads) in [
        ("AXList", "Theo plans", true),
        ("AXOutline", "Theo plans", true),
        // While a file gets another name.
        ("AXTextField", "Theo plans", false),
        ("AXList", "/Library/Fonts", false),
        ("AXList", "~/Notes", false),
    ] {
        let app = FakeElement::new("AXApplication").of(FINDER);
        let there = Attribute::Element(FakeElement::new(role).of(FINDER));
        world.desk.describe(FINDER, app.with("AXFocusedUIElement", there));
        world.act(text(said), &again::only("Finder")).unwrap();
        let (typed, to): (Vec<Input>, Vec<To>) = world.sent.sent().into_iter().unzip();
        let wanted = if reads { keys(said) } else { pieces(said) };
        assert_eq!(typed, wanted, "{role} {said:?}");
        assert!(to.iter().all(|to| *to == To::Process(FINDER)), "{to:?}");
    }
}

/// In some apps each figure is a tool.
#[test]
fn a_text_that_has_missed_its_field_goes_out_as_ever() {
    let mut world = world();
    let notes = only_notes(Mode::Drive);
    let [field, tools] = [("AXTextField", 140.0), ("AXGroup", 240.0)].map(|(role, y)| {
        let element = FakeElement::new(role).of(NOTES);
        element.placed(Rect::new(140.0, y, 100.0, 40.0))
    });
    world.show(&[field, tools]);
    for (y, wanted) in [(160.0, pieces("40")), (260.0, keys("40")), (160.0, pieces("40"))] {
        world.act(click(Point::new(190.0, y)), &notes).unwrap();
        world.sent.sent();
        world.act(text("40"), &notes).unwrap();
        assert_eq!(world.typed(), wanted, "{y}");
    }
    world.act(Action::Press(vec!["tab"]), &notes).unwrap();
    world.sent.sent();
    world.act(text("40"), &notes).unwrap();
    assert_eq!(world.typed(), keys("40"), "a key has gone somewhere else");
}

/// An app that was made for the iPad has one name for all of its window.
#[test]
fn an_app_that_names_nothing_gets_a_text_as_ever() {
    let mut world = world();
    let window = FakeElement::new("AXGroup").of(NOTES);
    let window = window.with("AXSubrole", Attribute::Text("iOSContentGroup".into()));
    world.show(&[window]);
    world.act(text("40"), &only_notes(Mode::Drive)).unwrap();
    assert_eq!(world.typed(), pieces("40"));
}

/// A page hears every key. Of a text that had missed its field one with mail archived three, answered
/// two and deleted one, also where a button for a menu or a list of its own had the keys.
#[test]
fn a_page_gets_them_only_where_they_choose() {
    let mut world = world();
    for (role, takes, reads) in [
        (
            "AXPopUpButton",
            &["AXValue"][..],
            ["New York", "12+30=", "0517"].as_slice(),
        ),
        // A button that opens a menu.
        ("AXPopUpButton", &[], &[]),
        // A list of messages says that it can be set, too.
        ("AXList", &["AXValue"], &[]),
        ("AXIncrementor", &["AXValue"], &["0517"]),
        ("AXImage", &[], &[]),
        ("AXWebArea", &[], &[]),
    ] {
        world.show_with_keys(of_a_page(role).taking(takes));
        for said in ["New York", "12+30=", "0517"] {
            world.act(text(said), &only_notes(Mode::Drive)).unwrap();
            let wanted = if reads.contains(&said) {
                keys(said)
            } else {
                pieces(said)
            };
            assert_eq!(world.typed(), wanted, "{role} {takes:?} {said:?}");
        }
    }
}

/// Once another tab is on, nothing in the page has them. Chrome then names all that is in its window.
#[test]
fn a_window_of_chrome_gets_no_text_while_nothing_in_it_has_the_keys() {
    let mut world = world();
    let [field, app] = world.show_in_page(of_chrome(message_box()));
    let all = of_chrome(FakeElement::new("AXGroup").of(NOTES));
    let _ = app.clone().with("AXFocusedUIElement", Attribute::Element(all));
    let done = world.act(text("Hi Ada"), &only_notes(Mode::Background));
    assert_eq!((done.map(drop), world.typed()), (Err("not_in_background"), vec![]));
    let _ = app.with("AXFocusedUIElement", Attribute::Element(field.clone()));
    world.writes_in(&field);
    world.act(text("Hi Ada"), &only_notes(Mode::Background)).unwrap();
    assert_eq!(world.typed(), letters("Hi Ada"));
}

fn press(key: Key) -> Vec<Input> {
    vec![Input::KeyDown(key), Input::KeyUp(key)]
}

/// It does not hear there where the caret is and what is selected: it writes and deletes where it had it last. A letter
/// stood in the middle of another word, a text before the one that it was to replace, and what went out was not always
/// what the page showed.
#[test]
fn behind_the_windows_draft_gets_a_text_only_while_it_is_empty() {
    let press = |keys: &[Key]| Action::Press(keys.to_vec());
    for (class, holds, selected, action, answer) in [
        (DRAFT, "\n", "", text("Hi"), Ok(())),
        (DRAFT, "boats", "", text("Hi"), Err("not_in_background")),
        (DRAFT, "boats", "boats", text("Hi"), Err("not_in_background")),
        // Nobody sees in which of several empty lines it has it.
        (DRAFT, "\n\n\n", "", text("Hi"), Err("not_in_background")),
        (DRAFT, "boats", "", press(&["delete"]), Err("not_in_background")),
        (
            DRAFT,
            "boats",
            "boats",
            press(&["alt", "forwarddelete"]),
            Err("not_in_background"),
        ),
        (DRAFT, "boats", "", press(&["right"]), Ok(())),
        ("tiptap ProseMirror", "boats", "boats", text("Hi"), Ok(())),
        ("tiptap ProseMirror", "boats", "", press(&["delete"]), Ok(())),
    ] {
        let mut world = world();
        world.desk.bring_forward(CHAT);
        let field = message_box().holding(holds);
        let field = field.with("AXSelectedText", Attribute::Text(selected.into()));
        let field = world.show_with_keys(of_class(of_chrome(field), class));
        world.makes_in(&field, move |typed, _| (format!("{typed}{holds}"), typed.len()));
        let done = world.act(action, &only_notes(Mode::Background));
        assert_eq!(done.map(drop), answer, "{class}: {selected:?} of {holds:?}");
        assert_eq!(world.typed().is_empty(), answer.is_err());
    }
}

/// It goes along with what is written there, so its caret is behind that.
#[test]
fn draft_gets_more_of_a_text_that_was_begun_behind_the_windows() {
    let press = |keys: &[Key]| Some(Action::Press(keys.to_vec()));
    for (between, selected, answer) in [
        (None, "", Ok(())),
        (press(&["shift", "return"]), "", Ok(())),
        (Some(click(INSIDE)), "", Ok(())),
        (press(&["left"]), "", Err("not_in_background")),
        (None, "Hello", Err("not_in_background")),
    ] {
        let mut world = world();
        world.desk.bring_forward(CHAT);
        let field = of_class(of_chrome(message_box()), DRAFT).taking(&["AXFocused"]);
        let field = world.show_with_keys(field);
        world.makes_in(&field, |typed, _| (typed.into(), typed.len()));
        let behind = only_notes(Mode::Background);
        world.act(text("Hello"), &behind).unwrap();
        let what = format!("{between:?}, over {selected:?}");
        if let Some(between) = between {
            world.act(between, &behind).unwrap();
        }
        let _ = field.with("AXSelectedText", Attribute::Text(selected.into()));
        assert_eq!(world.act(text("👍 Ada"), &behind).map(drop), answer, "{what}");
        // An arrow would go over the next letter.
        assert!(!world.typed().contains(&Input::KeyDown("right")), "{what}");
    }
}

/// The app in front hears where its caret is and what is selected, and Dardo works there too when it stays behind the
/// windows. All of this went well in 0.5.8, and was refused.
#[test]
fn in_front_draft_gets_a_text_as_any_other_box() {
    let delete = Action::Press(vec!["delete"]);
    for (selected, action) in [("", text("Hi")), ("boats", text("Hi")), ("boats", delete)] {
        // Who has the keys, if macOS says it: this app, or a box of Dardo itself in front of it.
        for (types, answer) in [
            (Err(Unanswered::NoReply), Ok(())),
            (Ok(Some(NOTES)), Ok(())),
            (Ok(Some(own())), Err("not_in_background")),
        ] {
            let mut world = world();
            world.desk.say_who_types(types);
            let field = message_box().holding("boats");
            let field = field.with("AXSelectedText", Attribute::Text(selected.into()));
            let field = world.show_with_keys(of_class(of_chrome(field), DRAFT));
            world.makes_in(&field, move |typed, _| match (selected, typed) {
                ("", _) | (_, "") => (format!("boats{typed}"), 5 + typed.len()),
                _ => (typed.into(), typed.len()),
            });
            let done = world.act(action.clone(), &only_notes(Mode::Background));
            assert_eq!(
                done.map(drop),
                answer,
                "{action:?} over {selected:?}, {types:?} has the keys"
            );
        }
    }
}

/// These are what Draft made of tags and names, one after the other, in Chromium 156 to 159 without the focus. Dardo said
/// that the text is there, and went on to send it.
#[test]
fn draft_has_to_show_every_sign_of_a_text() {
    for (said, makes) in [
        ("@ada @theo", "@@ada @theo"),
        ("Great boat trip today! #sea #sun", "#Great boat trip today! #sea #sun"),
        ("Thanks @ada, @theo!", " @Thanks @ada, @theo!"),
    ] {
        let mut world = world();
        world.desk.bring_forward(CHAT);
        let field = world.show_with_keys(of_class(of_chrome(message_box()), DRAFT));
        world.makes_in(&field, move |typed, _| {
            let shows = if typed == said { makes } else { typed };
            (shows.into(), shows.len())
        });
        let done = world.act(text(said), &only_notes(Mode::Background));
        assert_eq!(done.map(drop), Err("not_seen"), "{makes}");
    }
}

/// They ask for a text and go to another window while it is written. From then on Draft hears nothing of its caret, and
/// Dardo said that the text is there.
#[test]
fn draft_can_lose_the_keys_while_a_text_is_written() {
    let mut world = world();
    let field = world.show_with_keys(of_class(of_chrome(message_box()), DRAFT));
    let desk = Arc::clone(&world.desk);
    world.makes_in(&field, move |typed, _| {
        if typed.len() > 4 {
            desk.bring_forward(CHAT);
        }
        let shows = if typed == "@ada @theo" { "@@ada @theo" } else { typed };
        (shows.into(), shows.len())
    });
    let done = world.act(text("@ada @theo"), &only_notes(Mode::Background));
    assert_eq!(done.map(drop), Err("not_seen"));
}

/// A page that is busy has the last sign later than the last letter. Dardo said that the text is mixed up.
#[test]
fn draft_gets_its_time_for_the_last_sign_of_a_text() {
    let mut world = world();
    world.desk.bring_forward(CHAT);
    let field = world.show_with_keys(of_class(of_chrome(message_box()), DRAFT));
    let since = OnceLock::new();
    world.makes_in(&field, move |typed, _| {
        let is_early =
            |since: &OnceLock<Instant>| since.get_or_init(Instant::now).elapsed() < Duration::from_millis(500);
        let shows = if typed == "Hi Ada!" && is_early(&since) {
            "Hi Ada"
        } else {
            typed
        };
        (shows.into(), shows.len())
    });
    let done = world.act(text("Hi Ada!"), &only_notes(Mode::Background));
    assert_eq!(done.map(drop), Ok(()));
}

/// Dardo went on with half of a text, and nobody was told.
#[test]
fn draft_has_to_show_a_text_as_it_is() {
    let mut world = world();
    world.desk.bring_forward(CHAT);
    let field = world.show_with_keys(of_class(of_chrome(message_box()), DRAFT));
    world.makes_in(&field, |typed, _| (typed.replacen('d', "", 1), typed.len()));
    let done = world.act(text("Hi Ada"), &only_notes(Mode::Background));
    assert_eq!(done.map(drop), Err("not_seen"));
    // And it is none that was begun well.
    let done = world.act(text("!"), &only_notes(Mode::Background));
    assert_eq!(done.map(drop), Err("not_in_background"));
}

/// The first letter of a text stood behind all others.
#[test]
fn an_editor_that_leaves_its_caret_gets_it_over_the_first_letter() {
    let over = |first: &[Input], arrow, rest| [first, &press(arrow), &letters(rest)].concat();
    for (said, stays, wanted) in [
        ("Ana", false, letters("Ana")),
        ("Ana", true, over(&letters("A"), "right", "na")),
        ("עדה", true, over(&letters("ע"), "left", "דה")),
        ("\nAna", true, over(&SHIFT_RETURN, "right", "Ana")),
    ] {
        let mut world = world();
        let field = world.show_with_keys(of_chrome(message_box()));
        world.makes_in(&field, move |typed, has_arrow| {
            let is_there = has_arrow || !stays;
            (typed.into(), if is_there { typed.encode_utf16().count() } else { 0 })
        });
        world.act(text(said), &only_notes(Mode::Background)).unwrap();
        assert_eq!(world.typed(), wanted, "{said}, stays: {stays}");
    }
}

/// In Draft its first half stood behind the second. In a box that is written from the right the arrow parted the two.
#[test]
fn half_of_a_sign_goes_out_alone_only_where_the_caret_is_known_to_stay() {
    let sign = letters("👍");
    let apart = [&sign[..1], &press("right"), &sign[1..], &letters(" Ana")].concat();
    for (class, holds, wanted) in [
        (DRAFT, "", &apart),
        (DRAFT, "\n", &apart),
        ("tiptap ProseMirror", "", &letters("👍 Ana")),
    ] {
        let mut world = world();
        world.desk.bring_forward(CHAT);
        let field = of_class(of_chrome(message_box().holding(holds)), class);
        let field = world.show_with_keys(field);
        world.writes_in(&field);
        drop(world.act(text("👍 Ana"), &only_notes(Mode::Background)));
        assert_eq!(&world.typed(), wanted, "{class}, with {holds:?}");
    }
}

/// A shortcut had opened a search, and its page said so a moment later. The letters went there, and Dardo waited for them
/// in the box for two seconds.
#[test]
fn nobody_waits_for_a_text_where_the_keys_are_no_more() {
    let mut world = world();
    let [field, app] = world.show_in_page(of_chrome(message_box()));
    let app = app.with("AXFocusedUIElement", Attribute::Element(field.clone()));
    let search = of_chrome(of_a_page("AXTextField")).of(NOTES);
    world.later(1, Duration::ZERO, move |_| {
        drop(app.with("AXFocusedUIElement", Attribute::Element(search)));
    });
    let asked = field.reads();
    world.act(text("Ada"), &only_notes(Mode::Background)).unwrap();
    assert_eq!(world.typed(), letters("Ada"));
    let asked = field.reads() - asked;
    assert!(asked < 100, "{asked}");
}

/// The page marked a suggestion that is in no list, and was busy: Dardo said that the text is there, and it was half of it.
#[test]
fn what_is_no_field_takes_no_letters_from_a_box() {
    let mut world = world();
    let [field, app] = world.show_in_page(of_chrome(message_box()));
    let app = app.with("AXFocusedUIElement", Attribute::Element(field.clone()));
    let marked = of_chrome(FakeElement::new("AXStaticText").holding("Ada Byron")).of(NOTES);
    let since = OnceLock::new();
    world.makes_in(&field, move |typed, _| match typed.len() {
        6 => {
            let _ = app
                .clone()
                .with("AXFocusedUIElement", Attribute::Element(marked.clone()));
            match since.get_or_init(Instant::now).elapsed() < Duration::from_millis(400) {
                true => ("Hi".into(), 2),
                false => (typed.into(), 6),
            }
        }
        all => (typed.into(), all),
    });
    world.act(text("Hi Ada"), &only_notes(Mode::Background)).unwrap();
    assert_eq!((field as Handle).value().as_deref(), Some("Hi Ada"));
}

/// Chrome says that it can cancel what its page marks in a menu, and does nothing then.
#[test]
fn escape_goes_out_as_a_key_in_a_page_of_chrome() {
    let marked = || of_a_page("AXMenuItem").doing(&["AXCancel"]);
    for (element, wanted, done) in [
        (of_chrome(marked()), press("escape"), &[][..]),
        (marked(), vec![], &["AXCancel"]),
    ] {
        let mut world = world();
        let marked = world.show_with_keys(element);
        let escape = Action::Press(vec!["escape"]);
        world.act(escape, &only_notes(Mode::Background)).unwrap();
        assert_eq!(world.typed(), wanted);
        assert_eq!(marked.done(), done);
    }
}

/// It lost its caret once more at the first tag of a text, and Dardo sent what came of that.
#[test]
fn an_editor_that_leaves_its_caret_has_to_show_the_text_as_it_is() {
    for (stays, makes, answer) in [
        (true, "Hello #boats", Ok(())),
        (true, "boats Hello #", Err("not_seen")),
        // A box makes something else of it, like a name.
        (false, "Hello Ada Byron", Ok(())),
    ] {
        let mut world = world();
        let field = world.show_with_keys(of_chrome(message_box()));
        world.makes_in(&field, move |typed, _| match typed.len() {
            1 if stays => (typed.into(), 0),
            12 => (makes.into(), 0),
            all => (typed.into(), all),
        });
        let done = world.act(text("Hello #boats"), &only_notes(Mode::Background));
        assert_eq!(done.map(drop), answer, "{makes}");
    }
}

/// Nobody sees it, so it says that the box is empty until something is asked of it.
#[test]
fn a_page_that_tells_nothing_new_is_asked_to_show_its_box() {
    let mut world = world();
    let field = message_box().doing(&["AXScrollToVisible"]);
    let field = world.show_with_keys(of_chrome(field));
    let (sent, me) = (world.sent.clone(), Arc::downgrade(&field));
    let _ = field.clone().meanwhile(move || {
        let Some(field) = me.upgrade() else { return };
        if field.done().iter().any(|done| done == "AXScrollToVisible") {
            field.holding(if sent.so_far().len() > 1 { "Ana" } else { "A" });
        }
    });
    world.act(text("Ana"), &only_notes(Mode::Background)).unwrap();
    assert!(field.done().contains(&"AXScrollToVisible".into()));
    assert_eq!(world.typed(), [letters("A"), press("right"), letters("na")].concat());
}

/// The picture that came next showed half of it, and the model typed it once more.
#[test]
fn nothing_comes_next_until_the_page_has_taken_the_text() {
    let mut world = world();
    let field = world.show_with_keys(of_chrome(message_box()));
    let (takes, (tell, told)) = (field.clone(), mpsc::channel());
    world.later(1, Duration::ZERO, move |_| {
        for (after, text) in [(0, "O"), (100, "On my"), (150, "On my way")] {
            thread::sleep(Duration::from_millis(after));
            tell.send(Instant::now()).unwrap();
            let caret = Attribute::Range(text.len(), 0);
            let _ = takes.clone().holding(text).with("AXSelectedTextRange", caret);
        }
    });
    let done = world.act(text("On my way"), &only_notes(Mode::Background)).unwrap();
    assert_eq!((field as Handle).value().as_deref(), Some("On my way"));
    assert_eq!(world.typed(), letters("On my way"));
    let shown: Vec<_> = told.iter().collect();
    assert!(done.at > shown[1], "a picture from before that shows half of it");
}

/// It was held back for a second, and the letters came on top of it.
#[test]
fn a_busy_page_gets_a_text_once() {
    for (reads, answer) in [(40, Ok(())), (4_000, Err("not_seen"))] {
        let mut world = world();
        let field = of_a_page("AXTextField").holding("").taking(&["AXFocused", "AXValue"]);
        let field = world.show_with_keys(of_chrome(field.late(reads)));
        let named = using(use_of(&field, Deed::Type("Hello".into())));
        let done = code(world.run(named, &only_notes(Mode::Background)));
        assert_eq!((done.map(drop), world.typed()), (answer, vec![]));
        assert_eq!(field.done().last().map(|done| &**done), Some("AXValue = \"Hello\""));
    }
}

#[test]
fn a_box_that_shows_nothing_of_a_text_has_not_got_it() {
    let behind = only_notes(Mode::Background);
    let mut world = world();
    let field = world.show_with_keys(of_chrome(message_box()));
    assert_eq!(world.act(text("Ana"), &behind).map(drop), Err("not_seen"));
    // An editor of code draws it elsewhere.
    let _ = of_class(field, "inputarea");
    assert_eq!(world.act(text("Ana"), &behind).map(drop), Ok(()));
}

/// All letters were on their way, and Dardo said that the text is not there.
#[test]
fn a_page_that_is_busy_gets_its_time_to_show_a_text() {
    for (role, busy) in [("AXTextField", 400), ("AXTextArea", 700)] {
        let mut world = world();
        let field = of_a_page(role).holding("");
        let field = field.with("AXSelectedTextRange", Attribute::Range(0, 0));
        let field = world.show_with_keys(of_chrome(field));
        world.later(1, Duration::from_millis(busy), move |_| {
            let caret = Attribute::Range(6, 0);
            let _ = field.holding("Hi Ada").with("AXSelectedTextRange", caret);
        });
        world.act(text("Hi Ada"), &only_notes(Mode::Background)).unwrap();
        assert_eq!(world.typed(), letters("Hi Ada"), "{role}");
    }
}

/// Nobody had seen the first letter yet, so its caret counted as moved, and that letter ended up behind all others.
#[test]
fn an_editor_that_leaves_its_caret_may_be_in_a_page_that_is_busy() {
    let mut world = world();
    let field = world.show_with_keys(of_chrome(message_box()));
    let since = OnceLock::new();
    world.makes_in(&field, move |typed, _| match typed.len() {
        1 if since.get_or_init(Instant::now).elapsed() < Duration::from_millis(400) => (String::new(), 0),
        1 => (typed.into(), 0),
        all => (typed.into(), all),
    });
    world.act(text("Ana"), &only_notes(Mode::Background)).unwrap();
    assert_eq!(world.typed(), [letters("A"), press("right"), letters("na")].concat());
}

/// Nobody sees the page, so it said nothing while it was still at the rest of the text.
#[test]
fn a_page_that_is_busy_gets_its_time_to_go_on_with_a_text() {
    for stays in [false, true] {
        let mut world = world();
        let field = world.show_with_keys(of_chrome(message_box()));
        let since = OnceLock::new();
        world.makes_in(&field, move |typed, _| match typed.len() {
            1 if stays => (typed.into(), 0),
            6 if since.get_or_init(Instant::now).elapsed() < Duration::from_millis(700) => ("Hi".into(), 2),
            all => (typed.into(), all),
        });
        world.act(text("Hi Ada"), &only_notes(Mode::Background)).unwrap();
        assert_eq!((field as Handle).value().as_deref(), Some("Hi Ada"), "stays: {stays}");
    }
}

/// Chrome says then that the suggestion has the keys.
#[test]
fn a_box_gets_its_letters_while_the_page_marks_a_suggestion_for_it() {
    let behind = only_notes(Mode::Background);
    for way in ["named", "clicked", "neither"] {
        let mut world = world();
        let field = of_chrome(message_box().taking(&["AXFocused"])).of(NOTES);
        let marked = of_chrome(FakeElement::new("AXStaticText").holding("Ada Byron")).of(NOTES);
        let list = of_chrome(FakeElement::new("AXList")).of(NOTES);
        let list = list.around(std::slice::from_ref(&marked));
        let _ = field.clone().with("AXOwns", Attribute::Elements(vec![list.clone()]));
        let page = of_chrome(FakeElement::new("AXWebArea")).of(NOTES);
        let page = page.around(&[field.clone(), list]);
        let fields = Attribute::Elements(vec![field.clone()]);
        let page = page.with("AXUIElementsForSearchPredicate", fields);
        let app = FakeElement::new("AXApplication").of(NOTES).around(&[page]);
        world
            .desk
            .describe(NOTES, app.with("AXFocusedUIElement", Attribute::Element(marked)));
        world.writes_in(&field);
        let line = match way {
            "named" => using(use_of(&field, Deed::Type("Ada".into()))),
            _ => Order::Act(text("Ada")),
        };
        if way == "clicked" {
            world.act(click(Point::new(150.0, 150.0)), &behind).unwrap();
        }
        code(world.run(line, &behind)).unwrap();
        assert_eq!(world.typed(), letters("Ada"), "{way}");
    }
}

/// A field for addresses makes a name of each at its comma.
#[test]
fn a_field_that_is_empty_again_has_had_the_text() {
    let said = "ada@example.com,";
    let mut world = world();
    let field = world.show_with_keys(of_chrome(of_a_page("AXTextField").holding("")));
    world.later(said.len(), Duration::from_millis(30), move |_| {
        let field = field.holding("ada@exam");
        // Some of these ask what it holds.
        let asked = field.reads() + 20;
        while field.reads() < asked {
            thread::sleep(Duration::from_millis(1));
        }
        let _ = field.holding("");
    });
    world.act(text(said), &only_notes(Mode::Background)).unwrap();
    assert_eq!(world.typed(), letters(said));
}

#[test]
fn a_list_has_a_text_once_it_shows_a_name_that_begins_so() {
    for (shows, answer) in [("Spain", Ok(())), ("Portugal", Err("not_seen"))] {
        let mut world = world();
        let list = of_a_page("AXPopUpButton").holding(shows).taking(&["AXValue"]);
        world.show_with_keys(of_chrome(list));
        let done = world.act(text("sp"), &only_notes(Mode::Background));
        assert_eq!((done.map(drop), world.typed()), (answer, letters("sp")));
    }
}

/// A long text would jump before the eyes of the user.
#[test]
fn no_slow_field_of_another_app_is_asked_to_show_itself() {
    for in_a_page in [false, true] {
        let mut world = world();
        let field = of_a_page("AXTextField").holding("").taking(&["AXFocused", "AXValue"]);
        let field = field.doing(&["AXScrollToVisible"]).late(10).of(NOTES);
        match in_a_page {
            true => drop(world.show_with_keys(field.clone())),
            false => world.show(std::slice::from_ref(&field)),
        }
        let named = using(use_of(&field, Deed::Type("Hello".into())));
        code(world.run(named, &only_notes(Mode::Drive))).unwrap();
        assert_eq!((field.clone() as Handle).value().as_deref(), Some("Hello"));
        assert!(!field.done().contains(&"AXScrollToVisible".into()), "{in_a_page}");
    }
}

/// The page had not said yet that the first field lost them, so the text went into that one, or took the place of all it
/// held.
#[test]
fn a_click_waits_until_the_page_says_that_its_field_has_the_keys() {
    let behind = only_notes(Mode::Background);
    let says = |element: Arc<FakeElement>, is_so| element.with("AXFocused", Attribute::Flag(is_so)).of(NOTES);
    for (is_electron, selects) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut world = world();
        let field = |holds| {
            let field = of_chrome(of_a_page("AXTextField").holding(holds)).deaf_to(&["AXFocused"]);
            field
                .with("AXSelectedTextRange", Attribute::Range(0, 0))
                .taking(&["AXValue", "AXSelectedTextRange"])
        };
        let first = says(field("Theo"), true).placed(Rect::new(140.0, 200.0, 100.0, 20.0));
        let clicked = says(field(""), false);
        let fields = Attribute::Elements(vec![first.clone(), clicked.clone()]);
        let page = says(of_chrome(FakeElement::new("AXWebArea")), false).with("AXUIElementsForSearchPredicate", fields);
        let page = page.around(&[first.clone(), clicked.clone()]);
        let window = FakeElement::new("AXWindow").of(NOTES).around(&[page]);
        let all = Rect::new(0.0, 0.0, 1440.0, 900.0);
        let app = FakeElement::new("AXApplication").of(NOTES).placed(all);
        let app = app.around(std::slice::from_ref(&window));
        let app = match is_electron {
            true => app
                .with("AXManualAccessibility", Attribute::Flag(false))
                .with("AXFocusedWindow", Attribute::Element(window)),
            false => app.with("AXFocusedUIElement", Attribute::Element(first.clone())),
        };
        world.desk.describe(NOTES, app.clone());
        let (had, has) = (first.clone(), clicked.clone());
        let tells = thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            let (_, has) = (says(had, false), says(has, true));
            if !is_electron {
                drop(app.with("AXFocusedUIElement", Attribute::Element(has)));
            }
        });
        world.act(click(INSIDE), &behind).unwrap();
        if selects {
            world.act(Action::Press(vec!["cmd", "a"]), &behind).unwrap();
        }
        world.act(text("Ada"), &behind).unwrap();
        tells.join().unwrap();
        let held = [first, clicked].map(|field| (field as Handle).value().unwrap());
        assert_eq!(held, ["Theo", "Ada"], "Electron: {is_electron}, all of it: {selects}");
    }
}

/// Behind the windows it stood before what somebody had begun to write there.
#[test]
fn a_text_goes_on_with_what_stands_in_the_field_that_was_clicked() {
    for has_keys in [false, true] {
        let mut world = world();
        let field = of_chrome(message_box().holding("Hi Ada,\nhello")).counting("Hi Ada,hello");
        let [field, app] = world.show_in_page(field.taking(&["AXFocused", "AXSelectedTextRange"]));
        if has_keys {
            let _ = app.with("AXFocusedUIElement", Attribute::Element(field.clone()));
        }
        world.act(click(INSIDE), &only_notes(Mode::Background)).unwrap();
        // Where it has the keys already somebody left the caret there.
        let caret = if has_keys { 0 } else { 12 };
        assert_eq!(crate::field::selected(&(field as Handle)), Some((caret, 0)));
    }
}

/// Such an app says nothing of its keys behind the windows. All of a text was lost there after cmd+a, or after the
/// shortcut that opens a search, and Dardo said that it had typed it.
#[test]
fn a_page_of_an_electron_app_says_itself_where_the_letters_go() {
    let behind = only_notes(Mode::Background);
    let says = |element: Arc<FakeElement>, is_so| element.with("AXFocused", Attribute::Flag(is_so));
    // It has the keys at once, a moment later, or never.
    for (after, answer) in [(Some(0), Ok(())), (Some(300), Ok(())), (None, Err("not_in_background"))] {
        let mut world = world();
        let field = says(of_chrome(message_box()), after == Some(0)).of(NOTES);
        let page = says(of_chrome(FakeElement::new("AXWebArea")), false).of(NOTES);
        let fields = Attribute::Elements(vec![field.clone()]);
        let page = page.with("AXUIElementsForSearchPredicate", fields);
        let page = page.around(std::slice::from_ref(&field));
        let window = FakeElement::new("AXWindow").of(NOTES).around(&[page]);
        let app = FakeElement::new("AXApplication").of(NOTES);
        let app = app.with("AXManualAccessibility", Attribute::Flag(false));
        world
            .desk
            .describe(NOTES, app.with("AXFocusedWindow", Attribute::Element(window)));
        world.writes_in(&field);
        let opens = after.map(|after| {
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(after));
                drop(says(field, true));
            })
        });
        let done = world.act(text("Ada"), &behind);
        let typed = if answer.is_ok() { letters("Ada") } else { vec![] };
        assert_eq!((done.map(drop), world.typed()), (answer, typed), "{after:?}");
        opens.into_iter().for_each(|opens| opens.join().unwrap());
    }
}

/// A dialog of the page did not give the keys away, and its search got the message.
#[test]
fn a_text_for_a_box_that_a_line_names_goes_to_no_other() {
    let said = "Hi Ada";
    let named = || of_chrome(message_box().taking(&["AXFocused"])).of(NOTES);
    let search = of_chrome(of_a_page("AXTextField").holding("")).of(NOTES);
    let part = of_chrome(message_box()).of(NOTES);
    for (named, beside, keys, answer) in [
        (named(), vec![search.clone()], search, Err("not_in_background")),
        (named().around(std::slice::from_ref(&part)), vec![], part, Ok(())),
    ] {
        let mut world = world();
        let page = of_chrome(FakeElement::new("AXWebArea")).of(NOTES);
        let page = page.around(&[vec![named.clone()], beside].concat());
        let app = FakeElement::new("AXApplication").of(NOTES).around(&[page]);
        world.writes_in(&keys);
        world
            .desk
            .describe(NOTES, app.with("AXFocusedUIElement", Attribute::Element(keys)));
        let line = using(use_of(&named, Deed::Type(said.into())));
        let done = code(world.run(line, &only_notes(Mode::Background)));
        let wanted = if answer.is_ok() { letters(said) } else { vec![] };
        assert_eq!((done.map(drop), world.typed()), (answer, wanted));
    }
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
    let document = Attribute::Text("Document content".into());
    for (element, between, what) in [
        (message_box(), SHIFT_RETURN.to_vec(), "a message"),
        (
            of_class(message_box(), "composer rich"),
            SHIFT_RETURN.to_vec(),
            "of no known kind",
        ),
        (
            message_box().with("AXDescription", document),
            enter.to_vec(),
            "a document",
        ),
        (of_a_page("AXTextField"), letters(" "), "one line"),
    ] {
        let mut world = world();
        let field = world.show_with_keys(of_chrome(element));
        world.writes_in(&field);
        for breaks in ["\n", "\r\n", "\r", "\u{2028}"] {
            for (first, second) in [("One", "two"), ("", "Hi")] {
                let said = format!("{first}{breaks}{second}");
                world.act(text(&said), &only_notes(Mode::Background)).unwrap();
                let wanted = [letters(first), between.clone(), letters(second)].concat();
                assert_eq!(world.typed(), wanted, "{what}, {said:?}");
            }
        }
    }
}

/// In a chat of VS Code Return sent the first line, and in a terminal two commands were one.
#[test]
fn a_new_line_that_may_send_or_run_something_is_for_the_model_to_press() {
    let sized = |w, h| message_box().placed(Rect::new(140.0, 140.0, w, h));
    for (element, what) in [
        (
            of_class(message_box(), "cm-content cm-lineWrapping"),
            "a cell of a notebook",
        ),
        (of_class(message_box(), "native-edit-context"), "a chat or a file"),
        (
            of_class(of_a_page("AXTextField"), "xterm-helper-textarea"),
            "a terminal",
        ),
        (sized(0.0, 0.0), "an older editor"),
        (sized(1.0, 18.0), "another"),
    ] {
        let mut world = world();
        world.show_with_keys(of_chrome(element));
        let behind = only_notes(Mode::Background);
        let refused = world.act(text("npm install\nnpm test"), &behind);
        assert_eq!(
            (refused.map(drop), world.typed()),
            (Err("not_in_background"), vec![]),
            "{what}"
        );
        let done = world.act(text("npm install"), &behind);
        assert_eq!(
            (done.map(drop), world.typed()),
            (Ok(()), letters("npm install")),
            "{what}"
        );
    }
}

/// Every letter would be a shortcut of the page there, and the blank press the button.
#[test]
fn a_page_of_chrome_without_a_field_for_it_gets_no_letter() {
    let refused = Err("not_in_background");
    let itself = |element: Arc<FakeElement>| {
        let me = Attribute::Element(element.clone());
        element.with("AXEditableAncestor", me)
    };
    let in_an_editor = of_a_page("AXButton").with("AXEditableAncestor", Attribute::Element(message_box()));
    for (element, answer, what) in [
        (of_a_page("AXButton"), refused, "a button"),
        (in_an_editor, refused, "a button in an editor"),
        (of_a_page("AXPopUpButton"), refused, "a button with a menu"),
        (of_a_page("AXGroup"), refused, "a page to read"),
        (itself(of_a_page("AXGroup")), Ok(()), "a page to write in"),
        (of_a_page("AXPopUpButton").taking(&["AXValue"]), Ok(()), "a list"),
        (of_a_page("AXIncrementor"), Ok(()), "a day"),
    ] {
        let mut world = world();
        world.show_with_keys(of_chrome(element.titled("Send")));
        let done = world.act(text("Yes, send it"), &only_notes(Mode::Background));
        let wanted = if answer.is_ok() {
            letters("Yes, send it")
        } else {
            vec![]
        };
        assert_eq!((done.map(drop), world.typed()), (answer, wanted), "{what}");
    }
}

/// Somebody writes a mail in one window of their browser, while Dardo works in another one behind it. The browser has one
/// place for the keys, and that is theirs.
#[test]
fn nothing_goes_into_the_window_of_the_browser_that_the_user_writes_in() {
    let mut world = world();
    let box_in = |window: &str| {
        let window = FakeElement::new("AXWindow").of(NOTES).titled(window);
        let field = of_chrome(message_box()).taking(&["AXFocused"]);
        field.with("AXWindow", Attribute::Element(window))
    };
    let theirs = box_in("Nora's letter").of(NOTES).holding("Dear Nora");
    let [field, app] = world.show_in_page(box_in("Ada's trips"));
    let _ = app.with("AXFocusedUIElement", Attribute::Element(theirs));
    let behind = only_notes(Mode::Background);
    for first in [Some(click(INSIDE)), None] {
        if let Some(first) = first.clone() {
            world.act(first, &behind).unwrap();
        }
        let done = world.act(text("Hi Ada"), &behind);
        assert_eq!(
            (done.map(drop), world.typed()),
            (Err("not_in_background"), vec![]),
            "{first:?}"
        );
    }
    let named = using(use_of(&field, Deed::Type("Hi Ada".into())));
    let done = code(world.run(named, &behind));
    assert_eq!((done.map(drop), world.typed()), (Err("not_in_background"), vec![]));
}

#[test]
fn a_box_has_the_keys_a_moment_after_the_click() {
    let mut world = world();
    let [field, app] = world.show_in_page(of_chrome(message_box()));
    world.writes_in(&field);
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
    let without_classes = FakeElement::new("AXTextArea").holding("");
    for (element, wanted, what) in [
        (of_chrome(message_box()), &apart, "a message"),
        (message_box(), &apart, "in any browser"),
        (without_classes, &pieces(&said), "in one that tells no classes"),
        (of_class(message_box(), "inputarea"), &pieces(&said), "code"),
        (of_a_page("AXTextField"), &pieces(&said), "one line"),
    ] {
        let mut world = world();
        world.show_with_keys(element);
        world.act(text(&said), &only_notes(Mode::Drive)).unwrap();
        assert_eq!(&world.typed(), wanted, "{what}");
        // One line is typed as in any field.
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

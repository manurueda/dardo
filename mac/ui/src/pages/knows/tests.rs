use std::sync::Arc;

use dardo_app::Wish;
use dardo_kernel::config::SpokenShortcut;
use dardo_language::Written;
use dardo_text::tongue::Tongue;

use super::*;
use crate::page::Mark;
use crate::testing::samples;

const NAME: &str = "Name";
const TEXT: &str = "Who it is, or what it is";
const ALSO: &str = "Other names";
const SAVE: &str = "Save";
const DELETE: &str = "Delete";

/// The page after each thing that they do.
struct Seen {
    view: View,
    own: Own,
    /// What the app heard of whether something is written and not kept.
    told_of_draft: Vec<bool>,
}

fn knowing() -> View {
    let view = samples::with_cards(
        &[
            ["Marta", "Martita, my partner", "", "By WhatsApp"],
            ["The shop", "", "~/work/shop", "The website"],
            ["Payroll", "", "drive.example/pay", ""],
            ["The move", "", "", "The lorries"],
        ],
        1,
    );
    samples::with(view, |settings| {
        settings.words = vec!["Siobhan".into(), "Kubernetes".into()];
        settings.shortcuts = vec![order("agenda", "open Calendar")];
    })
}

fn order(says: &str, means: &str) -> SpokenShortcut {
    SpokenShortcut {
        says: says.into(),
        means: means.into(),
    }
}

impl Seen {
    fn with(view: View) -> Seen {
        Seen {
            view,
            own: samples::own(),
            told_of_draft: vec![],
        }
    }

    fn new() -> Seen {
        Seen::with(knowing())
    }

    fn at(which: Which) -> Seen {
        let mut seen = Seen::new();
        seen.own.knows.look_at(Some(which));
        seen
    }

    fn marta() -> Seen {
        Seen::at(Which::Card("Marta".into()))
    }

    fn cards(&self) -> Cards {
        match body(&self.view, &self.own) {
            Body::Cards(cards) => cards,
            _ => panic!("the page has cards"),
        }
    }

    fn names(&self) -> Vec<String> {
        self.cards().tiles.into_iter().map(|tile| tile.name).collect()
    }

    fn under(&self, name: &str) -> String {
        let tile = self.cards().tiles.into_iter().find(|tile| tile.name == name);
        match tile.expect("there is one").under {
            Under::About(words) | Under::Said(words) | Under::Seen(words, _) => words,
        }
    }

    fn card(&self) -> Page {
        self.cards().open.expect("one is open").1
    }

    fn opens(&mut self, name: &str) {
        let cards = self.cards();
        let place = cards
            .tiles
            .iter()
            .position(|tile| tile.name == name)
            .expect("there is one");
        cards.press.run(place, &mut self.own);
    }

    /// And the app does what they want.
    fn does(&mut self, what: impl FnOnce(&Page, &mut Own)) {
        what(&self.card(), &mut self.own);
        self.is_done();
    }

    fn is_done(&mut self) {
        for wish in self.own.wishes() {
            match wish {
                Wish::Change(change) => change(Arc::make_mut(&mut self.view.settings)),
                Wish::Know(change) => change(&mut Arc::make_mut(&mut self.view.known).book),
                Wish::Writes(on) => self.told_of_draft.push(on),
                _ => panic!("nothing else is to be wanted there"),
            }
        }
        self.own.knows.hear(&self.view);
    }

    fn writes(&mut self, part: &str, text: &str) {
        self.does(|card, own| card.write(part, text, own));
    }

    fn enters(&mut self, part: &str, text: &str) {
        self.writes(part, text);
        self.does(|card, own| card.enter(part, own));
    }

    fn presses(&mut self, button: &str) {
        self.does(|card, own| card.press(button, own));
    }

    fn wrong(&self) -> Option<String> {
        let page = self.card();
        let wrong = page.0.iter().find(|row| row.mark == Some(Mark::Failed));
        wrong.map(|row| row.words.clone())
    }

    fn told(&self) -> Vec<String> {
        self.view.known.book.cards.iter().map(Card::told).collect()
    }

    fn open(&self) -> Option<&Which> {
        self.own.knows.open.as_ref()
    }

    /// Whether Esc did anything there.
    fn escapes(&mut self) -> bool {
        let leave = leave(&self.own);
        if let Some(leave) = &leave {
            leave.run((), &mut self.own);
        }
        leave.is_some()
    }
}

#[test]
fn all_of_it_lies_on_tiles_the_newest_first() {
    let seen = Seen::new();
    let names = [
        "About me",
        "My words",
        "Marta",
        "The shop",
        "Payroll",
        "“Agenda”",
        "The move",
    ];
    assert_eq!(seen.names(), names);
    assert_eq!(seen.cards().late, Some((6, "Not used for three months")));
    let under = names.map(|name| seen.under(name));
    let says = [
        "How you like things done",
        "Siobhan, Kubernetes",
        "By WhatsApp",
        "The website",
        "drive.example/pay",
        "Open Calendar",
        "The lorries",
    ];
    assert_eq!(under, says);
    let signs = seen.cards().tiles.into_iter().map(|tile| tile.front);
    let signs: Vec<Front> = signs.collect();
    let letter = |letter: &str| Front::Letter(letter.into());
    let [me, words, folder, page, order] =
        [Sign::Me, Sign::Size, Sign::Folder, Sign::Globe, Sign::Shortcuts].map(Front::Sign);
    assert_eq!(signs, [me, words, letter("M"), folder, page, order, letter("T")]);
}

#[test]
fn an_order_of_theirs_stands_where_they_said_it_last() {
    let mut seen = Seen::new();
    let said = samples::order("Agenda", samples::NOW - 30.0, dardo_protocol::brain::End::Done);
    seen.view.orders = Arc::new(vec![said]);
    assert_eq!(seen.names()[2..4], ["“Agenda”", "Marta"]);
    seen.opens("“Agenda”");
    assert_eq!(seen.card().words(), ["Used today at 15:03"]);
}

#[test]
fn a_card_says_when_they_named_it_last() {
    let mut seen = Seen::new();
    for (name, used) in [
        ("Marta", "Used today at 15:03"),
        ("The shop", "Used today at 10:00"),
        ("The move", "Not used since September 10"),
    ] {
        seen.opens(name);
        assert!(seen.card().words().contains(&used), "{:?}", seen.card().words());
    }
    // It was kept, and nobody has named it since.
    let known = Arc::make_mut(&mut seen.view.known);
    known.last.get_mut("Marta").expect("it is there").used = None;
    seen.opens("Marta");
    assert_eq!(seen.card().words(), [ALSO]);
}

#[test]
fn nothing_is_kept_before_they_say_so() {
    let mut seen = Seen::marta();
    let before = seen.told();
    seen.writes(TEXT, "By mail");
    seen.opens("The shop");
    assert!(!seen.cards().is_written, "it is of another one");
    seen.opens("Marta");
    assert!(seen.cards().is_written, "what they wrote is still there");
    assert_eq!(seen.told(), before);
    seen.presses("Cancel");
    assert!(!seen.cards().is_written);
    assert_eq!((seen.told(), seen.open().is_some()), (before, true));
}

#[test]
fn return_keeps_it_and_so_does_the_button() {
    let mut seen = Seen::marta();
    seen.enters(TEXT, "By mail\nNot on Fridays");
    assert_eq!(
        seen.told()[0],
        "Marta (also: Martita, my partner): By mail Not on Fridays"
    );
    assert!(!seen.cards().is_written);
    seen.writes(NAME, "Marta Ruiz");
    seen.writes(ALSO, "Marta, Martita");
    seen.presses(SAVE);
    assert_eq!(
        seen.told()[0],
        "Marta Ruiz (also: Marta, Martita): By mail Not on Fridays"
    );
    assert_eq!(
        seen.open(),
        Some(&Which::Card("Marta Ruiz".into())),
        "it is the one they see"
    );
}

#[test]
fn what_nobody_changed_is_not_kept_again() {
    let mut seen = Seen::marta();
    seen.writes(TEXT, "By mail");
    seen.writes(TEXT, "By WhatsApp");
    let card = seen.card();
    card.press(SAVE, &mut seen.own);
    assert!(seen.own.wishes().is_empty());
    assert!(!seen.cards().is_written);
}

/// It stands nowhere else until then, and a newer version would begin without it.
#[test]
fn the_app_hears_of_what_they_have_not_kept_yet() {
    let mut seen = Seen::marta();
    seen.is_done();
    assert!(seen.told_of_draft.is_empty());
    seen.writes(TEXT, "By mail");
    seen.writes(TEXT, "By mail, and never on Fridays");
    assert_eq!(seen.told_of_draft, [true], "once");
    seen.own.knows.look_at(None);
    seen.is_done();
    seen.opens("The shop");
    seen.writes(TEXT, "Two streets away");
    seen.presses(SAVE);
    assert_eq!(seen.told_of_draft, [true], "the first one still waits for them");
    seen.own.knows.look_at(Some(Which::Card("Marta".into())));
    seen.presses("Cancel");
    assert_eq!(seen.told_of_draft, [true, false]);
    seen.writes(TEXT, "By mail");
    seen.presses(SAVE);
    assert_eq!(seen.told_of_draft, [true, false, true, false]);
    seen.writes(TEXT, "By letter");
    seen.writes(TEXT, "By mail");
    assert_eq!(seen.told_of_draft[4..], [true, false], "it is as it was");
}

#[test]
fn what_it_was_told_while_they_wrote_stays() {
    let mut seen = Seen::marta();
    seen.writes(TEXT, "By mail");
    let known = Arc::make_mut(&mut seen.view.known);
    known.book.cards[0].text += "\nHer birthday is on 3 May";
    seen.presses(SAVE);
    let told = &seen.told()[0];
    assert!(told.contains("By mail") && told.contains("3 May"), "{told}");
}

#[test]
fn what_cannot_stay_says_why_until_they_write_on() {
    let mut seen = Seen::marta();
    let before = seen.told();
    for (part, text, why) in [
        (
            TEXT,
            "Her password is cloud-7431",
            "I keep no passwords or card numbers",
        ),
        (TEXT, "4111 1111 1111 1111", "I keep no passwords or card numbers"),
        (NAME, "The shop", "There is already one called The shop"),
        (NAME, " ", "The name is missing, or what it is"),
        (NAME, &"M".repeat(400), "That is too long"),
    ] {
        seen.enters(part, text);
        assert_eq!(seen.wrong().as_deref(), Some(why), "{text}");
        seen.writes(part, "Marta or so");
        assert_eq!(seen.wrong(), None, "they write on");
        seen.enters(part, text);
        seen.presses("Leave it as it was");
        assert!(seen.wrong().is_none() && !seen.cards().is_written, "{text}");
    }
    assert_eq!(seen.told(), before);
}

#[test]
fn a_new_one_is_empty_until_they_keep_it() {
    let mut seen = Seen::at(Which::New);
    assert_eq!(seen.cards().open.map(|(at, _)| at), Some(None));
    seen.enters(NAME, "Theo");
    assert!(seen.wrong().is_some(), "nobody knows who that is");
    seen.enters(TEXT, "My accountant");
    assert_eq!(seen.told().last().unwrap(), "Theo: My accountant");
    assert_eq!(seen.open(), Some(&Which::Card("Theo".into())));
    seen.own.knows.look_at(Some(Which::New));
    assert!(!seen.cards().is_written, "the next one can come");
}

#[test]
fn a_new_one_in_quotes_or_that_opens_something_is_an_order() {
    let mut seen = Seen::at(Which::New);
    seen.writes(NAME, "“Good morning”");
    seen.enters(TEXT, "Open Gmail, Calendar and Notes");
    seen.own.knows.look_at(Some(Which::New));
    seen.writes(NAME, "mail");
    seen.enters(TEXT, "Open Gmail");
    seen.own.knows.look_at(Some(Which::New));
    seen.writes(NAME, "Nora");
    seen.enters(TEXT, "Write to her on WhatsApp");
    let orders = &seen.view.settings.shortcuts[1..];
    let means = [
        order("Good morning", "Open Gmail, Calendar and Notes"),
        order("mail", "Open Gmail"),
    ];
    assert_eq!(orders, means);
    assert_eq!(seen.told().last().unwrap(), "Nora: Write to her on WhatsApp");
}

#[test]
fn it_goes_once_they_have_said_so_twice() {
    let mut seen = Seen::marta();
    let asks = "Delete Marta?";
    seen.presses(asks);
    assert_eq!(seen.card().words().last(), Some(&asks));
    assert!(seen.escapes());
    assert_eq!(seen.told().len(), 4, "Esc is a no");
    seen.presses(asks);
    seen.presses("Cancel");
    assert_eq!(seen.told().len(), 4);
    seen.presses(asks);
    seen.presses(asks);
    assert_eq!((seen.told().len(), seen.open()), (3, None));
    seen.opens("“Agenda”");
    seen.presses("Delete “Agenda”?");
    seen.presses("Delete “Agenda”?");
    assert!(seen.view.settings.shortcuts.is_empty());
}

#[test]
fn the_first_two_are_always_there() {
    for which in [Which::Me, Which::Words, Which::New] {
        let seen = Seen::at(which);
        let card = seen.card();
        let buttons = card.0.iter().flat_map(|row| &row.controls);
        assert!(!buttons.into_iter().any(|control| control.name.starts_with(DELETE)));
    }
    let seen = Seen::with(samples::ready());
    assert_eq!(seen.names(), ["About me", "My words"]);
    let says = [
        "“Remember that Marta is my partner”",
        "Say it like this, and it is here",
    ];
    assert_eq!(seen.cards().none, Some(says.map(String::from)));
}

#[test]
fn how_they_like_things_is_a_sentence_in_each_line() {
    let mut seen = Seen::at(Which::Me);
    seen.writes("How you like things done", "I go by train\n\nShort answers");
    seen.presses(SAVE);
    assert_eq!(seen.view.known.book.sentences, ["I go by train", "Short answers"]);
    assert_eq!(seen.under("About me"), "I go by train. Short answers");
}

#[test]
fn their_words_stand_between_commas() {
    let hint = "Names and words that it hears wrong";
    let mut seen = Seen::at(Which::Words);
    seen.writes(hint, "Siobhan, Zaragoza, Siobhan");
    Arc::make_mut(&mut seen.view.settings).words.push("Ada Byron".into());
    seen.presses(SAVE);
    let words = ["Siobhan", "Zaragoza", "Ada Byron"];
    assert_eq!(seen.view.settings.words, words, "one that came meanwhile stays");
    seen.enters(hint, "Zaragoza");
    assert_eq!(seen.view.settings.words, ["Zaragoza"]);
    seen.enters(hint, "");
    assert!(seen.view.settings.words.is_empty());
}

#[test]
fn an_order_changes_in_its_place() {
    let mut seen = Seen::at(Which::Shortcut("agenda".into()));
    seen.enters(TEXT, "Open Notes");
    seen.enters(NAME, "“Notes”");
    assert_eq!(seen.view.settings.shortcuts, [order("Notes", "Open Notes")]);
    assert_eq!(seen.open(), Some(&Which::Shortcut("Notes".into())));
    seen.own.knows.look_at(Some(Which::New));
    seen.writes(NAME, "“Notes”");
    seen.enters(TEXT, "Open Mail");
    assert_eq!(seen.wrong().unwrap(), "There is already one called Notes");
}

/// They had "clic" before it was an order. Nobody gets a new one like it.
#[test]
fn a_word_that_is_an_order_by_itself_can_be_none() {
    let taken = |says: &str| format!("“{says}” already does something else, so pick another word.");
    let mut seen = Seen::at(Which::New);
    Arc::make_mut(&mut seen.view.settings).shortcuts = vec![order("clic", "press cmd+shift+4")];
    for says in ["“Pincha”", "“Para”"] {
        seen.writes(NAME, says);
        seen.enters(TEXT, "Open Mail");
        assert_eq!(seen.wrong().unwrap(), taken(says.trim_matches(['“', '”'])));
    }
    seen.opens("“Clic”");
    seen.enters(TEXT, "Open Notes");
    assert_eq!(seen.wrong(), None);
    assert_eq!(seen.view.settings.shortcuts, [order("Clic", "Open Notes")]);
}

#[test]
fn an_order_in_a_language_that_they_do_not_speak_can_be_one() {
    let mut seen = Seen::at(Which::New);
    seen.view.tongue = Tongue::chosen("de", &[]);
    seen.writes(NAME, "“Lauter”");
    seen.enters(TEXT, "Open Gmail");
    assert!(seen.wrong().is_some());
    seen.view.tongue = Tongue::SPANISH;
    seen.does(|card, own| card.enter(TEXT, own));
    assert_eq!(seen.view.settings.shortcuts[1], order("Lauter", "Open Gmail"));
}

#[test]
fn they_find_one_by_anything_that_stands_on_it() {
    let mut seen = Seen::new();
    for (what, found) in [
        ("whatsapp", "Marta"),
        ("PARTNER", "Marta"),
        ("work/shop", "The shop"),
        ("calendar", "“Agenda”"),
        ("Siobhán", "My words"),
    ] {
        seen.own.knows.search = what.into();
        assert_eq!(seen.names(), [found], "{what}");
    }
    seen.own.knows.search = "Lola".into();
    let nothing = ["I know nothing about “Lola”".into(), String::new()];
    assert_eq!((seen.names().len(), seen.cards().none), (0, Some(nothing)));
}

/// "What do you know about Marta?"
#[test]
fn what_they_ask_about_opens_by_its_name() {
    let mut seen = Seen::new();
    for (name, open) in [
        ("Marta", Which::Card("Marta".into())),
        ("martita", Which::Card("Marta".into())),
        ("the shop", Which::Card("The shop".into())),
        ("My words", Which::Words),
        ("about me", Which::Me),
        ("agenda", Which::Shortcut("agenda".into())),
    ] {
        show(Some(name), &seen.view, &mut seen.own);
        assert_eq!(seen.open(), Some(&open), "{name}");
        assert_eq!(&*seen.own.knows.search, "", "{name}");
    }
    show(Some("Theo"), &seen.view, &mut seen.own);
    assert_eq!((seen.open(), seen.names().len()), (None, 0));
    assert_eq!(seen.cards().none.unwrap()[0], "I know nothing about “Theo”");
    show(None, &seen.view, &mut seen.own);
    assert_eq!((seen.open(), seen.names().len()), (None, 7));
}

#[test]
fn esc_takes_back_one_thing_after_the_other() {
    let mut seen = Seen::new();
    seen.own.knows.search = "marta".into();
    seen.opens("Marta");
    seen.enters(TEXT, "The PIN is 4417");
    assert!(seen.wrong().is_some());
    assert!(seen.escapes());
    assert!(!seen.cards().is_written && seen.wrong().is_none());
    assert!(!seen.escapes(), "then the button before the title does it");
    back(&seen.view, &seen.own).expect("one is open");
    seen.own.knows.look_at(None);
    assert!(seen.escapes());
    assert_eq!(&*seen.own.knows.search, "");
    assert!(!seen.escapes(), "then the window closes");
    seen.own.knows.look_at(Some(Which::New));
    seen.writes(NAME, "Theo");
    assert!(seen.escapes());
    assert_eq!(seen.open(), None, "there is nothing else of it");
}

#[test]
fn whoever_wants_no_memory_has_their_words_and_orders() {
    let mut seen = Seen::new();
    Arc::make_mut(&mut seen.view.settings).memory = false;
    seen.view.known = Arc::default();
    assert_eq!(seen.names(), ["My words", "“Agenda”"]);
    assert_eq!(
        seen.cards().none.unwrap()[0],
        "My memory is off, so I keep nothing else"
    );
    assert_eq!(
        beside(&seen.view, &seen.own).len(),
        1,
        "only the field to look for something"
    );
}

/// Somebody wrote it into the file.
#[test]
fn a_secret_that_stands_there_is_for_their_eyes_alone() {
    let mut seen = Seen::marta();
    assert!(!seen.cards().is_private);
    let known = Arc::make_mut(&mut seen.view.known);
    known.book.cards[0].text = "Her password is cloud-7431".into();
    known.book.sentences = vec!["My PIN is 4417".into(), "Short answers".into()];
    assert!(seen.cards().is_private);
    assert_eq!(
        (seen.under("Marta"), seen.under("About me")),
        ("".into(), "Short answers".into())
    );
    seen.opens("About me");
    assert!(seen.cards().is_private);
}

#[test]
fn one_that_is_gone_is_not_open_any_more() {
    let mut seen = Seen::marta();
    Arc::make_mut(&mut seen.view.known).book.cards.remove(0);
    seen.is_done();
    assert_eq!(seen.open(), None);
    // Unless they write on it: then it comes back once they keep that.
    let mut seen = Seen::marta();
    seen.writes(TEXT, "By mail");
    Arc::make_mut(&mut seen.view.known).book.cards.remove(0);
    seen.is_done();
    seen.presses(SAVE);
    assert_eq!(
        seen.told().last().unwrap(),
        "Marta (also: Martita, my partner): By mail"
    );
}

#[test]
fn it_is_all_in_the_language_of_the_windows() {
    let mut seen = Seen::marta();
    seen.view.shown_in = Written::of("es");
    seen.own.clock.language = seen.view.shown_in;
    assert_eq!(seen.names()[..2], ["Sobre mí", "Mis palabras"]);
    assert_eq!(seen.card().words(), ["Otros nombres", "Usada hoy a las 15:03"]);
    seen.own.knows.asks = true;
    assert_eq!(seen.card().words(), ["Otros nombres", "¿Borrar Marta?"]);
}

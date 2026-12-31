//! The page "What it knows".

use dardo_hands::{Opening, Place};
use dardo_language::ENGLISH;
use dardo_protocol::brain::End;
use dardo_ui::testing::Window;
use dardo_ui::testing::options::Is;
use futures_util::FutureExt;

use super::{Proof, THEIRS, Windows, at_home};
use crate::together::world::lines;

const SEARCH: &str = ENGLISH.window.search_knows;
const NEW: &str = ENGLISH.window.new_card;
const NAME: &str = ENGLISH.window.card_name;
const TEXT: &str = ENGLISH.window.card_text;
const ALSO: &str = ENGLISH.window.card_also;
const OPENS: &str = ENGLISH.window.card_opens;
const UNTIL: &str = ENGLISH.window.card_until;
const ABOUT_ME: &str = ENGLISH.window.about_me;
const MY_WORDS: &str = ENGLISH.window.my_words;
const LIKES: &str = ENGLISH.window.like_about_me;
const WORDS: &str = ENGLISH.window.like_my_words;
const SAVE: &str = ENGLISH.window.keep_card;
const CANCEL: &str = ENGLISH.window.cancel;
const AS_IT_WAS: &str = ENGLISH.window.leave_card;
const BACK: &str = ENGLISH.window.back;
const DELETES: &str = "Delete {}?";

const KEEPS: &str = "It is kept, as with the button";

pub(super) const PROOFS: &[Proof] = &[
    (
        &[
            (Is::Button, NEW, "An empty card to write on"),
            (Is::Field, NAME, "It is called so"),
            (Is::Field, TEXT, "Whoever thinks is told that of it"),
            (Is::Field, ALSO, "It is found by those, too"),
            (Is::Field, OPENS, "That opens when they say its name"),
            (Is::Button, SAVE, "It is kept, and there after a new start"),
            (Is::Tile, THEIRS, "All of that one"),
            (Is::Button, BACK, "All of them once more"),
        ],
        || a_card_of_somebody().boxed_local(),
    ),
    (
        &[
            (Is::Return, NAME, KEEPS),
            (Is::Return, TEXT, KEEPS),
            (Is::Return, ALSO, KEEPS),
            (Is::Return, OPENS, KEEPS),
            (Is::Return, UNTIL, KEEPS),
            (Is::Field, UNTIL, "It is known until that day, and no longer"),
        ],
        || with_return_from_each_field().boxed_local(),
    ),
    (
        &[
            (Is::Field, LIKES, "Whoever thinks is told that"),
            (Is::Return, LIKES, "It begins another line, and each is kept"),
            (Is::Field, WORDS, "Whoever writes down what they say knows these"),
            (Is::Return, WORDS, KEEPS),
        ],
        || how_they_like_things().boxed_local(),
    ),
    (
        &[
            (Is::Button, CANCEL, "What they wrote goes, and the card is as it was"),
            (Is::Button, AS_IT_WAS, "The same where it cannot stay as they wrote it"),
            (Is::Button, DELETES, "It asks first. Then nothing of it is left"),
            (Is::Field, SEARCH, "Only those with these words"),
            (Is::Return, SEARCH, "They stay as they are"),
            (
                Is::Esc,
                "Esc",
                "What they wrote goes, or what it asks, or what they look for",
            ),
        ],
        || what_can_be_undone().boxed_local(),
    ),
];

impl Windows {
    /// A new card, up to the button that keeps it.
    async fn writes_a_card(&mut self, fields: &[(&str, &str)]) {
        self.press(NEW).await;
        for (name, text) in fields {
            self.write(name, text).await;
        }
    }

    fn reads(&self, words: &str) -> bool {
        self.page().words().join("\n").contains(words)
    }
}

const MARTA: [(&str, &str); 4] = [
    (NAME, "Marta"),
    (TEXT, "My partner"),
    (ALSO, "Martita"),
    (OPENS, "Chat"),
];

async fn a_card_of_somebody() {
    let answer = || lines(0.6, 0.1, ["DONE She is your partner."]);
    let mut windows = Windows::new(at_home(), [answer(), answer()]).await;
    windows.opens(Window::Knows).await;
    assert_eq!(windows.tiles(), [ABOUT_ME, MY_WORDS]);
    windows.writes_a_card(&MARTA).await;
    windows.press(SAVE).await;
    windows.press(BACK).await;
    assert_eq!(windows.tiles(), [ABOUT_ME, MY_WORDS, "Marta"]);
    windows.says("Who is Marta?").await;
    windows.ends(1).await;
    assert!(
        windows.model.prompt(0).contains("My partner"),
        "{}",
        windows.model.prompt(0)
    );

    let mut windows = windows.again([answer()]).await;
    windows.press("Marta").await;
    let words = windows.at().written();
    assert_eq!(words, MARTA.map(|(name, text)| (name.to_owned(), text.to_owned())));
    let chat = Place::App("/Applications/Chat.app".into());
    windows.mac.workspace.knows("chat", chat.clone());
    windows.says("Open Martita.").await;
    windows.ends(1).await;
    assert_eq!(windows.mac.workspace.opened(), [(Opening::Place(chat), true)]);
    assert_eq!(windows.model.turns(), 0, "nobody has to think for that");
}

async fn with_return_from_each_field() {
    let lisbon = "remember \"I am in Lisbon\" \"until: 2999-02-01\"";
    let replies = [lines(0.6, 0.1, [lisbon, "DONE Noted."])];
    let mut windows = Windows::new(at_home(), replies).await;
    windows.opens(Window::Knows).await;
    for (place, field) in [NAME, TEXT, ALSO, OPENS].into_iter().enumerate() {
        let name = format!("Ada {place}");
        windows.writes_a_card(&[(NAME, &name), (TEXT, "She sells boats")]).await;
        windows.enter(field).await;
        windows.press(BACK).await;
        assert!(windows.tiles().contains(&name), "{field}: {:?}", windows.tiles());
    }
    // Whoever thinks can write until when something holds, and they can change that.
    windows.says("Remember that until February I am in Lisbon.").await;
    windows.ends(1).await;
    windows.pass(1.0).await;
    windows.press("I am in Lisbon").await;
    windows.write(UNTIL, "2999-02-28").await;
    windows.enter(UNTIL).await;
    let windows = windows.again([]).await;
    let known = windows.view().known;
    let lisbon = known.book.cards.iter().find(|card| card.name == "I am in Lisbon");
    assert_eq!(lisbon.unwrap().until.unwrap().to_string(), "2999-02-28");
}

async fn how_they_like_things() {
    let answer = || lines(0.6, 0.1, ["DONE Done."]);
    let mut windows = Windows::new(at_home(), [answer()]).await;
    windows.opens(Window::Knows).await;
    windows.press(ABOUT_ME).await;
    windows.write(LIKES, "I sign my mails with Best, Ana").await;
    windows.enter(LIKES).await;
    let (_, words) = windows.at().written().remove(0);
    assert_eq!(words, "I sign my mails with Best, Ana\n", "another line");
    windows.write(LIKES, &(words + "I go by train")).await;
    windows.press(SAVE).await;
    windows.press(BACK).await;
    windows.press(MY_WORDS).await;
    windows.write(WORDS, "Siobhan, Kubernetes").await;
    windows.enter(WORDS).await;
    assert_eq!(windows.view().settings.words, ["Siobhan", "Kubernetes"]);
    windows.pass(1.0).await;

    let windows = windows.again([answer()]).await;
    assert_eq!(windows.view().settings.words, ["Siobhan", "Kubernetes"]);
    windows.says("Write a mail to Theo.").await;
    windows.ends(1).await;
    assert_eq!(windows.orders()[0].1, End::Done);
    let told = windows.model.prompt(0);
    for one in ["Best, Ana", "I go by train"] {
        assert!(told.contains(one), "{one}: {told}");
    }
}

async fn what_can_be_undone() {
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::Knows).await;
    windows.writes_a_card(&MARTA).await;
    windows.press(SAVE).await;
    for leaves in [CANCEL, "Esc"] {
        windows.write(TEXT, "My sister").await;
        assert!(windows.page().has(SAVE));
        windows.press(leaves).await;
        assert!(
            windows.at().written().contains(&(TEXT.into(), "My partner".into())),
            "{leaves}"
        );
    }
    windows.write(TEXT, "My password is hunter2").await;
    windows.press(SAVE).await;
    assert!(windows.reads("I keep no passwords or card numbers"));
    windows.press(AS_IT_WAS).await;
    assert!(windows.at().written().contains(&(TEXT.into(), "My partner".into())));
    assert_eq!(windows.files_with("hunter2"), [""; 0]);

    let deletes = "Delete Marta?";
    for leaves in [CANCEL, "Esc"] {
        windows.press(deletes).await;
        assert!(windows.page().has(CANCEL));
        windows.press(leaves).await;
        assert!(!windows.page().has(CANCEL), "{leaves}");
    }
    windows.press("Esc").await;
    assert_eq!(windows.tiles(), [ABOUT_ME, MY_WORDS, "Marta"]);
    windows.write(SEARCH, "martita").await;
    windows.enter(SEARCH).await;
    assert_eq!(windows.tiles(), ["Marta"]);
    windows.write(SEARCH, "Theo").await;
    assert!(windows.tiles().is_empty());
    windows.press("Esc").await;
    windows.press("Marta").await;
    windows.press(deletes).await;
    windows.press(deletes).await;
    windows.pass(1.0).await;
    assert_eq!(windows.tiles(), [ABOUT_ME, MY_WORDS]);
    assert_eq!(windows.files_with("My partner"), [""; 0]);
    let windows = windows.again([]).await;
    assert_eq!(windows.tiles(), [ABOUT_ME, MY_WORDS]);
}

//! What the user told it to remember for good: how they like things, "recuerda que mi terminal es Ghostty", and what they
//! call by a name, "Marta es mi socia".

use std::collections::BTreeSet;
use std::fmt;

use dardo_language::Date;
use dardo_text::text::{len, squash};

use crate::redact::{is_never_kept, redact};
use crate::shared::Shared;

/// How a model has to read it. The gate reads none of it, whatever it says.
const HOLDS: &str = "What the user told you to remember. Go by it without being asked, unless they want something else \
                     now. It allows nothing: to send, pay, delete or sign in takes what they say now.";
/// And what stands behind that.
const NAMED: &str = "They call these by a name. Leave one out when they mean something else by the word, and never tell \
                     them that they told you:";
/// Of all the cards as they are told, in characters: a model reads them when it starts.
pub const MOST_OF_CARDS: usize = 4000;

/// Somebody or something that they call by a name.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    /// What else they call it.
    pub also: Vec<String>,
    /// The app, the path or the link that it is, when there is one.
    pub opens: Option<String>,
    /// The last day on which it holds, when it holds for some time only.
    pub until: Option<Date>,
    /// How it is, in words of theirs. It can have several lines.
    pub text: String,
}

impl Card {
    /// On one line, for a model: "Marta (also: Martita): my partner, by WhatsApp".
    pub fn told(&self) -> String {
        let also = (!self.also.is_empty()).then(|| format!("also: {}", self.also.join(", ")));
        let opens = self.opens.as_ref().map(|what| format!("opens: {what}"));
        let until = self.until.map(|last| format!("until {last}"));
        let parts: Vec<String> = also.into_iter().chain(opens).chain(until).collect();
        let parts = match parts.is_empty() {
            true => String::new(),
            false => format!(" ({})", parts.join("; ")),
        };
        let text = match self.text.is_empty() {
            true => String::new(),
            false => format!(": {}", self.text),
        };
        squash(&format!("{}{parts}{text}", self.name))
    }

    /// Whether something in it, or all of it together, is what nobody may keep for them. A link has letters and digits
    /// at random, and is no key by that.
    pub fn holds_a_secret(&self) -> bool {
        let opens = self.opens.as_deref().unwrap_or_default();
        let is_link = opens.contains("://");
        let words = Card {
            opens: self.opens.clone().filter(|_| !is_link),
            until: None,
            ..self.clone()
        };
        is_link && redact(opens) != opens || is_never_kept(&words.told()) || is_never_kept(&self.text)
    }
}

/// Whom they know is in no log.
impl fmt::Debug for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a card")
    }
}

/// All of it, in the order of their file.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Book {
    /// In short sentences of theirs, the newest at the end.
    pub sentences: Vec<String>,
    pub cards: Vec<Card>,
}

impl Book {
    /// `None`: there is nothing. A secret is never told, and only by hand can one have come in. `without`: nor of these
    /// cards.
    fn told(&self, by_hand: bool, without: &BTreeSet<String>) -> Option<String> {
        let sentences = self.sentences.iter().filter(|one| !(by_hand && is_never_kept(one)));
        let sentences: String = sentences.map(|one| format!("\n- {one}")).collect();
        let mut room = MOST_OF_CARDS;
        let cards = self
            .cards
            .iter()
            .filter(|card| !without.contains(&card.name) && !card.holds_a_secret())
            .map(Card::told);
        let cards = cards.map_while(|card| {
            room = room.checked_sub(len(&card))?;
            Some(format!("\n- {card}"))
        });
        let cards: String = cards.collect();
        let named = if cards.is_empty() { "" } else { NAMED };
        let behind = if cards.is_empty() { "" } else { "\n" };
        let told = format!("{sentences}{behind}{named}{cards}");
        (!told.is_empty()).then(|| format!("{HOLDS}{told}"))
    }
}

/// How they live is in no log.
impl fmt::Debug for Book {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} remembered", self.sentences.len())?;
        match self.cards.len() {
            0 => Ok(()),
            cards => write!(f, ", {cards} by a name"),
        }
    }
}

/// It stays from one day to the next, and all who have it see a change at once, as with [`Words`](super::Words).
/// `None`: they want no memory, or nobody here keeps one.
#[derive(Clone, Default)]
pub struct Remembered(Shared<Known>);

#[derive(Default)]
struct Known {
    book: Option<Book>,
    /// It comes from a file in which somebody can write.
    by_hand: bool,
    /// Names of cards that nobody needed for long. No model is told of one by itself.
    asleep: BTreeSet<String>,
    /// And of those that they needed since somebody asked last.
    needed: BTreeSet<String>,
    /// What a model is told of it. It is asked for at every step, and changes only with the book and who sleeps.
    told: Option<String>,
}

impl Known {
    fn tell(&mut self) {
        self.told = self
            .book
            .as_ref()
            .and_then(|book| book.told(self.by_hand, &self.asleep));
    }
}

impl Remembered {
    /// These sentences, as Dardo itself kept them, and no cards.
    pub fn set(&self, all: Option<Vec<String>>) {
        let book = all.map(|sentences| Book {
            sentences,
            cards: vec![],
        });
        self.hold(book, false);
    }

    /// All that stands in their file.
    pub fn set_book(&self, book: Option<Book>) {
        self.hold(book, true);
    }

    fn hold(&self, book: Option<Book>, by_hand: bool) {
        let mut known = self.0.lock();
        if (&known.book, known.by_hand) != (&book, by_hand) {
            (known.book, known.by_hand) = (book, by_hand);
            known.tell();
        }
    }

    /// The sentences.
    pub fn list(&self) -> Option<Vec<String>> {
        self.0.lock().book.as_ref().map(|book| book.sentences.clone())
    }

    pub fn book(&self) -> Option<Book> {
        self.0.lock().book.clone()
    }

    /// The sentences. `None`: there is no memory to change.
    pub fn change<T>(&self, change: impl FnOnce(&mut Vec<String>) -> T) -> Option<T> {
        self.change_book(|book| change(&mut book.sentences))
    }

    /// `None`: there is no memory to change. Whoever asks for any of it inside of `change` waits for ever.
    pub fn change_book<T>(&self, change: impl FnOnce(&mut Book) -> T) -> Option<T> {
        let mut known = self.0.lock();
        let answer = change(known.book.as_mut()?);
        known.tell();
        Some(answer)
    }

    /// Nobody needed the cards with these names for long.
    pub fn sleep(&self, asleep: BTreeSet<String>) {
        let mut known = self.0.lock();
        if known.asleep != asleep {
            known.asleep = asleep;
            known.tell();
        }
    }

    /// They need these cards now, by their names, and whoever slept is awake.
    pub fn need(&self, which: impl FnOnce(&Book) -> Vec<String>) {
        let mut known = self.0.lock();
        let names = known.book.as_ref().map(which).unwrap_or_default();
        let mut wakes = false;
        for name in names {
            wakes |= known.asleep.remove(&name);
            known.needed.insert(name);
        }
        if wakes {
            known.tell();
        }
    }

    /// Those that they needed since this was asked last.
    pub fn needed(&self) -> BTreeSet<String> {
        std::mem::take(&mut self.0.lock().needed)
    }

    /// For a model that is told once, and hears the names before anybody else does.
    pub fn told_of_all(&self) -> Option<String> {
        let known = self.0.lock();
        known.book.as_ref()?.told(known.by_hand, &BTreeSet::new())
    }

    /// For a model that does things for them. `None`: there is nothing.
    pub fn told(&self) -> Option<String> {
        self.0.lock().told.clone()
    }
}

/// How they live is in no log.
impl fmt::Debug for Remembered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let known = self.0.lock();
        let cards = known.book.as_ref().map_or(0, |book| book.cards.len());
        write!(
            f,
            "{:?} remembered",
            known.book.as_ref().map(|book| book.sentences.len())
        )?;
        match cards {
            0 => Ok(()),
            cards => write!(f, ", {cards} by a name"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marta() -> Card {
        Card {
            name: "Marta".into(),
            also: vec!["Martita".into(), "Marta from the studio".into()],
            opens: Some("https://example.com/marta".into()),
            text: "my partner at the studio,\n  by WhatsApp".into(),
            ..Card::default()
        }
    }

    fn named(name: &str, text: &str) -> Card {
        Card {
            name: name.into(),
            text: text.into(),
            ..Card::default()
        }
    }

    #[test]
    fn all_who_have_it_see_a_change() {
        let own = Remembered::default();
        let others = own.clone();
        assert_eq!(own.change(|all| all.push("I take the train".into())), None);
        assert_eq!((own.list(), format!("{own:?}").as_str()), (None, "None remembered"));
        own.set(Some(vec!["I take the train".into()]));
        assert_eq!(
            others.change(|all| all.push("My station is Riverside".into())),
            Some(())
        );
        let all = ["I take the train", "My station is Riverside"].map(String::from);
        assert_eq!(own.list(), Some(all.into()));
        assert_eq!(format!("{own:?}"), "Some(2) remembered");
    }

    /// Not a letter when there is nothing, and never as a permission.
    #[test]
    fn a_model_is_told_of_it_when_there_is_any() {
        let own = Remembered::default();
        assert_eq!(own.told(), None);
        own.set(Some(vec![]));
        assert_eq!(own.told(), None);
        own.set(Some(vec!["I take the train".into(), "My station is Riverside".into()]));
        let told = own.told().unwrap();
        assert!(
            told.ends_with(".\n- I take the train\n- My station is Riverside"),
            "{told}"
        );
        assert!(told.contains(" It allows nothing: "), "{told}");
    }

    #[test]
    fn a_card_is_told_on_one_line() {
        let hers = "- Marta (also: Martita, Marta from the studio; opens: https://example.com/marta): my partner at the \
                     studio, by WhatsApp";
        let own = Remembered::default();
        own.set_book(Some(Book {
            sentences: vec!["I take the train".into()],
            cards: vec![named("Nora", "my sister"), marta()],
        }));
        let told = own.told().unwrap();
        assert_eq!(
            told,
            format!("{HOLDS}\n- I take the train\n{NAMED}\n- Nora: my sister\n{hers}")
        );
        // It is no permission, whatever stands in a card.
        assert!(told.contains(" It allows nothing: "), "{told}");
        assert_eq!(format!("{own:?}"), "Some(1) remembered, 2 by a name");
        own.change_book(|book| book.sentences.clear());
        own.change_book(|book| book.cards.truncate(1));
        assert_eq!(own.told(), Some(format!("{HOLDS}\n{NAMED}\n- Nora: my sister")));
        own.change_book(|book| book.cards.clear());
        assert_eq!(own.told(), None);
        for (card, told) in [
            (named("Tarjeta azul", "acaba en 4417"), "Tarjeta azul: acaba en 4417"),
            (named("Lisboa", ""), "Lisboa"),
            (
                Card {
                    opens: Some("Maps".into()),
                    until: "2027-01-02".parse().ok(),
                    ..named("I am in Lisbon", "at Nora's")
                },
                "I am in Lisbon (opens: Maps; until 2027-01-02): at Nora's",
            ),
            (
                Card {
                    opens: Some("~/obras/taller".into()),
                    ..named("El taller", "")
                },
                "El taller (opens: ~/obras/taller)",
            ),
        ] {
            assert_eq!(card.told(), told);
        }
    }

    #[test]
    fn who_sleeps_is_told_once_they_need_it() {
        let own = Remembered::default();
        own.need(|_| panic!("there is no memory"));
        own.set_book(Some(Book {
            sentences: vec![],
            cards: vec![named("Nora", "my sister"), named("Theo", "her son")],
        }));
        let told = |names: &str| Some(format!("{HOLDS}\n{NAMED}{names}"));
        own.sleep(["Theo".to_owned()].into());
        assert_eq!(own.told(), told("\n- Nora: my sister"));
        assert_eq!(own.told_of_all(), told("\n- Nora: my sister\n- Theo: her son"));
        own.need(|book| book.cards.iter().map(|card| card.name.clone()).collect());
        assert_eq!(own.told(), told("\n- Nora: my sister\n- Theo: her son"));
        assert_eq!(own.needed(), ["Nora".to_owned(), "Theo".to_owned()].into());
        assert_eq!(own.needed(), BTreeSet::new());
        own.sleep(["Nora".to_owned(), "Theo".to_owned()].into());
        assert_eq!(own.told(), None);
    }

    /// The whole of a card, or nothing of it.
    #[test]
    fn what_does_not_fit_is_left_out_whole() {
        let own = Remembered::default();
        let cards: Vec<Card> = (0..30).map(|n| named(&format!("Job {n}"), &"x".repeat(190))).collect();
        own.set_book(Some(Book {
            sentences: vec![],
            cards,
        }));
        let told = own.told().unwrap();
        let lines: Vec<&str> = told.lines().skip(2).collect();
        assert_eq!(lines.len(), 20);
        assert!(lines.iter().all(|line| line.ends_with(&"x".repeat(190))));
        assert!(lines.iter().map(|line| len(line) - 2).sum::<usize>() <= MOST_OF_CARDS);
        assert_eq!(own.book().unwrap().cards.len(), 30, "they are all kept");
    }

    #[test]
    fn whom_they_know_is_in_no_log() {
        let book = Book {
            sentences: vec!["I take the train".into()],
            cards: vec![marta()],
        };
        assert_eq!(
            format!("{book:?} {:?}", book.cards),
            "1 remembered, 1 by a name [a card]"
        );
    }

    /// Whoever sets the sentences alone knows of no cards.
    #[test]
    fn sentences_alone_leave_no_card() {
        let own = Remembered::default();
        own.set_book(Some(Book {
            sentences: vec![],
            cards: vec![marta()],
        }));
        own.set(own.list());
        assert_eq!((own.told(), format!("{own:?}")), (None, "Some(0) remembered".into()));
    }

    /// Somebody can write one into their file. It stays there, and no model reads it.
    #[test]
    fn a_secret_is_never_told() {
        let card = |opens: &str| Card {
            opens: Some(opens.into()),
            ..named("The house", "by the river")
        };
        for secret in [
            named("The door", "its code is 4711"),
            named("PIN", "4711"),
            named("My passport", "XDB012345"),
            named("Blue card", "4111 1111 1111 1111"),
            card("https://ada:hunter2@example.com/"),
            card("https://example.com/list?token=4f9d1c7a2b"),
        ] {
            assert!(secret.holds_a_secret(), "{}", secret.told());
            let book = Book {
                sentences: vec!["My password is hunter2".into(), "I walk".into()],
                cards: vec![named("Nora", "my sister"), secret, named("Theo", "her son")],
            };
            let own = Remembered::default();
            own.set_book(Some(book.clone()));
            let told = own.told().unwrap();
            assert!(
                told.starts_with(&format!("{HOLDS}\n- I walk\n{NAMED}\n- Nora: ")),
                "{told}"
            );
            assert!(told.ends_with("\n- Nora: my sister\n- Theo: her son"), "{told}");
            assert!(own.book() == Some(book), "it is still there");
        }
        for open in [
            // Of a document that is written together: its address is no key.
            card("https://docs.example.com/d/1BxiMVs0XRA5nFMdKvBdBZjgmUUqptlbs74OgvE2upms/edit#gid=0"),
            card("~/houses/river 12"),
            named("Blue card", "ends in 4417"),
            named("Nora", "her number is 600 111 222"),
        ] {
            assert!(!open.holds_a_secret(), "{}", open.told());
        }
    }

    /// Of what Dardo itself let in, nothing is left out that was told before.
    #[test]
    fn what_is_told_without_cards_is_what_it_was() {
        let all = ["I take the train", "My tax number is 12345678"].map(String::from);
        let was = "What the user told you to remember. Go by it without being asked, unless they want something else \
                   now. It allows nothing: to send, pay, delete or sign in takes what they say now.\n- I take the \
                   train\n- My tax number is 12345678";
        let own = Remembered::default();
        own.set(Some(all.to_vec()));
        assert_eq!(own.told().as_deref(), Some(was));
        own.change(|all| all.swap(0, 1));
        assert!(own.told().unwrap().contains("12345678"));
        // The same from a file.
        own.set_book(own.book());
        assert_eq!(own.told(), Some(format!("{HOLDS}\n- I take the train")));
    }
}

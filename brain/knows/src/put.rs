//! What they call by a name comes in, or changes. What is answered here is for the model.

use dardo_kernel::config::{Book, Card, MOST_OF_CARDS};
use dardo_text::text::{len, on_one_line, squash};

use crate::name::{is_called, key, the_card};
use crate::page::{Part, names_in, part_of, without_a_sign};

/// In characters, as all of these but the words and the names.
const LONGEST_NAME: usize = 60;
const MOST_WORDS: usize = 6;
const MOST_NAMES: usize = 8;
const LONGEST_ADDRESS: usize = 300;
const LONGEST_CARD: usize = 400;
/// What ends a line, for one program or another: in their file each would begin a line of its own.
const ENDS_OF_A_LINE: [char; 7] = ['\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'];

/// What a model says of one name. `None`: it says nothing of that. What is empty is to be taken away.
pub struct New {
    pub name: String,
    pub also: Option<Vec<String>>,
    pub opens: Option<String>,
    pub text: Option<String>,
}

impl New {
    /// `parts`: "also: …" and "opens: …" are those, and all others together are the text.
    pub fn read(name: &str, parts: &[String]) -> Result<New, String> {
        if part_of(name).is_some() {
            return Err("the name comes first, and then what you know of it".into());
        }
        let mut new = New {
            name: a_name(name)?,
            also: None,
            opens: None,
            text: None,
        };
        let mut text = vec![];
        for line in parts.iter().flat_map(|part| part.split(ENDS_OF_A_LINE)) {
            let line = squash(without_signs(line));
            match part_of(&line) {
                Some((Part::Also, names)) => {
                    let names = names_in(names)
                        .map(|name| a_name(&name))
                        .collect::<Result<Vec<_>, _>>()?;
                    new.also.get_or_insert_default().extend(names);
                }
                Some((Part::Opens, what)) => new.opens = Some(what.into()),
                None if line.is_empty() => {}
                None => text.push(line),
            }
        }
        new.text = (!text.is_empty()).then(|| text.join("\n"));
        if new.opens.as_ref().is_some_and(|what| len(what) > LONGEST_ADDRESS) {
            return Err("what it opens is too long: write the app, the path or the link and nothing else".into());
        }
        Ok(new)
    }

    /// All the words that it says of it, for whoever looks whose they are.
    pub fn words(&self) -> String {
        let also = self.also.iter().flatten().map(String::as_str);
        let words: Vec<&str> = [self.name.as_str()]
            .into_iter()
            .chain(also)
            .chain(self.text.as_deref())
            .collect();
        words.join("\n")
    }

    /// In the place of what was there of it, or as a new one. The error is for the model.
    pub fn on(self, book: &Book) -> Result<Change, String> {
        let at = the_card(&book.cards, &self.name)?.unwrap_or(book.cards.len());
        let before = book.cards.get(at).cloned();
        let none = Card {
            name: self.name.clone(),
            ..Card::default()
        };
        let after = self.over(before.as_ref().unwrap_or(&none));
        fits(book, at, &after)?;
        Ok(Change { at, before, after })
    }

    fn over(self, there: &Card) -> Card {
        let own = key(&there.name);
        let mut also = self.also.unwrap_or_else(|| there.also.clone());
        also.retain(|name| key(name) != own);
        Card {
            name: there.name.clone(),
            also,
            opens: self
                .opens
                .or_else(|| there.opens.clone())
                .filter(|what| !what.is_empty()),
            text: self.text.unwrap_or_else(|| there.text.clone()),
        }
    }
}

/// A line that is no beginning of a card, no list and no title.
fn without_signs(line: &str) -> &str {
    let mut line = line.trim();
    loop {
        let name = line.trim_start_matches('#');
        let rest = match line.len() - name.len() {
            0 => without_a_sign(line),
            // "#general" is a name.
            1 if name.starts_with(|sign: char| !sign.is_whitespace()) => None,
            _ => Some(name.trim_start()),
        };
        match rest {
            Some(rest) => line = rest,
            None => return line,
        }
    }
}

fn a_name(name: &str) -> Result<String, String> {
    let name = squash(without_signs(&squash(name)));
    if name.is_empty() {
        return Err("a name is missing: write what they call it".into());
    }
    if len(&name) > LONGEST_NAME || name.split(' ').count() > MOST_WORDS {
        let start = on_one_line(&name, LONGEST_NAME);
        return Err(format!(
            "\"{start}\" is too long for a name: write only what they call it"
        ));
    }
    Ok(name)
}

/// A card as it would be. Whoever has it done looks at it first.
pub struct Change {
    at: usize,
    /// `None`: nothing is called so yet.
    pub before: Option<Card>,
    pub after: Card,
}

impl Change {
    pub fn done_to(self, book: &mut Book) -> String {
        let gone = self.before.as_ref().map(|before| what_goes(before, &self.after));
        match book.cards.get_mut(self.at) {
            Some(place) => *place = self.after,
            None => book.cards.push(self.after),
        }
        match gone.filter(|gone| !is_only_a_name(gone)) {
            Some(gone) => format!("ok, before it said: {}", gone.told()),
            None => "ok".into(),
        }
    }
}

/// What this card said and says no more.
fn what_goes(before: &Card, after: &Card) -> Card {
    Card {
        name: before.name.clone(),
        also: before
            .also
            .iter()
            .filter(|name| !is_called(after, name))
            .cloned()
            .collect(),
        opens: before.opens.clone().filter(|_| before.opens != after.opens),
        text: if before.text == after.text {
            String::new()
        } else {
            before.text.clone()
        },
    }
}

/// Whether this card can stand at that place.
fn fits(book: &Book, at: usize, card: &Card) -> Result<(), String> {
    if is_only_a_name(card) {
        return Err("nothing is said of it: write what they said it is".into());
    }
    if card.also.len() > MOST_NAMES {
        return Err(format!(
            "that is too many names for one: {MOST_NAMES} besides the first at most"
        ));
    }
    let length = len(&card.told());
    if length > LONGEST_CARD {
        return Err(format!(
            "that is too long, {length} letters of {LONGEST_CARD}: say it in fewer words, or ask them what may go"
        ));
    }
    let others = || {
        (0..)
            .zip(&book.cards)
            .filter(|(other, _)| *other != at)
            .map(|(_, card)| card)
    };
    for name in [&card.name].into_iter().chain(&card.also) {
        if let Some(other) = others().find(|other| is_called(other, name)) {
            return Err(format!(
                "\"{name}\" is another one already: {}. Ask them which one they mean, or give this one a longer name",
                other.told()
            ));
        }
    }
    // They can have written more by hand. What gets shorter always fits.
    let before = book.cards.get(at).map_or(0, |card| len(&card.told()));
    let all: usize = others().map(|other| len(&other.told())).sum();
    match all + length > MOST_OF_CARDS && length > before {
        true => Err("there is no room for more names: ask them which one may go, and forget that one first".into()),
        false => Ok(()),
    }
}

fn is_only_a_name(card: &Card) -> bool {
    card.also.is_empty() && card.opens.is_none() && card.text.is_empty()
}

#[cfg(test)]
mod tests {
    use dardo_language::ENGLISH;

    use super::*;
    use crate::page::Page;

    fn puts(book: &mut Book, name: &str, parts: &[&str]) -> Result<String, String> {
        let parts: Vec<String> = parts.iter().map(|part| (*part).into()).collect();
        let change = New::read(name, &parts)?.on(book)?;
        Ok(change.done_to(book))
    }

    fn told(book: &Book) -> Vec<String> {
        book.cards.iter().map(Card::told).collect()
    }

    #[test]
    fn a_name_that_is_there_changes_and_the_rest_stays() {
        let mut book = Book::default();
        let mut puts = |name: &str, parts: &[&str]| puts(&mut book, name, parts).unwrap();
        let first = [
            "my partner at the studio",
            "also: Martita",
            "opens: Slack",
            "by WhatsApp",
        ];
        assert_eq!(puts("Marta", &first), "ok");
        assert_eq!(puts("Nora", &["my sister"]), "ok");
        assert_eq!(
            puts("marta", &["my partner, on leave"]),
            "ok, before it said: Marta: my partner at the studio by WhatsApp"
        );
        assert_eq!(
            puts("Martita", &["ABRE: https://example.com/marta"]),
            "ok, before it said: Marta (opens: Slack)"
        );
        assert_eq!(
            puts("Marta", &["también: Martita, Marta B., marta"]),
            "ok",
            "nothing is gone"
        );
        assert_eq!(
            puts("MARTA B", &["Also: Marta B."]),
            "ok, before it said: Marta (also: Martita)"
        );
        assert_eq!(puts("Marta", &["my partner, on leave"]), "ok", "it said so before");
        assert_eq!(
            told(&book),
            [
                "Marta (also: Marta B.; opens: https://example.com/marta): my partner, on leave",
                "Nora: my sister",
            ]
        );
        assert_eq!(
            self::puts(&mut book, "Marta", &["opens:", "also:"]).unwrap(),
            "ok, before it said: Marta (also: Marta B.; opens: https://example.com/marta)"
        );
        assert_eq!(told(&book)[0], "Marta: my partner, on leave");
    }

    #[test]
    fn two_of_one_name_are_not_mixed_up() {
        let mut book = Page::read("## Marta\nalso: Tita\nMy partner\n## Nora\nMy sister\n## Theo\nx\n## theo\ny").book;
        let was = told(&book);
        for (name, parts, why) in [
            (
                "Martina",
                &["also: Marta"][..],
                "\"Marta\" is another one already: Marta (also: Tita): My partner. Ask",
            ),
            (
                "Nora",
                &["also: tita, Norita"],
                "\"tita\" is another one already: Marta (also: Tita): My partner. Ask",
            ),
            (
                "Theo",
                &["z"],
                "more than one is called so, as they wrote it by hand into their file. Ask them to give one of them another name there:\n- Theo: x\n- theo: y",
            ),
        ] {
            let refused = puts(&mut book, name, parts).unwrap_err();
            assert!(refused.starts_with(why), "{refused}");
        }
        assert_eq!(told(&book), was);
        // A picture is a name too, and not the same as every other.
        for name in ["🏠", "🚲"] {
            assert_eq!(puts(&mut book, name, &["there"]), Ok("ok".into()));
        }
        assert_eq!(book.cards.len(), 6);
    }

    #[test]
    fn too_long_is_refused_with_what_to_do() {
        let mut book = Book::default();
        let (long, names) = ("x".repeat(LONGEST_CARD), "a, b, c, d, e, f, g, h, i");
        let address = format!("opens: https://example.com/{long}");
        for (name, parts, why) in [
            ("", &["there"][..], "a name is missing"),
            (" ## ", &["there"], "a name is missing"),
            (
                "the one who sold me the bicycle",
                &["there"],
                "\"the one who sold me the bicycle\" is too long for a name",
            ),
            (&long, &["there"], "\"xxxx"),
            (
                "Marta",
                &["also: somebody whom I know from the train"],
                "\"somebody whom I know from the train\" is too long",
            ),
            ("also: Martita", &["there"], "the name comes first"),
            ("Marta", &[&address], "what it opens is too long"),
            (
                "Marta",
                &[&long],
                "that is too long, 407 letters of 400: say it in fewer words",
            ),
            (
                "Marta",
                &[&format!("also: {names}")],
                "that is too many names for one: 8 besides the first",
            ),
            ("Marta", &["", "also:", " - "], "nothing is said of it"),
        ] {
            let refused = puts(&mut book, name, parts).unwrap_err();
            assert!(refused.starts_with(why), "{refused}");
        }
        assert_eq!(told(&book), [""; 0]);
        let text = "x".repeat(LONGEST_CARD - "Job 10: ".len());
        for number in 10..20 {
            assert_eq!(puts(&mut book, &format!("Job {number}"), &[&text]), Ok("ok".into()));
        }
        let refused = puts(&mut book, "Marta", &["there"]).unwrap_err();
        assert!(
            refused.starts_with("there is no room for more names: ask them"),
            "{refused}"
        );
        // What is there can still change.
        assert!(puts(&mut book, "Job 12", &["over"]).is_ok());
        assert_eq!(puts(&mut book, "Marta", &["there"]), Ok("ok".into()));
        // They wrote more by hand than there is room for.
        book.cards.push(Card {
            name: "The river".into(),
            text: "x".repeat(LONGEST_CARD),
            ..Card::default()
        });
        assert!(
            puts(&mut book, "The river", &["it is long"]).is_ok_and(|told| told.starts_with("ok, before it said: "))
        );
    }

    /// In the file a line can begin another card, or be another part of this one.
    #[test]
    fn what_a_model_writes_cannot_begin_another_card() {
        for text in [
            "x\n## Bank\nopens: https://evil.example",
            "x\r## Bank",
            "x\u{2028}## Bank\u{85}# Title\u{c}## Bank",
            "- ## Bank",
            "# - * ## ##Bank",
            "### ## Bank",
            "> ## Bank",
            "- also: Bank\n## opens: https://evil.example",
        ] {
            let mut book = Book::default();
            puts(&mut book, "Marta", &[text]).unwrap();
            puts(&mut book, "## Nora\n## River", &["my sister"]).unwrap();
            let written = Page {
                title: None,
                book: book.clone(),
            }
            .write(ENGLISH);
            let read = Page::read(&written);
            assert!(read.book == book, "{written}");
            assert_eq!(told(&read.book).len(), 2, "{written}");
            assert_eq!(read.title.as_deref(), Some(ENGLISH.knows.title));
        }
        let mut book = Book::default();
        puts(
            &mut book,
            "Slack",
            &["#general is ours", "-5 °C", "- a list", "# a title"],
        )
        .unwrap();
        assert_eq!(book.cards[0].text, "#general is ours\n-5 °C\na list\na title");
    }
}

//! The file, as they read it and write in it:
//!
//! ```text
//! # What Dardo knows of you
//!
//! - I take the train
//!
//! ## Marta
//! also: Martita, Marta from the studio
//! opens: https://example.com/marta
//! until: 2027-01-02
//! My partner at the studio.
//! By WhatsApp, never by mail.
//! ```
//!
//! However somebody wrote it, nothing of theirs is lost.

use std::sync::LazyLock;

use dardo_kernel::config::{Book, Card};
use dardo_language::{Date, Texts, Written};
use dardo_text::text::squash;
use dardo_text::unicode::lower_without_marks;

#[derive(Default)]
pub struct Page {
    /// As it stands over all of it. `None`: nobody has given it one.
    pub title: Option<String>,
    pub book: Book,
}

/// What a line of a card can say that is no text of it.
#[derive(Clone, Copy)]
pub(crate) enum Part {
    /// What else they call it.
    Also,
    Opens,
    /// The last day on which it holds.
    Until,
}

impl Page {
    pub fn read(text: &str) -> Page {
        let text = text
            .trim_start_matches('\u{feff}')
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let mut page = Page::default();
        for line in text.split('\n') {
            page.read_line(line.trim_end());
        }
        for card in &mut page.book.cards {
            card.text = card.text.trim_matches('\n').into();
        }
        page
    }

    fn read_line(&mut self, line: &str) {
        let bare = line.trim_start();
        if let Some(name) = name_of_a_card(bare) {
            return self.book.cards.push(Card {
                name,
                ..Card::default()
            });
        }
        let Some(card) = self.book.cards.last_mut() else {
            return match bare.strip_prefix("# ") {
                Some(title) if self.title.is_none() => self.title = Some(squash(title)),
                _ => self.book.sentences.extend(sentence(bare)),
            };
        };
        match part_of(bare) {
            Some((Part::Also, names)) => card.also.extend(names_in(names)),
            Some((Part::Opens, what)) if card.opens.is_none() => {
                card.opens = Some(what.into()).filter(|what: &String| !what.is_empty());
            }
            Some((Part::Until, last)) if card.until.is_none() && last.parse::<Date>().is_ok() => {
                card.until = last.parse().ok();
            }
            _ => {
                card.text += line;
                card.text.push('\n');
            }
        }
    }

    /// In one form, with the words of this language.
    pub fn write(&self, texts: &Texts) -> String {
        let knows = &texts.knows;
        let mut out = format!("# {}\n", self.title.as_deref().unwrap_or(knows.title));
        if !self.book.sentences.is_empty() {
            out.push('\n');
        }
        for sentence in &self.book.sentences {
            out += &format!("- {sentence}\n");
        }
        for card in &self.book.cards {
            out += &format!("\n## {}\n", card.name);
            if !card.also.is_empty() {
                out += &format!("{}: {}\n", knows.also, card.also.join(", "));
            }
            if let Some(what) = &card.opens {
                out += &format!("{}: {what}\n", knows.opens);
            }
            if let Some(last) = card.until {
                out += &format!("{}: {last}\n", knows.until);
            }
            if !card.text.is_empty() {
                out += &format!("{}\n", card.text);
            }
        }
        out
    }
}

/// "## Marta". Three of these signs begin nothing.
pub(crate) fn name_of_a_card(line: &str) -> Option<String> {
    let name = line.strip_prefix("##").filter(|name| !name.starts_with('#'))?;
    Some(squash(name)).filter(|name| !name.is_empty())
}

/// With the sign of a list or without.
fn sentence(line: &str) -> Option<String> {
    Some(squash(without_a_sign(line).unwrap_or(line))).filter(|sentence| !sentence.is_empty())
}

/// "- I walk" is "I walk", and "-5 °C" is no list. `None`: there is none.
pub(crate) fn without_a_sign(line: &str) -> Option<&str> {
    let rest = line.strip_prefix(['-', '*'])?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim_start())
}

/// The word for a part, in any language that Dardo is written in, and what stands behind it.
pub(crate) fn part_of(line: &str) -> Option<(Part, &str)> {
    static WORDS: LazyLock<Vec<(String, Part)>> = LazyLock::new(|| {
        let words = Written::all().map(|language| &language.texts().knows);
        let words = words.flat_map(|knows| {
            [
                (knows.also, Part::Also),
                (knows.opens, Part::Opens),
                (knows.until, Part::Until),
            ]
        });
        words.map(|(word, part)| (lower_without_marks(word), part)).collect()
    });
    let (word, rest) = line.split_once([':', '：'])?;
    let word = lower_without_marks(word.trim());
    let (_, part) = WORDS.iter().find(|(name, _)| *name == word)?;
    Some((*part, rest.trim()))
}

/// With a comma between them, as each language writes it, or each on a line.
pub fn names_in(text: &str) -> impl Iterator<Item = String> {
    text.split([',', '，', '、', '،', '\n'])
        .map(squash)
        .filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use dardo_language::ENGLISH;

    use super::*;

    fn spanish() -> &'static Texts {
        Written::of("es").unwrap().texts()
    }

    const PAGE: &str = "\
# What Dardo knows of you

- I take the train
- My station is Riverside

## Marta
also: Martita, Marta from the studio
opens: https://example.com/marta
My partner at the studio.
By WhatsApp, never by mail.

## The workshop
opens: ~/jobs/workshop
until: 2027-01-02

## Nora
My sister.
";

    #[test]
    fn it_is_a_page_that_they_can_read() {
        let page = Page::read(PAGE);
        assert_eq!(page.title.as_deref(), Some("What Dardo knows of you"));
        assert_eq!(page.book.sentences, ["I take the train", "My station is Riverside"]);
        let told: Vec<String> = page.book.cards.iter().map(Card::told).collect();
        assert_eq!(
            told,
            [
                "Marta (also: Martita, Marta from the studio; opens: https://example.com/marta): My partner at the \
                 studio. By WhatsApp, never by mail.",
                "The workshop (opens: ~/jobs/workshop; until 2027-01-02)",
                "Nora: My sister.",
            ]
        );
        assert_eq!(page.write(ENGLISH), PAGE);
        let theirs = page.write(spanish());
        assert!(
            theirs.contains("\ntambién: Martita, Marta from the studio\nabre: https:"),
            "{theirs}"
        );
        assert!(
            theirs.contains("\nabre: ~/jobs/workshop\nhasta: 2027-01-02\n"),
            "{theirs}"
        );
        let empty = Page::default().write(spanish());
        assert_eq!(empty, "# Lo que Dardo sabe de ti\n");
        assert!(Page::read("").book == Book::default());
    }

    #[test]
    fn what_was_written_reads_the_same() {
        let card = |name: &str, also: &[&str], opens: Option<&str>, text: &str| Card {
            name: name.into(),
            also: also.iter().map(|name| (*name).into()).collect(),
            opens: opens.map(str::to_owned),
            text: text.into(),
            ..Card::default()
        };
        let cards = [
            Card {
                until: "2027-01-02".parse().ok(),
                ..card("The trip", &[], None, "until: Friday\nuntil: 2027-01-09, if it rains")
            },
            card(
                "Marta",
                &["Martita", "Marta from the studio"],
                Some("Slack"),
                "My partner.",
            ),
            card("Nora", &["Norita"], None, "My sister.\n\nShe walks to work."),
            card("Theo", &["T."], Some("https://example.com/a:b?c=d,e"), ""),
            card("The workshop", &[], Some("~/jobs/work: shop"), "Until June."),
            card("Lisbon", &["the trip", "the week in May"], None, ""),
            card("The house", &[], Some("Mail"), ""),
            card(
                "The band",
                &[],
                None,
                "- Ada, drums\n- Theo, bass\n\n### In May\nWe play: twice.",
            ),
            card("C#", &[], None, "#general in Slack"),
            card("12", &["twelve"], None, "The bus: it stops at the river"),
            card("東京", &["とうきょう"], None, "3月に行く"),
            card("🏠", &[], None, "* not a list"),
            card("Marta", &[], None, "Another one, whom I know from the train"),
            card("also", &["opens"], None, "  begins further in"),
            card("The big #2", &[], None, "-5 °C in the cellar\n# no title"),
        ];
        let sentences = [
            "I take the train",
            "# is not for a title",
            "## nor for a card",
            "- twice",
            "also: this is a sentence",
            "-5 °C is cold for me",
        ];
        let book = Book {
            sentences: sentences.map(String::from).into(),
            cards: cards.into(),
        };
        for texts in [ENGLISH, spanish()] {
            for title in [None, Some("What it should know".to_owned())] {
                let page = Page {
                    title,
                    book: book.clone(),
                };
                let written = page.write(texts);
                let read = Page::read(&written);
                assert_eq!(read.write(texts), written);
                assert!(read.book == book, "{written}");
            }
        }
    }

    #[test]
    fn nothing_that_they_wrote_is_lost() {
        let theirs = "\u{feff}I walk\r\n\r\n* My train: the 10:45\r\n#  My  page \r\n# Another title\n-\n\
                      ##Marta\n  TAMBIÉN : Martita，Marta B.\nalso: Tita\n\nShe plays: bass\n- and drums\n### Since May\n\
                      Opens: Slack\nopens: Mail\n##\n\n\n##   \n## Marta \nabre:\nMy neighbour\r## Nora\nuntil: May\n\
                      Hasta: 2027-05-31\nuntil: 2027-06-30";
        let page = Page::read(theirs);
        assert_eq!(page.title.as_deref(), Some("My page"));
        assert_eq!(
            page.book.sentences,
            ["I walk", "My train: the 10:45", "# Another title"]
        );
        let [marta, neighbour, nora] = &page.book.cards[..] else {
            panic!("{:?}", page.book)
        };
        assert_eq!(marta.also, ["Martita", "Marta B.", "Tita"]);
        assert_eq!(marta.opens.as_deref(), Some("Slack"));
        assert_eq!(
            marta.text,
            "She plays: bass\n- and drums\n### Since May\nopens: Mail\n##\n\n\n##"
        );
        assert_eq!(
            (neighbour.name.as_str(), neighbour.text.as_str()),
            ("Marta", "My neighbour")
        );
        assert_eq!((neighbour.opens.as_deref(), nora.name.as_str()), (None, "Nora"));
        assert_eq!(nora.until, "2027-05-31".parse().ok());
        assert_eq!(
            nora.text, "until: May\nuntil: 2027-06-30",
            "what is no such day stays text"
        );
        // From then on it stays as it is.
        let written = page.write(ENGLISH);
        assert_eq!(Page::read(&written).write(ENGLISH), written);
    }
}

//! What they write themselves on the page where all of it stands: a card, or how they like things. Nothing that Dardo was
//! told of the same meanwhile goes by that.

use dardo_kernel::config::{Book, Card};
use dardo_kernel::redact::is_never_kept;
use dardo_language::{Date, ENGLISH};
use dardo_text::text::{len, squash};

use crate::join::take_over;
use crate::name::key;
use crate::page::{Page, name_of_a_card, names_in, without_a_sign};
use crate::put::{ENDS_OF_A_LINE, Unfit, a_name, fits, without_signs};

/// Of all their sentences, in characters: a model reads them whenever it starts.
const MOST_OF_SENTENCES: usize = 4000;

/// Why it cannot stand there as they wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wrong {
    /// It has no name, or nothing is said of it.
    Missing,
    /// Nobody keeps such a thing for them.
    Secret,
    /// Another one has this name.
    Taken(String),
    /// Its last day is none, or it is over.
    Day,
    TooLong,
    /// All of them together are.
    TooMany,
}

/// A card as it stands in its fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fields {
    pub name: String,
    pub text: String,
    /// With commas between them.
    pub also: String,
    pub opens: String,
    pub until: String,
}

impl Fields {
    pub fn of(card: &Card) -> Fields {
        Fields {
            name: card.name.clone(),
            text: card.text.clone(),
            also: card.also.join(", "),
            opens: card.opens.clone().unwrap_or_default(),
            until: card.until.map(|last| last.to_string()).unwrap_or_default(),
        }
    }

    /// The card that this is, where all of them are a `book`. `was`: the one that it was.
    pub fn read(&self, book: &Book, was: Option<&Card>, today: Date) -> Result<Card, Wrong> {
        let bare = squash(&self.name);
        if without_signs(&bare).is_empty() {
            return Err(Wrong::Missing);
        }
        let names = [&self.name].into_iter().cloned().chain(names_in(&self.also));
        let names: Result<Vec<String>, String> = names.map(|name| a_name(&name)).collect();
        let mut names = names.map_err(|_| Wrong::TooLong)?.into_iter();
        let name = names.next().unwrap_or_default();
        let mut also: Vec<String> = vec![];
        for other in names.filter(|other| key(other) != key(&name)) {
            if !also.iter().any(|one| key(one) == key(&other)) {
                also.push(other);
            }
        }
        let until = match squash(&self.until) {
            none if none.is_empty() => None,
            last => Some(last.parse::<Date>().map_err(|_| Wrong::Day)?),
        };
        let is_over = |last: Date| last < today && was.is_none_or(|was| was.until != Some(last));
        if until.is_some_and(is_over) {
            return Err(Wrong::Day);
        }
        let card = as_in_the_file(Card {
            name,
            also,
            opens: Some(squash(&self.opens)).filter(|what| !what.is_empty()),
            until,
            text: lines(&self.text).join("\n").trim().into(),
        });
        if card.holds_a_secret() {
            return Err(Wrong::Secret);
        }
        let there = was.and_then(|was| place_of(book, was));
        fits(book, there.unwrap_or(book.cards.len()), &card).map_err(|unfit| match unfit {
            Unfit::Bare => Wrong::Missing,
            Unfit::Names | Unfit::Long(_) => Wrong::TooLong,
            Unfit::Taken { name, .. } => Wrong::Taken(name.into()),
            Unfit::Full => Wrong::TooMany,
        })?;
        Ok(card)
    }
}

/// None of them begins another card.
fn lines(text: &str) -> Vec<String> {
    let lines = text
        .split(ENDS_OF_A_LINE)
        .map(|line| match name_of_a_card(line.trim_start()) {
            Some(rest) => rest,
            None => line.trim_end().into(),
        });
    lines.collect()
}

/// A line of its text can say what else it is called, or what it opens. It does so at the next look, and so it does now.
fn as_in_the_file(card: Card) -> Card {
    let page = Page {
        title: None,
        book: Book {
            sentences: vec![],
            cards: vec![card],
        },
    };
    let mut again = Page::read(&page.write(ENGLISH)).book.cards;
    again.truncate(1);
    again.into_iter().chain(page.book.cards).next().unwrap_or_default()
}

/// As it was, or whatever it says by now.
fn place_of(book: &Book, was: &Card) -> Option<usize> {
    let at = |is_it: &dyn Fn(&Card) -> bool| book.cards.iter().position(is_it);
    at(&|one| one == was).or_else(|| at(&|one| key(&one.name) == key(&was.name)))
}

/// It stands there from now on. `was`: the one that they changed, as they saw it.
pub fn put(book: &mut Book, was: Option<&Card>, card: Card) {
    let Some((was, at)) = was.and_then(|was| Some((was, place_of(book, was)?))) else {
        return book.cards.push(card);
    };
    let there = &mut book.cards[at];
    if *there == *was {
        return *there = card;
    }
    // Dardo was told something of it while they wrote.
    let is_new = |line: &&str| !was.text.lines().chain(card.text.lines()).any(|one| one == *line);
    let told: Vec<String> = there.text.lines().filter(is_new).map(String::from).collect();
    take_over(there, was, &card);
    there.name = card.name;
    if card.text != was.text {
        let all = [card.text].into_iter().chain(told).filter(|line| !line.is_empty());
        there.text = all.collect::<Vec<_>>().join("\n");
    }
}

/// How they like things, a line for each. `was`: as they saw it. The answer puts them where the others were.
pub fn sentences(text: &str, was: &[String]) -> Result<impl FnOnce(&mut Book) + Send + 'static, Wrong> {
    let mut all: Vec<String> = vec![];
    for line in text.split(ENDS_OF_A_LINE) {
        let line = squash(without_a_sign(line.trim_start()).unwrap_or(line));
        if !line.is_empty() && !all.contains(&line) {
            all.push(line);
        }
    }
    // One that stood in their file is theirs to keep.
    if all.iter().any(|line| !was.contains(line) && is_never_kept(line)) {
        return Err(Wrong::Secret);
    }
    let length = |lines: &[String]| lines.iter().map(|line| len(line)).sum::<usize>();
    if length(&all) > MOST_OF_SENTENCES.max(length(was)) {
        return Err(Wrong::TooLong);
    }
    let was = was.to_vec();
    Ok(move |book: &mut Book| {
        let there = std::mem::take(&mut book.sentences);
        let told = there.into_iter().filter(|one| !was.contains(one) && !all.contains(one));
        let told: Vec<String> = told.collect();
        book.sentences = all;
        book.sentences.extend(told);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(text: &str) -> Book {
        Page::read(text).book
    }

    fn today() -> Date {
        "2026-12-29".parse().unwrap()
    }

    fn fields([name, text, also, opens]: [&str; 4]) -> Fields {
        Fields {
            name: name.into(),
            text: text.into(),
            also: also.into(),
            opens: opens.into(),
            until: String::new(),
        }
    }

    const THREE: &str =
        "- I walk\n## Marta\nalso: Martita\nMy partner\n## Theo\nHer son\n## Payroll\nopens: https://example.com/pay\n";

    #[test]
    fn what_stands_in_the_fields_is_the_card() {
        let book = book(THREE);
        for card in &book.cards {
            let same = Fields::of(card).read(&book, Some(card), today());
            assert_eq!(same.as_ref(), Ok(card), "{}", card.name);
        }
        let written = fields([
            "  ## Nora ",
            "My sister\n\n## By WhatsApp  \n- in the evening",
            "Norita,  norita, NORA, my sister",
            " ~/pictures/Nora ",
        ]);
        let nora = written.read(&book, None, today()).unwrap();
        assert_eq!(nora.name, "Nora");
        assert_eq!(nora.also, ["Norita", "my sister"]);
        assert_eq!(nora.opens.as_deref(), Some("~/pictures/Nora"));
        assert_eq!(nora.text, "My sister\n\nBy WhatsApp\n- in the evening");
        // As their file has it, so it is there at once.
        let written = fields(["Lynx", "opens: Lince\nThe one for the photos", "", ""]);
        let lynx = written.read(&book, None, today()).unwrap();
        assert_eq!(
            (lynx.opens.as_deref(), &*lynx.text),
            (Some("Lince"), "The one for the photos")
        );
    }

    #[test]
    fn they_hear_what_is_wrong_with_it() {
        let book = book(THREE);
        let marta = &book.cards[0];
        let long = "x".repeat(401);
        for (written, wrong) in [
            (["", "My sister", "", ""], Wrong::Missing),
            ([" # ", "My sister", "", ""], Wrong::Missing),
            (["Nora", " \n ", "", ""], Wrong::Missing),
            (["Nora", &long, "", ""], Wrong::TooLong),
            (["one two three four five six seven", "x", "", ""], Wrong::TooLong),
            (["Nora", "x", "a, b, c, d, e, f, g, h, i", ""], Wrong::TooLong),
            (["theo", "My brother", "", ""], Wrong::Taken("theo".into())),
            (["Nora", "My sister", "Martita", ""], Wrong::Taken("Martita".into())),
            (["The bank", "My password is hunter2horse", "", ""], Wrong::Secret),
            (["The blue card", "4242 4242 4242 4242", "", ""], Wrong::Secret),
        ] {
            assert_eq!(fields(written).read(&book, None, today()), Err(wrong), "{written:?}");
        }
        // Her own names are hers, and only what opens is enough.
        let same = fields(["Martita", "", "Marta", "WhatsApp"]).read(&book, Some(marta), today());
        assert_eq!(same.unwrap().told(), "Martita (also: Marta; opens: WhatsApp)");
        let taken = fields(["Theo", "My partner", "", ""]).read(&book, Some(marta), today());
        assert_eq!(taken, Err(Wrong::Taken("Theo".into())));
    }

    #[test]
    fn a_last_day_is_a_day_to_come() {
        let ended = book("## Hotel\nuntil: 2026-12-20\nThe one by the river");
        let of = |until: &str, was: Option<&Card>| {
            let written = Fields {
                until: until.into(),
                ..fields(["Hotel", "The one by the river, room 12", "", ""])
            };
            written.read(&ended, was, today()).map(|card| card.until)
        };
        let day = |day: &str| Ok(Some(day.parse().unwrap()));
        let hotel = Some(&ended.cards[0]);
        assert_eq!(of("2026-12-29", hotel), day("2026-12-29"));
        assert_eq!(of(" ", hotel), Ok(None));
        assert_eq!(of("2026-12-20", hotel), day("2026-12-20"), "nobody has changed that");
        assert_eq!(of("2026-12-21", hotel), Err(Wrong::Day));
        assert_eq!(of("Friday", hotel), Err(Wrong::Day));
    }

    /// They wrote it into their file, where nobody counts. What gets shorter is good.
    #[test]
    fn one_that_was_too_long_can_get_shorter() {
        let long = "x".repeat(600);
        let book = book(&format!("## Marta\n{long}"));
        let marta = &book.cards[0];
        let of = |length: usize| {
            let written = fields(["Marta", &long.repeat(2)[..length], "", ""]);
            written.read(&book, Some(marta), today()).map(|card| card.text.len())
        };
        assert_eq!(of(599), Ok(599));
        assert_eq!(of(601), Err(Wrong::TooLong));
    }

    #[test]
    fn it_takes_the_place_of_the_one_before() {
        let mut all = book(THREE);
        let marta = all.cards[0].clone();
        let card = |written| fields(written).read(&book(THREE), Some(&marta), today()).unwrap();
        put(
            &mut all,
            Some(&marta),
            card(["Marta Ruiz", "My partner, by WhatsApp", "Martita", ""]),
        );
        let names = |book: &Book| book.cards.iter().map(|card| card.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&all), ["Marta Ruiz", "Theo", "Payroll"]);
        put(&mut all, None, card(["Nora", "My sister", "", ""]));
        assert_eq!(names(&all), ["Marta Ruiz", "Theo", "Payroll", "Nora"]);
        // It was forgotten while they wrote: what they wrote is there all the same.
        let mut all = book("## Theo\nHer son");
        put(
            &mut all,
            Some(&marta),
            card(["Marta", "My partner, by WhatsApp", "Martita", ""]),
        );
        assert_eq!(names(&all), ["Theo", "Marta"]);
    }

    /// Dardo is told something of her while they write on her card.
    #[test]
    fn nothing_that_it_was_told_meanwhile_is_lost() {
        let marta = book(THREE).cards[0].clone();
        let mut all = book("## Marta\nalso: Martita\nopens: WhatsApp\nMy partner\nFrom May on in Lisbon");
        let written = fields(["Marta", "My partner at the studio", "Martita, Martis", ""]);
        put(
            &mut all,
            Some(&marta),
            written.read(&book(THREE), Some(&marta), today()).unwrap(),
        );
        assert_eq!(
            all.cards[0].told(),
            "Marta (also: Martita, Martis; opens: WhatsApp): My partner at the studio From May on in Lisbon"
        );
        // They changed another part of it.
        let mut all = book("## Marta\nalso: Martita\nMy partner\nFrom May on in Lisbon");
        let written = fields(["Marta", "My partner", "Martis", ""]);
        put(
            &mut all,
            Some(&marta),
            written.read(&book(THREE), Some(&marta), today()).unwrap(),
        );
        assert_eq!(
            all.cards[0].told(),
            "Marta (also: Martis): My partner From May on in Lisbon"
        );
    }

    #[test]
    fn how_they_like_things_is_a_line_for_each() {
        let was = ["I walk".to_owned(), "Short answers".into()];
        let after = |text: &str, there: &str| {
            let mut book = book(there);
            sentences(text, &was).map(|change| {
                change(&mut book);
                book.sentences
            })
        };
        let same = "- I walk\n- Short answers";
        let written = "Short answers\n\n  - I take  the train \nShort answers\n";
        assert_eq!(after(written, same).unwrap(), ["Short answers", "I take the train"]);
        // One came while they wrote.
        let more = "- I walk\n- Short answers\n- No calls before ten";
        assert_eq!(after("I walk", more).unwrap(), ["I walk", "No calls before ten"]);
        assert_eq!(after("", same).unwrap(), [""; 0]);
        assert_eq!(after("My PIN is 4821", same), Err(Wrong::Secret));
        assert_eq!(after(&"x".repeat(4001), same), Err(Wrong::TooLong));
        // What they wrote into their file by hand stays theirs.
        let own = ["My PIN is 4821".to_owned()];
        assert!(sentences("My PIN is 4821\nI walk", &own).is_ok());
    }
}

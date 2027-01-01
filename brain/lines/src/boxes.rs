//! What a page made a button and its browser calls a box, a picture or a text: `<div onclick>Delete</div>`. The eyes of
//! every system find it with this, and the brain asks before it presses one of that name.

use crate::buttons::{Does, does};

/// In points.
const ROW: f64 = 64.0;

/// In characters: what is written on a button, and the help of an icon.
const LABEL: usize = 24;
const HELP: usize = 60;

/// What is at a place, or around that.
#[derive(Debug, Clone)]
pub struct Shown {
    pub kind: Kind,
    /// Across and down, in points.
    pub size: Option<[f64; 2]>,
    /// What its app calls it. The best comes first.
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Heading,
    /// Of a list or a table, or a cell of one.
    Row,
    Other,
}

/// The app, asked about one of [those](Shown) by its number. Each answer takes its time, so only what counts is asked.
pub trait App {
    /// What is written in a text.
    fn text(&mut self, nth: usize) -> Option<String>;
    /// Whether it says itself that a click does something there.
    fn can_press(&mut self, nth: usize) -> bool;
    /// All that is written in it, but for what is on a control in it.
    fn texts(&mut self, nth: usize) -> Vec<String>;
    /// Whether the cell of a row goes by its name when that is only what is written in it. Chrome calls it so. On a
    /// Mac it asks, as it did before; the others tell of the cell as it is, or not at all.
    fn goes_by_its_cells(&self) -> bool {
        false
    }
}

/// One of them that goes by the name of a button.
#[derive(Debug, PartialEq, Eq)]
pub struct Named {
    pub nth: usize,
    /// "Pay 40 €", "Delete conversation".
    pub name: String,
    /// What it says of what it does: "Pay €", "Delete".
    pub does: String,
    /// What it says that is something else: the picture "Send" is in a box "Delete".
    pub also: Option<String>,
}

impl Named {
    /// All that it goes by, in the three places that a PC has for a name. What its app calls it stays, and what `more`
    /// there is comes last.
    pub fn names(self, [title, label, more]: [Option<String>; 3]) -> [Option<String>; 3] {
        let mut names = vec![self.name];
        for name in [title, label, self.also].into_iter().flatten() {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        // The brain knows a word by itself in more languages than in a sentence.
        let left = [Some(self.does), more].into_iter().flatten();
        let mut left = Vec::from_iter(left.filter(|name| !names.contains(name))).into_iter();
        let mut names = names.into_iter();
        let [first, second, third] = [names.next(), names.next(), names.next()];
        let third = third.or_else(|| left.next());
        [first, second.or_else(|| left.next()), third]
    }
}

/// What is higher holds more than one row, and is no button.
pub fn is_low([_, high]: [f64; 2]) -> bool {
    high <= ROW
}

/// Which of them is a button, and what that says. `shown`: from the inside out. A text to read is none, nor is the row
/// of a list: there "Delete" is the title of a mail.
pub fn name_of(shown: &[Shown], app: &mut dyn App) -> Option<Named> {
    let low = &shown[..shown.iter().take_while(|shown| shown.size.is_some_and(is_low)).count()];
    let there = low
        .first()
        .filter(|first| first.kind == Kind::Text)
        .and_then(|_| app.text(0));
    // Not every app says which box it is that waits for the click.
    let pressed = (0..low.len()).find(|nth| app.can_press(*nth));
    let nth = pressed.or(low.len().checked_sub(1))?;
    let only_shows = |kind: Kind| pressed.is_none() && low.iter().any(|shown| shown.kind == kind);
    if only_shows(Kind::Heading) {
        return None;
    }
    let mut texts = app.texts(nth);
    // A sign or a number says nothing.
    texts.retain(|text| text.chars().filter(|c| c.is_alphabetic()).count() > 1);
    let is_a_row = texts.iter().any(|text| is_to_read(text)) || texts.len() == 1 && only_shows(Kind::Row);
    // The text that is there, or the only one beside a picture.
    let only = texts.first().filter(|_| texts.len() == 1).cloned();
    let mut read = there.into_iter().chain(only).filter(|_| !is_a_row);
    let text = read.find_map(|text| does_by_name(&text).map(|does| (text, does)));
    // An icon that can be pressed says more: "Delete conversation". A larger picture says what is on it.
    let is_small = low[nth].size.is_some_and(|[wide, _]| wide <= ROW);
    let is_icon = pressed.is_some() && is_small && texts.is_empty();
    // Some browsers call the cell of a table what is written in it.
    let is_told = !is_a_row || app.goes_by_its_cells();
    let is_read = |name: &&String| !is_told && texts.iter().any(|text| text.trim() == name.trim());
    let own = low[..=nth]
        .iter()
        .flat_map(|shown| &shown.names)
        .filter(|name| !is_read(name));
    let own = own.filter_map(|name| {
        let says_more = is_icon && name.chars().count() <= HELP;
        let mut words = name.split_whitespace().filter(|_| says_more);
        let does = does_by_name(name).or_else(|| words.find_map(does_by_name))?;
        Some((name.clone(), does))
    });
    let mut said = text.into_iter().chain(own);
    let (name, words) = said.next()?;
    let also = said.map(|(_, words)| words).find(|other| does(other) != does(&words));
    Some(Named {
        nth,
        name: name.trim().to_string(),
        does: words,
        also,
    })
}

/// The name of a button by itself, as "Delete" and "Pay 40 €".
pub fn says_what_it_does(name: &str) -> bool {
    does_by_name(name).is_some()
}

/// More than a button has on it, or a part of a sentence: "the old files".
fn is_to_read(text: &str) -> bool {
    let words = text.split_whitespace().count();
    let goes_on = words > 1 && text.trim_start().starts_with(char::is_lowercase);
    goes_on || words > 3 || text.chars().count() > LABEL
}

/// What a button says that is asked about by its name alone, if that is all of the name but for numbers: "Delete",
/// "Pay 40 €". What an "OK" does nobody knows without its page, and it stays a thing that nobody knows.
fn does_by_name(name: &str) -> Option<String> {
    let words = name.split_whitespace().filter(|word| !word.contains(char::is_numeric));
    let words = words.collect::<Vec<_>>().join(" ");
    let does = does(&words);
    let nobody_asks = matches!(does, Does::Nothing | Does::Agrees | Does::Confirms | Does::Orders);
    (!nobody_asks).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is written in each of them, and which one says that a click does something.
    struct Page {
        texts: Vec<Vec<&'static str>>,
        pressed: Option<usize>,
    }

    impl App for Page {
        fn text(&mut self, nth: usize) -> Option<String> {
            self.texts[nth].first().map(ToString::to_string)
        }
        fn can_press(&mut self, nth: usize) -> bool {
            self.pressed == Some(nth)
        }
        fn texts(&mut self, nth: usize) -> Vec<String> {
            self.texts[nth].iter().map(ToString::to_string).collect()
        }
    }

    /// The same page there.
    struct Mac(Page);

    impl App for Mac {
        fn text(&mut self, nth: usize) -> Option<String> {
            self.0.text(nth)
        }

        fn can_press(&mut self, nth: usize) -> bool {
            self.0.can_press(nth)
        }

        fn texts(&mut self, nth: usize) -> Vec<String> {
            self.0.texts(nth)
        }

        fn goes_by_its_cells(&self) -> bool {
            true
        }
    }

    fn shown(kind: Kind, name: &str) -> Shown {
        Shown {
            kind,
            size: Some([40.0, 20.0]),
            names: vec![String::new(), name.into()],
        }
    }

    /// A text in a box of this kind, where this is all that is written.
    fn on_a_text(kind: Kind, texts: &[&'static str], pressed: Option<usize>) -> Option<Named> {
        let mut page = Page {
            texts: vec![texts[..1].to_vec(), texts.to_vec()],
            pressed,
        };
        name_of(&[shown(Kind::Text, ""), shown(kind, "")], &mut page)
    }

    fn named(nth: usize, name: &str, does: &str) -> Option<Named> {
        Some(Named {
            nth,
            name: name.into(),
            does: does.into(),
            also: None,
        })
    }

    #[test]
    fn a_text_that_says_what_a_button_does_is_one() {
        let other = Kind::Other;
        assert_eq!(on_a_text(other, &["Delete"], None), named(1, "Delete", "Delete"));
        assert_eq!(
            on_a_text(other, &["Pay 40 €", "12"], None),
            named(1, "Pay 40 €", "Pay €")
        );
        // One of a menu, and one that waits for the click itself.
        assert_eq!(
            on_a_text(other, &["Delete", "Archive"], None),
            named(1, "Delete", "Delete")
        );
        assert_eq!(
            on_a_text(other, &["Delete", "Do not delete the old files"], Some(0)),
            named(0, "Delete", "Delete")
        );
        for nobody_asks in ["OK", "Report 12", "Archive", "12", ""] {
            assert_eq!(on_a_text(other, &[nobody_asks], None), None, "{nobody_asks}");
        }
    }

    #[test]
    fn a_text_to_read_is_none() {
        for (kind, texts) in [
            (Kind::Heading, &["Delete"][..]),
            (Kind::Row, &["Delete"]),
            (Kind::Other, &["Delete", "Do not delete the old files"]),
            (Kind::Other, &["Delete", "the old files"]),
        ] {
            assert_eq!(on_a_text(kind, texts, None), None, "{kind:?} {texts:?}");
        }
        // What waits for the click is a button all the same.
        for kind in [Kind::Heading, Kind::Row] {
            assert_eq!(
                on_a_text(kind, &["Delete"], Some(1)),
                named(1, "Delete", "Delete"),
                "{kind:?}"
            );
        }
    }

    /// The row of a mail waits for the click, and the cell with its title has that for a name.
    #[test]
    fn a_cell_called_what_is_written_in_it_is_none() {
        for kind in [Kind::Row, Kind::Other] {
            let mut page = Page {
                texts: vec![
                    vec!["Delete"],
                    vec!["Delete"],
                    vec!["Delete", "Ana", "The plan for the noon"],
                ],
                pressed: Some(2),
            };
            let row = [shown(Kind::Text, ""), shown(kind, "Delete"), shown(kind, "")];
            assert_eq!(name_of(&row, &mut page), None, "{kind:?}");
            let asks = name_of(&row, &mut Mac(page));
            assert_eq!(asks, named(2, "Delete", "Delete"), "{kind:?}");
        }
    }

    #[test]
    fn a_picture_goes_by_its_name() {
        let picture = |name: &str, size: Option<[f64; 2]>, pressed: Option<usize>| {
            let mut page = Page {
                texts: vec![vec![]],
                pressed,
            };
            let picture = Shown {
                size,
                ..shown(Kind::Other, name)
            };
            name_of(&[picture], &mut page)
        };
        let small = Some([20.0, 20.0]);
        assert_eq!(picture("Delete", small, None), named(0, "Delete", "Delete"));
        // An icon that waits for the click says more. A picture may show that, too.
        assert_eq!(
            picture("Delete conversation", small, Some(0)),
            named(0, "Delete conversation", "Delete")
        );
        assert_eq!(picture("Delete conversation", small, None), None);
        assert_eq!(picture("Delete conversation", Some([200.0, 20.0]), Some(0)), None);
        for no_button in [Some([200.0, 90.0]), None] {
            assert_eq!(picture("Delete", no_button, Some(0)), None, "{no_button:?}");
        }
    }

    #[test]
    fn a_pc_has_three_places_for_a_name() {
        let names = |name: &str, does: &str, also: Option<&str>, own: [Option<&str>; 3]| {
            let named = Named {
                nth: 0,
                name: name.into(),
                does: does.into(),
                also: also.map(String::from),
            };
            named
                .names(own.map(|name| name.map(String::from)))
                .map(Option::unwrap_or_default)
        };
        let delete = names("Delete", "Delete", None, [None, Some("Delete"), None]);
        assert_eq!(delete, ["Delete", "", ""]);
        let pay = names("Pay 40 €", "Pay €", None, [None, Some("Pay 40 €"), None]);
        assert_eq!(pay, ["Pay 40 €", "", "Pay €"]);
        let icon = names("Pay 40 €", "Pay €", None, [None, None, Some("Ana")]);
        assert_eq!(icon, ["Pay 40 €", "Ana", "Pay €"]);
        // What its app calls it stays, whatever else there is to say.
        let own = [Some("Pay €20 to Ana"), Some("Report 12"), Some("Ana")];
        assert_eq!(
            names("Send", "Send", Some("Delete"), own),
            ["Send", "Pay €20 to Ana", "Report 12"]
        );
        let picture = names("Send", "Send", Some("Delete"), [Some("Delete"), None, None]);
        assert_eq!(picture, ["Send", "Delete", ""]);
    }

    /// The picture "Send" in a box "Delete": whoever is asked hears of both.
    #[test]
    fn a_picture_in_a_box_of_another_name_says_both() {
        let told = |picture: &str, around: &str| {
            let mut page = Page {
                texts: vec![vec![]; 2],
                pressed: None,
            };
            let boxes = [picture, around].map(|name| shown(Kind::Other, name));
            name_of(&boxes, &mut page).map(|named| (named.does, named.also))
        };
        let both = |does: &str, also: Option<&str>| Some((does.to_string(), also.map(String::from)));
        assert_eq!(told("Send", "Delete"), both("Send", Some("Delete")));
        // The same in other words, and a name that says nothing.
        for (picture, around) in [("Delete", "Eliminar"), ("Delete", "Report 12"), ("Report 12", "Delete")] {
            assert_eq!(told(picture, around), both("Delete", None), "{picture} in {around}");
        }
    }
}

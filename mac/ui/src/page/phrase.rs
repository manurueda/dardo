//! A thing that one can say or press, or that is so by itself: all of it is one sentence. Where one
//! can try it there is a button for that while the pointer is.

use dardo_language::writing::in_quotes;

use super::{Control, Do, Kind, Row, Sign, bare};
use crate::own::Own;

#[derive(Clone, PartialEq, Default)]
pub struct Phrase {
    pub first: First,
    /// What one says stands over the rest, in large words.
    pub is_large: bool,
    /// What one says, in its marks, or the keys that one presses. Empty: nobody has to.
    pub says: String,
    /// All of it. With large words: what stands under them.
    pub told: String,
    /// The title of a button that does it, and what it does.
    pub tries: Option<(String, Do<()>)>,
}

/// What stands before the words.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum First {
    #[default]
    Nothing,
    Ring,
    /// They have tried it, and this is what one hears of that.
    Tick(&'static str),
    /// What it is about, and what that is called.
    Sign(Sign, &'static str),
}

/// A sentence that begins with what one says.
pub fn phrase(says: impl Into<String>, told: impl Into<String>) -> Phrase {
    Phrase {
        says: says.into(),
        told: told.into(),
        ..Phrase::default()
    }
}

impl Phrase {
    pub fn after(self, first: First) -> Phrase {
        Phrase { first, ..self }
    }

    /// There is a button that does it.
    #[track_caller]
    pub fn tried(self, title: impl Into<String>, press: impl Fn(&mut Own) + 'static) -> Phrase {
        let tries = Some((title.into(), Do::new(move |(), own| press(own))));
        Phrase { tries, ..self }
    }

    /// There is nothing to press.
    pub fn is_only_read(&self) -> bool {
        self.tries.is_none()
    }

    /// The sentence in its parts, and which of them somebody says or presses: that is the same thing
    /// wherever it stands, so it looks the same.
    pub fn parts(&self) -> Vec<(&str, bool)> {
        let words = &self.told;
        let byte = |letter: usize| words.char_indices().nth(letter).map_or(words.len(), |(at, _)| at);
        let mut said: Vec<_> = in_quotes(words)
            .into_iter()
            .map(|part| byte(part.start)..byte(part.end))
            .collect();
        // Keys stand in no marks.
        if let Some(at) = words
            .find(&*self.says)
            .filter(|_| !self.is_large && !self.says.is_empty())
        {
            let keys = at..at + self.says.len();
            if !said.iter().any(|part| part.start < keys.end && keys.start < part.end) {
                said.insert(0, keys);
            }
        }
        let (mut parts, mut at) = (vec![], 0);
        for part in said {
            parts.extend([(&words[at..part.start], false), (&words[part.clone()], true)]);
            at = part.end;
        }
        parts.push((&words[at..], false));
        parts.retain(|(part, _)| !part.is_empty());
        parts
    }

    /// All of it, for who has no pointer to rest there.
    pub fn heard(&self) -> String {
        let first = match self.first {
            First::Nothing | First::Ring => "",
            First::Tick(heard) | First::Sign(_, heard) => heard,
        };
        let says = if self.is_large { &*self.says } else { "" };
        let tries = self.tries.as_ref().map_or("", |(title, _)| title);
        let parts = [first, says, &self.told, tries];
        let parts = parts.into_iter().filter(|part| !part.is_empty());
        parts.collect::<Vec<_>>().join(", ")
    }
}

impl From<Phrase> for Row {
    fn from(phrase: Phrase) -> Row {
        bare(Control {
            name: phrase.heard(),
            kind: Kind::Phrase(phrase),
        })
        .loose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_hears_all_that_one_can_see() {
        let line = || phrase("“Open Notes”", "“Open Notes”: goes to it if it is open");
        assert_eq!(line().heard(), "“Open Notes”: goes to it if it is open");
        let tried = line().after(First::Tick("Done")).tried("Try it", |_| {});
        assert!(line().is_only_read() && !tried.is_only_read());
        let large = Phrase {
            is_large: true,
            told: "Goes to it if it is open".into(),
            ..line()
        };
        assert_eq!(large.heard(), "“Open Notes”, Goes to it if it is open");
        let found = line().after(First::Sign(Sign::Tabs, "Apps"));
        assert_eq!(found.heard(), "Apps, “Open Notes”: goes to it if it is open");
        let Row { words, controls, .. } = tried.into();
        assert!(words.is_empty());
        assert_eq!(controls[0].name, "Done, “Open Notes”: goes to it if it is open, Try it");
    }

    #[test]
    fn what_one_says_or_presses_is_a_part_of_its_own() {
        let parts = |says: &str, told: &str| {
            let phrase = phrase(says, told);
            let parts = phrase.parts().into_iter();
            parts
                .map(|(part, is_said)| (part.to_owned(), is_said))
                .collect::<Vec<_>>()
        };
        let part = |words: &str, is_said| (words.to_owned(), is_said);
        assert_eq!(
            parts("“Louder”", "“Louder”: “quieter” works, too"),
            [
                part("“Louder”", true),
                part(": ", false),
                part("“quieter”", true),
                part(" works, too", false)
            ]
        );
        assert_eq!(
            parts("Control twice", "Control twice: turns it off"),
            [part("Control twice", true), part(": turns it off", false)]
        );
        assert_eq!(parts("", "It listens"), [part("It listens", false)]);
        assert_eq!(parts("«Baja»", "«Baja»"), [part("«Baja»", true)]);
    }
}

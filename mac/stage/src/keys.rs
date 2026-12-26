//! Keys as they are on the keyboard of a Mac: one drawing for our windows and
//! for what the companion says.

#[cfg(target_os = "macos")]
mod this_mac;

use std::slice;

use dardo_language::Texts;

/// The letter that keys are in a printed text: what Unicode has for things
/// that are none.
pub(crate) const IN_TEXT: char = '\u{FFFC}';

/// With so many keys, those with a sign have no name: a row has one too.
const MANY: usize = 4;

/// What is printed on a key of a Mac.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cap {
    /// Only those that change what the others do have one.
    pub sign: Option<char>,
    pub name: String,
}

/// What to press.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keys {
    Twice(Cap),
    Together(Vec<Cap>),
}

/// How large they are.
#[derive(Debug, Clone, Copy)]
pub struct Measures {
    pub high: f64,
    /// How wide one with a sign is at least, and the space bar.
    wide: f64,
    long: f64,
    pub(crate) round: f64,
    /// From the edges of a key to what is printed on it.
    pad: f64,
    /// Between two keys.
    apart: f64,
    /// What is printed on a key: a name, and what has the key for itself.
    name: f64,
    alone: f64,
}

/// In a row of our windows.
pub const LARGE: Measures = Measures {
    high: 26.0,
    wide: 48.0,
    long: 68.0,
    round: 5.5,
    pad: 5.0,
    apart: 4.0,
    name: 11.0,
    alone: 13.0,
};

/// In a line of what the companion says: as high as that is. It gets no higher
/// for them.
pub(crate) const SMALL: Measures = Measures {
    high: 24.0,
    wide: 44.0,
    long: 60.0,
    round: 5.5,
    pad: 4.5,
    apart: 3.0,
    name: 10.0,
    alone: 12.0,
};

impl Keys {
    /// What a printed text has in their place. How often to press one stays with
    /// it.
    pub(crate) fn in_text(&self) -> &'static str {
        match self {
            Keys::Twice(_) => "\u{FFFC}\u{A0}×2",
            Keys::Together(_) => "\u{FFFC}",
        }
    }

    /// For who hears them: "shift, command and T".
    pub fn words(&self, texts: &Texts) -> String {
        match self {
            Keys::Twice(cap) => texts.keys.twice(&cap.name),
            Keys::Together(caps) => {
                let names: Vec<String> = caps.iter().map(|cap| cap.name.clone()).collect();
                texts.writing.and(&names)
            }
        }
    }

    fn caps(&self) -> &[Cap] {
        match self {
            Keys::Twice(cap) => slice::from_ref(cap),
            Keys::Together(caps) => caps,
        }
    }

    fn have_names(&self) -> bool {
        self.caps().len() < MANY
    }
}

#[cfg(test)]
mod tests {
    use dardo_language::{ENGLISH, Written};

    use super::*;

    pub fn cap(sign: &str, name: &str) -> Cap {
        Cap {
            sign: sign.chars().next(),
            name: name.into(),
        }
    }

    #[test]
    fn in_a_line_they_are_as_high_as_it_and_no_higher() {
        let [small, large] = [SMALL, LARGE].map(|of| (of.high, of.name));
        assert!(small.0 <= crate::layout::LINE);
        assert!(small.1 >= 10.0 && small.1 < large.1, "and what is on them can be read");
        for (high, name) in [small, large] {
            assert!(name / high >= 0.4, "from as far as the words beside it");
        }
    }

    #[test]
    fn who_hears_them_hears_their_names() {
        let [shift, command, key] = [cap("⇧", "shift"), cap("⌘", "command"), cap("", "T")];
        for (keys, words) in [
            (Keys::Twice(shift.clone()), "shift twice"),
            (Keys::Together(vec![shift.clone()]), "shift"),
            (Keys::Together(vec![command.clone(), key.clone()]), "command and T"),
            (
                Keys::Together(vec![shift.clone(), command, key]),
                "shift, command and T",
            ),
        ] {
            assert_eq!(keys.words(ENGLISH), words);
        }
        let spanish = Written::of("es").unwrap().texts();
        assert_eq!(Keys::Twice(shift).words(spanish), "shift dos veces");
    }
}

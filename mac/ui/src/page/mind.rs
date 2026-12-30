//! Somebody who could think for Dardo, as a key that one presses.

use super::{Logo, Service, Sign};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mind {
    pub badge: Badge,
    pub name: String,
    pub how: How,
}

/// What is on the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Badge {
    /// Their own sign.
    Service(Service),
    /// The same of all others that we have one of.
    Logo(Logo),
    /// One of ours, for what has none.
    Sign(Sign),
    /// A few letters of the name, for whoever does not lend their sign.
    Letters(&'static str),
}

/// How the key stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum How {
    #[default]
    Rests,
    /// This one thinks.
    Lit,
    /// They want this one, and something is missing first.
    Pressed,
    /// It is asked for a word.
    Tried,
}

impl Badge {
    /// The first letter, as they write it.
    pub fn first_of(name: &'static str) -> Badge {
        let first = name.char_indices().find(|(_, sign)| sign.is_alphanumeric());
        Badge::Letters(first.map_or(name, |(at, sign)| &name[at..at + sign.len_utf8()]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_letter_is_as_they_write_it() {
        let first = ["OpenRouter", "evroc", "llama.cpp", "“X”"].map(Badge::first_of);
        assert_eq!(first, ["O", "e", "l", "X"].map(Badge::Letters));
    }
}

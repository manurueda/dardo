//! What they want those who make Dardo to know, in words of their own.

use dardo_text::text::{is_printable_char, len};

use crate::consent::Number;
use crate::letter::Letter;
use crate::lists::Kind;

/// So many letters it has at most, for all of it has to fit where they read it.
pub const LONGEST: usize = 400;

/// They read it beside the pointer, and pressed the button that sends it. So it has nothing to do
/// with whether they said yes to being told about, and nobody can tell that both come from the
/// same computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentence(String);

impl Sentence {
    /// What of these words can be read, on one line. The end of a very long one is cut off before
    /// anybody reads it. `None`: there is nothing to read.
    pub fn of(words: &str) -> Option<Sentence> {
        let seen: String = words
            .chars()
            .map(|letter| if letter.is_whitespace() { ' ' } else { letter })
            .filter(|&letter| is_printable_char(letter))
            .collect();
        let mut text = seen.split_whitespace().collect::<Vec<_>>().join(" ");
        if len(&text) > LONGEST {
            text = text.chars().take(LONGEST - 1).collect();
            text = format!("{}…", text.trim_end());
        }
        text.chars().any(char::is_alphanumeric).then_some(Sentence(text))
    }

    /// All that there is to read, and all that goes out.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// As it goes out. `number`: made for this one alone.
    pub fn letter(&self, number: Number) -> Letter {
        Letter::new(Kind::Sentence, number, [("words", self.0.clone().into())])
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn it_is_what_they_said_and_nothing_goes_with_it() {
        let said = "La flecha «no» se ve, y dice \"hola\"... a veces";
        let number = Number::random().unwrap();
        let sentence = Sentence::of(said).unwrap();
        assert_eq!(sentence.as_str(), said);
        let whole = json!({
            "event": "sentence",
            "distinct_id": number.to_string(),
            "properties": {
                "$process_person_profile": false,
                "$geoip_disable": true,
                "words": said,
            },
        });
        assert_eq!(sentence.letter(number).as_json(), &whole);
    }

    #[test]
    fn what_nobody_can_read_is_not_in_it() {
        // A mark that turns the letters behind it around, a space without width, a new line.
        let sentence = Sentence::of("  the \u{202e}arrow\u{200b}\n is\tsmall ").unwrap();
        assert_eq!(sentence.as_str(), "the arrow is small");
        for nothing in ["", "  \n", "...", "\u{200b}", "¿?"] {
            assert_eq!(Sentence::of(nothing), None, "{nothing:?}");
        }
    }

    #[test]
    fn the_end_of_a_very_long_one_is_cut_off_and_one_sees_that() {
        let whole = "ñ".repeat(LONGEST);
        assert_eq!(Sentence::of(&whole).unwrap().as_str(), whole);
        let cut = Sentence::of(&format!("{whole}a")).unwrap();
        assert_eq!(len(cut.as_str()), LONGEST);
        assert!(cut.as_str().ends_with("ñ…"));
    }
}

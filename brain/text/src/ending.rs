//! Whether somebody who pauses can have said all of a sentence.

use crate::text::lower;
use crate::tongue::Tongue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// Its last word needs another one: "open the", "write to Ana and".
    GoesOn,
    /// One word alone. It can be all that they say; mostly it is how something
    /// begins.
    OneWord,
    /// More may belong to it: it ends in a number or in a name.
    MayGoOn,
    /// It can be over.
    Whole,
}

const NEED_ANOTHER: &[&str] = &["a", "an", "and", "or", "the", "to", "y", "el", "la"];

/// `sentence`: with the marks that the model wrote. `tongue`: what they speak.
pub fn ending(sentence: &str, _tongue: Tongue) -> Ending {
    let bare = |word: &str| word.trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
    let words: Vec<String> = sentence.split_whitespace().map(bare).collect();
    match words.last() {
        None => Ending::GoesOn,
        Some(last) if last.is_empty() || NEED_ANOTHER.contains(&lower(last).as_str()) => Ending::GoesOn,
        Some(_) if words.len() == 1 => Ending::OneWord,
        Some(last) if last.starts_with(|c: char| c.is_uppercase() || c.is_numeric()) => Ending::MayGoOn,
        Some(_) => Ending::Whole,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_word_tells_whether_more_comes() {
        let how = |sentence| ending(sentence, Tongue::UNKNOWN);
        assert_eq!(how("Open the."), Ending::GoesOn);
        assert_eq!(how("Stop."), Ending::OneWord);
        assert_eq!(how("Go to tab 3."), Ending::MayGoOn);
        assert_eq!(how("Write to Ana."), Ending::MayGoOn);
        assert_eq!(how("Open the mail."), Ending::Whole);
    }
}

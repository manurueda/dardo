//! The version of something, as numbers. What is no number in its text goes nowhere.

use std::fmt;

/// Of Dardo, or of the system: "0.6.1", "27.0".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Version([u32; 3]);

impl Version {
    /// Of a text with nothing but numbers and dots in it. What comes after the third one says
    /// nothing to us.
    pub fn of(text: &str) -> Option<Version> {
        let mut numbers = [0; 3];
        for (place, part) in text.trim().split('.').enumerate() {
            let is_plain = part.len() <= 6 && part.bytes().all(|letter| letter.is_ascii_digit());
            let number = part.parse().ok().filter(|_| is_plain)?;
            if let Some(room) = numbers.get_mut(place) {
                *room = number;
            }
        }
        Some(Version(numbers))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_numbers_and_nothing_else() {
        for (text, told) in [
            ("0.6.1", Some("0.6.1")),
            (" 27.0\n", Some("27.0.0")),
            ("10.0.26100.4", Some("10.0.26100")),
            ("0.6.1-ada", None),
            ("Ada's Mac", None),
            ("+1.2", None),
            ("1..2", None),
            ("", None),
        ] {
            let version = Version::of(text).map(|version| version.to_string());
            assert_eq!(version.as_deref(), told, "{text}");
        }
    }
}

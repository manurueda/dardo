//! All that is said of letters: their font, sizes, weights and spacing, over
//! the screen and in the windows. The font is Geist. Its files are in `fonts`
//! and part of the program: nobody installs it, and no other app sees it.

#[cfg(target_os = "macos")]
mod this_mac;

#[cfg(target_os = "macos")]
pub use this_mac::{code, even_digits, font, written};

/// How letters of one size are set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letters {
    pub points: f64,
    /// From one line to the next.
    pub pitch: f64,
    /// Added between two of them, in points.
    pub tracking: f64,
}

/// What a page of a window is about, and what one writes in the box.
pub const TITLE: Letters = Letters {
    points: 22.0,
    pitch: 28.0,
    tracking: -0.55,
};
/// What is said and typed over the screen. There it is what a title is in a
/// window: no place has more than three sizes.
pub const LARGE: Letters = Letters {
    points: 17.0,
    pitch: 24.0,
    tracking: -0.29,
};
/// The title of an answer.
pub const HEADING: Letters = Letters {
    tracking: -0.34,
    ..LARGE
};
pub const BODY: Letters = Letters {
    points: 14.0,
    pitch: 21.0,
    tracking: -0.08,
};
pub const SMALL: Letters = Letters {
    points: 12.0,
    pitch: 16.0,
    tracking: 0.0,
};
/// Of a sum that they are asked for: it has its line for itself, and nothing over it. Any tighter,
/// and the 6 and the 7 in it touch.
pub const SUM: Letters = Letters {
    points: 44.0,
    pitch: 48.0,
    tracking: -1.1,
};
/// The same when it is a long one.
pub const LONG_SUM: Letters = Letters {
    points: 30.0,
    pitch: 36.0,
    tracking: -0.75,
};
/// Lines of code are read one by one.
pub const CODE: Letters = Letters { pitch: 18.0, ..SMALL };

impl Letters {
    /// How high the capitals are.
    pub fn capitals(self) -> f64 {
        0.71 * self.points
    }

    /// What letters stand on, from the top of their line: its middle is that
    /// of the capitals.
    pub fn base(self) -> f64 {
        (self.pitch + self.capitals()) / 2.0
    }
}

/// How strong letters are, as their font counts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    /// To read.
    Regular = 400,
    /// To press.
    Medium = 500,
    /// Of titles, and what stands out in a text.
    Strong = 600,
}

/// Whether ” opens in it, as in Swedish, or “ closes, as in German.
fn turns_its_quotes(words: &str) -> bool {
    let signs: Vec<char> = words.chars().collect();
    let is_quote = |at: usize| {
        let before = at.checked_sub(1).map_or(' ', |before| signs[before]);
        let is_a_letter_next = signs.get(at + 1).is_some_and(|sign| sign.is_alphanumeric());
        match signs[at] {
            '”' => (before.is_whitespace() || before == '(') && is_a_letter_next,
            '“' => !before.is_whitespace() && !is_a_letter_next,
            _ => false,
        }
    };
    (0..signs.len()).any(is_quote)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_are_turned_where_the_sign_that_closes_opens() {
        for turned in [
            "Säg ”öppna Anteckningar”",
            "”open Notes“ کہیں",
            "(”open Notes”)",
            "Sag „öffne Notizen“.",
        ] {
            assert!(turns_its_quotes(turned), "{turned}");
        }
        for usual in [
            "Say “open Notes”, or (“press Save”)",
            "“메모 열어 줘”라고",
            "说“打开备忘录”",
            "«open Notes»",
            "14” wide",
            "",
        ] {
            assert!(!turns_its_quotes(usual), "{usual}");
        }
    }
}

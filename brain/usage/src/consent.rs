//! What they said when they were asked whether their Dardo may tell how it is used.

use std::fmt;
use std::time::SystemTime;

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use crate::month::Month;

/// A yes has a number in it, and nothing else does: without a yes there is nobody to tell
/// anything about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "Written", into = "Written")]
pub enum Consent {
    /// Nobody asked them yet.
    #[default]
    NotAsked,
    No,
    /// The number is of that month alone.
    Yes(Number, Month),
}

impl Consent {
    /// An error is why there can be no number, for the end of a sentence.
    pub(crate) fn yes(now: SystemTime) -> Result<Consent, String> {
        Ok(Consent::Yes(Number::random()?, Month::of(now)))
    }

    /// The number of a yes. In another month than its own there is a new one from now on.
    pub(crate) fn number(&mut self, now: SystemTime) -> Option<Number> {
        if matches!(self, Consent::Yes(_, month) if *month != Month::of(now)) {
            *self = Consent::yes(now).ok()?;
        }
        match self {
            Consent::Yes(number, _) => Some(*number),
            _ => None,
        }
    }
}

/// Which computer it is, for as long as a yes lasts and never longer than its month. It is made
/// at random, from nothing of the computer or of who uses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Number(u128);

impl Number {
    /// Of nobody.
    pub(crate) const EXAMPLE: Number = Number(0x5f0c_1e9a_7b3d_42c6_8e11_a0f4_d2b7_9c35);

    /// An error is why this computer has none, for the end of a sentence.
    pub fn random() -> Result<Number, String> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|why| format!("this computer has no random bytes: {why}"))?;
        Ok(Number(u128::from_le_bytes(bytes)))
    }

    fn of(text: &str) -> Option<Number> {
        let is_hex = text.len() == 32 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
        u128::from_str_radix(text, 16).ok().filter(|_| is_hex).map(Number)
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

/// In the file with their settings: `null`, `false`, or the number of a yes and its month.
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum Written {
    Said(bool),
    Yes {
        number: String,
        month: Month,
    },
    NotAsked(()),
    /// Somebody wrote it by hand.
    #[serde(skip_serializing)]
    Other(IgnoredAny),
}

impl From<Written> for Consent {
    /// A yes without a number, such as somebody writes by hand, is none: they are asked.
    fn from(written: Written) -> Consent {
        match written {
            Written::Said(false) => Consent::No,
            Written::Yes { number, month } => {
                Number::of(&number).map_or(Consent::NotAsked, |number| Consent::Yes(number, month))
            }
            Written::Said(true) | Written::NotAsked(()) | Written::Other(_) => Consent::NotAsked,
        }
    }
}

impl From<Consent> for Written {
    fn from(consent: Consent) -> Written {
        match consent {
            Consent::NotAsked => Written::NotAsked(()),
            Consent::No => Written::Said(false),
            Consent::Yes(number, month) => Written::Yes {
                number: number.to_string(),
                month,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::{Value, json};

    use super::*;

    /// The first second of the year 2027.
    fn new_year() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_798_761_600)
    }

    #[test]
    fn what_they_said_is_the_same_once_it_is_read_again() {
        let yes = Consent::Yes(Number(0x5f0c), Month::of(new_year()));
        let number = "00000000000000000000000000005f0c";
        for (consent, written) in [
            (Consent::NotAsked, Value::Null),
            (Consent::No, json!(false)),
            (yes, json!({"number": number, "month": 24_322})),
        ] {
            assert_eq!(serde_json::to_value(consent).unwrap(), written);
            assert_eq!(serde_json::from_value::<Consent>(written).unwrap(), consent);
        }
    }

    #[test]
    fn nothing_but_a_number_of_ours_is_a_yes() {
        for written in [
            json!(true),
            json!(5),
            json!("yes"),
            json!("00000000000000000000000000005f0c"),
            json!({"number": "00000000000000000000000000005f0c"}),
            json!({"number": "+0000000000000000000000000005f0c", "month": 24_322}),
            json!({"number": "", "month": 24_322}),
        ] {
            assert_eq!(serde_json::from_value::<Consent>(written).unwrap(), Consent::NotAsked);
        }
    }

    #[test]
    fn no_two_numbers_are_the_same() {
        assert_ne!(Number::random().unwrap(), Number::random().unwrap());
    }

    #[test]
    fn a_number_lasts_until_the_first_day_of_the_next_month() {
        let day = Duration::from_secs(24 * 60 * 60);
        let mut said = Consent::yes(new_year()).unwrap();
        let first = said.number(new_year()).unwrap();
        assert_eq!(said.number(new_year() + 31 * day - Duration::from_secs(1)), Some(first));
        let february = said.number(new_year() + 31 * day).unwrap();
        assert_ne!(february, first);
        assert_eq!(said.number(new_year() + 58 * day), Some(february), "it was kept");
        // Whoever sets the clock back gets no number back.
        let again = said.number(new_year()).unwrap();
        assert!(again != first && again != february);
        for nobody in [Consent::NotAsked, Consent::No] {
            assert_eq!({ nobody }.number(new_year()), None);
        }
    }

    /// Those who read the papers are promised this, in the same words.
    #[test]
    fn both_papers_say_for_how_long_a_number_lasts() {
        let promise = "a random number, made from nothing of your Mac or of you: there is a new one on the first \
                       day of each month and each time that you turn this on, and turning it off throws it away. It \
                       shows how many people use Dardo and whether they come back, and nobody can be followed for \
                       longer than a month";
        for paper in [
            include_str!("../../../SECURITY.md"),
            include_str!("../../../docs/REFERENCE.md"),
        ] {
            let paper: Vec<&str> = paper.split_whitespace().collect();
            assert!(paper.join(" ").contains(promise));
        }
    }
}

//! What Dardo has asked them whether to keep: a few things a day, and none that they have turned down not long ago. That
//! is in a file beside theirs. No name stands in it, only a number for each.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use dardo_kernel::private;
use dardo_language::Date;
use serde::{Deserialize, Serialize};

use crate::name::key;

pub(crate) const OFFERED: &str = "offers.json";
const A_DAY: usize = 3;
/// So many days nobody asks them once more what they did not want.
const RESTS: i64 = 90;

pub struct Offered(PathBuf);

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct There {
    /// The day of each time that they were asked, on the last one.
    asked: Vec<String>,
    /// When they turned it down.
    refused: BTreeMap<String, String>,
}

impl Offered {
    /// `knows`: the file with what they told it.
    pub fn beside(knows: &Path) -> Offered {
        Offered(knows.with_extension(OFFERED))
    }

    /// Whether they may be asked today about what is called so.
    pub fn may_ask(&self, name: &str, today: Date) -> bool {
        let there = self.read(today);
        there.asked.len() < A_DAY && !there.refused.contains_key(&number(name))
    }

    /// They were asked.
    pub fn asks(&self, today: Date) -> io::Result<()> {
        self.change(today, |there| there.asked.push(today.to_string()))
    }

    /// They do not want what is called so.
    pub fn refuses(&self, name: &str, today: Date) -> io::Result<()> {
        self.change(today, |there| {
            drop(there.refused.insert(number(name), today.to_string()))
        })
    }

    /// What holds today. A file that nobody can read says nothing.
    fn read(&self, today: Date) -> There {
        let text = fs::read_to_string(&self.0).unwrap_or_default();
        let mut there: There = serde_json::from_str(&text).unwrap_or_default();
        let days = |day: &str| day.parse().map_or(RESTS, |day: Date| (today.days() - day.days()).abs());
        there.asked.retain(|day| days(day) == 0);
        there.refused.retain(|_, day| days(day) < RESTS);
        there
    }

    fn change(&self, today: Date, change: impl FnOnce(&mut There)) -> io::Result<()> {
        let mut there = self.read(today);
        change(&mut there);
        private::replace(&self.0, &serde_json::to_vec_pretty(&there)?)
    }
}

/// The same for all ways to write a name, today and in another version: FNV-1a.
fn number(name: &str) -> String {
    let next = |all: u64, one: u8| (all ^ u64::from(one)).wrapping_mul(0x0000_0100_0000_01b3);
    format!("{:016x}", key(name).bytes().fold(0xcbf2_9ce4_8422_2325, next))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn three_a_day_are_enough() {
        let folder = tempfile::tempdir().unwrap();
        let offered = Offered::beside(&folder.path().join("own/knows.md"));
        let (today, tomorrow) = (day("2026-12-31"), day("2027-01-01"));
        for _ in 0..3 {
            assert!(offered.may_ask("Marta", today));
            offered.asks(today).unwrap();
        }
        assert!(!offered.may_ask("Nora", today));
        assert!(offered.may_ask("Nora", tomorrow));
        offered.asks(tomorrow).unwrap();
        assert!(offered.may_ask("Nora", tomorrow), "they count from the beginning again");
    }

    #[test]
    fn nobody_asks_again_for_long_what_they_did_not_want() {
        let folder = tempfile::tempdir().unwrap();
        let knows = folder.path().join("knows.md");
        let offered = Offered::beside(&knows);
        offered.refuses("José María", day("2026-12-29")).unwrap();
        for (name, on, may) in [
            ("José María", "2026-12-29", false),
            ("jose maria", "2027-03-28", false),
            ("José María", "2027-03-29", true),
            ("José", "2026-12-29", true),
        ] {
            assert_eq!(offered.may_ask(name, day(on)), may, "{name} {on}");
        }
        let text = fs::read_to_string(folder.path().join("knows.offers.json")).unwrap();
        assert!(!text.to_lowercase().contains("mar"), "{text}");
        // What came after that goes on by the same numbers.
        assert_eq!(number("a"), "af63dc4c8601ec8c");
        // Whoever has everything forgotten begins anew.
        crate::Knows::delete(&knows).unwrap();
        assert!(offered.may_ask("José María", day("2026-12-29")));
    }

    #[test]
    fn a_file_that_nobody_can_read_says_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let knows = folder.path().join("knows.md");
        fs::write(folder.path().join("knows.offers.json"), "{\"asked\": [").unwrap();
        let offered = Offered::beside(&knows);
        assert!(offered.may_ask("Marta", day("2026-12-29")));
        offered.asks(day("2026-12-29")).unwrap();
        // The clock was wrong when they were asked.
        assert!(offered.may_ask("Marta", day("2026-12-28")));
    }
}

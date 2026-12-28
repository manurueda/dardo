//! When each card was needed last. It stands beside their file, which is theirs: a day behind each name, and nothing else.

use std::collections::{BTreeMap, BTreeSet};

use dardo_kernel::config::Book;
use dardo_language::Date;

/// So many days nobody needed it. Then no model is told of it, until they name it.
const SLEEPS_AFTER: i64 = 90;

#[derive(Default)]
pub(crate) struct Needed(BTreeMap<String, Date>);

impl Needed {
    /// What nobody can read any more begins again today.
    pub fn read(text: &str) -> Needed {
        let days: BTreeMap<String, String> = serde_json::from_str(text).unwrap_or_default();
        let days = days
            .into_iter()
            .filter_map(|(name, day)| Some((name, day.parse().ok()?)));
        Needed(days.collect())
    }

    pub fn write(&self) -> String {
        let days: BTreeMap<&str, String> = self.0.iter().map(|(name, day)| (&**name, day.to_string())).collect();
        serde_json::to_string_pretty(&days).unwrap_or_default() + "\n"
    }

    /// `now`: these are. Whoever has no day yet counts from today on, and whoever is on no card has no name here either.
    /// Whether anything is new.
    pub fn count(&mut self, book: &Book, now: &BTreeSet<String>, today: Date) -> bool {
        let names: BTreeSet<&str> = book.cards.iter().map(|card| card.name.as_str()).collect();
        let before = self.0.len();
        self.0.retain(|name, _| names.contains(name.as_str()));
        let mut is_new = self.0.len() < before;
        for name in names {
            if now.contains(name) || !self.0.contains_key(name) {
                is_new |= self.0.insert(name.into(), today) != Some(today);
            }
        }
        is_new
    }

    pub fn asleep(&self, today: Date) -> BTreeSet<String> {
        let sleeps = |day: &Date| today.days() - day.days() >= SLEEPS_AFTER;
        let names = self.0.iter().filter(|(_, day)| sleeps(day));
        names.map(|(name, _)| name.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Page;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn names(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).into()).collect()
    }

    #[test]
    fn one_that_nobody_needs_for_ninety_days_sleeps() {
        let book = Page::read("- I walk\n## Marta\nMy partner\n## Nora\nMy sister").book;
        let mut needed = Needed::default();
        assert!(
            needed.count(&book, &names(&[]), day("2026-12-28")),
            "they count from today on"
        );
        assert!(
            !needed.count(&book, &names(&["Marta"]), day("2026-12-28")),
            "once a day is enough"
        );
        assert!(needed.count(&book, &names(&["Marta", "Theo"]), day("2027-01-15")));
        assert_eq!(
            needed.write(),
            "{\n  \"Marta\": \"2027-01-15\",\n  \"Nora\": \"2026-12-28\"\n}\n"
        );
        let mut needed = Needed::read(&needed.write());
        assert_eq!(needed.asleep(day("2027-03-27")), names(&[]));
        assert_eq!(needed.asleep(day("2027-03-28")), names(&["Nora"]));
        assert_eq!(needed.asleep(day("2027-04-15")), names(&["Marta", "Nora"]));
        // They name her, and she is awake.
        assert!(needed.count(&book, &names(&["Nora"]), day("2027-04-15")));
        assert_eq!(needed.asleep(day("2027-04-15")), names(&["Marta"]));
    }

    #[test]
    fn whoever_is_on_no_card_has_no_name_there() {
        let mut needed = Needed::read("{\"Marta\": \"2026-12-01\", \"Nora\": \"soon\", \"Theo\": \"2026-12-02\"}");
        let book = Page::read("- I walk\n## Marta\n## Nora").book;
        assert!(needed.count(&book, &names(&[]), day("2026-12-28")));
        assert_eq!(
            needed.write(),
            "{\n  \"Marta\": \"2026-12-01\",\n  \"Nora\": \"2026-12-28\"\n}\n"
        );
        for none in ["", "[]", "{\"Marta\": 3}"] {
            assert_eq!(Needed::read(none).write(), "{}\n");
        }
    }
}

//! When each card was needed last, and when it came or changed. It stands beside their file, which is theirs: two times
//! behind each name, and nothing else.

use std::collections::{BTreeMap, BTreeSet};

use dardo_kernel::config::Book;
use dardo_language::Date;
use serde::{Deserialize, Serialize};

const DAY: u64 = 86_400;
/// So long nobody needed it. Then no model is told of it, until they name it.
const SLEEPS_AFTER: u64 = 90 * DAY;

/// Of one card, in seconds since 1970.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Last {
    /// It was new then, or not as before.
    pub kept: u64,
    /// They named it in something that they wanted. `None`: not yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used: Option<u64>,
}

impl Last {
    /// Somebody had it in mind.
    pub fn at(self) -> u64 {
        self.kept.max(self.used.unwrap_or_default())
    }

    /// Before there was a time there was a day, and nobody knows of what.
    fn read(written: Written) -> Option<Last> {
        match written {
            Written::Last(last) => Some(last),
            Written::Day(day) => {
                let day: Date = day.parse().ok()?;
                let noon = day.days() as u64 * DAY + DAY / 2;
                Some(Last { kept: noon, used: None })
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Last(Last),
    Day(String),
}

#[derive(Default)]
pub(crate) struct Needed(BTreeMap<String, Last>);

impl Needed {
    /// What nobody can read any more begins again now.
    pub fn read(text: &str) -> Needed {
        let all: BTreeMap<String, serde_json::Value> = serde_json::from_str(text).unwrap_or_default();
        let all = all.into_iter().filter_map(|(name, last)| {
            let last = serde_json::from_value(last).ok().and_then(Last::read)?;
            Some((name, last))
        });
        Needed(all.collect())
    }

    pub fn write(&self) -> String {
        serde_json::to_string_pretty(&self.0).unwrap_or_default() + "\n"
    }

    /// `used`: they named these `now`, and those that `changed` are not as before. Whoever has no time yet counts from now
    /// on, and whoever is on no card has no name here either. Whether anything is new.
    pub fn count(&mut self, book: &Book, used: &BTreeSet<String>, changed: &BTreeSet<String>, now: u64) -> bool {
        let names: BTreeSet<&str> = book.cards.iter().map(|card| card.name.as_str()).collect();
        let before = self.0.len();
        self.0.retain(|name, _| names.contains(name.as_str()));
        let mut is_new = self.0.len() < before;
        for name in names {
            let last = self.0.get(name).copied();
            let mut next = last.unwrap_or(Last { kept: now, used: None });
            if changed.contains(name) {
                next.kept = now;
            }
            if used.contains(name) {
                next.used = Some(now);
            }
            if last != Some(next) {
                self.0.insert(name.into(), next);
                is_new = true;
            }
        }
        is_new
    }

    pub fn asleep(&self, now: u64) -> BTreeSet<String> {
        let sleeps = |last: &Last| now.saturating_sub(last.at()) >= SLEEPS_AFTER;
        let names = self.0.iter().filter(|(_, last)| sleeps(last));
        names.map(|(name, _)| name.clone()).collect()
    }

    pub fn all(&self) -> &BTreeMap<String, Last> {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Page;

    const NOW: u64 = 1_798_540_830;

    fn names(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).into()).collect()
    }

    #[test]
    fn one_that_nobody_needs_for_ninety_days_sleeps() {
        let book = Page::read("- I walk\n## Marta\nMy partner\n## Nora\nMy sister").book;
        let (none, mut needed) = (names(&[]), Needed::default());
        assert!(needed.count(&book, &none, &none, NOW), "they count from now on");
        assert!(!needed.count(&book, &none, &none, NOW + DAY), "and once is enough");
        let later = NOW + 18 * DAY;
        assert!(needed.count(&book, &names(&["Marta", "Theo"]), &none, later));
        let last = |used| Last { kept: NOW, used };
        let marta = [("Marta".into(), last(Some(later))), ("Nora".into(), last(None))];
        assert_eq!(*needed.all(), BTreeMap::from(marta));
        let mut needed = Needed::read(&needed.write());
        assert_eq!(needed.asleep(NOW + 90 * DAY - 1), none);
        assert_eq!(needed.asleep(NOW + 90 * DAY), names(&["Nora"]));
        assert_eq!(needed.asleep(later + 90 * DAY), names(&["Marta", "Nora"]));
        // They name her, or write something else on her card, and she is awake.
        assert!(needed.count(&book, &names(&["Nora"]), &none, later + 90 * DAY));
        assert_eq!(needed.asleep(later + 90 * DAY), names(&["Marta"]));
        assert!(needed.count(&book, &none, &names(&["Marta"]), later + 90 * DAY));
        assert_eq!(needed.asleep(later + 90 * DAY), none);
        let marta = needed.all()["Marta"];
        assert_eq!(marta.used, Some(later), "nobody has used it since");
        // A clock that somebody puts back makes nobody sleep.
        assert_eq!(needed.asleep(NOW), none);
    }

    #[test]
    fn whoever_is_on_no_card_has_no_name_there() {
        let marta = "{\"kept\": 1798540000}";
        let mut needed = Needed::read(&format!(
            "{{\"Marta\": {marta}, \"Nora\": \"soon\", \"Theo\": {marta}}}"
        ));
        let book = Page::read("- I walk\n## Marta\n## Nora").book;
        assert!(needed.count(&book, &names(&[]), &names(&[]), NOW));
        let kept = needed.all().iter().map(|(name, last)| (name.as_str(), last.kept));
        assert_eq!(kept.collect::<Vec<_>>(), [("Marta", 1_798_540_000), ("Nora", NOW)]);
        for none in ["", "[]", "{\"Marta\": 3}", "{\"Marta\": {}}"] {
            assert_eq!(Needed::read(none).write(), "{}\n");
        }
    }

    /// The version before this one wrote a day. It is no day of use.
    #[test]
    fn a_day_from_before_still_counts() {
        let needed = Needed::read("{\"Marta\": \"2026-12-29\"}");
        let noon = Last {
            kept: 1_798_545_600,
            used: None,
        };
        assert_eq!(*needed.all(), BTreeMap::from([("Marta".into(), noon)]));
        assert_eq!(needed.asleep(noon.kept + 90 * DAY), names(&["Marta"]));
    }
}

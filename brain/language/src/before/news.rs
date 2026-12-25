//! What each version of Dardo brought.
//!
//! A new version of Dardo is one entry more, at the top of `VERSIONS`:
//! 1. in `en/news.rs`, with its number, its day, what is new and what is better;
//! 2. the same in `es/news.rs` and every other language, line for line;
//! 3. each line in few words of the user. While a language lacks one, nothing compiles.

use crate::before::learn::{Thing, have_the_same};

pub struct Texts {
    /// Over what a version brought: its number, and when it came.
    pub head: fn(number: &str, when: When) -> String,
    /// Brings the versions before those that one sees at first.
    pub older: &'static str,
    /// Of the signs before what one can do since then, and before what works as it
    /// should: for who hears them.
    pub is_new: &'static str,
    pub is_better: &'static str,
    /// From the newest.
    pub versions: &'static [Version],
}

pub struct Version {
    pub number: &'static str,
    pub date: Date,
    /// What one can do since then.
    pub new: &'static [Thing],
    /// What works since then as it should.
    pub better: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i64,
    pub month: u8,
    pub day: u8,
}

/// A day, as one speaks of it today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Today,
    Yesterday,
    ThisYear(Date),
    YearsAgo(Date),
}

pub(crate) const fn on(year: i64, month: u8, day: u8) -> Date {
    Date { year, month, day }
}

impl Date {
    /// `today`: in days since 1970, where the user is.
    pub fn seen_from(self, today: i64) -> When {
        let new_year = on(self.year + 1, 1, 1);
        match today - self.days() {
            // A clock can be wrong.
            ..=0 => When::Today,
            1 => When::Yesterday,
            _ if today < new_year.days() => When::ThisYear(self),
            _ => When::YearsAgo(self),
        }
    }

    /// Since 1970. Counted in years that begin in March, so the leap day is the last
    /// one.
    fn days(self) -> i64 {
        const BEFORE_1970: i64 = 719_468;
        let (year, month) = match self.month {
            1 | 2 => (self.year - 1, self.month + 9),
            month => (self.year, month - 3),
        };
        let leap_days = year / 4 - year / 100 + year / 400;
        let of_the_year = (153 * i64::from(month) + 2) / 5 + i64::from(self.day) - 1;
        365 * year + leap_days + of_the_year - BEFORE_1970
    }
}

/// Whether two languages have the same versions, with as many lines.
pub(crate) const fn are_alike(one: &[Version], other: &[Version]) -> bool {
    let mut is_so = one.len() == other.len();
    let mut at = 0;
    while is_so && at < one.len() {
        let (this, that) = (&one[at], &other[at]);
        is_so = is_same(this.number, that.number)
            && this.date.year == that.date.year
            && this.date.month == that.date.month
            && this.date.day == that.date.day
            && have_the_same(this.new, that.new)
            && this.better.len() == that.better.len();
        at += 1;
    }
    is_so
}

const fn is_same(one: &str, other: &str) -> bool {
    let (one, other) = (one.as_bytes(), other.as_bytes());
    let mut is_so = one.len() == other.len();
    let mut at = 0;
    while is_so && at < one.len() {
        is_so = one[at] == other[at];
        at += 1;
    }
    is_so
}

//! For how long a number lasts.

use std::time::SystemTime;

use serde::{Deserialize, Serialize};

const DAY: u64 = 24 * 60 * 60;

/// One of the calendar, counted one by one. It begins everywhere at the same moment, so a new
/// number tells nobody where in the world somebody is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Month(u64);

impl Month {
    /// Of the days since 1970, as Howard Hinnant does it (`civil_from_days`): in years that begin
    /// in March, so that the leap day is the last one of its year.
    pub fn of(time: SystemTime) -> Month {
        let since = time.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        let days = since.as_secs() / DAY + 719_468;
        let (era, day) = (days / 146_097, days % 146_097);
        let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
        let day = day - (365 * year + year / 4 - year / 100);
        Month(12 * (400 * era + year) + (5 * day + 2) / 153)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_new_one_begins_on_each_first_day_and_on_no_other() {
        let at = |seconds| Month::of(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds));
        let (Month(mut month), mut day) = (at(0), 0);
        for year in 1970..2410 {
            let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
            let february = if is_leap { 29 } else { 28 };
            for long in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
                for of_it in day..day + long {
                    let ends = [of_it * DAY, (of_it + 1) * DAY - 1].map(at);
                    assert_eq!(ends, [Month(month); 2], "{year}, day {of_it} since 1970");
                }
                (month, day) = (month + 1, day + long);
            }
        }
        assert_eq!(day * DAY, 13_885_084_800, "it has come to the year 2410");
    }

    #[test]
    fn a_clock_before_1970_has_one_too() {
        let before = SystemTime::UNIX_EPOCH - Duration::from_secs(DAY);
        assert_eq!(Month::of(before), Month::of(SystemTime::UNIX_EPOCH));
    }
}

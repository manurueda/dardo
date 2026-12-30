//! Times in words, for whoever looks at them now.

use dardo_app::words::how_often;
use dardo_language::{Date, Texts, Written, texts};

const DAY: f64 = 86_400.0;

/// All in seconds since 1970.
#[derive(Clone, Copy)]
pub struct Clock {
    pub now: f64,
    /// What a clock on the wall here shows more than one in Greenwich, at a
    /// moment.
    pub offset: fn(f64) -> f64,
    /// The user reads 3 in the afternoon as "3:00 PM".
    pub is_twelve_hours: bool,
    /// And the words around it in this one.
    pub language: Option<Written>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    Today,
    Yesterday,
    Earlier,
}

impl Clock {
    /// In days since 1970, where the user is.
    pub fn today(&self) -> i64 {
        self.date(self.now)
    }

    pub fn day(&self, then: f64) -> Day {
        match self.today() - self.date(then) {
            ..=0 => Day::Today,
            1 => Day::Yesterday,
            _ => Day::Earlier,
        }
    }

    pub fn day_name(&self, then: f64) -> String {
        match self.day(then) {
            Day::Today => self.texts().clock.today.into(),
            Day::Yesterday => self.texts().clock.yesterday.into(),
            Day::Earlier => self.date_name(then),
        }
    }

    /// For whoever reads it on another day.
    pub fn date_name(&self, then: f64) -> String {
        let Date { day, month, .. } = date_of(self.date(then));
        self.texts().writing.short_date(day.into(), usize::from(month) - 1)
    }

    /// In a sentence: "December 22", and with its year when that is another one.
    pub fn long_date(&self, then: f64) -> String {
        let Date { year, month, day } = date_of(self.date(then));
        let year = (year != self.this_day().year).then_some(year);
        self.texts().writing.date(day, month, year)
    }

    pub fn this_day(&self) -> Date {
        date_of(self.today())
    }

    pub fn time(&self, then: f64) -> String {
        let [hour, minute] = self.hour_and_minute(then);
        self.texts().writing.time(hour, minute, self.is_twelve_hours)
    }

    /// "until Monday 07:00". Of today it is only the hour.
    pub fn until(&self, then: f64) -> String {
        self.texts().until(
            self.day_of_the_week(then),
            self.hour_and_minute(then),
            self.is_twelve_hours,
        )
    }

    /// "Monday at 07:00", where it stands alone. Of today it is only the hour.
    pub fn at(&self, then: f64) -> String {
        self.texts().at(
            self.day_of_the_week(then),
            self.hour_and_minute(then),
            self.is_twelve_hours,
        )
    }

    /// From 0, which is Monday. `None`: today.
    fn day_of_the_week(&self, then: f64) -> Option<usize> {
        let date = self.date(then);
        // The first day of 1970 was a Thursday.
        (date != self.today()).then(|| (date + 3).rem_euclid(7) as usize)
    }

    /// "Used today at 15:04".
    pub fn used_today(&self, then: f64) -> String {
        self.texts()
            .used_today(self.hour_and_minute(then), self.is_twelve_hours)
    }

    /// How long something was.
    pub fn took(&self, seconds: f64) -> String {
        let Texts { writing, clock, .. } = self.texts();
        // What rounds up to the next unit is said in it.
        if seconds < 9.95 {
            clock.seconds(&writing.number(seconds, 1))
        } else if seconds < 59.5 {
            clock.seconds(&writing.number(seconds, 0))
        } else if seconds < 3570.0 {
            clock.minutes(&writing.number(seconds / 60.0, 0))
        } else {
            clock.hours(&writing.number(seconds / 3600.0, 0))
        }
    }

    /// "10 min": how often something is done, as somebody said it.
    pub fn every(&self, seconds: u32) -> String {
        how_often(seconds, &self.texts().clock)
    }

    /// "4 min": how long until something comes. `every`: how often it does.
    pub fn left(&self, then: f64, every: u32) -> String {
        let clock = &self.texts().clock;
        let left = (then - self.now).max(1.0);
        // Nobody wants to see each second go by. What comes soon again goes by ten of them, but for a while after a turn
        // that came to nothing: then it waits for longer than `every`.
        let every = f64::from(every);
        if every < 120.0 && left < every + 10.0 {
            return clock.seconds(&((left / 10.0).ceil() * 10.0).min(every).to_string());
        }
        match (left / 60.0).ceil() {
            minutes if minutes <= 90.0 => clock.minutes(&minutes.to_string()),
            minutes => clock.hours(&(minutes / 60.0).round().to_string()),
        }
    }

    /// When a clock on the wall says that hour next, and not in a few minutes.
    pub fn next(&self, hour: u32) -> f64 {
        const SOON: f64 = 1800.0;
        let here = self.here(self.now);
        let today = here.div_euclid(DAY) * DAY + f64::from(hour) * 3600.0;
        let next = if today - here < SOON { today + DAY } else { today };
        next - (self.offset)(self.now)
    }

    fn texts(&self) -> &'static Texts {
        texts(self.language)
    }

    fn hour_and_minute(&self, then: f64) -> [u32; 2] {
        let minutes = (self.here(then).rem_euclid(DAY) / 60.0) as u32;
        [minutes / 60, minutes % 60]
    }

    fn here(&self, then: f64) -> f64 {
        then + (self.offset)(then)
    }

    /// In days since 1970.
    fn date(&self, then: f64) -> i64 {
        self.here(then).div_euclid(DAY) as i64
    }
}

/// `days`: since 1970. Counted in years that begin in March, so the leap day is the last one.
fn date_of(days: i64) -> Date {
    const FOUR_CENTURIES: i64 = 146_097;
    let since = days + 719_468;
    let (centuries, day) = (since.div_euclid(FOUR_CENTURIES), since.rem_euclid(FOUR_CENTURIES));
    let year = (day - day / 1460 + day / 36_524 - day / (FOUR_CENTURIES - 1)) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let is_in_the_next = month >= 10;
    Date {
        year: 400 * centuries + year + i64::from(is_in_the_next),
        month: if is_in_the_next { month - 9 } else { month + 3 } as u8,
        day: day as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tuesday, 22 December 2026, 15:04 in Greenwich.
    const NOW: f64 = 1_797_951_840.0;
    const HOUR: f64 = 3600.0;

    fn madrid() -> Clock {
        Clock {
            now: NOW,
            offset: |_| HOUR,
            is_twelve_hours: false,
            language: None,
        }
    }

    fn in_spanish(clock: Clock) -> Clock {
        Clock {
            language: Written::of("es"),
            ..clock
        }
    }

    #[test]
    fn what_comes_says_how_long_that_is_and_not_each_second() {
        let left = |seconds: f64, every: u32| madrid().left(NOW + seconds, every);
        assert_eq!(
            [600.0, 599.0, 61.0, 59.0, 0.0].map(|left_| left(left_, 600)),
            ["10 min", "10 min", "2 min", "1 min", "1 min"]
        );
        assert_eq!(
            [30.0, 21.0, 9.0, -4.0].map(|left_| left(left_, 30)),
            ["30 s", "30 s", "10 s", "10 s"]
        );
        // After a turn that came to nothing.
        assert_eq!(
            [960.0, 480.0, 70.0, 60.4].map(|left_| left(left_, 60)),
            ["16 min", "8 min", "2 min", "60 s"]
        );
        assert_eq!(
            [5400.0, 5401.0, 40_000.0].map(|left_| left(left_, 86_400)),
            ["90 min", "2 h", "11 h"]
        );
        assert_eq!(
            [45, 90, 5400, 7200].map(|every| madrid().every(every)),
            ["45 s", "90 s", "90 min", "2 h"]
        );
    }

    #[test]
    fn the_next_evening_is_where_the_user_is() {
        // It is four minutes after four there.
        let next = |hour: u32| madrid().next(hour);
        assert_eq!(madrid().time(next(22)), "22:00");
        assert_eq!(
            (next(22) - NOW, next(16) - NOW),
            (5.0 * HOUR + 56.0 * 60.0, 23.0 * HOUR + 56.0 * 60.0)
        );
    }

    #[test]
    fn a_day_ends_at_midnight_where_the_user_is() {
        let clock = madrid();
        assert_eq!(clock.time(NOW), "16:04");
        let midnight = NOW - 16.0 * HOUR - 4.0 * 60.0;
        assert_eq!(clock.day(midnight), Day::Today);
        assert_eq!(clock.day(midnight - 1.0), Day::Yesterday);
        assert_eq!(clock.day(midnight - DAY - 1.0), Day::Earlier);
        assert_eq!(clock.day_name(midnight - 1.0), "Yesterday");
        assert_eq!(clock.day_name(midnight - DAY - 1.0), "Dec 20");
        let clock = in_spanish(clock);
        assert_eq!(clock.day_name(NOW), "Hoy");
        assert_eq!(clock.day_name(midnight - 1.0), "Ayer");
        assert_eq!(clock.day_name(midnight - DAY - 1.0), "20 dic");
        // A clock that was put right since then.
        assert_eq!(clock.day(NOW + 5.0), Day::Today);
    }

    #[test]
    fn a_day_of_another_season_has_its_own_offset() {
        let new_york = Clock {
            now: NOW,
            offset: |then| {
                if then > 1_793_500_000.0 {
                    -5.0 * HOUR
                } else {
                    -4.0 * HOUR
                }
            },
            is_twelve_hours: true,
            language: None,
        };
        assert_eq!(new_york.time(NOW), "10:04 AM");
        assert_eq!(in_spanish(new_york).time(NOW), "10:04 a. m.");
        assert_eq!(new_york.time(1_782_057_600.0), "12:00 PM");
        assert_eq!(new_york.day_name(1_782_057_600.0), "Jun 21");
    }

    #[test]
    fn it_says_until_when_with_the_day_unless_that_is_today() {
        let clock = madrid();
        assert_eq!(clock.until(NOW + 2.0 * HOUR), "until 18:04");
        // It is Tuesday, and midnight is in 7 hours and 56 minutes.
        let midnight = NOW + 8.0 * HOUR - 4.0 * 60.0;
        assert_eq!(clock.until(midnight - 60.0), "until 23:59");
        assert_eq!(clock.until(midnight), "until Wednesday 00:00");
        let monday = midnight + 5.0 * DAY + 7.0 * HOUR;
        assert_eq!(clock.until(monday), "until Monday 07:00");
        assert_eq!(in_spanish(clock).until(monday), "hasta el lunes a las 7:00");
        let new_york = Clock {
            offset: |_| -5.0 * HOUR,
            is_twelve_hours: true,
            ..clock
        };
        assert_eq!(new_york.until(monday), "until Monday 1:00 AM");
        assert_eq!(in_spanish(new_york).until(monday), "hasta el lunes a la 1:00 a. m.");
    }

    #[test]
    fn how_long_it_was() {
        for (seconds, english, spanish) in [
            (0.44, "0.4 s", "0,4 s"),
            (9.94, "9.9 s", "9,9 s"),
            (9.96, "10 s", "10 s"),
            (59.7, "1 min", "1 min"),
            (95.0, "2 min", "2 min"),
            (3580.0, "1 h", "1 h"),
            (7400.0, "2 h", "2 h"),
        ] {
            let read = [madrid(), in_spanish(madrid())].map(|clock| clock.took(seconds));
            assert_eq!(read, [english, spanish], "{seconds}");
        }
    }

    #[test]
    fn every_day_has_its_date() {
        for (date, day, month) in [
            (0, 1, "Jan"),
            (59, 1, "Mar"),
            (19_782, 29, "Feb"),
            (19_783, 1, "Mar"),
            (20_088, 31, "Dec"),
        ] {
            let name = madrid().date_name(date as f64 * DAY);
            assert_eq!(name, format!("{month} {day}"));
        }
    }

    #[test]
    fn a_day_in_a_sentence_has_its_year_when_that_is_another_one() {
        assert_eq!(madrid().this_day().to_string(), "2026-12-22");
        let (new_year, eve) = (NOW - 355.0 * DAY, NOW - 356.0 * DAY);
        let read = [madrid(), in_spanish(madrid())].map(|clock| [new_year, eve].map(|day| clock.long_date(day)));
        assert_eq!(read[0], ["January 1", "December 31, 2025"]);
        assert_eq!(read[1], ["1 de enero", "31 de diciembre de 2025"]);
    }
}

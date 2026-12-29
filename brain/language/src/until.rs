//! How often, and until when: the hour, and before it the day, unless that is today.

use crate::Texts;
use crate::written::clock::{self, Until};

/// From Monday on.
const DAYS: [fn(&Until, u64, &str) -> String; 7] = [
    Until::monday,
    Until::tuesday,
    Until::wednesday,
    Until::thursday,
    Until::friday,
    Until::saturday,
    Until::sunday,
];

impl clock::Texts {
    /// "30 s", "10 min", "2 h": how often something goes on by itself, as somebody said it. Never "1 min" or "1 h": what
    /// some languages put before it goes only with more than one of them ("Alle 60 min", "Toutes les 60 s").
    pub fn how_often(&self, seconds: u32) -> String {
        let whole = |unit: u32| (seconds > unit && seconds.is_multiple_of(unit)).then(|| (seconds / unit).to_string());
        if let Some(hours) = whole(3600) {
            self.hours(&hours)
        } else if let Some(minutes) = whole(60) {
            self.minutes(&minutes)
        } else {
            self.seconds(&seconds.to_string())
        }
    }
}

impl Texts {
    /// "until Monday 7:00 AM". `day`: of the week, from 0, which is Monday. `None`: today.
    /// `hour`: from 0 to 23.
    pub fn until(&self, day: Option<usize>, [hour, minute]: [u32; 2], is_twelve_hours: bool) -> String {
        let time = self.writing.time(hour, minute, is_twelve_hours);
        // The number that they read has to go with the words around it: it is "hasta la 1:00"
        // and "hasta las 13:00".
        let hour = self.writing.hour(hour, is_twelve_hours).into();
        let until = &self.clock.until;
        match day {
            Some(day) => DAYS[day % 7](until, hour, &time),
            None => until.today(hour, &time),
        }
    }

    /// "Used today at 15:04", of a card that they have. `hour`: from 0 to 23.
    pub fn used_today(&self, [hour, minute]: [u32; 2], is_twelve_hours: bool) -> String {
        let time = self.writing.time(hour, minute, is_twelve_hours);
        // As above: "a la 1:00" and "a las 13:00".
        let hour = self.writing.hour(hour, is_twelve_hours).into();
        self.window.used_today(hour, &time)
    }
}

#[cfg(test)]
mod tests {
    use crate::Written;

    #[test]
    fn each_day_of_the_week_has_its_name() {
        for language in Written::all() {
            let (code, texts) = (language.code(), language.texts());
            let time = texts.writing.time(7, 0, false);
            let until = |day| texts.until(day, [7, 0], false);
            let days: Vec<_> = (0..7).map(|day| until(Some(day))).collect();
            for (place, day) in days.iter().enumerate() {
                assert!(day.contains(&time) && !days[..place].contains(day), "{code}: {day}");
                assert!(until(None).len() < day.len(), "{code}: today is only the hour");
            }
        }
    }

    #[test]
    fn one_o_clock_is_a_single_hour_in_spanish() {
        let texts = Written::of("es").unwrap().texts();
        for (day, time, is_twelve_hours, says) in [
            (None, [1, 0], false, "hasta la 1:00"),
            (None, [10, 0], false, "hasta las 10:00"),
            (None, [13, 0], false, "hasta las 13:00"),
            (Some(0), [7, 0], false, "hasta el lunes a las 7:00"),
            (Some(6), [13, 30], true, "hasta el domingo a la 1:30 p. m."),
        ] {
            assert_eq!(texts.until(day, time, is_twelve_hours), says);
        }
        for (time, says) in [([1, 5], "Usada hoy a la 1:05"), ([13, 5], "Usada hoy a las 13:05")] {
            assert_eq!(texts.used_today(time, false), says);
        }
        assert_eq!(crate::ENGLISH.until(Some(2), [0, 5], true), "until Wednesday 12:05 AM");
    }
}

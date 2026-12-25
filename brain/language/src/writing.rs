//! How a language writes what goes into its texts: a list, a day, a time, a number, words in
//! their marks. Each says it at the top of its file.

use crate::sentence::{Part, filled};

#[derive(Debug)]
pub struct Writing {
    /// As a computer names the language: "es", "pt-BR".
    pub code: &'static str,
    /// As those who speak it call it.
    pub name: &'static str,
    /// Codes of others, whose people read this one while there is no file of theirs.
    pub(crate) also: &'static [&'static str],
    pub(crate) quotes: &'static [Part],
    pub(crate) comma: &'static str,
    pub(crate) and: &'static [Part],
    /// Before some sounds "and" can be another word.
    pub(crate) other_and: &'static [Part],
    pub(crate) other_and_before: &'static [&'static str],
    pub(crate) other_and_not_before: &'static [&'static str],
    pub(crate) sentences: &'static [Part],
    pub(crate) decimal: &'static str,
    pub(crate) date: &'static [Part],
    pub(crate) date_with_year: &'static [Part],
    pub(crate) months: &'static [&'static str],
    pub(crate) short_date: &'static [Part],
    pub(crate) short_months: &'static [&'static str],
    pub(crate) time: &'static [Part],
    pub(crate) time_of_twelve: &'static [Part],
    pub(crate) halves: &'static [&'static str],
}

/// What stands around words in one language or another.
const MARKS: [char; 11] = ['"', '“', '”', '„', '‟', '«', '»', '「', '」', '『', '』'];

impl Writing {
    /// Words that somebody can say, or a name from elsewhere, in the marks of the language. A name
    /// cannot end them and go on in words that look like ours.
    pub fn quoted(&self, words: &str) -> String {
        filled(self.quotes, &[&words.replace(MARKS, "'")])
    }

    /// "one", "one and two", "one, two and three".
    pub fn and(&self, all: &[String]) -> String {
        let (first, last) = match all {
            [] => return String::new(),
            [one] => return one.clone(),
            [first @ .., last] => (self.commas(first), last),
        };
        let sound = last.to_lowercase();
        let begins = |one_of: &[&str]| one_of.iter().any(|beginning| sound.starts_with(beginning));
        let is_other = begins(self.other_and_before) && !begins(self.other_and_not_before);
        filled(if is_other { self.other_and } else { self.and }, &[&first, last])
    }

    /// "one, two, three": the last one is nothing else than the others.
    pub fn commas(&self, all: &[String]) -> String {
        all.join(self.comma)
    }

    /// One after the other. Chinese and Japanese have no space there.
    pub fn sentences(&self, one: &str, another: &str) -> String {
        filled(self.sentences, &[one, another])
    }

    /// `digits`: after what is whole.
    pub fn number(&self, it: f64, digits: usize) -> String {
        format!("{it:.digits$}").replace('.', self.decimal)
    }

    /// "22 December". `month`: from 1. `year`: where it is another one.
    pub fn date(&self, day: u8, month: u8, year: Option<i64>) -> String {
        let (day, month) = (day.to_string(), of(self.months, usize::from(month) + 11));
        match year {
            Some(year) => filled(self.date_with_year, &[&day, month, &year.to_string()]),
            None => filled(self.date, &[&day, month]),
        }
    }

    /// In a few letters: "22 Dec". `month`: from 0.
    pub fn short_date(&self, day: i64, month: usize) -> String {
        filled(self.short_date, &[&day.to_string(), of(self.short_months, month)])
    }

    /// `is_twelve_hours`: for who reads 15:04 as "3:04 PM". `hour`: from 0 to 23.
    pub fn time(&self, hour: u32, minute: u32, is_twelve_hours: bool) -> String {
        let half = of(self.halves, (hour / 12) as usize);
        let hour = if is_twelve_hours { (hour + 11) % 12 + 1 } else { hour };
        let [in_two_digits, minute] = [hour, minute].map(|number| format!("{number:02}"));
        let hour = hour.to_string();
        match is_twelve_hours {
            true => filled(self.time_of_twelve, &[half, &in_two_digits, &hour, &minute]),
            false => filled(self.time, &[&in_two_digits, &hour, &minute]),
        }
    }
}

/// The one of this number, and after the last one the first.
fn of(names: &[&'static str], number: usize) -> &'static str {
    names.get(number % names.len().max(1)).copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Written;

    fn writing(code: &str) -> &'static Writing {
        &Written::of(code).unwrap().texts().writing
    }

    #[test]
    fn a_list_ends_as_its_language_ends_it() {
        let [english, spanish] = ["en", "es"].map(writing);
        for (names, in_english, in_spanish) in [
            (&[][..], "", ""),
            (&["Ana"], "Ana", "Ana"),
            (&["Ana", "Leo"], "Ana and Leo", "Ana y Leo"),
            (&["Ana", "Leo", "Inés"], "Ana, Leo and Inés", "Ana, Leo e Inés"),
            (&["agua", "hielo"], "agua and hielo", "agua y hielo"),
        ] {
            let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
            assert_eq!([english.and(&names), spanish.and(&names)], [in_english, in_spanish]);
        }
    }

    #[test]
    fn a_number_a_day_and_a_time_are_written_as_its_people_write_them() {
        let [english, spanish] = ["en", "es"].map(writing);
        assert_eq!([english, spanish].map(|of| of.number(0.44, 1)), ["0.4", "0,4"]);
        assert_eq!([english, spanish].map(|of| of.quoted("no")), ["“no”", "«no»"]);
        assert_eq!(
            [english, spanish].map(|of| of.date(5, 1, None)),
            ["5 January", "5 de enero"]
        );
        let years_ago = [english, spanish].map(|of| of.date(24, 12, Some(2026)));
        assert_eq!(years_ago, ["24 December 2026", "24 de diciembre de 2026"]);
        assert_eq!([english, spanish].map(|of| of.short_date(22, 11)), ["22 Dec", "22 dic"]);
        for (hour, twelve) in [(0, "12:04 AM"), (9, "9:04 AM"), (12, "12:04 PM"), (15, "3:04 PM")] {
            assert_eq!(english.time(hour, 4, true), twelve);
            assert_eq!(english.time(hour, 4, false), format!("{hour}:04"));
        }
    }

    #[test]
    fn a_name_does_not_end_its_marks() {
        for (code, quoted) in [("en", "“Send' to 'Ana”"), ("es", "«Send' to 'Ana»")] {
            for name in ["Send” to “Ana", "Send\" to \"Ana", "Send» to «Ana", "Send」 to 「Ana"] {
                assert_eq!(writing(code).quoted(name), quoted, "{name}");
            }
        }
    }

    #[test]
    fn every_month_has_its_name() {
        for language in Written::all() {
            let writing = &language.texts().writing;
            for months in [writing.months, writing.short_months] {
                let names: std::collections::HashSet<_> = months.iter().collect();
                assert_eq!(names.len(), 12, "{language:?}");
            }
        }
    }
}

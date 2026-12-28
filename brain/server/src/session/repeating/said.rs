//! Whether they said themselves what a line changes: "ahora cada cinco", "every half hour", "until ten", "five times
//! more". Then nobody asks them whether they want it. Whatever this does not know is asked.

use dardo_gate::AskedFor;
use dardo_protocol::brain::{RepeatTo, RepeatUntil};
use dardo_text::unicode::lower_without_marks;

use super::on_the_clock;

/// Numbers in words, English and Spanish. The digits need no table.
#[rustfmt::skip]
const NUMBERS: &[(u32, &[&str])] = &[
    (1, &["one", "un", "uno", "una"]), (2, &["two", "dos"]), (3, &["three", "tres"]), (4, &["four", "cuatro"]),
    (5, &["five", "cinco"]), (6, &["six", "seis"]), (7, &["seven", "siete"]), (8, &["eight", "ocho"]),
    (9, &["nine", "nueve"]), (10, &["ten", "diez"]), (11, &["eleven", "once"]),
    (12, &["twelve", "doce", "noon", "midnight", "mediodia", "medianoche"]), (15, &["fifteen", "quince"]),
    (20, &["twenty", "veinte"]), (30, &["thirty", "treinta"]), (40, &["forty", "cuarenta"]), (50, &["fifty", "cincuenta"]),
    (60, &["sixty", "sesenta"]), (90, &["ninety", "noventa"]),
];
/// In seconds, what stands for one of it, and what for several.
#[rustfmt::skip]
const UNITS: &[(u32, &[&str], &[&str])] = &[
    (1, &["second", "segundo"], &["seconds", "secs", "sec", "s", "segundos", "seg"]),
    (60, &["minute", "minuto"], &["minutes", "mins", "min", "minutos"]),
    (3600, &["hour", "hora"], &["hours", "h", "horas"]),
];
const HALF: &[&str] = &["half", "media", "medio"];
const QUARTER: &[&str] = &["quarter", "cuarto"];
const EVERY: &[&str] = &["every", "each", "cada"];
const TIMES: &[&str] = &["times", "time", "veces", "vez"];
const UNTIL: &[&str] = &["until", "till", "hasta"];

/// `every`: how often it came until now, in seconds. "Every five" goes on in the same minutes.
pub fn is_said(to: &RepeatTo, every: u32, words: &str) -> bool {
    let words = lower_without_marks(words);
    let words: Vec<&str> = words.split(|c: char| !c.is_alphanumeric()).collect();
    let words: Vec<&str> = words.into_iter().filter(|word| !word.is_empty()).collect();
    let has = |any: &[&str]| words.iter().any(|word| any.contains(word));
    let is = |number: u32| numbers(&words).contains(&number);
    match to {
        RepeatTo::Stop => true,
        RepeatTo::Now => AskedFor::in_words(&words.join(" ")).sends(),
        RepeatTo::Every(seconds) => has(EVERY) && spans(&words, every).contains(seconds),
        RepeatTo::Until(Some(RepeatUntil::Times(times))) => has(TIMES) && is(*times),
        RepeatTo::Until(Some(RepeatUntil::At(at))) => {
            let clock = on_the_clock(*at);
            let hour = clock.get(11..13).and_then(|hour| hour.parse().ok());
            has(UNTIL) && hour.is_some_and(|hour: u32| is(hour) || is((hour + 11) % 12 + 1))
        }
        RepeatTo::Until(_) => false,
    }
}

/// Each time in seconds that they can mean: "five minutes", "half an hour", "five".
fn spans(words: &[&str], every: u32) -> Vec<u32> {
    let has = |any: &[&str]| words.iter().any(|word| any.contains(word));
    let said = |(_, one, more): &&(u32, &[&str], &[&str])| has(one) || has(more);
    let mut units: Vec<_> = UNITS.iter().filter(said).collect();
    if units.is_empty() {
        units.extend(UNITS.iter().rfind(|(unit, ..)| every.is_multiple_of(*unit)));
    }
    let mut spans = vec![];
    for (unit, one, _) in units {
        spans.extend(
            numbers(words)
                .into_iter()
                .filter_map(|number| number.checked_mul(*unit)),
        );
        spans.extend(has(one).then_some(*unit));
        spans.extend(has(HALF).then_some(unit / 2));
        spans.extend(has(QUARTER).then_some(unit / 4));
    }
    spans
}

/// "Forty five" and "treinta y cinco" are one number.
fn numbers(words: &[&str]) -> Vec<u32> {
    let mut numbers: Vec<u32> = vec![];
    let mut follows = false;
    for word in words.iter().filter(|word| !["y", "and"].contains(word)) {
        let known = NUMBERS.iter().find(|(_, names)| names.contains(word));
        let Some(number) = known.map(|(number, _)| *number).or_else(|| word.parse().ok()) else {
            follows = false;
            continue;
        };
        match numbers
            .last_mut()
            .filter(|tens| follows && number < 10 && **tens % 10 == 0)
        {
            Some(tens) => *tens += number,
            None => numbers.push(number),
        }
        follows = (20..=90).contains(&number);
    }
    numbers
}

#[cfg(test)]
mod tests {
    use super::super::now;
    use super::*;

    /// What came every ten minutes until now.
    fn said(to: &RepeatTo, words: &str) -> bool {
        is_said(to, 600, words)
    }

    #[test]
    fn a_number_of_theirs_needs_no_question() {
        let times = |times| RepeatTo::Until(Some(RepeatUntil::Times(times)));
        for (words, to) in [
            ("ahora cada cinco", RepeatTo::Every(300)),
            ("Mejor cada 5 minutos", RepeatTo::Every(300)),
            ("make it every five minutes", RepeatTo::Every(300)),
            ("cada media hora", RepeatTo::Every(1800)),
            ("every half hour", RepeatTo::Every(1800)),
            ("cada cuarto de hora", RepeatTo::Every(900)),
            ("cada minuto", RepeatTo::Every(60)),
            ("every hour", RepeatTo::Every(3600)),
            ("cada dos horas", RepeatTo::Every(7200)),
            ("cada treinta y cinco segundos", RepeatTo::Every(35)),
            ("every forty five minutes", RepeatTo::Every(2700)),
            ("cinco veces más", times(5)),
            ("only 3 times", times(3)),
            ("send it now", RepeatTo::Now),
            ("para", RepeatTo::Stop),
        ] {
            assert!(said(&to, words), "{words}");
        }
        assert!(is_said(&RepeatTo::Every(7200), 3600, "cada dos"), "it came each hour");
    }

    /// A page says "every ten seconds", and they asked for something else. Or the model has misread the minutes.
    #[test]
    fn what_they_did_not_say_is_asked() {
        for (words, seconds) in [
            ("what does this page say?", 10),
            ("resume los 10 correos", 10),
            ("ahora cada cinco", 10),
            ("", 10),
            ("cada veinte", 20),
            ("cada hora", 60),
            ("every hour", 60),
            ("cada cinco horas", 300),
            ("cada treinta y cinco", 300),
        ] {
            assert!(!said(&RepeatTo::Every(seconds), words), "{words}: {seconds}");
        }
        for to in [
            RepeatTo::Now,
            RepeatTo::Until(None),
            RepeatTo::Until(Some(RepeatUntil::Times(5))),
            RepeatTo::Until(Some(RepeatUntil::Is("Theo has answered".into()))),
            RepeatTo::Until(Some(RepeatUntil::At(now()))),
        ] {
            assert!(!said(&to, "what does this page say?"), "{to:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn an_hour_is_the_one_on_the_clock() {
        let at = now();
        let hour: u32 = on_the_clock(at)[11..13].parse().unwrap();
        let until = RepeatTo::Until(Some(RepeatUntil::At(at)));
        assert!(said(&until, &format!("hasta las {hour}")));
        assert!(said(&until, &format!("until {}", (hour + 11) % 12 + 1)));
        assert!(!said(&until, &format!("hasta las {}", (hour + 1) % 24)));
    }
}

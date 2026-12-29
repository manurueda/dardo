//! The only question about a message that goes out again and again by itself: who gets it, in which app, how often, until
//! when, and what it says.

use dardo_language::Texts;
use dardo_lines::repeating::{Message, Words};
use dardo_protocol::brain::RepeatUntil;
use dardo_repeat::{Wish, says_the_same};

use super::on_the_clock;
use super::watching::is_so;

/// What they say yes to comes first, and when it ends comes last. It has to stand on its card as a whole: see
/// [`Client::fits`](crate::session::client::Client::fits).
pub fn question(texts: &Texts, wish: &Wish, message: &Message) -> String {
    let (says, writing) = (&texts.repeats, &texts.writing);
    let Message { to, app, words } = message;
    let text = what_goes_out(texts, words);
    let time = texts.clock.how_often(wish.every);
    let sees = wish.is.as_ref().map(|_| writing.quoted(&is_so(texts, wish)));
    match (sees, wish.until()) {
        (Some(sees), _) if wish.then.is_some() && wish.always => says.send_each_so(app, &text, &sees, to),
        (Some(sees), _) if wish.then.is_some() => says.send_once_so(app, &text, &sees, to),
        (Some(sees), _) if !wish.always => says.send_until_so(app, &text, &time, &sees, to),
        (_, Some(RepeatUntil::At(at))) => {
            let [hour, minute] = hour_of(at);
            let end = writing.time(hour, minute, false);
            says.send_until(hour.into(), app, &end, &text, &time, to)
        }
        (_, Some(RepeatUntil::Times(times))) => says.send_times(u64::from(times), app, &text, &time, to),
        _ => says.send_on(app, &text, &time, to),
    }
}

/// The next one once so many have gone out: see [`dardo_repeat::ONE_YES`].
pub fn one_more(texts: &Texts, message: &Message, times: u32) -> String {
    let Message { to, app, words } = message;
    let text = what_goes_out(texts, words);
    texts.repeats.go_on(u64::from(times), app, &text, to)
}

fn what_goes_out(texts: &Texts, words: &Words) -> String {
    match words {
        Words::Same(words) => texts.writing.quoted(words),
        Words::New(what) => texts.repeats.new_words(&texts.writing.quoted(what)),
    }
}

/// The hour and the minute at which it ends: it is never more than a day away.
fn hour_of(at: f64) -> [u32; 2] {
    let clock = on_the_clock(at);
    let (hour, minute) = clock[11..].split_once(':').unwrap_or_default();
    [hour, minute].map(|part| part.parse().unwrap_or_default())
}

/// Whoever the words name, besides the app: "Ada" in "Answer Ada that I am late", and "Ada Lind" as one. The word that
/// begins a sentence is no name, for all that anybody knows.
pub fn names(words: &str, app: &str) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for sentence in words.split(['.', '?', '!', ':', '¿', '¡', '\n']) {
        let mut goes_on = false;
        for word in sentence.split_whitespace().skip(1) {
            let name = word.trim_matches(|c: char| !c.is_alphanumeric());
            let is_name = name.chars().next().is_some_and(char::is_uppercase) && name.chars().count() > 1;
            match names.last_mut().filter(|_| goes_on && is_name) {
                Some(last) => *last = format!("{last} {name}"),
                None if is_name => names.push(name.to_owned()),
                None => {}
            }
            goes_on = is_name && word.ends_with(char::is_alphanumeric);
        }
    }
    names.retain(|name| !says_the_same(name, app));
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;
    use dardo_protocol::brain::RepeatKind;
    use dardo_repeat::Wish;

    use super::super::now;
    use super::*;

    fn wish(line: &str) -> (Wish, Message) {
        let line = dardo_lines::testing::line(line);
        let dardo_lines::Verb::Repeat(dardo_lines::repeating::Repeating::Begins(every)) = line.verb else {
            panic!("{line:?}")
        };
        let message = every.sends.clone().unwrap();
        (Wish::of(*every, |_, _| now()), message)
    }

    #[tokio::test(start_paused = true)]
    async fn they_hear_who_gets_it_where_how_often_and_until_when() {
        let texts = Written::of("es").unwrap().texts();
        let to = r#"to "Marta" by "WhatsApp" saying "¿Cómo vas?""#;
        let says = |line: &str| {
            let (wish, message) = wish(line);
            question(texts, &wish, &message)
        };
        for (line, asks) in [
            (
                format!(r#"every 600 do "Pregunta a Marta" until "Marta ha contestado" {to}"#),
                "¿Envío «¿Cómo vas?» a Marta en WhatsApp cada 10 min sin preguntar, hasta ver «Marta ha contestado»?",
            ),
            (
                format!(r#"every 600 do "Pregunta a Marta" {to}"#),
                "¿Envío «¿Cómo vas?» a Marta en WhatsApp cada 10 min sin preguntar, hasta que lo pares?",
            ),
            (
                format!(r#"every 600 do "Pregunta a Marta" times 5 {to}"#),
                "¿Envío «¿Cómo vas?» a Marta en WhatsApp 5 veces, cada 10 min, sin preguntar?",
            ),
            (
                format!(r#"every 60 look "Mira si ya está" until "Ya está" then "Avisa a Marta" {to}"#),
                "¿Envío «¿Cómo vas?» a Marta en WhatsApp sin preguntar, cuando vea «Ya está»?",
            ),
            (
                format!(r#"every 60 look "Mira si ya está" until "Ya está" then "Avisa a Marta" always {to}"#),
                "¿Envío «¿Cómo vas?» a Marta en WhatsApp sin preguntar, cada vez que vea «Ya está»?",
            ),
            (
                r#"every 3600 do "Manda a Ana las ventas de hoy" to "Ana" by "Slack" about "las ventas de hoy""#.into(),
                "¿Envío algo sobre «las ventas de hoy» a Ana en Slack cada 60 min sin preguntar, hasta que lo pares?",
            ),
        ] {
            assert_eq!(says(&line), asks, "{line}");
        }
        let until = says(&format!(r#"every 600 do "Pregunta a Marta" until 22:00 {to}"#));
        let clock = on_the_clock(now());
        assert!(until.contains(clock[11..].trim_start_matches('0')), "{until}");
        let ends = if clock[11..].starts_with("01") {
            " hasta la "
        } else {
            " hasta las "
        };
        assert!(until.contains(ends), "{until}");
    }

    #[test]
    fn a_name_is_what_has_a_capital_inside_a_sentence() {
        for (words, who) in [
            ("Answer Ada that I am late", &["Ada"][..]),
            ("Envía a Marta: ¿cómo vas?", &["Marta"]),
            ("Escribe a Ada Lind que llego tarde", &["Ada Lind"]),
            ("Tell Ada, Theo and Nora the numbers", &["Ada", "Theo", "Nora"]),
            ("Send the report to Theo by Mail", &["Theo"]),
            ("Reload the page", &[]),
            ("send it to everybody", &[]),
        ] {
            assert_eq!(names(words, "Mail"), who, "{words}");
        }
    }

    #[test]
    fn a_question_has_no_kind_of_its_own() {
        assert_eq!(
            wish(r#"every 60 do "Ask" to "Ada" by "Mail" saying "Hi""#).0.kind,
            RepeatKind::Does
        );
    }
}

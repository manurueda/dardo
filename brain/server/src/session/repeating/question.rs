//! The only question about a message that goes out again and again by itself: who gets it, in which app, how often, until
//! when, and what it says.

use std::iter;

use dardo_language::Texts;
use dardo_lines::repeating::{Message, Words};
use dardo_protocol::ToSend;
use dardo_protocol::brain::RepeatUntil;
use dardo_repeat::{ONE_YES, Wish, says_the_same};

use super::on_the_clock;
use super::watching::is_so;

/// What they say yes to comes first, and when it ends comes last. It has to stand on its card as a whole, so here it is
/// twice: in one sentence, and in parts for a card with more room. See [`Client::fits`](crate::session::client::Client::fits).
pub fn question(texts: &Texts, wish: &Wish, message: &Message) -> (String, ToSend) {
    let (says, writing) = (&texts.repeats, &texts.writing);
    let Message { to, app, words } = message;
    let text = what_goes_out(texts, words);
    let time = texts.clock.how_often(wish.every);
    let sees = wish.is.as_ref().map(|_| writing.quoted(&is_so(texts, wish)));
    let (sentence, how) = match (sees, wish.until()) {
        (Some(sees), _) if wish.then.is_some() && wish.always => {
            (says.send_each_so(app, &text, &sees, to), says.card_each_so(&sees))
        }
        (Some(sees), _) if wish.then.is_some() => (says.send_once_so(app, &text, &sees, to), says.card_once_so(&sees)),
        (Some(sees), _) if !wish.always => (
            says.send_until_so(app, &text, &time, &sees, to),
            says.card_until_so(&time, &sees),
        ),
        (_, Some(RepeatUntil::At(at))) => {
            let [hour, minute] = hour_of(at);
            let end = writing.time(hour, minute, false);
            let hour = u64::from(hour);
            (
                says.send_until(hour, app, &end, &text, &time, to),
                says.card_until(hour, &end, &time),
            )
        }
        (_, Some(RepeatUntil::Times(times))) => {
            let times = u64::from(times);
            (
                says.send_times(times, app, &text, &time, to),
                says.card_times(times, &time),
            )
        }
        _ => (says.send_on(app, &text, &time, to), says.card_on(&time)),
    };
    let asks_again = goes_beyond(wish).then(|| says.card_asks_again(ONE_YES.into()));
    let how = iter::once(how).chain(asks_again).collect();
    (sentence, in_parts(texts, message, how, says.card_asks))
}

/// The next one once so many have gone out: see [`ONE_YES`].
pub fn one_more(texts: &Texts, message: &Message, times: u32) -> (String, ToSend) {
    let (says, times) = (&texts.repeats, u64::from(times));
    let Message { to, app, words } = message;
    let sentence = says.go_on(times, app, &what_goes_out(texts, words), to);
    let how = vec![says.card_sent(times)];
    (sentence, in_parts(texts, message, how, says.card_goes_on))
}

/// More may go out than one yes is good for.
fn goes_beyond(wish: &Wish) -> bool {
    match wish.until() {
        Some(RepeatUntil::Times(times)) => times > ONE_YES,
        _ => wish.then.is_none() || wish.always,
    }
}

fn in_parts(texts: &Texts, message: &Message, how: Vec<String>, asks: &str) -> ToSend {
    let says = &texts.repeats;
    ToSend {
        to: says.card_to(&message.to),
        app: message.app.clone(),
        text: match &message.words {
            Words::Same(words) => words.clone(),
            Words::New(what) => says.card_new_words(&texts.writing.quoted(what)),
        },
        how,
        asks: asks.into(),
    }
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
        let ten = "A los 10 mensajes te pregunto si sigo.";
        for (line, asks, how) in [
            (
                format!(r#"every 600 do "Pregunta a Marta" until "Marta ha contestado" {to}"#),
                "¿Envío «¿Cómo vas?» a Marta en WhatsApp cada 10 min sin preguntar, hasta ver «Marta ha contestado»?",
                &["Cada 10 min sin preguntar, hasta ver «Marta ha contestado».", ten][..],
            ),
            (
                format!(r#"every 600 do "Pregunta a Marta" {to}"#),
                "¿Envío «¿Cómo vas?» a Marta en WhatsApp cada 10 min sin preguntar, hasta que lo pares?",
                &["Cada 10 min sin preguntar, hasta que lo pares.", ten],
            ),
            (
                format!(r#"every 600 do "Pregunta a Marta" times 5 {to}"#),
                "¿Envío «¿Cómo vas?» a Marta en WhatsApp 5 veces, cada 10 min, sin preguntar?",
                &["5 veces, cada 10 min, sin preguntar."],
            ),
            (
                format!(r#"every 60 look "Mira si ya está" until "Ya está" then "Avisa a Marta" {to}"#),
                "¿Envío «¿Cómo vas?» a Marta en WhatsApp sin preguntar, cuando vea «Ya está»?",
                &["Sin preguntar, cuando vea «Ya está»."],
            ),
            (
                format!(r#"every 60 look "Mira si ya está" until "Ya está" then "Avisa a Marta" always {to}"#),
                "¿Envío «¿Cómo vas?» a Marta en WhatsApp sin preguntar, cada vez que vea «Ya está»?",
                &["Sin preguntar, cada vez que vea «Ya está».", ten],
            ),
            (
                r#"every 3600 do "Manda a Ana las ventas de hoy" to "Ana" by "Slack" about "las ventas de hoy""#.into(),
                "¿Envío algo sobre «las ventas de hoy» a Ana en Slack cada 60 min sin preguntar, hasta que lo pares?",
                &["Cada 60 min sin preguntar, hasta que lo pares.", ten],
            ),
        ] {
            let (sentence, parts) = says(&line);
            assert_eq!(sentence, asks);
            assert_eq!(parts.how, *how, "{line}");
        }
        // Nobody quotes the message where it stands alone, and a sentence begins there.
        let (_, parts) = says(&format!(r#"every 600 do "Pregunta a Marta" times 11 {to}"#));
        let [who, app, text, asks] = [parts.to, parts.app, parts.text, parts.asks];
        assert_eq!(
            [&*who, &*app, &*text, &*asks],
            ["Para Marta", "WhatsApp", "¿Cómo vas?", "¿Lo envío?"]
        );
        assert_eq!(
            parts.how,
            ["11 veces, cada 10 min, sin preguntar.", ten],
            "one yes is good for ten"
        );
        let (_, parts) = says(r#"every 3600 do "Manda las ventas" to "Ana" by "Slack" about "las ventas de hoy""#);
        assert_eq!(parts.text, "Algo sobre «las ventas de hoy»");
        let (until, parts) = says(&format!(r#"every 600 do "Pregunta a Marta" until 22:00 {to}"#));
        let clock = on_the_clock(now());
        assert!(until.contains(clock[11..].trim_start_matches('0')), "{until}");
        let ends = if clock[11..].starts_with("01") {
            " hasta la "
        } else {
            " hasta las "
        };
        assert!(
            until.contains(ends) && parts.how[0].contains(ends),
            "{until} {:?}",
            parts.how
        );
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

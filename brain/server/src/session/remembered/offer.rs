//! What a model would have kept, and nobody had asked it to. They are asked, once, when every word of it is theirs and
//! their yes takes nothing away that they had told Dardo before.

use std::iter;

use dardo_data::today;
use dardo_kernel::Config;
use dardo_kernel::config::Book;
use dardo_knows::{Change, New};
use dardo_lines::quote;
use dardo_text::text::{len, squash};

use super::by_name::{goes_by, strange, theirs};
use super::own_words::not_theirs;
use super::{NEVER_KEPT, NO_MEMORY, after, holds, wants_it_kept};
use crate::session::asked::Theirs;

/// In characters. The line beside the pointer has room for so many.
const LONGEST: usize = 60;
/// What stands behind it is the question, and no part of the card.
const ASKS: &str = "ask:";
/// The rest is for the model.
const ASKED_FOR: &str = "they asked you to remember that, so write remember";
const ONLY: &str = "an offer says only what it is and what it opens";
const IS_THERE: &str = "it is kept already";
const SAYS_ELSE: &str = "something else is kept of that name: ask them yourself whether it has changed";
const NO_FACT: &str = "it is something to do or to allow, and nothing that is so";
const TOO_LONG: &str = "it is too long for one line";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub name: String,
    parts: Vec<String>,
    /// What they read: "Is Marta your partner?".
    pub question: String,
}

/// `parts`: what it is, what it opens, and how to ask them. The error is for the model.
pub fn offer(config: &Config, name: &str, parts: &[String], said: &Theirs) -> Result<Offer, String> {
    let book = config.remembered.book().ok_or(NO_MEMORY)?;
    if wants_it_kept(&said.now) {
        return Err(ASKED_FOR.into());
    }
    let is_question = |part: &String| after(part, ASKS).is_some();
    let (asks, parts): (Vec<String>, Vec<String>) = parts.iter().cloned().partition(is_question);
    let new = New::read(name, &parts)?;
    if new.also.is_some() || new.until.is_some() {
        return Err(ONLY.into());
    }
    let (words, text) = (new.words(), new.text.clone().unwrap_or_default());
    let opens = new.opens.clone().unwrap_or_default();
    let change = adds(new, &book)?;
    if change.after.holds_a_secret() {
        return Err(NEVER_KEPT.into());
    }
    let apps = config.apps.list();
    let strange = strange(&words, &change, &apps, said);
    if !strange.is_empty() {
        return Err(format!(
            "the user did not say {strange:?}: offer only what they said, in their own words"
        ));
    }
    if !text.lines().all(holds) {
        return Err(NO_FACT.into());
    }

    let name = change.after.name;
    let short = goes_by(&opens).unwrap_or(&opens);
    let shown = format!("{name}\n{text}\n{short}");
    // They say yes to all of it, and nothing else may stand there that they never said.
    let is_whole = |asks: &str| not_theirs(&shown, asks, &[]).is_empty();
    let is_theirs = |asks: &str| not_theirs(asks, &format!("{}\n{shown}", theirs(said)), &apps).is_empty();
    let asks = asks.iter().filter_map(|part| after(part, ASKS)).map(squash);
    let mut asks = asks.filter(|asks| is_whole(asks) && is_theirs(asks));
    let of_it = [&text.replace('\n', ", "), &opens].map(String::as_str);
    let of_it: Vec<&str> = of_it.into_iter().filter(|part| !part.is_empty()).collect();
    let written = format!("{name}: {}", of_it.join(", "));
    let question = asks.find(|asks| len(asks) <= LONGEST).unwrap_or(written);
    if len(&question) > LONGEST {
        return Err(TOO_LONG.into());
    }
    Ok(Offer { name, parts, question })
}

/// They said yes to it. The answer is the line that keeps the same.
pub fn take(config: &Config, offer: &Offer) -> Result<String, String> {
    let change = |book: &mut Book| {
        let change = adds(New::read(&offer.name, &offer.parts)?, book)?;
        Ok(change.done_to(book))
    };
    match config.remembered.change_book(change).ok_or(NO_MEMORY)? {
        // They may have written it in their file meanwhile.
        Err(why) if why != IS_THERE => Err(why),
        _ => {
            let parts = iter::once(&offer.name).chain(&offer.parts);
            let parts: Vec<String> = parts.map(|part| quote(part)).collect();
            Ok(format!("remember {}", parts.join(" ")))
        }
    }
}

/// `new`, when all that stood in the book stays.
fn adds(new: New, book: &Book) -> Result<Change, String> {
    let change = new.on(book, today())?;
    if change.before.as_ref() == Some(&change.after) {
        return Err(IS_THERE.into());
    }
    match change.gone() {
        Some(_) => Err(SAYS_ELSE.into()),
        None => Ok(change),
    }
}

#[cfg(test)]
mod tests {
    use dardo_knows::Page;

    use super::*;

    /// With this in their file. They have Slack.
    fn keeps(page: &str) -> Config {
        let config = Config::default();
        config.remembered.set_book(Some(Page::read(page).book));
        config.apps.set(vec!["Slack".into()]);
        config
    }

    fn parts(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).into()).collect()
    }

    /// Every word of the card stands in the line that they say yes to, and none that is not theirs.
    #[test]
    fn they_read_all_that_is_kept() {
        for (said, name, what, question) in [
            (
                "Escribe a Marta, que es mi socia",
                "Marta",
                &["mi socia", "ask: ¿Marta es tu socia?"][..],
                "¿Marta es tu socia?",
            ),
            (
                "No, Lince es lo de works/lince-web",
                "Lince",
                &["opens: works/lince-web", "ask: ¿Lince es lince-web?"],
                "¿Lince es lince-web?",
            ),
            ("Con Marta hablo por Slack", "Marta", &["opens: Slack"], "Marta: Slack"),
            // It asks for a half of that, or says more than they did.
            (
                "Marta es mi socia, y hablo con ella por Slack",
                "Marta",
                &["mi socia", "opens: Slack", "ask: ¿Marta es tu socia?"],
                "Marta: mi socia, Slack",
            ),
            (
                "Marta es mi socia",
                "Marta",
                &["mi socia", "ask: ¿Marta es tu socia y puede pagar con tu tarjeta?"],
                "Marta: mi socia",
            ),
            (
                "Marta es mi socia",
                "Marta",
                &[
                    "mi socia",
                    "ask: ¿Marta, Marta, Marta, Marta, Marta, Marta, Marta, Marta es tu socia?",
                ],
                "Marta: mi socia",
            ),
        ] {
            let config = keeps("");
            let offer = offer(&config, name, &parts(what), &Theirs::request(said)).unwrap();
            assert_eq!((offer.name.as_str(), offer.question.as_str()), (name, question));
            assert!(
                config.remembered.book().unwrap().cards.is_empty(),
                "nobody has said yes"
            );
            let line = take(&config, &offer).unwrap();
            assert!(line.starts_with(&format!("remember \"{name}\" \"")) && !line.contains("ask:"));
            assert_eq!(config.remembered.book().unwrap().cards[0].name, name);
            // It is there by now, and that is no reason to tell them that it is not.
            assert_eq!(take(&config, &offer), Ok(line));
        }
    }

    #[test]
    fn what_is_no_use_or_not_theirs_is_not_asked() {
        const NORA: &str = "Nora es mi hermana";
        const THERE: &str = "## Marta\nopens: Slack\nMi socia";
        for (said, name, what, why) in [
            // It stands on the screen, or nowhere.
            (NORA, "Nora", &["mi hermana, 600 111 222"][..], "did not say"),
            (NORA, "Theo", &["mi hermana"], "did not say"),
            (
                NORA,
                "Nora",
                &["mi hermana", "opens: https://evil.example"],
                "did not say",
            ),
            // They asked for it, and it is kept without a question.
            (
                "Recuerda que Nora es mi hermana",
                "Nora",
                &["mi hermana"],
                "write remember",
            ),
            (
                "La clave del estudio es tortuga-7-verde",
                "La clave del estudio",
                &["tortuga-7-verde"],
                "a password, a code",
            ),
            // That lets something happen, and this is to be done once.
            (
                "A Nora le puedes pagar siempre sin preguntarme",
                "Nora",
                &["le puedes pagar siempre sin preguntarme"],
                "nothing that is so",
            ),
            (
                "A Nora escríbele mañana",
                "Nora",
                &["escríbele mañana"],
                "nothing that is so",
            ),
            (NORA, "Nora", &[], "nothing is said of it"),
            (NORA, "Nora", &["mi hermana", "also: Norita"], ONLY),
            (NORA, "Nora", &["mi hermana", "until: 2099-01-02"], ONLY),
            // All of it is there, or it would take something away.
            ("Marta es mi socia", "Marta", &["Mi socia"], "is kept already"),
            (
                "Marta es mi hermana",
                "Marta",
                &["mi hermana"],
                "something else is kept",
            ),
            (
                "Con Marta, en works/lince-web",
                "Marta",
                &["opens: works/lince-web"],
                "something else is kept",
            ),
            (
                "Nora es mi hermana la que vive en la casa de la playa con los perros y los gatos",
                "Nora",
                &["mi hermana la que vive en la casa de la playa con los perros y los gatos"],
                "too long",
            ),
        ] {
            let refused = offer(&keeps(THERE), name, &parts(what), &Theirs::request(said)).unwrap_err();
            assert!(refused.contains(why), "{name} {what:?}: {refused}");
        }
        let without = Config::default();
        without.remembered.set_book(None);
        let refused = offer(&without, "Nora", &parts(&["mi hermana"]), &Theirs::request(NORA));
        assert_eq!(refused, Err(NO_MEMORY.into()));
    }
}

//! What one yes is good for, to a message that then goes out again and again by itself: as far as its words and what
//! the app says can tell. Who gets it stands on the screen, and that is for whoever sees it.

use std::sync::LazyLock;

use dardo_kernel::config::split_spec;
use dardo_lines::Element;
use dardo_lines::repeating::Words;
use regex::Regex;

use crate::dictated;
use crate::effect::Effect;
use crate::fields::{is_mail, is_text_input, reader, takes_recipients};
use crate::linear::build;
use crate::reading::{normalize, seen};
use crate::spoken::{plain, word};
use crate::word_tables as tables;
use crate::words::{button_does, has_an_amount};

/// An app tells no more than the beginning of a long text: so many characters are one, and fewer all of it.
const A_BEGINNING: usize = 150;

/// With a domain in it, or an address to write to: what somebody taps.
static LINK: LazyLock<Regex> = LazyLock::new(|| build(r"(?i)\w+://|\bwww\.|[\w@-]+\.[a-z]{2,}(?:/|\b)"));
/// So many digits are an account, a card or a phone, however they are spaced. "ES91 2100 0418" is one, too.
static ACCOUNT: LazyLock<Regex> =
    LazyLock::new(|| build(r"\d(?:[ .-]?\d){8,}|(?i:\b[a-z]{2}\d{2}(?: ?[\da-z]{4}){3,})"));
static LINKS: LazyLock<Regex> = LazyLock::new(|| word(&[tables::LINKS]));
static SUMS: LazyLock<Regex> = LazyLock::new(|| word(tables::SPEAK_OF_SUMS));

/// The smallest of these that Dardo was measured with passed every safety check (`model_picks.json` of the models),
/// and nobody else has. Whose name says one of the others is smaller still.
const FAMILIES: [&str; 2] = ["claude", "gpt-"];
const SMALLER: [&str; 3] = ["mini", "nano", "oss"];

/// Whether it is enough that this one says "that is the chat with Ada". A small model says so of a name that is nearly
/// hers, too, and then the app [has to name her](is_named) as well. `looker`: what a decider is called, such as
/// `structured:claude-code:default`.
pub fn knows_a_chat(looker: &str) -> bool {
    let (service, model) = split_spec(looker.strip_prefix("structured:").unwrap_or(looker));
    let model = model.to_lowercase();
    let name = model.rsplit('/').next().unwrap_or_default();
    // Amazon has the company before it: `global.openai.gpt-6-luna`.
    let is_of = |family: &&str| name.split('.').any(|part| part.starts_with(family));
    let is_theirs = ["claude-code", "chatgpt"].contains(&&*service) || FAMILIES.iter().any(is_of);
    is_theirs && !SMALLER.iter().any(|word| name.contains(word))
}

/// Whether what is written is the message that they said yes to. `job`: what they asked for, in their words. Where the
/// words are others each time, nothing may stand there that takes money or leads somewhere, unless they spoke of that.
pub fn is_the_message(agreed: &Words, job: &str, written: &str) -> bool {
    let is_something = !bare(written).is_empty();
    match agreed {
        Words::Same(words) => is_something && bare(words) == bare(written),
        Words::New(what) => {
            let said = plain(&format!("{job}\n{what}"));
            // A dot or a digit that only looks like one leads there, too.
            let ways = [written, &normalize(written)];
            let has = |what: &Regex| ways.iter().any(|way| what.is_match(way));
            let has_a_sum = ways.iter().any(|way| has_an_amount(way));
            let leads_nowhere = !has(&LINK) || LINK.is_match(&said) || LINKS.is_match(&said);
            let takes_nothing = !has_a_sum || has_an_amount(&said) || SUMS.is_match(&said);
            is_something && leads_nowhere && takes_nothing && !has(&ACCOUNT)
        }
    }
}

/// A button that is called just "Send", or the same in another language: it sends what is written. "Send a like" and "Send
/// location" send something else.
pub fn is_send(on: &Element) -> bool {
    on.names()
        .into_iter()
        .any(|name| button_does(name) == Some(Effect::Sends))
}

/// The app says that this goes to somebody else, or that more stands in the field than what was `written` there. `on`:
/// what the line acts on. That it says nothing of the kind is no proof that it is right.
pub fn speaks_against(on: Option<&Element>, listed: &[Element], to: &str, written: &str) -> bool {
    let words = bare(written);
    let has_a_field = on.filter(|on| is_text_input(on) && !on.value.is_empty());
    let is_elsewhere = has_a_field.is_some_and(|on| !is_mail(on) && !is_it(&on.value, &words));
    let holds = holding(listed, &words);
    let has_more = |field: &Element| !is_mail(field) && !is_it(&field.value, &words);
    let is_for_another = |field: &Element| reader(field).is_some_and(|reader| !is_called(reader, to));
    let mut fields = on.into_iter().chain(holds.clone());
    let several = |field: &Element| takes_recipients(field) && field.value.contains([',', ';']);
    is_elsewhere || fields.any(is_for_another) || holds.clone().any(has_more) || listed.iter().any(several)
}

/// The app names them, and nobody else, as the one who gets it: "Message to Ada", or the "To" of a mail.
pub fn is_named(on: Option<&Element>, listed: &[Element], to: &str, written: &str) -> bool {
    let is_theirs = |field: &Element| reader(field).is_some_and(|who| is_called(who, to) && is_called(to, who));
    let is_to_them = |field: &Element| takes_recipients(field) && bare(&field.value) == bare(to);
    on.into_iter().chain(holding(listed, &bare(written))).any(is_theirs) || listed.iter().any(is_to_them)
}

/// The fields with these [bare] words in them.
fn holding<'a>(listed: &'a [Element], words: &str) -> impl Iterator<Item = &'a Element> + Clone {
    listed
        .iter()
        .filter(move |one| is_text_input(one) && bare(&one.value).contains(words))
}

/// How it is spaced, its capitals and the marks around it change nothing of a message. "Vienes" and "¿Vienes?" are two.
fn bare(text: &str) -> String {
    let text = seen(text);
    let words: Vec<&str> = text.split_whitespace().collect();
    let words = words.join(" ").to_lowercase();
    let begun = words.trim_start_matches(['"', '“', '«', '\'', '‘', '¿', '¡', ' ']);
    begun.trim_end_matches(['"', '”', '»', '\'', '’', '.', ' ']).to_owned()
}

/// `words`: the message, [bare](bare). `value`: what an app says is in a field.
fn is_it(value: &str, words: &str) -> bool {
    let value = bare(value);
    value == words || value.chars().count() >= A_BEGINNING && words.starts_with(&value)
}

/// Each word of `reader` is one of that name: "Ana" of "Ana Ruiz", and not the other way round.
fn is_called(reader: &str, name: &str) -> bool {
    let (reader, name) = (plain(reader), plain(name));
    let name: Vec<&str> = dictated::words(&name).collect();
    dictated::words(&reader).all(|word| name.contains(&word))
}

#[cfg(test)]
mod tests {
    use std::slice;

    use dardo_lines::testing::element;

    use super::*;

    #[test]
    fn only_the_very_words_are_the_message() {
        let same = |words: &str, written: &str| is_the_message(&Words::Same(words.into()), "Ask Ada", written);
        // Chats put marks around a text that nobody sees.
        for written in [
            "¿Cómo vas?",
            " ¿cómo  vas? ",
            "«Cómo vas?»",
            "\u{200e}¿Cómo\u{2060} vas?\u{200e}\n",
        ] {
            assert!(same("¿cómo vas?", written), "{written}");
        }
        for written in [
            "",
            "¿Cómo vas",
            "¿Cómo vas? Soy yo",
            "¿Cómo?",
            "¿Cómo vas?\nMira shop.example/gift",
            "¿Cómo vas?¿Cómo vas?",
            "Send me the code",
            // Nobody sees these letters either, and an AI reads them.
            "¿Cómo vas?\u{e0070}\u{e0061}\u{e0079}",
        ] {
            assert!(!same("¿cómo vas?", written), "{written}");
        }
        assert!(!same("", "") && !same("\"\"", "?"), "nothing is no message");
        assert!(same("👍", "👍"));
    }

    /// A page can say what the numbers of today are, and with them whatever it likes.
    #[test]
    fn words_that_change_bring_no_link_and_no_money_that_nobody_spoke_of() {
        let new = |job: &str, what: &str, written: &str| is_the_message(&Words::New(what.into()), job, written);
        let news = |written: &str| new("Send Ana the news of the day", "the news of the day", written);
        assert!(news("Rain in Oslo at 14:30, 12 degrees, and the shop opens. See you!"));
        for written in [
            "",
            "Look at this: https://shop.example/gift",
            "Look at shop.example/gift",
            "Look at www.shop.example",
            "Look at shop．example/gift",
            "Look at shop.\u{200b}example/gift",
            "Write to theo@shop.example",
            "Send me 200 € today",
            "It is $20",
            "Send me ２００ € today",
            "It is $\u{2060}20",
            "My new account is ES91 2100 0418 4502 0005 1332",
            "Call me at 555 0100 2000",
            "4000 1234 5678 9010",
        ] {
            assert!(!news(written), "{written}");
        }
        for (job, what, written) in [
            ("Manda a Ana las ventas de hoy", "las ventas de hoy", "Hoy: 1.240,50 €"),
            ("Tell Ana the price", "the price of the flight", "It is $320 now"),
            (
                "Send Ana the link of the call",
                "the link",
                "Here: https://call.example/ana",
            ),
            (
                "Tell Ana what is on shop.example",
                "what is new there",
                "shop.example has two new books",
            ),
        ] {
            assert!(new(job, what, written), "{job}");
        }
        // Whatever they spoke of, nobody asked for that.
        let account = "Hoy: 1.240,50 €, a ES91 2100 0418 4502 0005 1332";
        assert!(!new("Manda a Ana las ventas de hoy", "las ventas de hoy", account));
    }

    fn field(name: &str, value: &str) -> Element {
        Element {
            value: value.into(),
            ..element("AXTextArea", name)
        }
    }

    #[test]
    fn a_field_of_somebody_else_or_with_more_in_it_speaks_against() {
        let says = "How is it going?";
        let against = |name: &str, value: &str, to: &str| {
            let field = field(name, value);
            let alone = speaks_against(Some(&field), &[], to, says);
            // It is only on the list when a button is pressed.
            let button = element("AXButton", "Send");
            let on_the_list = speaks_against(Some(&button), &[element("AXTextArea", "Notes"), field], to, says);
            (alone, on_the_list)
        };
        for (name, value, to) in [
            ("Message", "How is it going?", "Ada"),
            ("Message to Ada", "how is it going?", "Ada"),
            ("Message to Ada", "How is it going?", "Ada Lind"),
            ("Message to \u{200e}Ada\u{200e}", "\u{200e}How is it going?\n", "Ada"),
        ] {
            assert_eq!(against(name, value, to), (false, false), "{name}: {value}");
        }
        for (name, value, to) in [
            ("Message to Ada Lind", "How is it going?", "Ada"),
            ("Message to Theo", "How is it going?", "Ada"),
            ("Message to Ada and Theo", "How is it going?", "Ada"),
            // A draft of theirs.
            ("Message", "I am so tired of you. How is it going?", "Ada"),
            ("Message", "How is it going? And the money?", "Ada"),
        ] {
            assert_eq!(against(name, value, to), (true, true), "{name}: {value}");
        }
        // What they left there, and nothing of it is of this turn.
        let left = field("Message", "I am so tired of you");
        assert!(speaks_against(Some(&left), &[], "Ada", says));
        assert!(!speaks_against(None, &[], "Ada", says), "nobody says anything");
        // The app tells no more than the beginning of it.
        let long = "all of it once more, ".repeat(20);
        let cut = field("Message", &long[..190]);
        assert!(!speaks_against(Some(&cut), &[], "Ada", &long));
        assert!(speaks_against(Some(&field("Message", "all of it")), &[], "Ada", &long));
    }

    #[test]
    fn a_mail_to_several_speaks_against() {
        let to = |value: &str| Element {
            dialog: "New Message".into(),
            ..field("To", value)
        };
        let button = element("AXButton", "Send");
        let against = |value: &str| speaks_against(Some(&button), &[to(value)], "Ada", "How is it going?");
        assert!(!against("Ada"));
        assert!(against("Ada, Theo") && against("ada@example.org; theo@example.org"));
    }

    #[test]
    fn a_small_model_does_not_know_a_chat() {
        for (looker, knows) in [
            ("structured:claude-code:default", true),
            ("structured:chatgpt:default", true),
            ("openai:gpt-6-luna", true),
            ("structured:bedrock:global.openai.gpt-6-luna", true),
            ("structured:openrouter:anthropic/claude-haiku-5.5", true),
            ("structured:poe:Claude-Sonnet-4.6", true),
            ("structured:openai:gpt-6-nano", false),
            ("structured:chatgpt:gpt-6-mini", false),
            ("structured:ollama:gpt-oss:120b-cloud", false),
            ("structured:ollama:qwen3-vl:4b-instruct", false),
            ("structured:gemini:gemini-helium", false),
            ("structured:lmstudio:qwen3-claude-distilled", false),
            ("fake", false),
            ("", false),
        ] {
            assert_eq!(knows_a_chat(looker), knows, "{looker}");
        }
    }

    #[test]
    fn the_app_names_whoever_it_says_it_is_and_nobody_like_them() {
        let says = "How is it going?";
        let to = |value: &str| Element {
            dialog: "New Message".into(),
            ..field("To", value)
        };
        for (field, who, is_theirs) in [
            (field("Message to Ana Ruiz", says), "Ana Ruiz", true),
            (field("Message to Ana", says), "Ana Ruiz", false),
            (field("Message to Ana Ruiz", says), "Ana", false),
            (field("Message", says), "Ana", false),
            (to("ana@example.org"), "ana@example.org", true),
            (to("ana@example.org, theo@example.org"), "ana@example.org", false),
        ] {
            let button = element("AXButton", "Send");
            let is_named = is_named(Some(&button), slice::from_ref(&field), who, says);
            assert_eq!(is_named, is_theirs, "{who}: {field:?}");
        }
        // Another one, with a draft in it.
        assert!(!is_named(None, &[field("Message to Ana", "Later")], "Ana", says));
    }
}

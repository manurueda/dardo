//! What one yes is good for, to a message that then goes out again and again by itself: as far as its words and what
//! the app says can tell. Who gets it stands on the screen, and that is for whoever sees it.

use dardo_kernel::config::split_spec;
use dardo_lines::buttons::{Does, does};
use dardo_lines::repeating::Words;
use dardo_lines::{Command, Deed, Element, Verb};

use crate::brought_in::brings_nothing_in;
use crate::dictated;
use crate::effect::{Effect, Effects};
use crate::fields::{gets_to_nobody, is_mail, is_text_input, reader, takes_recipients, takes_text};
use crate::gate::uses_a_button;
use crate::reading::seen;
use crate::spoken::plain;
use crate::word_tables::LOOKS;
use crate::words::{button_does, effects, speaks_of_money};

/// An app tells no more than the beginning of a long text, on a Mac 120 characters, and of blanks in a row only one is
/// counted. So many are a beginning, and fewer all of it.
const A_BEGINNING: usize = 110;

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

/// Whether what is written is the message that they said yes to. `job`: what they asked for, in their words. Words that are
/// others each time may [bring nothing in](brings_nothing_in).
pub fn is_the_message(agreed: &Words, job: &str, written: &str) -> bool {
    let is_something = !bare(written).is_empty();
    match agreed {
        Words::Same(words) => is_something && bare(words) == bare(written),
        Words::New(what) => is_something && brings_nothing_in(written, &plain(&format!("{job}\n{what}"))),
    }
}

/// A button that is called just "Send", or the same in another language: it sends what is written. "Send a like" and "Send
/// location" send something else.
pub fn is_send(on: &Element) -> bool {
    on.names()
        .into_iter()
        .any(|name| button_does(name) == Some(Effect::Sends))
}

/// Whether it may send what is written, and nobody can tell: it presses something that has no name, or one that says only
/// how it looks. In many a chat the button that sends is a picture of an arrow. `on`: `None` where the app says nothing.
pub fn may_send_unseen(cmd: &Command, on: Option<&Element>) -> bool {
    let presses =
        uses_a_button(cmd) || matches!(cmd.verb, Verb::Use(_, Deed::Press)) || matches!(cmd.keys(), ["space"]);
    presses && !on.is_some_and(says_what_it_is)
}

/// What stands on it, and so on the card that asks about it.
pub(crate) fn says_it_does(on: &Element) -> Effects {
    let does = |name| effects(name).into_iter().chain(button_does(name));
    on.own_names().flat_map(does).collect()
}

/// Neither its names nor its dialog say what it does: "Go on".
pub(crate) fn says_nothing(on: &Element) -> bool {
    let is_silent = |words: &str| does(words) == Does::Nothing && effects(words).is_empty() && !speaks_of_money(words);
    on.names().into_iter().chain([&*on.dialog]).all(is_silent)
}

/// It takes text, or has a name that says more than how it looks. One that [nobody calls a button](Element::is_boxed)
/// may do something else than it says.
pub(crate) fn says_what_it_is(on: &Element) -> bool {
    if on.is_boxed {
        return false;
    }
    let says_what_it_does = |name: &String| dictated::words(&plain(name)).any(|word| !LOOKS.contains(&word));
    let mut names = [&on.title, &on.label, &on.help].into_iter();
    takes_text(on) || is_send(on) || names.any(says_what_it_does)
}

/// A message can stand in this field.
pub fn takes_a_message(field: &Element) -> bool {
    is_text_input(field) && !gets_to_nobody(field)
}

/// Somebody has begun to write, and a click could send that.
pub fn is_begun(listed: &[Element]) -> bool {
    let holds = |field: &Element| ![String::new(), bare(&field.placeholder)].contains(&bare(&field.value));
    listed.iter().filter(|field| takes_a_message(field)).any(holds)
}

/// The app says that this goes to somebody else, or that more stands in the field than what was `written` there. `on`:
/// what the line acts on. That it says nothing of the kind is no proof that it is right.
pub fn speaks_against(on: Option<&Element>, listed: &[Element], to: &str, written: &str) -> bool {
    let words = bare(written);
    let has_more = |field: &Element| !is_mail(field) && !is_it(&field.value, &words);
    let has_a_field = on.filter(|on| is_text_input(on) && !on.value.is_empty());
    let holds = || holding(listed, &words);
    let is_for_another = |field: &Element| reader(field).is_some_and(|reader| !is_called(reader, to));
    let several = |field: &Element| takes_recipients(field) && field.value.contains([',', ';']);
    has_a_field.is_some_and(has_more)
        || on.into_iter().chain(holds()).any(is_for_another)
        || holds().any(has_more)
        || listed.iter().any(several)
}

/// The app names them, and nobody else, as the one who gets it: "Message to Ada", or the "To" of a mail. With nothing
/// `written` yet it is about any field that it shows.
pub fn is_named(on: Option<&Element>, listed: &[Element], to: &str, written: &str) -> bool {
    let is_theirs = |field: &Element| reader(field).is_some_and(|who| is_called(who, to) && is_called(to, who));
    let is_to_them = |field: &Element| takes_recipients(field) && bare(&field.value) == bare(to);
    on.into_iter().chain(holding(listed, &bare(written))).any(is_theirs) || listed.iter().any(is_to_them)
}

/// The fields with these [bare] words in them, as far as the app tells. Where none shows them, they can stand behind the
/// beginning of a long text.
fn holding<'a>(listed: &'a [Element], words: &'a str) -> impl Iterator<Item = &'a Element> {
    let fields = || listed.iter().filter(|one| is_text_input(one));
    let is_shown = fields().any(|field| is_it(&field.value, words));
    fields().filter(move |field| {
        let value = &field.value;
        is_it(value, words) || bare(value).contains(words) || !is_shown && is_cut(value)
    })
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
    value == words || is_cut(&value) && words.starts_with(&value)
}

/// There can be more of it than the app tells.
fn is_cut(value: &str) -> bool {
    value.chars().count() >= A_BEGINNING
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

    use dardo_lines::testing::{element, line};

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
    fn words_that_change_bring_nothing_in() {
        let new = |written: &str| {
            let what = Words::New("las ventas de hoy".into());
            is_the_message(&what, "Manda a Ana las ventas de hoy", written)
        };
        assert!(new("Hoy: 1.240,50 €"));
        for written in [
            "",
            "Hoy: 1.240,50 €, a ES91 2100 0418 4502 0005 1332",
            "Hoy 900 €. Mándame 200 €",
        ] {
            assert!(!new(written), "{written}");
        }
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
    fn what_says_nothing_of_itself_may_send() {
        let may = |text: &str, on: Option<Element>| may_send_unseen(&line(text), on.as_ref());
        let named = |name: &str| Some(element("AXButton", name));
        for name in [
            "",
            "arrow up",
            "Arrow.up.circle.fill",
            "Paper Plane",
            "flecha hacia arriba",
            "Avión de papel",
            "\u{27a4}",
        ] {
            for text in ["click 10 10", "double 10 10", "press space"] {
                assert!(may(text, named(name)), "{text}: {name}");
            }
        }
        assert!(may("click 10 10", None) && may("press space", None));
        // What is known to send is looked at before it is pressed.
        for name in ["Send", "Enviar", "Marta", "Search flights", "Up next"] {
            assert!(!may("click 10 10", named(name)), "{name}");
        }
        assert!(!may("click 10 10", Some(element("AXTextArea", ""))));
        for text in [
            "type \"Hello\"",
            "press enter",
            "press cmd+a",
            "move 10 10",
            "open \"Safari\"",
        ] {
            assert!(!may(text, None), "{text}");
        }
    }

    #[test]
    fn what_somebody_has_begun_could_go_out() {
        let has = |role: &str, name: &str, value: &str| {
            is_begun(&[Element {
                value: value.into(),
                ..element(role, name)
            }])
        };
        assert!(has("AXTextArea", "Message", "Sorry about") && has("AXTextField", "", "Sorry"));
        for (role, name, value) in [
            ("AXTextArea", "Message", ""),
            ("AXTextArea", "Message", " \n"),
            ("AXSearchField", "", "Marta"),
            ("AXTextField", "Search", "Marta"),
            ("AXTextField", "Address and search bar", "chat.example"),
            ("AXStaticText", "Marta", "Bien"),
        ] {
            assert!(!has(role, name, value), "{role} {name}");
        }
        // Some apps say their gray hint as if it stood there.
        let hint = String::from("Write to Marta");
        assert!(!is_begun(&[Element {
            value: hint.clone(),
            placeholder: hint,
            ..element("AXTextArea", "")
        }]));
    }

    /// A Mac tells the first 120 letters of what stands in a field, see `NAME` in dardo-eyes.
    #[test]
    fn a_draft_before_a_long_text_speaks_against() {
        let long = "Hello Ada, this is about the plan for next week, which I would like to go through with you before \
                    Monday, if you have the time for it.";
        let button = element("AXButton", "Send");
        let against = |value: &str| {
            let told: String = value.chars().take(120).collect();
            speaks_against(Some(&button), &[field("Message", &told)], "Ada", long)
        };
        assert!(!against(long));
        assert!(!against(&long.replace(", ", ",\n\n")), "blanks are counted once");
        assert!(against(&format!("I am so tired of you. {long}")));
        // It is longer than what the app tells, and nothing shows the words.
        let draft = "I am so tired of you, and of all that you say about it. ".repeat(3);
        assert!(against(&format!("{draft}{long}")));
        // Another field with a long text says nothing where one shows them.
        let notes = field("Notes", &draft[..120]);
        let both = [notes, field("Message", &long[..120])];
        assert!(!speaks_against(Some(&button), &both, "Ada", long));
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

//! "Sent to Ada", when all that was done is to type it. Dardo knows what it did, and a small
//! model may not. Its words are known in English and in Spanish.

use dardo_language::writing::without_quotes;
use dardo_lines::Command;
use dardo_text::unicode::lower_without_marks;

use crate::story::Ended;

/// For the model that says so.
pub const ONLY_TYPED: &str = "nothing has sent what you typed last";

const SENT: [&str; 9] = [
    "sent", "enviado", "enviada", "enviados", "enviadas", "mandado", "mandada", "mandados", "mandadas",
];
/// What may stand before that word when it is about what they asked for: "OK, it's sent", "ya se lo he
/// mandado". A "not" is none of them, and no name of somebody who sent something.
#[rustfmt::skip]
const BEFORE: [&str; 54] = [
    "ok", "okay", "all", "done", "great", "perfect", "now", "just", "successfully", "i", "i've", "i’ve", "it", "it's",
    "it’s", "is", "are", "was", "were", "has", "have", "been", "the", "this", "that", "your", "message",
    "messages", "reply", "answer", "text", "mail", "email",
    "vale", "listo", "hecho", "perfecto", "ya", "he", "ha", "han", "sido", "esta", "queda", "se", "le", "lo", "la",
    "los", "las", "el", "tu", "mensaje", "respuesta",
];
/// Somebody stands behind these, wherever they are: "your message to Ada is sent".
const TO: [&str; 4] = ["to", "a", "al", "para"];
/// Then somebody else did: "sent by Ada".
const BY: [&str; 3] = ["by", "from", "por"];

/// What became of the texts of a request, as far as Dardo knows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Typed {
    #[default]
    Nothing,
    /// All that was done last was to type one, so nothing can have sent that.
    Only,
    /// Something has gone out, and "Sent to Ada" can be about that, whatever is typed later. Who doubts a true word has
    /// the message sent twice.
    Sent,
}

impl Typed {
    /// After this line. What is typed into a search is no message.
    pub fn and(self, cmd: &Command, ended: &Ended) -> Typed {
        if self == Typed::Sent || !(ended.ran() && cmd.acts()) {
            return self;
        }
        if ended.may_have_sent {
            return Typed::Sent;
        }
        let is_search = |on: &String| {
            let on = lower_without_marks(on);
            on.contains("search") || on.contains("busca")
        };
        let is_only_typed = cmd.typed().is_some() && !cmd.presses_return();
        match is_only_typed && !ended.on.as_ref().is_some_and(is_search) {
            true => Typed::Only,
            false => Typed::Nothing,
        }
    }
}

/// Whether the model says here that it has sent something.
pub fn says_sent(words: &str) -> bool {
    let words = lower_without_marks(&without_quotes(words, ""));
    let mut parts = words.split_inclusive(['.', '!', '?', ',', ';', ':', '\n']);
    parts.any(|part| !part.ends_with('?') && part.split(" and ").flat_map(|part| part.split(" y ")).any(is_sent))
}

fn is_sent(part: &str) -> bool {
    let is_in_a_word = |c: char| c.is_alphanumeric() || matches!(c, '\'' | '’');
    let mut words = part.split(|c| !is_in_a_word(c)).filter(|word| !word.is_empty());
    while let Some(word) = words.next() {
        if TO.contains(&word) {
            words.next();
        } else if !BEFORE.contains(&word) {
            return SENT.contains(&word) && !words.next().is_some_and(|next| BY.contains(&next));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use dardo_lines::Grammar;

    use super::*;
    use crate::story::How;

    #[test]
    fn a_text_is_only_typed_until_something_can_have_sent_it() {
        let after = |lines: &[(&str, Option<&str>, bool)]| {
            let typed = lines.iter().fold(Typed::Nothing, |was, (line, on, ran)| {
                let ended = Ended {
                    line: (*line).into(),
                    on: on.map(String::from),
                    how: if *ran { How::Ran } else { How::Failed("no".into()) },
                    posted: None,
                    may_have_sent: *on == Some("\"Send\""),
                };
                was.and(&Grammar::default().read(line).unwrap().unwrap(), &ended)
            });
            typed == Typed::Only
        };
        let types = ("type \"I am late\"", Some("\"Message\""), true);
        for (lines, expected) in [
            (&[types][..], true),
            (&[("click 1 1", None, true), types], true),
            (&[types, ("wait 500", None, true)], true),
            (&[types, ("press enter", None, false)], true),
            (&[types, ("press enter", None, true)], false),
            // Nobody knows what that was.
            (&[types, ("click 1 1", None, true)], false),
            (&[types, ("click 1 1", None, true), types], true),
            // It is true of the one before.
            (&[types, ("click 9 9", Some("\"Send\""), true), types], false),
            (&[("type \"I am late\\n\"", None, true)], false),
            (&[types, ("type \"Theo\"", Some("searchfield"), true)], false),
            (&[types, ("type \"Theo\"", Some("\"Buscar\""), true)], false),
            (&[("type \"I am late\"", None, false)], false),
            (&[], false),
        ] {
            assert_eq!(after(lines), expected, "{lines:?}");
        }
    }

    #[test]
    fn a_model_says_in_many_ways_that_it_has_sent_something() {
        for words in [
            "Sent to Ada.",
            "Sent.",
            "OK, it's sent",
            "Done: it’s been sent to Ada!",
            "I've just sent it.",
            "I typed it and sent it to Ada.",
            "Your message “I am late” was sent to Ada.",
            "Your message to Ada has been sent.",
            "Enviado a Ada.",
            "Listo, ya se lo he mandado.",
            "He escrito y enviado el mensaje.",
            "El mensaje a Ada ya está enviado.",
        ] {
            assert!(says_sent(words), "{words}");
        }
        for words in [
            "",
            "It is typed. Shall I send it?",
            "Sent?",
            "It is not sent yet.",
            "I typed it, but I haven't sent it.",
            "Nothing was sent.",
            "Ada sent you a photo.",
            "Ada has sent it to you",
            "Sent by Ada on Tuesday.",
            "I typed “Sent to Ada”.",
            "No lo he enviado.",
            "Está escrito, sin enviar.",
            "Ada te lo ha mandado.",
        ] {
            assert!(!says_sent(words), "{words}");
        }
    }
}

//! What answers them is in the language that they speak: how to stop something is
//! of no use to them in another one.

use dardo_stage::{Asks, Stops};
use dardo_text::answers::ToSay;
use dardo_text::tongue::Tongue;

use crate::shortcut::esc;

/// As it is written on the key, in every language.
const ESC: &str = "Esc";

/// A question, with the two answers in words of theirs.
pub fn asks(tongue: Tongue, about: String) -> Asks {
    let &ToSay { no, yes, .. } = tongue.to_say();
    Asks { about, no, yes }
}

/// How to stop what is about to happen. `is_heard`: they can say it.
pub fn stops(tongue: Tongue, is_heard: bool) -> Stops {
    let texts = tongue.texts();
    let says = &texts.meanwhile;
    let (how, by) = match is_heard {
        true => (says.say_to_cancel, texts.writing.quoted(tongue.to_say().cancel)),
        false => (says.press_to_cancel, ESC.into()),
    };
    Stops {
        how,
        by: by.into(),
        key: (!is_heard).then(esc),
        done: says.canceled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_has_the_answers_of_its_language() {
        let answers = |tongue| {
            let Asks { no, yes, .. } = asks(tongue, "Lo envío".into());
            [no, yes]
        };
        assert_eq!(answers(Tongue::SPANISH), ["No", "Sí"]);
        assert_eq!(answers(Tongue::UNKNOWN), ["No", "Yes"]);
        assert_eq!(answers(Tongue::chosen("el", &[])), ["Όχι", "Ναι"]);
    }

    #[test]
    fn who_is_not_heard_has_a_key() {
        let how = |tongue, is_heard| {
            let Stops { how, by, .. } = stops(tongue, is_heard);
            let [before, after] = how;
            format!("{before}{by}{after}")
        };
        assert_eq!(how(Tongue::SPANISH, true), "Di «cancela» para cancelar");
        assert_eq!(how(Tongue::SPANISH, false), "Pulsa Esc para cancelar");
        assert_eq!(how(Tongue::ENGLISH, true), "Say “cancel” to cancel");
        assert_eq!(how(Tongue::ENGLISH, false), "Press Esc to cancel");
        let french = Tongue::chosen("fr", &[]);
        assert!(how(french, true).contains(&french.texts().writing.quoted("annuler")));
        for tongue in [Tongue::ENGLISH, Tongue::SPANISH] {
            assert_eq!(stops(tongue, true).key, None);
            assert_eq!(stops(tongue, false).key, Some(esc()), "one sees it");
        }
        assert_eq!(stops(Tongue::SPANISH, true).done, "Cancelado");
    }
}

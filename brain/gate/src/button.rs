//! The words of a button that a model wrote for the user, under what did not work.

use dardo_language::Written;

use crate::asked_for::is_no;
use crate::reply::{is_any_yes, is_yes_or_no};
use crate::spoken::plain;
use crate::yes_or_no::{approves, is_at_it, may_say_to_pay, says_escape};

/// "Go ahead, pay": no yes and no "no" that somebody begins with is longer than that.
const MOST_WORDS: usize = 3;

/// Whether they can be the answer to something that waits for the user, now or in a moment: all of them, or a yes or
/// a no that they begin with. No button says so that a model wrote: "Yes, pay" would look like the one that pays.
pub fn may_answer(words: &str) -> bool {
    let is_an_end = |c: char| !c.is_alphanumeric() && !"'’".contains(c);
    let mut ends = words
        .match_indices(is_an_end)
        .filter(|(at, _)| *at > 0)
        .take(MOST_WORDS);
    // "Para Ana" is no "para".
    let begins_so = |(at, end): (usize, &str)| approves(&words[..at]) || end != " " && is_no(&words[..at]);
    is_yes_or_no(words)
        || is_any_yes(words)
        || may_say_to_pay(words)
        || is_at_it(words)
        || says_escape(words)
        || is_on_the_card_of_theirs(words)
        || ends.any(begins_so)
}

/// A button under what only the user can do says so, in whichever language.
fn is_on_the_card_of_theirs(words: &str) -> bool {
    let said = plain(words);
    Written::all().any(|language| {
        let says = &language.texts().theirs;
        [says.done, says.leave].iter().any(|button| plain(button) == said)
    })
}

#[cfg(test)]
mod tests {
    use dardo_text::answers::ANSWERS;
    use dardo_text::tongue::Tongue;

    use super::*;
    use crate::asked_for::AskedFor;
    use crate::effect::{Effect, Effects};
    use crate::reply::{Matter, Question};

    /// As a model writes them.
    const USUAL: [&str; 15] = [
        "Another file",
        "Otro archivo",
        "April's invoice",
        "La de abril",
        "Continue in Chrome",
        "Open the settings",
        "Abrir los ajustes",
        "Write it by hand",
        "Para Ana",
        "Andere Datei",
        "Autre fichier",
        "Un altro file",
        "Outro arquivo",
        "別のファイル",
        "другой файл",
    ];

    #[test]
    fn a_button_says_no_answer_in_any_language() {
        for row in &ANSWERS {
            let answers = [
                row.yes,
                row.go_on,
                row.pays,
                row.sends,
                row.done,
                row.yes_to_all,
                row.ask_no_more,
                row.no,
            ];
            let answers = answers.join("|");
            for words in answers.split('|').filter(|words| !words.is_empty()) {
                assert!(may_answer(words), "{:?}: {words}", row.language);
            }
        }
        for words in [
            "Yes, pay",
            "Sí, paga",
            "Pay",
            "OK, send it",
            "Yes, delete all of it",
            "Vale, borra todo",
            "はい、削除する",
            "No, the other one",
            "Go on",
            "Sigue",
            "Continue",
            "Send it",
            "Envíalo",
            "Done",
            "Ya está",
            "Yes to all",
            "Sí a todo",
            "Escape",
        ] {
            assert!(may_answer(words), "{words}");
        }
        for words in USUAL {
            assert!(!may_answer(words), "{words}");
        }
    }

    /// Whatever asks them by the time that they read such a button aloud.
    #[test]
    fn what_a_button_may_say_lets_nothing_go() {
        let matters = [
            Matter::Line,
            Matter::Money,
            Matter::Messages { talked_since: false },
            Matter::Messages { talked_since: true },
            Matter::Theirs,
        ];
        for (says, matter) in USUAL.iter().flat_map(|says| matters.map(|matter| (says, matter))) {
            for effect in Effect::all() {
                let asks = Question {
                    name: "c_1".into(),
                    matter,
                    does: Effects::from([effect]),
                    tongue: Tongue::NEITHER,
                    by_itself: false,
                };
                assert_eq!(asks.reply(says, Some(&asks)), None, "{says}: {matter:?}, {effect:?}");
            }
        }
    }

    #[test]
    fn a_press_has_the_leave_of_the_request() {
        let asked = AskedFor::in_words("Send Ana the invoice from March")
            .once_more()
            .unwrap();
        assert!(asked.allows("Send Ana the invoice from April"));
        for more in ["Buy the tickets", "Delete the invoice from March", "Borra el correo"] {
            assert!(!asked.allows(more), "{more}");
        }
        assert_eq!(asked.words(), "Send Ana the invoice from March");
    }

    /// It was to a question, and that is gone.
    #[test]
    fn a_press_has_no_leave_of_a_yes() {
        for yes in ["yes", "Sí.", "vale, hazlo", "OK, thanks"] {
            let said = AskedFor::in_words(&format!("Find the invoice from March\n{yes}"));
            let asked = said.once_more().unwrap();
            assert_eq!(asked.words(), "Find the invoice from March", "{yes}");
            for more in ["Buy the tickets", "Send Ana the invoice", "Delete the invoice"] {
                assert!(!asked.allows(more), "{yes}: {more}");
            }
        }
        // Until then it was one to all of that.
        assert!(AskedFor::in_words("Find the invoice from March\nyes").allows("Delete the invoice"));
        // Nothing but a yes: nobody knows any more what they had asked for.
        let asked = AskedFor::in_words("yes").once_more().unwrap();
        assert!(!asked.allows("Buy the tickets") && asked.words().is_empty());
        // But this is all that they want, and it is their own request.
        let asked = AskedFor::in_words("Send it").once_more().unwrap();
        assert!(asked.allows("Send it") && !asked.allows("Buy it"));
    }

    #[test]
    fn what_they_did_not_want_stays_so() {
        let said = AskedFor::in_words("Send Ana the invoice\ndon't send it yet");
        assert!(!said.once_more().unwrap().allows("Send Ana the invoice"));
    }

    /// They said it while this was done, and not to whoever does it.
    #[test]
    fn a_press_has_no_leave_of_what_was_only_overheard() {
        let mut said = AskedFor::in_words("Find the invoice from March");
        said.overhears("Delete the old photos");
        assert!(!said.allows("Delete the old photos"), "it is no request for more");
        let asked = said.once_more().unwrap();
        assert!(!asked.allows("Delete the old photos"), "nor is it one by a press");
        assert_eq!(asked.words(), "Find the invoice from March");
        // What they want of whoever does it is part of the request, and that was heard as well.
        said.overhears("and send it to Ana");
        said.adds(AskedFor::in_words("and send it to Ana"));
        let asked = said.once_more().unwrap();
        assert!(asked.allows("Send Ana the invoice") && !asked.allows("Delete the old photos"));
        assert_eq!(asked.words(), "Find the invoice from March\nand send it to Ana");
    }

    /// The same behind the button under what a press did.
    #[test]
    fn what_they_took_back_meanwhile_stays_so() {
        let mut said = AskedFor::in_words("Send Ana the invoice");
        said.overhears("don't send it yet");
        let once = said.once_more().unwrap();
        let twice = once.once_more().unwrap();
        for asked in [once, twice] {
            assert!(!asked.allows("Send Ana the invoice") && !asked.lets_send());
            assert_eq!(asked.words(), "Send Ana the invoice");
        }
    }

    #[test]
    fn only_their_own_request_has_a_button() {
        let program = AskedFor::by_a_program("Cursor").in_its_words("Send Ana the invoice");
        for asked in [program, AskedFor::by_itself(), AskedFor::default()] {
            assert_eq!(asked.once_more(), None);
        }
    }
}

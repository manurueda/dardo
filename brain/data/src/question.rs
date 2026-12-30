//! What the user was asked about a line, as the record may keep it.

use dardo_protocol::brain::{Answer, Asks, Question};

use crate::kept;

/// Before they have answered. `rule`: why somebody asks about this `line`. It names things as the line does. `says`: all
/// that they read, which has the text in it that would be written.
pub fn question(line: &str, how: Asks, rule: &str, does: Vec<String>, says: &str) -> Question {
    Question {
        how,
        rule: kept::how(line, rule),
        does,
        says: kept::says(says),
        answer: Answer::Nothing,
        took_ms: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(line: &str, rule: &str, says: &str) -> (String, String) {
        let question = question(line, Asks::First, rule, vec![], says);
        (question.rule, question.says)
    }

    #[test]
    fn it_has_the_rule_and_what_stood_on_the_card_and_no_text_of_theirs() {
        let long = "see you at eight and bring the red folder with you, or else we have to begin anew";
        let line = format!("type \"{long}\"");
        let begins = &long[..70];
        for (line, rule, says, expected) in [
            (
                "click 325 191",
                "risk 0.75 >= 0.6",
                "¿Pulso eso?",
                ["risk 0.75 >= 0.6", "¿Pulso eso?"],
            ),
            (
                "click 10 10",
                "target is button \"Delete\" in dialog \"Delete Report 12?\"",
                "Delete “Report 12”?",
                [
                    "target is button \"Delete\" in dialog \"Delete Report 12?\"",
                    "Delete \"…\"?",
                ],
            ),
            // The card has only the beginning of a long text.
            (
                &line,
                "types into textarea \"Notes\"",
                &format!("¿Escribo «{begins}…» en «Notas»?"),
                ["types into textarea (5 letters)", "¿Escribo \"…\" en \"…\"?"],
            ),
        ] {
            assert_eq!(
                kept(line, rule, says),
                (expected[0].into(), expected[1].into()),
                "{line}"
            );
        }
    }
}

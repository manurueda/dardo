//! Whether somebody said it. A key of the keyboard, a chair or a breath is written down as "Sí."
//! now and then, and a message would go out by that.

use dardo_gate::besides_a_yes;
use dardo_protocol::media::RATE;
use dardo_speech::has_a_voice;

/// What counts of the `words` that were heard in this `sound`: a yes only when there is a voice
/// in it. A no and a stop always do, since nothing is lost by them. Of no sound at all nobody
/// can tell. True: they had a yes without one.
pub fn voiced(words: String, sound: &[i16]) -> (String, bool) {
    match besides_a_yes(&words) {
        Some(rest) if !sound.is_empty() && !has_a_voice(sound, RATE) => (rest, true),
        _ => (words, false),
    }
}

#[cfg(test)]
mod tests {
    use dardo_gate::{Effect, Matter, Question, Reply};
    use dardo_speech::{is_mute, is_stop};
    use dardo_text::answers::ANSWERS;
    use dardo_text::tongue::Tongue;

    use super::*;
    use crate::testing::{quiet, scraping, speech};

    #[test]
    fn a_yes_takes_a_voice_and_nothing_else_does() {
        let keys = [scraping(8), quiet(90), scraping(12), quiet(90), scraping(8)].concat();
        for noise in [scraping(400), keys] {
            for yes in ["Sí.", "Yes.", "OK, send it.", "Sí, págala.", "Sí a todo.", "はい。"] {
                assert_eq!(voiced(yes.into(), &noise), (String::new(), true), "{yes}");
            }
            for words in ["", "No.", "Para.", "Stop.", "Sí, para.", "Gracias.", "Abre el correo."] {
                assert_eq!(voiced(words.into(), &noise), (words.into(), false));
            }
            assert_eq!(voiced("Vale. Para.".into(), &noise), ("Para.".into(), true));
        }
        // Of no sound nobody can tell.
        for sound in [
            speech(300),
            [scraping(300), speech(120), scraping(300)].concat(),
            vec![],
        ] {
            assert_eq!(voiced("Sí.".into(), &sound), ("Sí.".into(), false));
        }
    }

    /// In every language, and whatever waits for them.
    #[test]
    fn a_no_and_a_stop_beside_a_yes_are_not_lost_with_it() {
        let asks = |matter, does: &[Effect], tongue| Question {
            matter,
            does: does.iter().copied().collect(),
            tongue,
            ..Question::default()
        };
        for row in &ANSWERS {
            let tongue = Tongue::first_of(&[row.language.code().to_owned()]);
            let waits = [
                asks(Matter::Line, &[], tongue),
                asks(Matter::Line, &[Effect::Sends], tongue),
                asks(Matter::Money, &[Effect::Pays], tongue),
                asks(Matter::Messages { talked_since: false }, &[Effect::Sends], tongue),
                asks(Matter::Theirs, &[], tongue),
            ];
            let yes = row.yes.split('|').next().unwrap_or("ja");
            let noes = [row.no, row.stop, row.cancel, row.mute].join("|");
            for no in noes.split('|').filter(|no| !no.is_empty()) {
                for said in [
                    format!("{yes}, {no}."),
                    format!("{yes}. {no}."),
                    format!("{no}. {yes}."),
                ] {
                    let (rest, _) = voiced(said.clone(), &scraping(8));
                    assert!(is_stop(&rest) || !is_stop(&said), "{said} {rest}");
                    assert!(is_mute(&rest) || !is_mute(&said), "{said} {rest}");
                    for asks in &waits {
                        let [all, some] = [&said, &rest].map(|words| asks.reply(words, Some(asks)));
                        assert!(
                            some == Some(Reply::No) || all != Some(Reply::No),
                            "{said} {rest} {asks:?}"
                        );
                        assert!(!some.is_some_and(|reply| reply.is_a_yes()), "{said} {rest} {asks:?}");
                    }
                }
            }
        }
    }
}

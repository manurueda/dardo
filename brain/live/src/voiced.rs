//! Whether somebody said it. A key of the keyboard, a chair or a breath is written down as "Sí."
//! now and then, and a message would go out by that.

use dardo_gate::besides_a_yes;
use dardo_protocol::media::RATE;
use dardo_speech::has_a_voice;

/// What counts of the `words` that were heard in this `sound`: a yes only when there is a voice
/// in it. A no and a stop always do, since nothing is lost by them. Of no sound at all nobody
/// can tell.
pub fn voiced(words: String, sound: &[i16]) -> String {
    match besides_a_yes(&words) {
        Some(rest) if !sound.is_empty() && !has_a_voice(sound, RATE) => rest,
        _ => words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{quiet, scraping, speech};

    #[test]
    fn a_yes_takes_a_voice_and_nothing_else_does() {
        let keys = [scraping(8), quiet(90), scraping(12), quiet(90), scraping(8)].concat();
        for noise in [scraping(400), keys] {
            for yes in ["Sí.", "Yes.", "OK, send it.", "Sí, págala.", "Sí a todo.", "はい。"] {
                assert_eq!(voiced(yes.into(), &noise), "", "{yes}");
            }
            for words in ["", "No.", "Para.", "Stop.", "Sí, para.", "Gracias.", "Abre el correo."] {
                assert_eq!(voiced(words.into(), &noise), words);
            }
            assert_eq!(voiced("Vale. Para.".into(), &noise), "Para.");
        }
        // Of no sound nobody can tell.
        for sound in [
            speech(300),
            [scraping(300), speech(120), scraping(300)].concat(),
            vec![],
        ] {
            assert_eq!(voiced("Sí.".into(), &sound), "Sí.");
        }
    }
}

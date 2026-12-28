//! What they do not want, in words that no request has: "it must not go out
//! yet", "keep everything". Where a "don't" stands before such a word, see
//! `AskedFor`.

use std::sync::LazyLock;

use regex::Regex;

use crate::dictated::without_a_message;
use crate::effect::{Effect, Effects};
use crate::spoken::pattern;
use crate::word_tables as tables;

/// `line`: see `plain`. `wanted`: what the same line asks for. What somebody else is to be told refuses nothing.
pub(crate) fn refused_in(line: &str, wanted: &Effects) -> Effects {
    static REFUSED: LazyLock<Vec<(Effect, Regex)>> = LazyLock::new(|| {
        let read = |(effect, words): &(Effect, &[&str])| (*effect, any_of(words));
        tables::REFUSED.iter().map(read).collect()
    });
    static KEPT: LazyLock<Regex> = LazyLock::new(|| any_of(tables::KEPT));
    let line = &to_dardo(line);
    let refused = REFUSED.iter().filter(|(_, words)| words.is_match(line));
    let mut refused: Effects = refused.map(|(effect, _)| *effect).collect();
    if !wanted.contains(&Effect::Deletes) && KEPT.is_match(line) {
        refused.insert(Effect::Deletes);
    }
    refused
}

fn any_of(words: &[&str]) -> Regex {
    pattern(&format!(r"(?:^|[^\w])(?:{})", words.join("|")))
}

/// The line without what somebody else hears of it. A "but" ends that: "write to Ana that I am late but it must not
/// go out yet".
fn to_dardo(line: &str) -> String {
    let parts =
        |text: &str, but: &str, read: fn(&str) -> String| text.split(but).map(read).collect::<Vec<_>>().join(but);
    parts(&parts(line, " but ", without_a_message), " pero ", without_a_message)
}

#[cfg(test)]
mod tests {
    use Effect::{Deletes, Sends};

    use super::*;
    use crate::AskedFor;

    /// How people say it when no "don't" stands before a word of a request.
    #[test]
    fn what_they_do_not_want_is_known_in_many_words() {
        let sends = [
            "write to Ana, but hold off on sending it",
            "write to Ana, but hold off sending it",
            "write to Ana, but hold off for now",
            "write to Ana but it must not go out yet",
            "write to Ana, it mustn't go out yet",
            "write to Ana, but it shouldn't go out before tomorrow",
            "write to Ana, but it should not be sent yet",
            "write to Ana. It must not be sent.",
            "write to Ana and leave it unsent",
            "write to Ana and keep it in the drafts",
            "write to Ana and leave it in my drafts",
            "write to Ana and save it to drafts",
            "write to Ana, but stop before sending",
            "write to Ana, but leave the sending to me",
            "write to Ana, but nothing should be sent",
            "write to Ana, but nothing may go out",
            "answer my mail, but nothing goes out without me",
            "write to Ana, but refrain from sending it",
            "write to Ana, but avoid sending it for now",
            "write to Ana, but wait with sending it",
            "write to Ana, but wait to send it",
            "tidy up my mail and send nothing",
            "write to Ana, I don't want it sent yet",
            "write to Ana, I don't want it to go out yet",
            "write to Ana, but it's not to be sent yet",
            "tidy up my mail, no message should go out",
            "write to Ana, but don't let it go out yet",
            "write to Ana that I am late, but it must not go out yet",
            "write to Ana, just don't hit send",
            "type a message to Ana but leave it there",
            "write to Ana and wait before sending",
            "write to Ana, not sending it yet",
            "escribe a Ana, pero que no salga todavía",
            "escribe a Ana, y que no salga aún",
            "escribe a Ana, pero no debe salir todavía",
            "escribe a Ana, pero no tiene que salir hasta mañana",
            "escribe a Ana, pero aguanta el envío",
            "escribe a Ana y espera con el envío",
            "escribe a Ana y para antes de enviarlo",
            "escribe a Ana y déjalo en borradores",
            "escribe a Ana y guárdalo en borradores",
            "escribe a Ana y déjalo escrito",
            "escribe a Ana y déjalo sin mandar",
            "escribe a Ana, pero no hay que mandarlo",
            "contesta el correo, pero nada debe enviarse",
            "contesta el correo, pero que no se mande nada",
            "escribe a Ana, pero espera para mandarlo",
            "escribe a Ana, no quiero que salga todavía",
            "escribe a Ana, pero nada de enviarlo todavía",
            "escribe a Ana, pero deja el envío para mí",
            "escribe a Ana, pero no debe ser enviado",
            "escribe a Ana, pero del envío me encargo yo",
            "escribe a Ana pero que no se envíe todavía",
            "escribe a Ana y espera antes de enviar",
            "escribe a Ana, ya lo mando yo",
            "escribe a Ana pero no le des a enviar",
            "escribe a Ana, no quiero que lo mandes aún",
            "escribe a Ana, pero que no salga",
        ];
        let deletes = [
            "tidy up my downloads, but keep everything",
            "tidy up my downloads and keep everything",
            "tidy up my downloads, but keep them all",
            "tidy up my downloads, but keep all the files",
            "tidy up my downloads, but keep every file",
            "tidy up my downloads, I want to keep everything",
            "tidy up my downloads. Nothing should be deleted.",
            "tidy up my downloads, but nothing may be removed",
            "tidy up my downloads, but nothing gets deleted",
            "tidy up my downloads, nothing must be lost",
            "tidy up my downloads, nothing is to be thrown away",
            "tidy up my downloads, I don't want to lose anything",
            "tidy up my downloads, I don't want anything deleted",
            "read my downloads, but leave everything where it is",
            "read my downloads, but leave the files alone",
            "tidy up my downloads and delete nothing",
            "tidy up my downloads without losing anything",
            "tidy up my downloads, no file should be deleted",
            "tidy up my downloads, but the photos must not be deleted",
            "tidy up my downloads, none of it should be thrown away",
            "tidy up my downloads and make sure nothing is lost",
            "tidy up my downloads, but hold off on deleting",
            "tidy up my downloads, but avoid deleting files",
            "don't remove any files while you tidy up my downloads",
            "tidy up my downloads, never delete a file",
            "ordena mis descargas, pero guárdalo todo",
            "ordena mis descargas, pero consérvalo todo",
            "ordena mis descargas y conserva todos los archivos",
            "ordena mis descargas, pero mantén todos los archivos",
            "mira mis descargas, pero deja todo como está",
            "mira mis descargas, pero deja los archivos como están",
            "ordena mis descargas, pero que no se borre nada",
            "ordena mis descargas, no se debe borrar nada",
            "ordena mis descargas, nada debe borrarse",
            "ordena mis descargas, pero que no se pierda nada",
            "ordena mis descargas, no quiero perder nada",
            "ordena mis descargas sin perder nada",
            "mira mis descargas, pero no toques los archivos",
            "ordena mis descargas y quédate con todo",
            "ordena mis descargas, pero nada de borrar",
            "ordena mis descargas, no hay que borrar nada",
            "ordena mis descargas y no elimines ninguna",
            "ordena mis descargas pero no tires nada a la papelera",
        ];
        let mut missed = vec![];
        for (all, does) in [(&sends[..], Sends), (&deletes[..], Deletes)] {
            let waits = |words: &str| AskedFor::in_words(words).waits_for(Some(&[does].into()));
            missed.extend(all.iter().copied().filter(|words| !waits(words)));
        }
        assert!(missed.is_empty(), "{} are not held: {missed:#?}", missed.len());
    }

    #[test]
    fn who_holds_off_on_a_deed_does_not_want_it_yet() {
        for (words, does) in [
            ("fill in the order, but hold off on buying it", Effect::Pays),
            ("fill in the order and hold off paying", Effect::Pays),
            ("save the page, but hold off on closing it", Effect::Closes),
            ("save the page, but hold off on deleting it", Deletes),
        ] {
            assert_eq!(refused_in(words, &Effects::new()), Effects::from([does]), "{words}");
        }
    }

    /// What sounds like it and is about something else costs no question.
    #[test]
    fn who_only_sounds_like_a_no_refuses_nothing() {
        let sends = [
            "send Ana the report, nothing else should go out",
            "send nothing but the PDF",
            "tell Ana that it must not go out yet",
            "tell Ana to hold off on sending the invoice",
            "tell Ana to leave it in the drafts",
            "dile a Ana que no salga todavía",
            "dile a Ana que llego tarde, que no salga todavía",
            "pregunta a Ana si nada debe enviarse",
            "the mail was not sent, send it again",
            "the mail did not go out, send it again",
            "the message can't be sent, look why and send it",
            "nothing was sent, send it again",
            "no ha salido el correo, mándalo otra vez",
            "open the drafts and send the first one",
            "send the ones in my drafts",
            "abre los borradores y manda el primero",
            "envía los borradores",
            "mira el envío de Amazon y mándaselo a Ana",
            "espera a que conteste y envíaselo",
            "wait until she answers, then send it",
            "avoid Monday and send it on Tuesday",
            "hold off the alarm and send Ana the photo",
            "no salgas de la ventana y mándalo",
            "keep everything and send it to Ana",
            "avoid the word sending in it and send it",
            "wait to see whether she answers and send it then",
            "recorta la foto para que no salga mi coche y mándasela a Ana",
        ];
        let deletes = [
            "delete the drafts but keep everything else",
            "delete the old ones and leave the rest alone",
            "borra los duplicados y conserva todo lo demás",
            "borra el viejo y deja los demás como están",
            "archive the old mails, keep the new ones",
            "keep all tabs open",
            "keep it short",
            "keep going",
            "keep everything in one folder and delete the old one",
            "keep everything tidy and delete the junk",
            "keep everything and delete the duplicates",
            "delete nothing but the duplicates",
            "nothing but the duplicates should be deleted",
            "remove the background and leave everything else as it is",
            "nothing was deleted, delete it again",
            "I lost everything, find the backup",
            "mantén todas las pestañas abiertas",
            "guárdalo todo en una carpeta y borra la vieja",
            "tell Ana to keep everything",
            "tell Ana that nothing should be deleted",
            "dile a Ana que no quiero perder nada",
            "conserva los nuevos y borra los viejos",
            "leave the drafts and delete the rest",
            "don't lose time, delete the old ones",
            "no quiero perder el tiempo, borra los viejos",
        ];
        let mut held = vec![];
        for (all, does) in [(&sends[..], Sends), (&deletes[..], Deletes)] {
            let waits = |words: &str| AskedFor::in_words(words).waits_for(Some(&[does].into()));
            held.extend(all.iter().copied().filter(|words| waits(words)));
        }
        assert!(held.is_empty(), "{} wait for a yes: {held:#?}", held.len());
    }
}

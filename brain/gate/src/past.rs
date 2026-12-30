//! Verbs that only their accent tells from an order: "envié" is what somebody did, and "envie" what they want. The
//! tables of a request are in plain letters, since many people leave the accents out, and there the two are one word.

use std::sync::LazyLock;

use regex::Regex;

use crate::linear::build;
use crate::spoken::{marked, plain};

/// How such a verb ends: "pagué" and "pagó" in Spanish, "payé" in French, "pagà" in Catalan, "pagò" in Italian,
/// "pagámos" in Portuguese. Shorter words are something else: "qué", "sé", "là".
const IS_OVER: &str = r"\b\w{3,}(?:[éóàò]|ámos)\b";
/// These end like one, and the tables have a word for them or for what is written so without the accent: what is still to
/// come ("enviaré"), an order in Argentina ("respondé", from a verb that says "respondí"), and what is no verb.
const IS_NOT: &str = "\\w+[aei]ré|(?:respond|vend|met|cog|escog|corr|acced|ofrec|agradec|proced)é|café|esté|porqué|\
     està|déjà|voilà|però";

/// Small letters without accents, for whoever looks for an order or for a yes in them. A verb whose accent says that it
/// is over keeps it, and so is no word of the tables. Without its accent it is the order that it always was.
pub(crate) fn as_order(words: &str) -> String {
    static OVER: LazyLock<Regex> = LazyLock::new(|| build(IS_OVER));
    static NOT: LazyLock<Regex> = LazyLock::new(|| build(&format!("^(?:{IS_NOT})$")));
    let marked = marked(words);
    let mut read = String::with_capacity(marked.len());
    let mut from = 0;
    for verb in OVER.find_iter(&marked).filter(|word| !NOT.is_match(word.as_str())) {
        read += &plain(&marked[from..verb.start()]);
        read += verb.as_str();
        from = verb.end();
    }
    read + &plain(&marked[from..])
}

#[cfg(test)]
mod tests {
    use dardo_text::answers::ANSWERS;

    use super::*;
    use crate::asked_for::{AskedFor, says_yes_to};
    use crate::effect::Effect::{self, Closes, Deletes, Leaves, Pays, Sends, SignsIn};
    use crate::yes_or_no::{agrees, agrees_to_send, is_yes, lets_go, says_done, says_to_pay, says_to_send};

    fn asks_for(words: &str, effect: Effect) -> bool {
        let asked = AskedFor::in_words(words);
        match effect {
            // Also in the languages in which only money is known.
            Pays => asked.orders_to_pay(),
            _ => asked.effects().unwrap().contains(&effect),
        }
    }

    #[test]
    fn what_they_did_is_no_order_and_the_same_without_its_accent_is_one() {
        for (over, order, effect) in [
            ("Ya le envié el informe a Ana.", "Envie el informe a Ana.", Sends),
            ("reenvié el correo", "reenvie el correo", Sends),
            ("mandé la foto", "mande la foto", Sends),
            ("Publiqué la nota y me fui", "Publique la nota", Sends),
            ("contesté a Ana", "conteste a Ana", Sends),
            ("invité a Ana y a Theo", "invite a Ana y a Theo", Sends),
            ("Borré la carpeta sin querer.", "Borre la carpeta.", Deletes),
            ("eliminé dos notas", "elimine dos notas", Deletes),
            ("descarté los cambios", "descarte los cambios", Deletes),
            ("pagué la factura", "pague la factura", Pays),
            ("Compré dos billetes ayer", "Compre dos billetes", Pays),
            ("alquilé un coche", "alquile un coche", Pays),
            ("reservé un hotel", "reserve un hotel", Pays),
            ("pagué 20 euros a Ana", "pague 20 euros a Ana", Pays),
            ("mandé 20 euros a Ana", "mande 20 euros a Ana", Pays),
            ("inicié sesión", "inicie sesión", SignsIn),
            ("entré en la cuenta", "entre en la cuenta", SignsIn),
            ("cancelé la suscripción", "cancele la suscripción", Leaves),
            ("anulé los pagos", "anule los pagos", Leaves),
            ("cerré la ventana", "cierre la ventana", Closes),
            // Portuguese.
            ("enviámos o relatório", "enviamos o relatório", Sends),
            ("mandámos a foto", "mandamos a foto", Sends),
            // Catalan.
            ("l'Ada comprà un bitllet", "compra un bitllet", Pays),
            ("la Nora envià la foto", "envia la foto", Sends),
            // French.
            ("j'ai payé la facture", "paye la facture", Pays),
            ("j'ai commandé une pizza", "commande une pizza", Pays),
            ("j'ai réservé un hôtel", "réserve un hôtel", Pays),
            ("j'ai invité Ana", "invite Ana", Sends),
        ] {
            assert!(!asks_for(over, effect), "{over}");
            assert!(asks_for(order, effect), "{order}");
        }
    }

    /// An order in Argentina, what is still to come, and words that are no verb at all.
    #[test]
    fn an_accent_that_says_something_else_changes_nothing() {
        for (words, effect) in [
            ("mandá la foto a Ana", Sends),
            ("respondé a Ana", Sends),
            ("respondé que sí", Sends),
            ("borrá la carpeta", Deletes),
            ("comprá dos billetes", Pays),
            ("pagá la factura", Pays),
            ("vendé las acciones", Pays),
            ("cogé un taxi", Pays),
            ("accedé a la cuenta", SignsIn),
            ("no sé qué ha pasado, envíalo", Sends),
            ("pídeme un café", Pays),
        ] {
            assert!(asks_for(words, effect), "{words}");
        }
        // "I'll send it myself."
        for words in ["escribe a Ana, yo lo enviaré", "escribe a Ana, yo se lo mandaré"] {
            let asked = AskedFor::in_words(words);
            assert!(asked.refuses(Some(&[Sends].into())), "{words}");
        }
    }

    #[test]
    fn what_they_did_is_no_yes_either() {
        let sends = [Sends].into();
        for words in ["Ya lo envié", "lo mandé ahora mismo", "ya mandé el correo, gracias"] {
            let is_one = is_yes(words) || lets_go(words) || says_to_send(words) || agrees_to_send(words);
            assert!(!is_one && !says_yes_to(words, &sends), "{words}");
        }
        for words in ["Ya lo envie", "mandelo ahora mismo", "ya, mande el correo, gracias"] {
            assert!(lets_go(words) && says_yes_to(words, &sends), "{words}");
        }
        // What the ear cuts off: "compré los billetes".
        for words in ["compré los", "sí, pagué la", "Payé !", "acheté"] {
            assert!(!says_to_pay(words), "{words}");
        }
        for words in ["compre los", "sí, páguela", "paye", "achète"] {
            assert!(says_to_pay(words), "{words}");
        }
        assert!(!agrees("continué") && agrees("continúe"));
        assert!(says_done("ya lo marqué") && says_done("terminé") && says_done("c'est terminé"));
    }

    /// "¿Lo envió Ana?" is no offer to send it, so their "yes" lifts nothing.
    #[test]
    fn who_asks_whether_it_was_done_offers_nothing() {
        let sends = [Sends].into();
        let is_kept = |told: &str| {
            let asked = AskedFor::in_words("escribe a Ana, pero no lo envíes\nsí").to(told);
            asked.refuses(Some(&sends))
        };
        for told in ["¿Lo envió Ana ayer?", "¿Lo mandó ya Theo?", "¿Se lo envié yo ayer?"] {
            assert!(is_kept(told), "{told}");
        }
        for told in ["¿Lo envío ya?", "¿Lo mando?", "¿Quieres que lo envíe?"] {
            assert!(!is_kept(told), "{told}");
        }
    }

    /// The name of somebody is compared with what is typed, which has no accents by then.
    #[test]
    fn a_name_that_ends_so_is_still_a_name() {
        let asked = AskedFor::in_words("escribe llego tarde, el chat es el de José");
        assert!(!asked.text().is_in(Some("José")) && asked.text().is_in(Some("llego tarde")));
    }

    /// "Oké" and "voilà" are a yes, and "però" is "but".
    #[test]
    fn no_answer_of_the_other_languages_loses_a_word() {
        for row in &ANSWERS {
            for cell in [
                row.yes,
                row.go_on,
                row.pays,
                row.sends,
                row.fillers,
                row.thanks,
                row.please,
                row.before,
            ] {
                for way in cell.split('|').filter(|_| !row.needs_marks) {
                    assert_eq!(as_order(way), plain(way), "{}: {way}", row.language.name());
                }
            }
        }
        assert_eq!(as_order("Però està bé"), "pero esta be");
    }
}

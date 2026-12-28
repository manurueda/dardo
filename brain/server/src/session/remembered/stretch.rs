//! Their own words, of which a model has made others: it writes "My shoe size is 42" of "my shoe size is forty two", and
//! puts right what was heard wrong. Nobody can tell that from what it has read on a page. So the stretch of their words is
//! kept that its sentence stands for, and nothing else gets in.

use super::own_words::{Word, from_to, read};
use super::sentences;
use super::ways::{around_the_asking, says_not};

/// So many words more may stand before and behind what both say: "cuarenta y dos" is "42".
const MORE: usize = 3;
/// "Acuérdate de que", "remember that": what they want kept begins behind it. Without marks.
const THAT: [&str; 6] = ["che", "dass", "dat", "que", "that", "ze"];
/// "Remember to call Ana", "acuérdate de llamar a Ana": that is to be done, and once.
const TO_DO: [&str; 2] = ["de", "to"];

/// What `what` stands for in what they said. `None`: nothing there does, or nobody can tell where it begins or ends.
pub fn as_they_said<'s>(what: &str, said: &'s str) -> Option<&'s str> {
    let says_no = says_not(what);
    let mut what = read(what);
    let pieces: Vec<Vec<Word<'_>>> = sentences(said).flat_map(around_the_asking).map(read).collect();
    // To a day a model adds which year it will be.
    what.retain(|word| !is_a_year(word) || pieces.iter().any(|piece| has(piece, word)));
    let says: Vec<&Word<'_>> = what.iter().filter(|word| !word.is_small()).collect();
    // Of two that say as much of it the last one.
    let piece = pieces
        .iter()
        .max_by_key(|piece| says.iter().filter(|word| has(piece, word)).count())?;
    let (theirs, others): (Vec<&Word<'_>>, _) = says.iter().partition(|word| has(piece, word));
    // A model that makes one sentence of two is to write it again: neither of them is all of it.
    let is_of_two = others
        .iter()
        .any(|word: &&Word<'_>| pieces.iter().any(|piece| has(piece, word)));
    if theirs.is_empty() || theirs.len() < others.len() || is_of_two {
        return None;
    }
    let stretch = &piece[begins(&what, piece)?..=ends(&what, piece)?];
    let of_theirs_alone = || stretch.iter().filter(|word| !has(&what, word));
    let said_else: Vec<&Word<'_>> = of_theirs_alone()
        .filter(|word| !word.is_small() && !word.is_open())
        .collect();
    let written_else: Vec<&Word<'_>> = others.iter().copied().filter(|word| !word.is_a_number()).collect();
    // "Save my number" does not say which, and a model may have read one.
    let has_both_ends = has(piece, says.first()?) && has(piece, says.last()?);
    let is_enough = if has_both_ends {
        theirs.len() + said_else.len() > 1
    } else {
        !said_else.is_empty()
    };
    // It says more than they, who left open who "she" is or when "tomorrow" is.
    let more = others.iter().filter(|word| !word.is_open()).count();
    let knows_more = more > said_else.len() && of_theirs_alone().any(Word::is_open);
    // "CEO" was heard for "Teo", or a page has another boss for them: who it is only they can tell.
    let is_somebody_else = !said_else.is_empty()
        && !written_else.is_empty()
        && said_else.iter().chain(&written_else).any(|word| word.is_a_name());
    // "Save my order number, please" says none: a model has read one, and only they can tell that it is theirs.
    let is_read = written_else.len() < others.len() && !said_else.iter().any(|word| word.counts());
    if !is_enough || knows_more || is_somebody_else || is_read {
        return None;
    }
    let own = from_to(said, stretch.first()?.written, stretch.last()?.written);
    // "Sin azúcar" was heard as "es en azúcar": only they can tell.
    (says_not(own) == says_no).then_some(own)
}

/// Behind "that", if there is one, or with all that stands before it.
fn begins(what: &[Word<'_>], piece: &[Word<'_>]) -> Option<usize> {
    let first = |of: &[Word<'_>], other: &[Word<'_>]| of.iter().position(|word| !word.is_small() && has(other, word));
    let (before, first) = (first(what, piece)?, first(piece, what)?);
    let is_one = |word: &Word<'_>, of: &[&str]| matches!(&word.keys[..], [key] if of.contains(&key.as_str()));
    let that = piece[..first].iter().rposition(|word| is_one(word, &THAT));
    let begins = that.map_or(0, |at| at + 1);
    let is_to_do = that.is_none() && is_one(&piece[0], &TO_DO);
    (!is_to_do && first - begins <= before + MORE).then_some(begins)
}

/// Where both end, or behind what they said in the place of its last words.
fn ends(what: &[Word<'_>], piece: &[Word<'_>]) -> Option<usize> {
    let last = |of: &[Word<'_>], other: &[Word<'_>]| of.iter().rposition(|word| !word.is_small() && has(other, word));
    let (at, last) = (last(what, piece)?, last(piece, what)?);
    let behind = &what[at + 1..];
    if behind.iter().all(Word::is_small) {
        return Some(last);
    }
    let end = piece.len() - 1;
    (end - last <= behind.len() + MORE).then_some(end)
}

fn is_a_year(word: &Word<'_>) -> bool {
    let digits = word.written.strip_prefix("20");
    digits.is_some_and(|two| two.len() == 2 && two.bytes().all(|digit| digit.is_ascii_digit()))
}

/// Also in another form.
fn has(words: &[Word<'_>], word: &Word<'_>) -> bool {
    words.iter().any(|one| word.is(one) || word.is_a_form_of(one))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the ear wrote it, and as a model did then: a number in digits, the day of this week, what was heard wrong put
    /// right, one word more.
    #[test]
    fn what_a_model_says_in_other_words_stands_in_theirs() {
        for (said, what, own) in [
            (
                "recuerda que mi número de zapato es el cuarenta y dos",
                "Mi número de zapato es el 42",
                "mi número de zapato es el cuarenta y dos",
            ),
            (
                "Remember that my mother's birthday is on the 21st of June, and open Notes.",
                "My mother's birthday is on June 21",
                "my mother's birthday is on the 21st of June",
            ),
            (
                "I was born on the 3rd of March, 1990, save that in your memory.",
                "I was born on March 3, 1990",
                "I was born on the 3rd of March, 1990",
            ),
            (
                "Remember that I'm in Lisbon until the second of January.",
                "I'm in Lisbon until January 2, 2027",
                "I'm in Lisbon until the second of January",
            ),
            (
                "Abre Notas y acuérdate de que estoy en Lisboa hasta el 2 de enero.",
                "Estoy en Lisboa hasta el 2 de enero de 2027",
                "estoy en Lisboa hasta el 2 de enero",
            ),
            (
                "Los correos a clientes siempre con copia a Grace, recuérdalo.",
                "Los correos a clientes van siempre con copia a Grace",
                "Los correos a clientes siempre con copia a Grace",
            ),
            (
                "i prefer isle seats keep that in mind for next time",
                "I prefer aisle seats",
                "i prefer isle seats",
            ),
            // "So" for "that is why", and who she is they have said.
            (
                "Recuerda que mi marido no trabaja los lunes y que por eso los lunes no ceno en casa.",
                "Mi marido no trabaja los lunes, así que los lunes no ceno en casa",
                "mi marido no trabaja los lunes y que por eso los lunes no ceno en casa",
            ),
            (
                "Remember that Grace does the invoices, she's my accountant.",
                "Grace handles the invoices and is my accountant",
                "Grace does the invoices, she's my accountant",
            ),
            // In two breaths, and the asking alone.
            (
                "Mi jefa se llama Ana\nEse vuelo sale a las siete y media\nrecuérdalo",
                "Ese vuelo sale a las 7:30",
                "Ese vuelo sale a las siete y media",
            ),
        ] {
            assert_eq!(as_they_said(what, said), Some(own), "{what}");
        }
    }

    #[test]
    fn nobody_can_tell_what_they_said() {
        for (said, what) in [
            // A page has the number, and they have not said it.
            (
                "guarda mi número de teléfono en tu memoria",
                "Mi número de teléfono es 600111222",
            ),
            ("recuerda mi número de teléfono", "Mi número de teléfono es 600111222"),
            (
                "Recuerda mi número de pedido, por favor.",
                "Mi número de pedido es 4482",
            ),
            ("Recuerda a qué hora sale mi vuelo.", "Mi vuelo sale a las 7:30"),
            ("Remember the number on this page.", "The number is 4482"),
            // Or a calendar has the day.
            (
                "Remember that my Thursday flight leaves at half past 7.",
                "My flight on Thursday, December 31, 2026 leaves at half past 7",
            ),
            // Nobody here knows numbers in these words.
            (
                "Merk dir, dass meine Schuhgröße zweiundvierzig ist.",
                "Meine Schuhgröße ist 42",
            ),
            // Something else is on it, too, or somebody else.
            ("recuerda que uso Zed y léeme esta página", "El banco de Ada es otro"),
            ("recuerda que mi jefa es Ana", "Mi jefa es Eva"),
            // Who it is was heard wrong, or what.
            ("Nota que CEO es alérgico a los gatos.", "Teo es alérgico a los gatos"),
            ("remember that my terminal is ghosty", "My terminal is Ghostty"),
            (
                "Quiero que recuerdes que el Wii, Free de la oficina va fatal.",
                "El wifi de la oficina va fatal",
            ),
            // It says the contrary.
            (
                "Recuerda que me gusta el café solo es en azúcar.",
                "Me gusta el café solo y sin azúcar",
            ),
            ("remember that I never fly with that airline", "I fly with this airline"),
            // Who she is, which place and which day they have not said, and nobody knows it later.
            (
                "recuerda que ella lleva siempre las facturas",
                "Marta lleva siempre las facturas",
            ),
            (
                "remember that it closes at half past seven",
                "The studio closes at 7:30",
            ),
            ("remember that I don't work tomorrow", "I don't work on 29 December"),
            (
                "recuerda que mañana no trabajo en el estudio",
                "El 29 de diciembre no trabajo en el estudio",
            ),
            // It is to be done, and once.
            ("remember to call Ana at nine", "Call Ana at 9"),
            ("acuérdate de llamar a Ana a las nueve", "Llamar a Ana a las 9"),
            // Of two sentences neither is all of it.
            (
                "Recuerda que los martes no trabajo. Y los jueves tampoco.",
                "No trabajo los martes ni los jueves",
            ),
            // Where it ends nobody knows.
            (
                "recuerda que ceno a las siete y media y ábreme las notas de ayer",
                "Ceno a las 7:30",
            ),
            ("记住我的老板是王先生", "我的老板是李先生"),
            ("", "My terminal is Ghostty"),
            ("remember that", ""),
        ] {
            assert_eq!(as_they_said(what, said), None, "{what}");
        }
    }
}

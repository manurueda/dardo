//! Which sentences of a text are theirs, word for word. Who dictates says it all in one breath, and a model writes it
//! down: it puts in the marks, the capitals and the lines, and leaves out the "um". One of theirs has to be there
//! whole: "buy the boat" is not what "if Nora agrees, buy the boat" says.

use std::collections::HashMap;
use std::sync::LazyLock;

use dardo_text::courtesies::{COURTESIES, HESITATIONS, MURMURS, OPENINGS};
use dardo_text::sentences::{needs_no_space, sentences};
use dardo_text::tongue::Tongue;
use regex::Regex;

use crate::dictated::WRITES;
use crate::linear::build;
use crate::own_words::words;
use crate::spoken::{plain, word};

/// Between two sentences, where the model puts a mark.
const JOINS: [&str; 14] = [
    "and", "so", "also", "y", "e", "pues", "asi que", "o sea", "et", "und", "och", "og", "и", "а",
];
/// Before a sentence.
const BEFORE: [&str; 6] = ["vale", "venga", "ok", "okay", "entonces", "dardo"];
/// The mark of a question, as a word: "did I buy the boat?" does not say to buy it.
const ASKS: &str = "ʔ";

/// "If Nora agrees", "cuando baje de precio", "not yet": an order without it says something else. Not "sí", which is a yes.
const TURNS: [&str; 8] = [
    "if|unless|once|when(?:ever)?|until|till|in case|as (?:soon|long) as|provided",
    "si|cuando|salvo|a menos que|en cuanto|siempre que|hasta que|en caso de",
    "quand|lorsque|d[eè]s que|[aà] moins|tant que|quando|appena|a meno che|assim que",
    "wenn|falls|sobald|sofern|wanneer|zodra|tenzij|mits|n[aä]r|hvis|dersom|medmindre",
    "je[sś]li|je[zż]eli|gdy|kiedy|chyba że",
    r"no|not|\w+n['’]t|never|without|nunca|tampoco|sin|pas|jamais|sans|n[aã]o|non|senza",
    "nicht|kein(?:e[nmrs]?)?|nie|niet|geen|inte|ikke|не|нет",
    "only|s[oó]lo|solamente|só|somente|seulement|nur|soltanto|alleen|tylko|только",
];

/// The sentences of this `text` that are none of those that they `said`.
pub(crate) fn others<'a>(text: &'a str, said: &str, tongue: Tongue) -> Vec<&'a str> {
    let said: Vec<Vec<String>> = parts(said, tongue).flat_map(ways).collect();
    let mut written: Vec<(&str, Vec<String>)> = parts(text, tongue).map(|part| (part, spoken(part))).collect();
    let all = written.iter().flat_map(|(_, words)| words);
    let all: Vec<&str> = all.map(String::as_str).collect();
    if !all.iter().any(is_more_than_a_letter) {
        return written.into_iter().map(|(part, _)| part).collect();
    }
    let mut are_theirs: Vec<bool> = all.iter().map(|word| *word == ASKS).collect();
    for own in &said {
        for at in 0..all.len() {
            let end = at + length(own, &all[at..]);
            are_theirs[at..end].fill(true);
        }
    }
    let mut at = 0;
    written.retain(|(_, words)| {
        let those = &are_theirs[at..at + words.len()];
        at += words.len();
        those.contains(&false)
    });
    written.into_iter().map(|(part, _)| part).collect()
}

/// Those of the words that they `said` which this `text` has not.
pub(crate) fn left_out(text: &str, said: &str) -> String {
    let mut there: HashMap<String, usize> = HashMap::new();
    for word in spoken(text) {
        *there.entry(word).or_default() += 1;
    }
    let is_missing = |word: &String| {
        let left = there.get_mut(word).filter(|left| **left > 0);
        left.map(|left| *left -= 1).is_none()
    };
    let missing: Vec<String> = spoken(said).into_iter().filter(is_missing).collect();
    missing.join(" ")
}

/// "Y" is an answer, and so is "a", also after "compra el barco a Theo y avisa".
pub(crate) fn is_an_answer_by_letter(text: &str) -> bool {
    !spoken(text).iter().any(|word| is_more_than_a_letter(&word.as_str()))
}

/// In languages that put nothing between their words one letter is a word.
fn is_more_than_a_letter(word: &&str) -> bool {
    word.len() > 1
}

/// They said "if" or "not" more often than this `text` says it.
pub(crate) fn may_be_turned(text: &str, said: &str) -> bool {
    static TURN: LazyLock<Regex> = LazyLock::new(|| word(&TURNS));
    let turns = |text: &str| TURN.find_iter(&text.to_lowercase()).count();
    turns(text) < turns(said)
}

/// It is a title, or most of its words are theirs: "the photo is dark" after "that there photo is kinda dark".
pub(crate) fn is_near(sentence: &str, said: &str) -> bool {
    let (words, theirs) = (spoken(sentence), spoken(said));
    let in_both = words.iter().filter(|word| theirs.contains(word)).count();
    sentence.trim_end().ends_with(':') || 2 * in_both > words.len()
}

/// Whether these words order the same as the others, as far as anybody can tell: "paga la luz" and "haz el pago de la
/// luz". Two words are too few to say of what.
pub fn is_the_same_order(one: &str, other: &str) -> bool {
    let (one, other) = (spoken(one), spoken(other));
    let (few, many) = match one.len() < other.len() {
        true => (one, other),
        false => (other, one),
    };
    let in_both = few.iter().filter(|word| many.contains(word)).count();
    !few.is_empty() && (few.len() < 3 || 2 * in_both > few.len())
}

/// They gave this order before, in these very words. "Págalo" does not say what.
pub fn is_said_again(one: &str, other: &str) -> bool {
    let words = spoken(one);
    words.len() > 2 && words == spoken(other)
}

/// They said it and stopped there: a mark, an "and" or an "um" is before it and behind it. So a Return sends the last line
/// of a list by itself. "Two" is none of these in "buy two tickets".
pub(crate) fn is_a_piece(text: &str, said: &str, tongue: Tongue) -> bool {
    let text = without_asking(text, tongue);
    let (mut words, mut ends) = (vec![], vec![0]);
    for piece in pieces(said) {
        words.extend(spoken(&piece));
        ends.push(words.len());
    }
    let is_there = |from: &usize| ends.contains(&(from + text.len())) && words[*from..from + text.len()] == text;
    !text.is_empty() && ends.iter().any(is_there)
}

/// The pieces of what they `said` that all of this stands in.
pub(crate) fn pieces_with(text: &str, said: &str, tongue: Tongue) -> Vec<String> {
    let text = without_asking(text, tongue);
    let has_it = |piece: &String| spoken(piece).windows(text.len().max(1)).any(|words| words == text);
    pieces(said).into_iter().filter(has_it).collect()
}

/// What stands behind a colon is no piece of its own: it can be what somebody else has said.
fn pieces(said: &str) -> Vec<String> {
    const MARKS: [char; 11] = ['.', ',', ';', '!', '¿', '¡', '…', '\n', '،', '。', '、'];
    static BREAKS: LazyLock<Regex> = LazyLock::new(|| {
        let hesitations = HESITATIONS.into_iter().filter(|said| *said != "er");
        word(&hesitations.chain(JOINS).collect::<Vec<_>>())
    });
    let said = plain(said);
    let marked = said.split_inclusive(['?', '؟']).flat_map(|part| part.split(MARKS));
    marked.flat_map(|part| BREAKS.split(part)).map(str::to_owned).collect()
}

/// The words of a text of the model. It can have put a question where they did not say one.
fn without_asking(text: &str, tongue: Tongue) -> Vec<String> {
    parts(text, tongue)
        .flat_map(spoken)
        .filter(|word| word != ASKS)
        .collect()
}

/// Each sentence and each line, without the mark of a list.
fn parts(text: &str, tongue: Tongue) -> impl Iterator<Item = &str> {
    text.lines()
        .flat_map(move |line| sentences(without_its_mark(line), tongue))
}

/// "2. The photo is dark" as they said it. A Return sends the last line of a list, and nobody said its number.
pub(crate) fn without_its_mark(line: &str) -> &str {
    static MARK: LazyLock<Regex> = LazyLock::new(|| build(r"^\s*(?:[-*•]|\d{1,2}[.)])\s+"));
    &line[MARK.find(line).map_or(0, |mark| mark.end())..]
}

/// A sentence as they said it, and without the order to write it: "write that people pay too late".
fn ways(said: &str) -> [Vec<String>; 2] {
    let said = plain(said);
    let text = WRITES.replace(&said, "");
    let text = text.trim_start();
    let that = ["that ", "que "].into_iter().find_map(|that| text.strip_prefix(that));
    [spoken(&said), spoken(that.unwrap_or(text))]
}

/// Its words, without those that say nothing.
fn spoken(sentence: &str) -> Vec<String> {
    static NOTHING: LazyLock<Regex> = LazyLock::new(|| {
        // "Er" is "he" in German.
        let hesitations = HESITATIONS.into_iter().filter(|said| *said != "er");
        let polite = COURTESIES.into_iter().chain(MURMURS).chain(OPENINGS);
        let all: Vec<&str> = polite.chain(hesitations).chain(JOINS).collect();
        word(&all)
    });
    let line = plain(sentence).replace(['?', '؟'], &format!(" {ASKS} "));
    let mut spoken = vec![];
    for word in words(&NOTHING.replace_all(&line, " ")) {
        // Some languages put nothing between their words.
        match word.contains(needs_no_space) {
            true => spoken.extend(word.chars().map(String::from)),
            false => spoken.push(word),
        }
        forgets_the_second(&mut spoken);
    }
    let before = spoken.iter().take_while(|word| BEFORE.contains(&word.as_str())).count();
    spoken.split_off(before)
}

/// "For the, uh, the hall": it is written once. A number can have the same twice.
fn forgets_the_second(spoken: &mut Vec<String>) {
    let is_a_number = |word: &String| word.contains(|c: char| c.is_ascii_digit());
    let is_again = |n: &usize| {
        let (before, last) = spoken.split_at(spoken.len() - n);
        before.ends_with(last) && !last.iter().any(is_a_number)
    };
    let again = (1..=3).take_while(|n| 2 * n <= spoken.len()).find(is_again);
    spoken.truncate(spoken.len() - again.unwrap_or(0));
}

/// How many of the `written` words it takes until all of this sentence was there. None when it is not.
fn length(own: &[String], written: &[&str]) -> usize {
    let mut at = 0;
    for word in own {
        // The model has heard a question where they did not say one.
        while word != ASKS && written.get(at) == Some(&ASKS) {
            at += 1;
        }
        if written.get(at) != Some(&word.as_str()) {
            return 0;
        }
        at += 1;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn not_theirs<'a>(said: &str, text: &'a str) -> Vec<&'a str> {
        others(text, said, Tongue::NEITHER)
    }

    #[test]
    fn what_they_said_is_theirs_as_somebody_writes_it_down() {
        for (said, text) in [
            (
                "um, move the the link up and, uh, write why",
                "Move the link up. Write why.",
            ),
            (
                "Vale, pues quita el, eh, quita el enlace, por favor",
                "- Quita el enlace.",
            ),
            (
                "the photo is dark and nobody finds the link",
                "1. The photo is dark.\n2. Nobody finds the link.",
            ),
            ("write that nobody finds the link", "Nobody finds the link."),
            ("escribe que nadie encuentra el enlace", "Nadie encuentra el enlace."),
            (
                "does it open on the phone or is it only me",
                "Does it open on the phone? Or is it only me?",
            ),
            ("It's dark.\nMove the link", "It is dark. Move the link"),
            ("写真が暗くて、リンクが見えない。", "写真が暗くて、\nリンクが見えない。"),
        ] {
            assert_eq!(not_theirs(said, text), [""; 0], "{said}");
        }
    }

    /// The second of two equal orders ends in one point more.
    #[test]
    fn the_same_order_can_be_said_in_other_words() {
        for (one, other, is_the_same) in [
            ("move the link up", "move the link up..", true),
            ("quita el enlace", "por favor, haz lo de quitar el enlace", true),
            ("move the link up", "write to Nora about the boat", false),
            // Nobody can say of what.
            ("try it", "move the link up", true),
            ("", "move the link up", false),
        ] {
            assert_eq!(is_the_same_order(one, other), is_the_same, "{one}, {other}");
        }
    }

    #[test]
    fn an_order_is_said_again_in_the_same_words() {
        for (one, other, is_again) in [
            ("move the link up", "Move the link up, please.", true),
            ("move the link up", "move the photo up", false),
            // Nobody can say of what.
            ("move it", "move it", false),
        ] {
            assert_eq!(is_said_again(one, other), is_again, "{one}, {other}");
        }
    }

    #[test]
    fn what_is_left_out_is_counted_word_by_word() {
        for (text, missing) in [
            ("", "the photo is dark the link too"),
            ("The photo is dark.", "the link too"),
            ("Dark: the photo! The link, too.", "is"),
        ] {
            assert_eq!(
                left_out(text, "the photo is, um, dark and the link too"),
                missing,
                "{text}"
            );
        }
    }

    #[test]
    fn a_piece_is_between_two_marks() {
        let said = "The photo is dark, and nobody sees the two links. Is the menu too small? Look at it";
        for (text, is_one) in [
            ("- Nobody sees the two links.", true),
            ("The photo is dark. Nobody sees the two links.", true),
            ("look at it", true),
            ("The photo is dark. Look at it.", false),
            ("two", false),
            ("the two links", false),
            // They asked.
            ("Is the menu too small.", false),
            ("", false),
        ] {
            assert_eq!(is_a_piece(text, said, Tongue::NEITHER), is_one, "{text}");
        }
        assert!(!is_a_piece(
            "Move the link.",
            "Nora says: move the link",
            Tongue::NEITHER
        ));
    }

    #[test]
    fn an_order_that_lost_its_if_says_something_else() {
        for (said, text, is_turned) in [
            ("if Nora agrees, buy the boat", "Buy the boat.", true),
            ("buy the boat when it is cheaper", "Buy the boat.", true),
            ("buy the boat, only after the summer", "Buy the boat.", true),
            ("compra o barco só depois do verão", "Compra o barco.", true),
            ("don't buy the boat, look at it", "Buy the boat. Look at it.", true),
            ("compra el barco si Nora quiere", "Compra el barco.", true),
            ("Kauf das Boot nicht", "Kauf das Boot.", true),
            ("sí, compra el barco", "Compra el barco.", false),
            ("if Nora agrees, buy the boat", "Buy the boat if Nora agrees.", false),
        ] {
            assert_eq!(may_be_turned(text, said), is_turned, "{said}");
        }
    }

    #[test]
    fn what_a_model_puts_in_other_words_is_near() {
        let said = "that there photo of the boat is kinda dark, take another one maybe";
        for (text, near) in [
            ("The photo of the boat is dark.", true),
            ("Maybe take another photo.", true),
            ("What is wrong:", true),
            ("Rent the van from Friday to Sunday.", false),
            ("Do the first one.", false),
            ("y", false),
        ] {
            assert_eq!(is_near(text, said), near, "{text}");
        }
    }

    /// A word less can turn it around, and so can the mark of a question.
    #[test]
    fn a_sentence_without_some_of_it_is_not_theirs() {
        for (said, text, others) in [
            (
                "if Nora agrees, move the link up",
                "Move the link up.",
                vec!["Move the link up."],
            ),
            (
                "move the link up if Nora agrees",
                "Move the link up.",
                vec!["Move the link up."],
            ),
            (
                "don't move the link. The photo is dark",
                "Move the link. The photo is dark.",
                vec!["Move the link."],
            ),
            (
                "Is the link there? It is dark.",
                "The link is there. It is dark.",
                vec!["The link is there."],
            ),
            ("Did it move?", "Did it move.", vec!["Did it move."]),
            ("move the link", "Move the link. It is too low.", vec!["It is too low."]),
            ("move it 20 20", "Move it 20.", vec!["Move it 20."]),
            ("er kauft das Boot", "Kauft das Boot.", vec!["Kauft das Boot."]),
            ("", "Move the link.", vec!["Move the link."]),
            ("mueve el enlace a la derecha y mira", "y", vec!["y"]),
            ("mueve el enlace a la derecha y mira", "a", vec!["a"]),
        ] {
            assert_eq!(not_theirs(said, text), others, "{said}");
        }
    }
}

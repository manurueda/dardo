//! How a name sounds. An ear writes one that it does not know as it would be written in Spanish: "Iquer" is Iker, and
//! "linse" is Lince. It does no harm to English, where both sides change alike.

use std::mem;

use crate::called;

/// They stand before a name or within it, and not everybody says them each time.
const SMALL: [&str; 22] = [
    "el", "la", "los", "las", "un", "una", "mi", "mis", "tu", "tus", "de", "del", "al", "a", "en", "y", "que", "the",
    "my", "your", "of", "to",
];

/// All of its words.
pub fn all(text: &str) -> Vec<String> {
    called::words(text).iter().map(|word| sound(word)).collect()
}

/// Those that say which one it is: "la gestora" is "gestora". Of a name that has no others, all of them.
pub fn of_a_name(name: &str) -> Vec<String> {
    let mut words = called::words(name);
    words.retain(|word| !SMALL.contains(&word.as_str()));
    match words.is_empty() {
        true => all(name),
        false => words.iter().map(|word| sound(word)).collect(),
    }
}

/// Whether an ear that does not know one of these words may have written the other: "gosti" is Ghostty, and "eslac" is
/// Slack. Without case and marks.
pub fn are_alike(one: &str, other: &str) -> bool {
    let [one, other] = [one, other].map(|word| sound(word).chars().collect::<Vec<char>>());
    let may_slip = match one.len().min(other.len()) {
        0..4 => 0,
        4 | 5 => 1,
        _ => 2,
    };
    slips(&one, &other) <= may_slip
}

/// So many sounds are too much, are missing or are others.
fn slips(one: &[char], other: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (at, sound) in one.iter().enumerate() {
        let mut before = mem::replace(&mut row[0], at + 1);
        for (to, is) in other.iter().enumerate() {
            let another = before + usize::from(sound != is);
            before = row[to + 1];
            row[to + 1] = another.min(before + 1).min(row[to] + 1);
        }
    }
    row[other.len()]
}

fn sound(word: &str) -> String {
    let mut heard = String::with_capacity(word.len());
    let mut letters = word.chars().peekable();
    while let Some(letter) = letters.next() {
        let next = letters.peek().copied();
        let sound = match (letter, next) {
            ('c', Some('h')) => 'ʧ',
            ('q', Some('u')) => 'k',
            ('l', Some('l')) => 'y',
            ('c', Some('e' | 'i')) | ('z' | 'x', _) => 's',
            ('g', Some('e' | 'i')) => 'j',
            ('c', _) => 'k',
            ('v', _) => 'b',
            ('w', _) => 'u',
            ('h', _) => continue,
            _ => letter,
        };
        // One sound of two letters.
        if matches!((letter, next), ('c', Some('h')) | ('q', Some('u')) | ('l', Some('l'))) {
            letters.next();
        }
        // "100" is not "10".
        if sound.is_numeric() || !heard.ends_with(sound) {
            heard.push(sound);
        }
    }
    heard
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_sounds_the_same_is_the_same() {
        for (a, b) in [
            ("Iker", "Iquer"),
            ("Lince", "linse"),
            ("Vázquez", "basques"),
            ("Llorente", "yorente"),
            ("Geli", "Jeli"),
            ("Walter", "ualter"),
            ("Hanna", "ana"),
            ("Xavi", "sabi"),
            ("la gestora", "mi gestora"),
            ("la web del molino", "web molino"),
        ] {
            assert_eq!(of_a_name(a), of_a_name(b), "{a}, {b}");
        }
        for (a, b) in [
            ("Room 100", "Room 10"),
            ("Chema", "Quema"),
            ("Ana", "Ada"),
            ("la verde", "la azul"),
            ("Al", "La"),
        ] {
            assert_ne!(of_a_name(a), of_a_name(b), "{a}, {b}");
        }
        assert_eq!(of_a_name("東京"), ["東京"]);
        assert!(of_a_name(" ¿? ").is_empty());
    }

    #[test]
    fn an_app_is_heard_as_something_like_it() {
        for (a, b) in [
            ("gosti", "ghostty"),
            ("eslac", "slack"),
            ("ark", "arc"),
            ("aiterm", "iterm"),
            ("exel", "excel"),
            ("guasap", "whatsapp"),
            ("espotify", "spotify"),
            ("notas", "notes"),
        ] {
            assert!(are_alike(a, b) && are_alike(b, a), "{a}, {b}");
        }
        for (a, b) in [
            ("arco", "arc"),
            ("mal", "mail"),
            ("zoom", "zed"),
            ("studio", "slack"),
            ("nora", "notes"),
            ("notion", "notes"),
            ("", "arc"),
        ] {
            assert!(!are_alike(a, b) && !are_alike(b, a), "{a}, {b}");
        }
    }
}

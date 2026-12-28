//! How a name sounds. An ear writes one that it does not know as it would be written in Spanish: "Iquer" is Iker, and
//! "linse" is Lince. It does no harm to English, where both sides change alike.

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
}

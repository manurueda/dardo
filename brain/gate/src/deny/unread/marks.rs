//! What is known of a text beside its letters: signs that nobody types, and that stay in it wherever it goes on.

use std::ops::RangeInclusive;

/// Two pieces meet here in the middle of a word: `$a$b`.
pub(super) const JOINT: char = '\u{e000}';
/// It was in codes.
pub(super) const CODES: char = '\u{e001}';
/// A name that nothing in the text gives a value.
pub(super) const NAME: char = '\u{e002}';
/// What a program of this computer writes, or what stands in one of its files.
pub(super) const OUTPUT: char = '\u{e003}';
/// A text that nobody can read here: a file in codes, or letters that a program puts together.
pub(super) const HIDDEN: char = '\u{e004}';
/// What comes from somewhere else: one sign for each place.
const PLACES: RangeInclusive<char> = '\u{e100}'..='\u{e1ff}';

fn is_mark(c: char) -> bool {
    ('\u{e000}'..='\u{e1ff}').contains(&c)
}

/// The sign of the place with this number.
pub(super) fn from_place(number: usize) -> char {
    PLACES.clone().nth(number).unwrap_or(HIDDEN)
}

/// The number of the first place that something in the text comes from.
pub(super) fn place(text: &str) -> Option<usize> {
    let sign = text.chars().find(|c| PLACES.contains(c))?;
    Some(sign as usize - *PLACES.start() as usize)
}

/// A typed text has none of these.
pub(super) fn unmarked(c: char) -> char {
    if is_mark(c) { '\u{fffd}' } else { c }
}

/// The letters alone. What nobody knows is left out.
pub(super) fn letters(text: &str) -> String {
    text.chars().filter(|&c| !is_mark(c)).collect()
}

/// The text as somebody could have typed it: what nobody knows is a name in it, and nothing at the end of a word. `rm$x` is
/// `rm`, and `find $x/` is not `find /`.
pub(super) fn as_typed(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            JOINT | CODES => {}
            _ if is_mark(c) && out.ends_with(|last: char| last == '-' || last.is_alphanumeric()) => {}
            _ if is_mark(c) => out.push_str("$x"),
            _ => out.push(c),
        }
    }
    out
}

/// Something in it is known to nobody before it runs.
pub(super) fn has_gaps(text: &str) -> bool {
    text.chars().any(|c| is_mark(c) && c != JOINT && c != CODES)
}

/// It is not what somebody typed: it was in codes, or comes from somewhere else.
pub(super) fn is_hidden(text: &str) -> bool {
    text.contains([CODES, HIDDEN]) || place(text).is_some()
}

/// All of it is a name that nobody gives a value here.
pub(super) fn is_unknown(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && text.chars().all(|c| c == NAME)
}

/// Puts a piece behind a text. A mark says where the two make one word.
pub(super) fn join(text: &mut String, piece: &str) {
    let last = text.chars().rfind(|c| !is_mark(*c));
    let first = piece.chars().find(|c| !is_mark(*c));
    let meet = !text.ends_with(is_open) && !piece.starts_with(is_open);
    if meet && last.is_some_and(char::is_alphabetic) && first.is_some_and(char::is_alphabetic) {
        text.push(JOINT);
    }
    text.push_str(piece);
}

/// Letters may stand here that nobody knows.
fn is_open(c: char) -> bool {
    is_mark(c) && c != JOINT && c != CODES
}

/// For whoever reads it, on one line: a sign for what nobody knows. What was in codes may have letters that nobody sees or
/// takes for others, so these stand there as their number.
pub(super) fn shown(text: &str) -> String {
    let was_in_codes = text.contains(CODES);
    let mut out = String::new();
    for c in text.chars() {
        match c {
            JOINT | CODES | '\r' => {}
            '\n' => out.push_str("; "),
            '\t' => out.push(' '),
            _ if is_mark(c) => out.push('…'),
            _ if !was_in_codes || c.is_ascii_graphic() || matches!(c, ' ' | '…') => out.push(c),
            _ => out.extend(c.escape_unicode()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_pieces_meet_only_between_two_letters() {
        for (before, piece, joined) in [
            ("ki", "ll", "ki\u{e000}ll"),
            ("python", "3", "python3"),
            ("/bin/", "ls", "/bin/ls"),
            ("ls", "", "ls"),
            ("", "ls", "ls"),
            ("k\u{e002}", "ll", "k\u{e002}ll"),
            ("\u{e001}ki", "ll", "\u{e001}ki\u{e000}ll"),
        ] {
            let mut text = before.to_owned();
            join(&mut text, piece);
            assert_eq!(text, joined, "{before} {piece}");
        }
    }

    #[test]
    fn whoever_reads_it_sees_all_of_it() {
        assert_eq!(shown("ls\nrm\u{e002} x"), "ls; rm… x");
        assert_eq!(shown("\u{f1}"), "\u{f1}");
        assert_eq!(shown("\u{e001}k\u{456}ll\u{200b} x"), r"k\u{456}ll\u{200b} x");
        assert_eq!(letters("ki\u{e000}ll \u{e101}x"), "kill x");
        assert_eq!(as_typed("ki\u{e000}ll\u{e002} -9 \u{e003}/\u{e002}"), "kill -9 $x/$x");
    }

    #[test]
    fn each_place_has_its_sign() {
        assert_eq!(place(&format!("a{}b", from_place(7))), Some(7));
        assert_eq!(place(&format!("a{HIDDEN}")), None);
        assert_eq!(from_place(9_999), HIDDEN);
        assert_eq!(unmarked(from_place(1)), '\u{fffd}');
    }
}

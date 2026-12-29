//! What texts in codes say. No program runs for that: each is read letter by letter.

/// Base64, as `base64 -d` reads it, or `None` where that gives no text.
pub(super) fn from_base64(text: &str) -> Option<String> {
    printable(base64(text))
}

/// The same of PowerShell, whose texts have two bytes for each letter.
pub(super) fn from_wide_base64(text: &str) -> Option<String> {
    let units: Vec<u16> = base64(text)
        .chunks_exact(2)
        .map(|two| u16::from_le_bytes([two[0], two[1]]))
        .collect();
    is_text(String::from_utf16(&units).ok()?)
}

/// The numbers of the bytes, as `xxd -r -p` reads them.
pub(super) fn from_hex(text: &str) -> Option<String> {
    let digits: Vec<u32> = text.chars().filter_map(|c| c.to_digit(16)).collect();
    let bytes = digits.chunks_exact(2).map(|two| (two[0] * 16 + two[1]) as u8);
    printable(bytes.collect())
}

fn base64(text: &str) -> Vec<u8> {
    let (mut bytes, mut bits, mut held) = (vec![], 0, 0_u32);
    for c in text.chars().take_while(|c| *c != '=') {
        let value = match c {
            'A'..='Z' => c as u32 - 'A' as u32,
            'a'..='z' => c as u32 - 'a' as u32 + 26,
            '0'..='9' => c as u32 - '0' as u32 + 52,
            '+' | '-' => 62,
            '/' | '_' => 63,
            _ => continue,
        };
        held = held << 6 | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    bytes
}

fn printable(bytes: Vec<u8>) -> Option<String> {
    is_text(String::from_utf8(bytes).ok()?)
}

/// Nothing else is a command that somebody could read.
fn is_text(text: String) -> Option<String> {
    let is_one = |c: char| !c.is_control() || matches!(c, '\n' | '\r' | '\t');
    (!text.is_empty() && text.chars().all(is_one)).then_some(text)
}

/// What `$'…'`, `printf` and `echo -e` make of their escapes, and whether one of them spells a letter or a digit.
pub(super) fn unescaped(text: &str) -> (String, bool) {
    let text: Vec<char> = text.chars().collect();
    let (mut bytes, mut has_letters, mut rest) = (vec![], false, &text[..]);
    while let [c, after @ ..] = rest {
        let (code, length) = match (c, after) {
            ('\\', ['x', digits @ ..]) => number(digits, 16, 2, 1),
            ('\\', ['u', digits @ ..]) => number(digits, 16, 4, 1),
            ('\\', ['U', digits @ ..]) => number(digits, 16, 8, 1),
            ('\\', ['0', digits @ ..]) => number(digits, 8, 3, 1),
            ('\\', digits) => number(digits, 8, 3, 0),
            _ => (None, 0),
        };
        if let Some(code) = code {
            has_letters |= char::from_u32(code).is_some_and(|c| c.is_ascii_alphanumeric());
            match char::from_u32(code) {
                // Letters of other languages come byte by byte.
                _ if code < 0x100 && !matches!(after[0], 'u' | 'U') => bytes.push(code as u8),
                Some(c) => push(&mut bytes, c),
                None => {}
            }
            rest = &after[length..];
            continue;
        }
        let (sign, length) = match (c, after) {
            // Nothing of what follows is written.
            ('\\', ['c', ..]) => break,
            ('\\', [sign, ..]) => (escape(*sign), 1),
            _ => (Some(*c), 0),
        };
        match sign {
            Some(sign) => push(&mut bytes, sign),
            None => {
                push(&mut bytes, '\\');
                push(&mut bytes, after[0]);
            }
        }
        rest = &after[length..];
    }
    (String::from_utf8_lossy(&bytes).into_owned(), has_letters)
}

fn push(bytes: &mut Vec<u8>, c: char) {
    bytes.extend(c.encode_utf8(&mut [0; 4]).as_bytes());
}

fn escape(sign: char) -> Option<char> {
    Some(match sign {
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'a' | 'b' | 'e' | 'E' | 'f' | 'v' => '\u{1b}',
        '\\' | '\'' | '"' | '?' => sign,
        _ => return None,
    })
}

/// The number that these begin with, of `most` digits at most, and how many signs it takes with those `before` it.
fn number(text: &[char], radix: u32, most: usize, before: usize) -> (Option<u32>, usize) {
    let digits = text.iter().take(most).map_while(|c| c.to_digit(radix));
    let (number, length) = digits.fold((0_u32, 0), |(number, length), digit| {
        (number.wrapping_mul(radix).wrapping_add(digit), length + 1)
    });
    // `\0` alone is a number, too.
    let is_one = length > 0 || (before == 1 && radix == 8);
    (is_one.then_some(number), before + length)
}

/// What `tr` makes of a text, for the plain ways to say it: letters, `a-z` and `[:upper:]`.
pub(super) fn exchanged(text: &str, from: &str, into: Option<&str>) -> Option<String> {
    let from = letters(from)?;
    let Some(into) = into else {
        return Some(text.chars().filter(|c| !from.contains(c)).collect());
    };
    let into = letters(into)?;
    let last = *into.last()?;
    let exchange = |c: char| match from.iter().rposition(|&one| one == c) {
        Some(at) => into.get(at).copied().unwrap_or(last),
        None => c,
    };
    Some(text.chars().map(exchange).collect())
}

fn letters(set: &str) -> Option<Vec<char>> {
    let set = set.replace("[:upper:]", "A-Z").replace("[:lower:]", "a-z");
    let set: Vec<char> = unescaped(&set).0.chars().collect();
    let (mut letters, mut rest) = (vec![], &set[..]);
    while let [c, after @ ..] = rest {
        rest = match after {
            ['-', last, after @ ..] => {
                letters.extend((*c..=*last).take(0x100));
                after
            }
            _ => {
                letters.push(*c);
                after
            }
        };
    }
    // `[:alpha:]` and `[x*3]` say more than their letters.
    let is_plain = !set.contains(&'[') || set.iter().all(|c| !matches!(c, ':' | '*' | '='));
    is_plain.then_some(letters)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_in_codes_is_read() {
        for text in [
            "a2lsbGFsbCBGaW5kZXI=",
            "a2ls\nbGFs bCBG\naW5kZXI",
            "a2lsbGFsbCBGaW5kZXI=\n",
        ] {
            assert_eq!(from_base64(text).as_deref(), Some("killall Finder"), "{text}");
        }
        for text in ["6b696c6c616c6c2046696e646572", "6B69 6c6c 616c\n6c20 4669 6e64 6572\n"] {
            assert_eq!(from_hex(text).as_deref(), Some("killall Finder"), "{text}");
        }
        assert_eq!(from_wide_base64("bABzAA==").as_deref(), Some("ls"));
        // A program or a picture is no text.
        for text in ["", "AAEC", "/9j/4AAQ", "iVBORw0KGgo="] {
            assert_eq!(from_base64(text), None, "{text}");
        }
    }

    #[test]
    fn escapes_are_read_and_told_from_those_that_spell_no_letter() {
        for (text, read, has_letters) in [
            (r"\x6b\151ll", "kill", true),
            (r"\0153ill", "kill", true),
            (r"\u006bill \U0000006bill", "kill kill", true),
            (r"\xc3\xb1", "\u{f1}", false),
            (r"a\tb\n", "a\tb\n", false),
            (r"\x1b[31mred\033[0m", "\u{1b}[31mred\u{1b}[0m", false),
            (r"\d+ \. \\ 100%", r"\d+ \. \ 100%", false),
            (r"ls\c; rm x", "ls", false),
            (r"\", r"\", false),
            (r"\x \u", r"\x \u", false),
        ] {
            assert_eq!(unescaped(text), (read.into(), has_letters), "{text}");
        }
    }

    #[test]
    fn letters_are_exchanged_as_tr_does_it() {
        let rot13 = ("A-Za-z", Some("N-ZA-Mn-za-m"));
        for (text, (from, into), read) in [
            ("xvyynyy", rot13, "killall"),
            ("k.i.l.l", (".", None), "kill"),
            ("LS", ("[:upper:]", Some("[:lower:]")), "ls"),
            ("abc", ("a-c", Some("x")), "xxx"),
            (r"a\b", (r"\\", Some("/")), "a/b"),
        ] {
            assert_eq!(exchanged(text, from, into).as_deref(), Some(read), "{text}");
        }
        assert_eq!(exchanged("a1", "[:alpha:]", None), None);
    }
}

//! The words of a step, cut where one thing ends and the next begins. What stands in quotes, in brackets or behind a
//! colon is content: a text to write, a title, the name of a button.

use std::mem;
use std::ops::Range;

use dardo_text::sentences::needs_no_space;
use dardo_text::unicode::without_marks;

/// In Japanese, Korean and Chinese each sign is a word: not everybody writes the same spaces there, or any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Word {
    /// Empty for what stands in quotes: nobody says that to be done.
    pub marked: String,
    /// The same without its accents.
    pub plain: String,
    /// A space or a sign is before it.
    pub is_apart: bool,
    /// Where it stands in the step.
    pub at: Range<usize>,
}

/// Up to each comma and full stop. `step`: as `normalize` writes it.
pub(super) fn parts(step: &str) -> Vec<Vec<Word>> {
    let (mut parts, mut part) = (vec![], vec![]);
    let (mut at, mut is_apart) = (0, true);
    while let Some(c) = step[at..].chars().next() {
        let next = at + c.len_utf8();
        if c == ':' && !step[next..].starts_with(|c: char| c.is_ascii_digit()) {
            break;
        }
        at = if is_in_a_word(c) {
            let end = end_of_word(step, at);
            part.push(Word::new(&step[at..end], is_apart, at..end));
            end
        } else if let Some((inside, behind)) = content(step, at) {
            if !matches!(c, '(' | '[') {
                part.push(Word::new("", true, inside));
            }
            behind
        } else {
            if ends_a_part(step, at, c) {
                parts.push(mem::take(&mut part));
            }
            next
        };
        is_apart = !is_in_a_word(c);
    }
    parts.push(part);
    parts.retain(|part| !part.is_empty());
    parts
}

impl Word {
    fn new(word: &str, is_apart: bool, at: Range<usize>) -> Word {
        Word {
            marked: word.to_owned(),
            plain: without_marks(word),
            is_apart,
            at,
        }
    }
}

/// Letters and digits, and the vowels that Arabic may write over them.
fn is_in_a_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '\u{64b}'..='\u{65f}' | '\u{670}')
}

pub(super) fn is_korean(c: char) -> bool {
    matches!(c, '\u{ac00}'..='\u{d7a3}')
}

/// A sign of Japanese, Korean or Chinese.
pub(super) fn is_a_word_alone(c: char) -> bool {
    needs_no_space(c) || is_korean(c)
}

fn end_of_word(step: &str, at: usize) -> usize {
    let word = &step[at..];
    let mut letters = word.char_indices();
    if let Some((_, first)) = letters.next()
        && is_a_word_alone(first)
    {
        return at + first.len_utf8();
    }
    // "E-mail" is one word, or its "e" would be the Italian "and".
    let joins = |i: usize, c: char| c == '-' && word[..i].chars().count() == 1;
    let is_behind = |&(i, c): &(usize, char)| is_a_word_alone(c) || !(is_in_a_word(c) || joins(i, c));
    letters.find(is_behind).map_or(step.len(), |(i, _)| at + i)
}

/// What is in the quotes or the brackets that open here, and where the step goes on behind them. What nobody closes goes
/// on to the end.
fn content(step: &str, at: usize) -> Option<(Range<usize>, usize)> {
    let open = step[at..].chars().next()?;
    let from = at + open.len_utf8();
    let ends: &[char] = match open {
        '"' | '“' | '”' | '„' => &['"', '“', '”'],
        '«' => &['»'],
        '»' => &['«'],
        '‹' => &['›'],
        '「' => &['」'],
        '『' => &['』'],
        '《' => &['》'],
        '【' => &['】'],
        '(' => &[')'],
        '[' => &[']'],
        // Most of these are no quotes: "Schick's ab", "βάλ' τα".
        '\'' | '‘' | '‚' if !step[..at].ends_with(is_in_a_word) => {
            let mut ends = step[from..].match_indices(['\'', '’', '‘']);
            let is_last = |&(end, sign): &(usize, &str)| !step[from + end + sign.len()..].starts_with(is_in_a_word);
            let (end, sign) = ends.find(is_last)?;
            return Some((from..from + end, from + end + sign.len()));
        }
        _ => return None,
    };
    let to = step[from..].find(ends).map_or(step.len(), |end| from + end);
    let behind = step[to..].chars().next().map_or(to, |end| to + end.len_utf8());
    Some((from..to, behind))
}

/// Not in the middle of a number or a name: "3.5", "9,90", "notes.txt".
fn ends_a_part(step: &str, at: usize, c: char) -> bool {
    let (before, behind) = (&step[..at], &step[at + c.len_utf8()..]);
    let is_between = |is: fn(&char) -> bool| {
        let around = [before.chars().next_back(), behind.chars().next()];
        around.iter().flatten().filter(|c| is(c)).count() == 2
    };
    match c {
        '.' => !is_between(char::is_ascii_alphanumeric),
        ',' => !is_between(char::is_ascii_digit),
        '-' | '–' | '—' => is_between(|c| c.is_whitespace()),
        _ => "،、;؛!?؟。·\n".contains(c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::normalize;

    /// The words of each part, with `_` for what is in quotes.
    fn cut(step: &str) -> Vec<String> {
        let written = |word: &Word| match word.marked.as_str() {
            "" => "_".to_owned(),
            word => word.to_owned(),
        };
        let parts = parts(&normalize(step)).into_iter();
        parts
            .map(|part| part.iter().map(written).collect::<Vec<_>>().join(" "))
            .collect()
    }

    #[test]
    fn a_part_ends_at_a_comma_and_at_a_full_stop() {
        for (step, parts) in [
            (
                "Open the mail, please. Then go on!",
                &["open the mail", "please", "then go on"][..],
            ),
            ("打开日历，看看周四", &["打 开 日 历", "看 看 周 四"]),
            (
                "カレンダーを開いて、見せて。",
                &["カ レ ン ダ ー を 開 い て", "見 せ て"],
            ),
            ("افتح البريد، واقرأ", &["افتح البريد", "واقرأ"]),
            ("make it 3.5 wide, not 9,90", &["make it 3 5 wide", "not 9 90"]),
            ("open notes.txt at 6:52", &["open notes txt at 6 52"]),
            (
                "pon la nota - la de ayer - al lado",
                &["pon la nota", "la de ayer", "al lado"],
            ),
            ("메모 지워줘", &["메 모 지 워 줘"]),
            ("PDFを開いて", &["pdf を 開 い て"]),
            ("die E-Mail", &["die e-mail"]),
            ("", &[]),
            ("?!… ,", &[]),
        ] {
            assert_eq!(cut(step), parts, "{step}");
        }
    }

    #[test]
    fn what_is_in_quotes_in_brackets_or_behind_a_colon_is_no_word_of_it() {
        for (step, parts) in [
            ("write \"send it, now\" to Ana", &["write _ to ana"][..]),
            ("schreib „lösch das“ auf", &["schreib _ auf"]),
            ("escribe «borra todo» aquí", &["escribe _ aquí"]),
            ("「送信、削除」を押して", &["_ を 押 し て"]),
            ("press 'send' twice", &["press _ twice"]),
            ("open the note (delete me) of Ana", &["open the note of ana"]),
            ("type \"send it", &["type _"]),
            ("apunta: pan, leche y paga", &["apunta"]),
            // These quote nothing.
            ("Schick's ab", &["schick s ab"]),
            ("βάλ' τα δίπλα", &["βάλ τα δίπλα"]),
            ("ouvre l'onglet d'Ana", &["ouvre l onglet d ana"]),
            ("zet 't geluid uit", &["zet t geluid uit"]),
        ] {
            assert_eq!(cut(step), parts, "{step}");
        }
    }

    #[test]
    fn a_sign_knows_whether_its_word_begins_there() {
        let part = &parts("메모 지워")[0];
        let begins: Vec<bool> = part.iter().map(|word| word.is_apart).collect();
        assert_eq!(begins, [true, false, true, false]);
    }
}

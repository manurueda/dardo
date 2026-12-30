//! What a shell makes of the words of a command: names get their values, and commands in a word what they write.

use super::marks::{HIDDEN, JOINT, NAME, OUTPUT, has_gaps, join, letters};
use super::run::{DEEPEST, MOST_LETTERS, Shell};
use super::shell::{self, Piece, Set, Word};

impl Shell {
    /// `x=1`
    pub(super) fn sets(&mut self, set: &Set) {
        let values: Vec<String> = match &set.values[..] {
            [word] => vec![self.whole(word)],
            words => words.iter().flat_map(|word| self.fields(word)).collect(),
        };
        self.names(&set.name, values, set.adds);
    }

    /// Gives a name its values: more than one, or none, in a list.
    pub(super) fn names(&mut self, name: &str, mut values: Vec<String>, adds: bool) {
        let (name, index) = indexed(name);
        values.iter_mut().for_each(short);
        let known = self.left.names.entry(name.into()).or_default();
        if let Some(index) = index.filter(|index| *index < 0x100) {
            known.resize(known.len().max(index + 1), String::new());
            known[index] = values.concat();
        } else if adds && let ([value], Some(last)) = (&mut values[..], known.last_mut()) {
            join(last, value);
            short(last);
        } else if adds {
            known.append(&mut values);
        } else {
            *known = values;
        }
    }

    /// The word as one text.
    pub(super) fn whole(&mut self, word: &Word) -> String {
        self.fields_of(word, false).join(" ")
    }

    /// The words that a shell makes of it.
    pub(super) fn fields(&mut self, word: &Word) -> Vec<String> {
        let texts = self.fields_of(word, true);
        let has = |sign: char| {
            let is_one = |piece: &Piece| matches!(piece, Piece::Text { text, quoted: false } if text.contains(sign));
            word.pieces.iter().any(is_one)
        };
        match has('{') && has('}') {
            true => texts.into_iter().flat_map(alternatives).collect(),
            false => texts,
        }
    }

    /// `splits`: where a value has a space, the next word begins.
    fn fields_of(&mut self, word: &Word, splits: bool) -> Vec<String> {
        let (mut fields, mut field, mut after_text) = (vec![], None::<String>, true);
        for piece in &word.pieces {
            let (values, quoted) = match piece {
                Piece::Text { text, .. } => {
                    let field = field.get_or_insert_default();
                    match after_text {
                        true => field.push_str(text),
                        false => join(field, text),
                    }
                    after_text |= !text.is_empty();
                    continue;
                }
                Piece::Name { name, change, quoted } => (self.named(name, change), *quoted),
                Piece::Output { list, quoted } => {
                    let out = self.list(list, None);
                    (vec![out.trim_end_matches('\n').to_owned()], *quoted)
                }
                Piece::File(list) => (vec![self.file_of(list)], true),
                Piece::Taker(list) => (vec![self.taker_of(list)], true),
            };
            after_text = false;
            field.iter_mut().for_each(short);
            for (i, value) in values.iter().enumerate() {
                if i > 0 {
                    fields.extend(field.take());
                }
                if quoted || !splits {
                    join(field.get_or_insert_default(), value);
                    continue;
                }
                for (i, part) in value.split(char::is_whitespace).enumerate() {
                    if i > 0 {
                        fields.extend(field.take());
                    }
                    if !part.is_empty() {
                        join(field.get_or_insert_default(), part);
                    }
                }
            }
        }
        fields.extend(field);
        fields
    }

    /// What `$x` or `${x…}` stands for.
    fn named(&mut self, name: &str, change: &str) -> Vec<String> {
        let (base, index) = indexed(name);
        let known = match (base, base.parse::<usize>()) {
            ("IFS", _) => Some(vec![" ".into()]),
            // In a script that is the script itself.
            (_, Ok(0)) if self.is_script => Some(vec![OUTPUT.into()]),
            ("SHELL" | "BASH", _) | (_, Ok(0)) => Some(vec!["/bin/sh".into()]),
            ("@" | "*", _) => Some(self.arguments.clone().unwrap_or(vec![OUTPUT.into()])),
            (_, Ok(number)) => Some(match &self.arguments {
                Some(given) => given.get(number - 1).cloned().into_iter().collect(),
                None => vec![OUTPUT.into()],
            }),
            ("#" | "?" | "$" | "!" | "-", _) => Some(vec![OUTPUT.into()]),
            // PowerShell knows these by itself, and the rules know them, too.
            ("true" | "false" | "null", _) if !self.left.names.contains_key(base) => Some(vec![format!("${base}")]),
            _ => self.left.names.get(base).cloned(),
        };
        let known = match index {
            Some(index) => known.map(|values| values.get(index).cloned().into_iter().collect()),
            None => known,
        };
        if change.is_empty() {
            return known.unwrap_or(vec![NAME.into()]);
        }
        self.changed(known, change)
    }

    /// The same with what stands behind the name in `${…}`.
    fn changed(&mut self, known: Option<Vec<String>>, change: &str) -> Vec<String> {
        let is_there = known
            .as_ref()
            .is_some_and(|values| values.iter().any(|value| !value.is_empty()));
        let sign = change.trim_start_matches(':');
        if let Some(instead) = sign.strip_prefix(['-', '=', '+']) {
            if is_there && !sign.starts_with('+') {
                return known.unwrap_or_default();
            }
            let word: Vec<char> = instead.chars().collect();
            self.deep += 1;
            let text = match self.deep > DEEPEST {
                true => HIDDEN.into(),
                false => self.whole(&shell::read_word(&word)),
            };
            self.deep -= 1;
            return vec![text];
        }
        let Some(values) = known.filter(|_| is_there) else {
            // `${x:1}` of a name that nobody gives a value here is for nothing but to hide.
            let is_a_part = change.starts_with(':') && !sign.starts_with('?');
            return vec![if is_a_part { HIDDEN } else { NAME }.into()];
        };
        let value = values.join(" ");
        if sign.starts_with('?') || has_gaps(&value) {
            return vec![value];
        }
        match part_of(&letters(&value), change) {
            // The two do not stand beside each other in the text.
            Some(part) => vec![format!("{JOINT}{part}")],
            None => vec![HIDDEN.into()],
        }
    }
}

/// What grows and grows nobody reads.
fn short(text: &mut String) {
    if text.len() > MOST_LETTERS {
        *text = HIDDEN.into();
    }
}

/// `x[1]`
fn indexed(name: &str) -> (&str, Option<usize>) {
    match name.split_once('[') {
        Some((name, index)) => (name, index.trim_end_matches(']').parse().ok()),
        None => (name, None),
    }
}

/// `{rm,-r,old}` is three words, `a{b,c}` two, and `{r..r}m` one.
fn alternatives(word: String) -> Vec<String> {
    let mut words = vec![word];
    let next = |words: &[String]| words.iter().enumerate().find_map(|(i, word)| Some((i, braces(word)?)));
    while let Some((i, (open, close, inside))) = next(&words) {
        let word = words.remove(i);
        let each = inside.iter().map(|part| {
            let mut text = word[..open].to_owned();
            join(&mut text, part);
            join(&mut text, &word[close + 1..]);
            text
        });
        words.splice(i..i, each);
        // Nobody types more, and each may double what is there.
        if words.iter().map(String::len).sum::<usize>() > MOST_LETTERS {
            return vec![HIDDEN.into()];
        }
    }
    words
}

/// The innermost ones that stand for something else, and what they stand for.
fn braces(word: &str) -> Option<(usize, usize, Vec<String>)> {
    word.match_indices('}').find_map(|(close, _)| {
        let open = word[..close].rfind('{')?;
        Some((open, close, one_by_one(&word[open + 1..close])?))
    })
}

/// `a,b`, and the letters of `r..t`. Numbers hide no name.
fn one_by_one(inside: &str) -> Option<Vec<String>> {
    if inside.contains(',') {
        return Some(inside.split(',').map(str::to_owned).collect());
    }
    let ends: Vec<char> = inside.split("..").filter_map(|end| end.parse().ok()).collect();
    match ends[..] {
        [from, to, ..] if from.is_ascii_alphabetic() && to.is_ascii_alphabetic() => {
            Some((from.min(to)..=from.max(to)).map(String::from).collect())
        }
        _ => None,
    }
}

/// `${x:1:2}`, `${x/a/b}`, `${x#a}`, `${x^^}` of a text that is known. `None`: it is not one of the plain ones.
fn part_of(text: &str, change: &str) -> Option<String> {
    let is_plain = |part: &str| !part.contains(['*', '?', '[', '\\', '$', '`', '"', '\'']);
    if let Some(part) = change.strip_prefix(':') {
        let (from, length) = part.split_once(':').unwrap_or((part, "9999"));
        let (from, length) = (from.trim().parse().ok()?, length.trim().parse().ok()?);
        return Some(text.chars().skip(from).take(length).collect());
    }
    match change {
        "^^" => return Some(text.to_uppercase()),
        ",," => return Some(text.to_lowercase()),
        _ => {}
    }
    if let Some(rest) = change.strip_prefix('/') {
        let (is_all, rest) = (rest.starts_with('/'), rest.trim_start_matches('/'));
        let (from, into) = rest.split_once('/').unwrap_or((rest, ""));
        return (is_plain(from) && is_plain(into) && !from.is_empty()).then(|| match is_all {
            true => text.replace(from, into),
            false => text.replacen(from, into, 1),
        });
    }
    let (sign, part) = change.split_at_checked(1)?;
    let part = part.strip_prefix(sign).unwrap_or(part);
    match sign {
        "#" if is_plain(part) => Some(text.strip_prefix(part).unwrap_or(text).into()),
        "%" if is_plain(part) => Some(text.strip_suffix(part).unwrap_or(text).into()),
        _ => None,
    }
}

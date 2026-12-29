//! One word as a shell reads it: its quotes, its names, the commands inside of it, and the lines of a here-document.

use std::ops::Range;

use super::codes::unescaped;
use super::marks::CODES;
use super::shell::{Piece, Reader, Word, ends_word, is_in_a_name, plain};

impl Reader<'_> {
    /// The here-document whose end is told next. Its lines begin on the next one.
    pub(super) fn document(&mut self) -> Option<Word> {
        let has_tabs = self.peek() == Some('-');
        self.takes('-');
        self.blanks();
        let told = self.at;
        let ends = plain(&self.word());
        let is_quoted = self.text[told..self.at].iter().any(|c| matches!(c, '\'' | '"' | '\\'));
        let line_end = |from: usize| (from..self.end).find(|&at| self.text[at] == '\n').unwrap_or(self.end);
        let first = line_end(self.at);
        let start = self.jumps.get(&first).copied().unwrap_or(first + 1);
        let mut at = start;
        while at < self.end {
            let end = line_end(at);
            let line: String = self.text[at..end].iter().collect();
            let line = if has_tabs { line.trim_start_matches('\t') } else { &line };
            if line == ends {
                self.jumps.insert(first, (end + 1).min(self.end));
                return Some(self.text_of(start..at, is_quoted));
            }
            at = end + 1;
        }
        self.jumps.insert(first, self.end);
        None
    }

    /// The lines of a here-document. `is_quoted`: they are taken as they are.
    fn text_of(&mut self, lines: Range<usize>, is_quoted: bool) -> Word {
        if is_quoted {
            return Word {
                pieces: vec![Piece::Text {
                    text: self.text[lines.clone()].iter().collect(),
                    quoted: true,
                }],
                at: lines,
            };
        }
        let mut word = Word {
            at: lines.clone(),
            pieces: vec![],
        };
        let (at, end) = (self.at, self.end);
        let open = std::mem::take(&mut self.open);
        (self.at, self.end) = (lines.start, lines.end);
        self.quotes(&mut word, None);
        (self.at, self.end) = (at, end);
        self.open = open;
        word
    }

    pub(super) fn word(&mut self) -> Word {
        let start = self.at;
        let mut word = Word::default();
        while let Some(c) = self.peek() {
            match c {
                '<' | '>' | '=' if self.after(1) == Some('(') && (c != '=' || self.at == start) => {
                    self.at += 1;
                    let list = self.group();
                    word.pieces.push(match c {
                        '>' => Piece::Taker(list),
                        _ => Piece::File(list),
                    });
                }
                _ if ends_word(c) || self.closes(c) => break,
                '\'' => self.single_quotes(&mut word),
                '"' => {
                    self.at += 1;
                    self.quotes(&mut word, Some('"'));
                }
                '\\' => {
                    if let Some(c) = self.after(1) {
                        word.add(c, true);
                    }
                    self.at += 2;
                }
                '$' | '`' => self.dollar(&mut word, false),
                _ => {
                    word.add(c, false);
                    self.at += 1;
                }
            }
        }
        self.at = self.at.min(self.end);
        word.at = start..self.at;
        word
    }

    fn single_quotes(&mut self, word: &mut Word) {
        let body = self.at + 1;
        let close = (body..self.end).find(|&at| self.text[at] == '\'');
        if close.is_none() {
            self.stays_open = Some('\'');
        }
        let end = close.unwrap_or(self.end);
        word.pieces.push(Piece::Text {
            text: self.text[body..end].iter().collect(),
            quoted: true,
        });
        self.at = (end + 1).min(self.end);
    }

    /// To the closing sign, or to the end of a here-document.
    fn quotes(&mut self, word: &mut Word, close: Option<char>) {
        word.pieces.push(Piece::Text {
            text: String::new(),
            quoted: true,
        });
        while let Some(c) = self.peek() {
            match c {
                _ if Some(c) == close => {
                    self.at += 1;
                    return;
                }
                '\\' => {
                    let after = self.after(1);
                    if after.is_none_or(|c| !matches!(c, '$' | '`' | '\\' | '"')) {
                        word.add(c, true);
                    }
                    if let Some(c) = after {
                        word.add(c, true);
                    }
                    self.at += 2;
                }
                '$' | '`' => self.dollar(word, true),
                _ => {
                    word.add(c, true);
                    self.at += 1;
                }
            }
        }
        self.at = self.at.min(self.end);
        self.stays_open = close.or(self.stays_open);
    }

    /// What a `$` or a backtick begins.
    fn dollar(&mut self, word: &mut Word, quoted: bool) {
        if self.peek() == Some('`') {
            self.at += 1;
            self.open.push('`');
            let list = self.list(&[]);
            self.open.pop();
            self.takes('`');
            return word.pieces.push(Piece::Output { list, quoted });
        }
        self.at += 1;
        let name = |name: String| Piece::Name {
            name,
            change: String::new(),
            quoted,
        };
        let Some(c) = self.peek() else {
            return word.add('$', quoted);
        };
        match c {
            '\'' if !quoted => self.codes(word),
            // `$"…"`: the quotes come next.
            '"' if !quoted => {}
            '(' => {
                let piece = match self.arithmetic(self.at) {
                    Some(end) => {
                        self.at = end;
                        name("#".into())
                    }
                    None => Piece::Output {
                        list: self.group(),
                        quoted,
                    },
                };
                word.pieces.push(piece);
            }
            '{' => self.braces(word, quoted),
            _ if is_in_a_name(c) && !c.is_ascii_digit() => {
                let start = self.at;
                while self.peek().is_some_and(is_in_a_name) {
                    self.at += 1;
                }
                word.pieces.push(name(self.text[start..self.at].iter().collect()));
            }
            _ if c.is_ascii_digit() || "@*#?$!-".contains(c) => {
                self.at += 1;
                word.pieces.push(name(c.into()));
            }
            _ => word.add('$', quoted),
        }
    }

    /// `$'…'`
    fn codes(&mut self, word: &mut Word) {
        let mut end = self.at + 1;
        while end < self.end && self.text[end] != '\'' {
            end += if self.text[end] == '\\' { 2 } else { 1 };
        }
        if end >= self.end {
            self.stays_open = Some('\'');
        }
        let end = end.min(self.end);
        let body: String = self.text[self.at + 1..end].iter().collect();
        let (mut text, has_letters) = unescaped(&body);
        if has_letters {
            text.insert(0, CODES);
        }
        word.pieces.push(Piece::Text { text, quoted: true });
        self.at = (end + 1).min(self.end);
    }

    /// `${…}`
    fn braces(&mut self, word: &mut Word, quoted: bool) {
        let start = self.at + 1;
        let (mut at, mut open) = (start, 1);
        while at < self.end {
            match self.text[at] {
                '\\' => at += 1,
                '{' => open += 1,
                '}' => open -= 1,
                _ => {}
            }
            if open == 0 {
                break;
            }
            at += 1;
        }
        let end = at.min(self.end);
        self.at = (end + 1).min(self.end);
        let body = &self.text[start..end];
        // `${!x}`, `${#x}`, `${(U)x}`: what they do stands before the name.
        let before = match body {
            ['(', ..] => body.iter().position(|&c| c == ')').map_or(0, |at| at + 1),
            ['!' | '#', c, ..] if is_in_a_name(*c) => 1,
            _ => 0,
        };
        let rest = &body[before..];
        let mut length = rest.iter().take_while(|c| is_in_a_name(**c)).count();
        if length == 0 {
            length = rest.len().min(1);
        }
        if rest.get(length) == Some(&'[') {
            length += rest[length..].iter().position(|&c| c == ']').map_or(0, |at| at + 1);
        }
        let change = body[..before].iter().chain(&rest[length..]).collect();
        let name = rest[..length].iter().collect();
        word.pieces.push(Piece::Name { name, change, quoted });
    }
}

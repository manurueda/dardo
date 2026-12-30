//! A text as a shell takes it apart: its commands, the words of each, and the commands inside those.
//!
//! Where a shell would complain or wait for more, this reads on: what is open goes to the end of the text.

use std::collections::HashMap;
use std::ops::Range;

/// So deep nobody writes commands inside of commands.
const DEEPEST: usize = 24;
/// Nor a sum or the number in a list that has so many letters.
const LONGEST: usize = 200;

/// Commands one after the other, whatever stands between them.
pub(super) type List = Vec<Pipeline>;

/// Each of its commands reads what the one before it writes.
#[derive(Debug, Clone)]
pub(super) struct Pipeline {
    pub commands: Vec<Command>,
    /// Its characters in the text, as in all of these.
    pub at: Range<usize>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Command {
    pub at: Range<usize>,
    /// `x=1`, alone or before the program.
    pub sets: Vec<Set>,
    pub words: Vec<Word>,
    pub ways: Vec<Way>,
    pub inside: Option<Inside>,
}

/// A command that is made of others.
#[derive(Debug, Clone)]
pub(super) enum Inside {
    /// `( … )`, `{ …; }`, `if … fi`, `while … done`, `case … esac`: all that may run of it.
    All(List),
    /// `for x in a b; do … done`
    Each(String, Vec<Word>, List),
    /// `f() { …; }`
    Named(String, List),
}

#[derive(Debug, Clone)]
pub(super) struct Set {
    pub name: String,
    /// `x+=1`
    pub adds: bool,
    /// More than one, or none, in `x=(a b)`.
    pub values: Vec<Word>,
}

#[derive(Debug, Clone)]
pub(super) enum Way {
    /// `< file` and `<&3`
    From(Word),
    /// `3< file` and `3<> file`: `<&3` reads it.
    Opens(String, Word),
    /// `> file`, `>> file`. `is_output`: and not only what it complains of.
    Into { file: Word, adds: bool, is_output: bool },
    /// `<<< word` and `<<E`. `None`: its lines are still to be typed.
    Text(Option<Word>),
}

#[derive(Debug, Clone, Default)]
pub(super) struct Word {
    pub at: Range<usize>,
    pub pieces: Vec<Piece>,
}

/// `quoted`: it stays one word, whatever is in it.
#[derive(Debug, Clone)]
pub(super) enum Piece {
    Text {
        text: String,
        quoted: bool,
    },
    /// `$x`, `${x[0]:-a}`. `change`: `:-a`.
    Name {
        name: String,
        change: String,
        quoted: bool,
    },
    /// `$(…)` and backticks, and `(…)` in fish.
    Output {
        list: List,
        quoted: bool,
    },
    /// `<(…)`, `=(…)`: a file with what these write.
    File(List),
    /// `>(…)`: these read what is written into it.
    Taker(List),
}

/// How a text is read where the shells differ, or nobody knows what stood before it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Reading {
    /// zsh runs what stands behind a `#`.
    pub no_comments: bool,
}

/// What came of it.
pub(super) struct Read {
    pub list: List,
    /// The quote that is open at the end. So the text may as well begin inside of one.
    pub stays_open: Option<char>,
    /// Nobody has read all of it.
    pub too_deep: bool,
}

pub(super) fn read(text: &[char], reading: Reading) -> Read {
    let mut reader = Reader::new(text, reading);
    let list = reader.list(&[]);
    Read {
        list,
        stays_open: reader.stays_open,
        too_deep: reader.too_deep,
    }
}

/// A text that is all one word, such as the one in `${x:-…}`.
pub(super) fn read_word(text: &[char]) -> Word {
    let mut reader = Reader::new(text, Reading::default());
    let mut word = Word::default();
    while let Some(c) = reader.peek() {
        let more = reader.word();
        word.pieces.extend(more.pieces);
        if more.at.is_empty() {
            reader.at += 1;
            word.add(c, true);
        }
    }
    word
}

impl Word {
    pub(super) fn add(&mut self, c: char, is_quoted: bool) {
        match self.pieces.last_mut() {
            Some(Piece::Text { text, quoted }) if *quoted == is_quoted => text.push(c),
            _ => self.pieces.push(Piece::Text {
                text: c.into(),
                quoted: is_quoted,
            }),
        }
    }
}

pub(super) struct Reader<'t> {
    pub text: &'t [char],
    reading: Reading,
    pub at: usize,
    pub end: usize,
    /// What closes each that is open, the innermost last: `)` or a backtick.
    pub open: Vec<char>,
    /// From the end of a line to behind the here-documents of that line.
    pub jumps: HashMap<usize, usize>,
    deep: usize,
    pub stays_open: Option<char>,
    too_deep: bool,
}

/// Between two words.
fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t')
}

pub(super) fn ends_word(c: char) -> bool {
    is_blank(c) || matches!(c, '\n' | ';' | '&' | '|' | '<' | '>' | '(' | ')')
}

pub(super) fn is_in_a_name(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

impl<'t> Reader<'t> {
    fn new(text: &'t [char], reading: Reading) -> Reader<'t> {
        Reader {
            text,
            reading,
            at: 0,
            end: text.len(),
            open: vec![],
            jumps: HashMap::new(),
            deep: 0,
            stays_open: None,
            too_deep: false,
        }
    }

    pub(super) fn peek(&self) -> Option<char> {
        self.after(0)
    }

    pub(super) fn after(&self, length: usize) -> Option<char> {
        let at = self.at + length;
        self.text.get(at).copied().filter(|_| at < self.end)
    }

    fn starts(&self, with: &str) -> bool {
        let rest = &self.text[self.at.min(self.end)..self.end];
        rest.iter().take(with.len()).copied().eq(with.chars())
    }

    /// The whole word is this one.
    fn stands(&self, word: &str) -> bool {
        self.starts(word) && self.after(word.len()).is_none_or(|c| ends_word(c) || self.closes(c))
    }

    pub(super) fn closes(&self, c: char) -> bool {
        self.open.last() == Some(&c)
    }

    pub(super) fn blanks(&mut self) {
        while self.peek().is_some_and(is_blank) {
            self.at += 1;
        }
    }

    fn blanks_and_lines(&mut self) {
        while let Some(c) = self.peek() {
            match c {
                '\n' => self.line_break(),
                _ if is_blank(c) => self.at += 1,
                _ => return,
            }
        }
    }

    fn line_break(&mut self) {
        let next = self.at + 1;
        self.at = self.jumps.remove(&self.at).unwrap_or(next);
    }

    /// Takes one sign, if it is there.
    pub(super) fn takes(&mut self, sign: char) {
        if self.peek() == Some(sign) {
            self.at += 1;
        }
    }

    /// All commands up to one of these words where a command would begin, or to what closes this list.
    pub(super) fn list(&mut self, ends: &[&str]) -> List {
        let mut list = List::new();
        self.deep += 1;
        if self.deep > DEEPEST {
            self.too_deep = true;
            self.at = self.end;
        }
        while let Some(c) = self.peek() {
            match c {
                ')' | '`' if self.closes(c) => break,
                ';' if ends.contains(&";;") && matches!(self.after(1), Some(';' | '&')) => break,
                '\n' => self.line_break(),
                ' ' | '\t' | ';' | '&' | '|' | ')' => self.at += 1,
                _ if ends.iter().any(|end| self.stands(end)) => break,
                _ => {
                    let from = self.at;
                    list.push(self.pipeline());
                    self.at = self.at.max(from + 1);
                }
            }
        }
        self.deep -= 1;
        list
    }

    fn pipeline(&mut self) -> Pipeline {
        let start = self.at;
        let mut commands = vec![self.command()];
        while self.peek() == Some('|') && self.after(1) != Some('|') {
            self.at += 1;
            self.takes('&');
            self.blanks_and_lines();
            // No shell takes `| |`, as in a table: nothing goes from one side to the other.
            if self.peek() == Some('|') {
                break;
            }
            commands.push(self.command());
        }
        let mut end = commands.last().map_or(start, |last| last.at.end);
        // So are the lines of its here-documents.
        self.blanks();
        if let Some(after) = self.jumps.get(&self.at) {
            end = *after;
        }
        Pipeline {
            commands,
            at: start..end,
        }
    }

    fn command(&mut self) -> Command {
        let start = self.at;
        while let Some(word) = ["!", "then", "do", "else", "elif", "coproc"]
            .into_iter()
            .find(|word| self.stands(word))
        {
            self.at += word.len();
            self.blanks();
        }
        let mut command = Command {
            inside: self.inside(),
            ..Command::default()
        };
        let mut end = self.at;
        loop {
            self.blanks();
            let from = self.at;
            let Some(c) = self.peek() else { break };
            if matches!(c, '\n' | ';' | '|' | ')') || self.closes(c) || (c == '&' && self.after(1) != Some('>')) {
                break;
            }
            if c == '#' && !self.reading.no_comments {
                self.comment();
            } else if let Some(ways) = self.way() {
                command.ways.extend(ways);
            } else if command.inside.is_some() {
                break;
            } else if command.words.is_empty()
                && let Some(set) = self.set()
            {
                command.sets.push(set);
            } else if c == '(' {
                self.parentheses(&mut command);
            } else {
                command.words.push(self.word());
            }
            // Whatever it is: nothing stands still here.
            self.at = self.at.max(from + 1);
            end = self.at;
        }
        command.at = start..end.min(self.end);
        command
    }

    fn comment(&mut self) {
        while self.peek().is_some_and(|c| c != '\n') {
            self.at += 1;
        }
    }

    /// `f()` names what follows. Anywhere else fish runs what stands in them.
    fn parentheses(&mut self, command: &mut Command) {
        let start = self.at;
        if self.starts("()") && command.words.len() == 1 {
            self.at += 2;
            self.blanks_and_lines();
            let name = plain(&command.words.remove(0));
            command.inside = Some(Inside::Named(name, self.body()));
            return;
        }
        let list = self.group();
        command.words.push(Word {
            at: start..self.at,
            pieces: vec![Piece::Output { list, quoted: false }],
        });
    }

    /// The commands of a function.
    fn body(&mut self) -> List {
        match self.inside() {
            Some(Inside::All(list)) => list,
            _ => vec![],
        }
    }

    /// `( … )`
    pub(super) fn group(&mut self) -> List {
        self.at += 1;
        self.open.push(')');
        let list = self.list(&[]);
        self.open.pop();
        self.takes(')');
        list
    }

    /// From a word such as `if` to the one that ends it.
    fn until(&mut self, word: &str, end: &str) -> List {
        self.at += word.len();
        let list = self.list(&[end]);
        if self.stands(end) {
            self.at += end.len();
        }
        list
    }

    fn inside(&mut self) -> Option<Inside> {
        if self.peek()? == '(' {
            if let Some(end) = self.arithmetic(self.at) {
                self.at = end;
                return Some(Inside::All(vec![]));
            }
            return Some(Inside::All(self.group()));
        }
        let word = ["{", "if", "while", "until", "for", "select", "case", "function", "[["];
        let word = word.into_iter().find(|word| self.stands(word))?;
        Some(match word {
            "{" => Inside::All(self.until(word, "}")),
            "if" => Inside::All(self.until(word, "fi")),
            "while" | "until" => Inside::All(self.until(word, "done")),
            "case" => Inside::All(self.cases()),
            "function" => {
                self.at += word.len();
                self.blanks();
                let name = plain(&self.word());
                self.blanks_and_lines();
                if self.starts("()") {
                    self.at += 2;
                    self.blanks_and_lines();
                }
                Inside::Named(name, self.body())
            }
            // It compares, and `<` and `&&` are signs of its own.
            "[[" => {
                while self.peek().is_some() && !self.stands("]]") {
                    self.at += 1;
                }
                self.at = (self.at + 2).min(self.end);
                Inside::All(vec![])
            }
            _ => self.each(word),
        })
    }

    fn each(&mut self, word: &str) -> Inside {
        self.at += word.len();
        self.blanks();
        if let Some(end) = self.arithmetic(self.at) {
            self.at = end;
            return Inside::All(self.until("", "done"));
        }
        let name = plain(&self.word());
        self.blanks_and_lines();
        let mut words = vec![];
        if self.stands("in") {
            self.at += 2;
            self.blanks();
            while self.peek().is_some_and(|c| !matches!(c, '\n' | ';' | '&' | '|' | ')')) {
                let word = self.word();
                self.at = self.at.max(word.at.start + 1);
                words.push(word);
                self.blanks();
            }
        }
        Inside::Each(name, words, self.until("", "done"))
    }

    /// What stands behind the patterns.
    fn cases(&mut self) -> List {
        self.at += "case".len();
        self.blanks();
        self.word();
        self.blanks_and_lines();
        if self.stands("in") {
            self.at += 2;
        }
        let mut list = List::new();
        while let Some(c) = self.peek() {
            match c {
                '\n' => self.line_break(),
                _ if is_blank(c) || matches!(c, ';' | '&' | '|' | '(') => self.at += 1,
                ')' => {
                    self.at += 1;
                    self.open.push('\0');
                    list.extend(self.list(&[";;", "esac"]));
                    self.open.pop();
                }
                _ if self.stands("esac") => {
                    self.at += "esac".len();
                    break;
                }
                _ => {
                    let pattern = self.word();
                    self.at = self.at.max(pattern.at.start + 1);
                }
            }
        }
        list
    }

    /// Behind the `((…))` that begins at `start`, if it is one.
    pub(super) fn arithmetic(&self, start: usize) -> Option<usize> {
        let sign = |at: usize| self.text.get(at).filter(|_| at < self.end);
        if sign(start) != Some(&'(') || sign(start + 1) != Some(&'(') {
            return None;
        }
        let mut open = 0;
        for at in start..self.end.min(start + LONGEST) {
            match self.text[at] {
                '(' => open += 1,
                ')' if open == 1 => return (self.text[at - 1] == ')').then_some(at + 1),
                ')' => open -= 1,
                _ => {}
            }
        }
        None
    }

    /// `x=1`, `x+=1`, `x[0]=1`, `x=(a b)`.
    fn set(&mut self) -> Option<Set> {
        let rest = &self.text[self.at..self.end];
        let mut length = rest.iter().take_while(|c| is_in_a_name(**c)).count();
        if length == 0 || rest[0].is_ascii_digit() {
            return None;
        }
        if rest.get(length) == Some(&'[') {
            length += rest[length..].iter().take(LONGEST).position(|&c| c == ']')? + 1;
        }
        let name = rest[..length].iter().collect();
        let adds = rest.get(length) == Some(&'+');
        length += usize::from(adds);
        if rest.get(length) != Some(&'=') {
            return None;
        }
        self.at += length + 1;
        if self.peek() != Some('(') {
            let values = vec![self.word()];
            return Some(Set { name, adds, values });
        }
        self.at += 1;
        let mut values = vec![];
        loop {
            self.blanks_and_lines();
            if self.peek().is_none_or(|c| c == ')') {
                break;
            }
            let word = self.word();
            self.at = self.at.max(word.at.start + 1);
            values.push(word);
        }
        self.takes(')');
        Some(Set { name, adds, values })
    }

    /// Where its input comes from or its output goes. Nothing in it when it only joins two of those, as `2>&1` does.
    fn way(&mut self) -> Option<Vec<Way>> {
        let digits = self.text[self.at..self.end]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        let number: String = self.text[self.at..self.at + digits].iter().collect();
        let sign = if self.starts("&>") { 1 } else { digits };
        let c = self.after(sign).filter(|c| matches!(c, '<' | '>'))?;
        if self.after(sign + 1) == Some('(') {
            return None;
        }
        let is_output = self.peek() != Some('2') || digits != 1;
        self.at += sign;
        if self.starts("<<<") {
            self.at += 3;
            self.blanks();
            return Some(vec![Way::Text(Some(self.word()))]);
        }
        if self.starts("<<") {
            self.at += 2;
            return Some(vec![Way::Text(self.document())]);
        }
        self.at += 1;
        let adds = c == '>' && self.peek() == Some('>');
        let joins = self.after(usize::from(adds)) == Some('&');
        while self.peek().is_some_and(|c| matches!(c, '>' | '&' | '|')) {
            self.at += 1;
        }
        self.blanks();
        let file = self.word();
        let of = plain(&file);
        Some(match c {
            '<' if joins && of != "0" && of.parse::<u32>().is_ok() => vec![Way::From(opened(&of))],
            _ if joins && of.chars().all(|c| c.is_ascii_digit() || c == '-') => vec![],
            '<' if !matches!(&*number, "" | "0") => vec![Way::Opens(number, file)],
            '<' => vec![Way::From(file)],
            _ => vec![Way::Into { file, adds, is_output }],
        })
    }
}

/// The name of a file that is open under this number.
fn opened(number: &str) -> Word {
    let mut word = Word::default();
    let name = format!("/dev/fd/{number}");
    name.chars().for_each(|c| word.add(c, true));
    word
}

/// The word without its quotes, and nothing for what only a shell knows.
pub(super) fn plain(word: &Word) -> String {
    let texts = word.pieces.iter().filter_map(|piece| match piece {
        Piece::Text { text, .. } => Some(text.as_str()),
        _ => None,
    });
    texts.collect()
}

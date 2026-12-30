//! What a text runs, as far as that can be told without running anything: a shell is played, with its names, its pipes and the
//! files that the text itself writes.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use super::Unread;
use super::disk::far_away;
use super::left::{Later, Left};
use super::marks::{CODES, HIDDEN, JOINT, NAME, OUTPUT, as_typed, from_place, join, letters, place};
use super::page::Page;
use super::programs::{self, code_switches, is_shell, is_wrapper};
use super::shell::{self, Command, Inside, List, Piece, Pipeline, Reading, Way, Word};

/// So many commands a text may play, and more when it is long. Whoever wants more may hide something in it.
const MOST_WORK: usize = 2_000;
pub(super) const MOST_LETTERS: usize = 10_000;
pub(super) const DEEPEST: usize = 30;
/// So many values a loop is played for.
const MOST_ROUNDS: usize = 50;

/// Why nobody can read a command where it stands. The first ones say less.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum How {
    /// Its name is put together from pieces.
    Pieces,
    /// It is in codes, and these have been read.
    Codes,
    /// It is known to nobody before it runs.
    Unseen,
    /// So is this one, and it comes from there.
    From(String),
}

/// One word of a command, as the shell hands it on.
#[derive(Debug, Clone)]
pub(super) struct Field {
    pub text: String,
    pub at: Range<usize>,
}

/// Where a command ends, and where the first of those begins that are piped into it.
#[derive(Debug, Clone, Copy)]
pub(super) struct At {
    pub from: usize,
    pub end: usize,
}

pub(super) struct Shell {
    reading: Reading,
    pub is_script: bool,
    /// What `$1` and the next ones are. `None`: nobody knows.
    pub arguments: Option<Vec<String>>,
    /// Names, functions and files, with those of the lines before.
    pub left: Left,
    /// Those that run now: one that calls itself is played once.
    running: Vec<String>,
    /// What reads what is written into `>(…)`.
    pub takers: HashMap<String, Later>,
    pub pages: Vec<Page>,
    /// The part of the text that runs now.
    now: Range<usize>,
    /// What is left of it.
    work: usize,
    pub deep: usize,
    pub found: Vec<(Range<usize>, How)>,
    /// The texts that ran and that nobody could read.
    pub ran: Vec<String>,
    /// Commands as they are once the shell has put them together.
    pub comes_out: Vec<String>,
}

impl Shell {
    /// `left`: by the lines before, at the prompt. `None`: it is a script, and somebody gives that `$1`.
    pub(super) fn new(reading: Reading, left: Option<Left>) -> Shell {
        let is_script = left.is_none();
        let left = left.unwrap_or_default();
        Shell {
            reading,
            is_script,
            arguments: (!is_script).then(|| left.given.clone()),
            left,
            running: vec![],
            takers: HashMap::new(),
            pages: vec![],
            now: 0..0,
            work: MOST_WORK,
            deep: 0,
            found: vec![],
            ran: vec![],
            comes_out: vec![],
        }
    }

    /// Plays what somebody types, and tells the quote that is open at its end.
    pub(super) fn line(&mut self, text: &str) -> (Option<Unread>, Option<char>) {
        self.work += text.len() / 4;
        let (_, page, stays_open) = self.text(text, None);
        (self.told(&page), stays_open)
    }

    /// The same of a line in another language.
    pub(super) fn line_of_code(&mut self, text: &str) -> Option<Unread> {
        let page = Page::new(text.chars().collect());
        self.now = page.whole();
        self.pages.push(page);
        self.runs_code("", text, self.now.clone());
        let page = self.pages.pop()?;
        self.told(&page)
    }

    fn told(&self, page: &Page) -> Option<Unread> {
        // The names in a script get their values from whoever starts it.
        let is_told = |how: &How| !self.is_script || matches!(how, How::Codes | How::From(_));
        let found = || self.found.iter().filter(|(_, how)| is_told(how));
        let how = found().map(|(_, how)| how).max()?.clone();
        let mut places: Vec<&Range<usize>> = found().map(|(at, _)| at).collect();
        places.dedup();
        let mut parts: Vec<String> = places.into_iter().map(|at| page.part(at.clone())).collect();
        parts.dedup();
        Some(Unread {
            how,
            line: page.part(page.whole()),
            part: parts.join("; "),
        })
    }

    /// Plays a whole text: what it writes, how it reads with what was hidden in it, and the quote that stays open.
    pub(super) fn text(&mut self, text: &str, input: Option<&str>) -> (String, Page, Option<char>) {
        let text: Vec<char> = text.chars().collect();
        let read = shell::read(&text, self.reading);
        self.pages.push(Page::new(text.into()));
        let mut out = String::new();
        if read.too_deep || self.pages.len() > DEEPEST {
            self.finds(How::Unseen);
            out.push(HIDDEN);
        } else {
            for pipeline in &read.list {
                if self.pages.len() == 1 {
                    self.now = pipeline.at.clone();
                }
                join(&mut out, &self.pipeline(pipeline, input));
            }
        }
        let page = self.pages.pop().expect("it was put there above");
        (out, page, read.stays_open)
    }

    /// Shows this in the place of that part of the text.
    pub(super) fn edit(&mut self, at: Range<usize>, text: &str) {
        if let Some(page) = self.pages.last_mut() {
            page.edit(at, text);
        }
    }

    pub(super) fn finds(&mut self, how: How) {
        self.found.push((self.now.clone(), how));
    }

    /// A command that nobody reads in the text itself.
    pub(super) fn tells(&mut self, line: &str) {
        let line = as_typed(line);
        if !line.trim().is_empty() && !self.comes_out.contains(&line) {
            self.works(line.len());
            self.comes_out.push(line);
        }
    }

    /// `false`: it is more than anybody types.
    fn works(&mut self, letters: usize) -> bool {
        let had_some = self.work > 0;
        self.work = self.work.saturating_sub(1 + letters / 20);
        if self.work == 0 && had_some {
            self.finds(How::Unseen);
        }
        self.work > 0
    }

    /// A text from this place.
    pub(super) fn from(&mut self, place: &str) -> String {
        let place = letters(place);
        if place.is_empty() {
            return HIDDEN.into();
        }
        self.left.places.push(place);
        from_place(self.left.places.len() - 1).into()
    }

    pub(super) fn place_of(&self, text: &str) -> Option<String> {
        self.left.places.get(place(text)?).cloned()
    }

    pub(super) fn list(&mut self, list: &List, input: Option<&str>) -> String {
        self.deep += 1;
        let mut out = String::new();
        for pipeline in list {
            join(&mut out, &self.pipeline(pipeline, input));
        }
        self.deep -= 1;
        out
    }

    fn pipeline(&mut self, pipeline: &Pipeline, input: Option<&str>) -> String {
        let mut input = input.map(str::to_owned);
        let mut told = vec![];
        for (i, command) in pipeline.commands.iter().enumerate() {
            let is_last = i + 1 == pipeline.commands.len();
            let at = At {
                from: pipeline.at.start,
                end: if is_last { pipeline.at.end } else { command.at.end },
            };
            input = Some(self.command(command, input.as_deref(), at, &mut told));
        }
        if told.len() > 1 && told.iter().any(|(_, is_new)| *is_new) {
            let lines: Vec<&str> = told.iter().map(|(line, _)| line.as_str()).collect();
            self.tells(&lines.join(" | "));
        }
        input.unwrap_or_default()
    }

    /// `told`: the commands of this pipe as the shell has put them together, and whether that is something else than what
    /// stands there.
    fn command(&mut self, command: &Command, input: Option<&str>, at: At, told: &mut Vec<(String, bool)>) -> String {
        if self.deep > DEEPEST {
            self.finds(How::Unseen);
        }
        if self.deep > DEEPEST || !self.works(input.map_or(0, str::len)) {
            return HIDDEN.into();
        }
        let given = self.given(command);
        let mut input = given.or(input.map(str::to_owned));
        let into: Vec<(String, bool)> = command.ways.iter().filter_map(|way| self.output(way)).collect();
        // Whoever is written to there can answer.
        if let Some((there, _)) = into.iter().find(|(name, _)| far_away(name).is_some()) {
            input = Some(self.reads(there, None));
        }
        let mut out = match &command.inside {
            Some(Inside::All(list)) => self.list(list, input.as_deref()),
            Some(Inside::Each(name, words, list)) => self.each(name, words, list, input.as_deref()),
            Some(Inside::Named(name, list)) => {
                // Another line may call it.
                let later = self.later(list);
                self.function(name, &later, None, None, command.at.clone());
                self.left.functions.insert(name.clone(), later);
                String::new()
            }
            None => self.simple(command, input.as_deref(), at, told),
        };
        if out.len() > MOST_LETTERS {
            out = HIDDEN.into();
        }
        for (name, adds) in into {
            self.writes(&name, &out, adds);
            out = String::new();
        }
        out
    }

    /// What it reads instead of what comes through the pipe.
    fn given(&mut self, command: &Command) -> Option<String> {
        let mut input = None;
        for way in &command.ways {
            input = Some(match way {
                Way::From(file) => {
                    let name = self.whole(file);
                    self.reads(&name, None)
                }
                Way::Text(Some(word)) => self.whole(word) + "\n",
                // Each of its lines is looked at when it comes.
                Way::Text(None) => OUTPUT.into(),
                Way::Opens(number, file) => {
                    let name = self.whole(file);
                    let text = self.reads(&name, None);
                    self.writes(&format!("/dev/fd/{number}"), &text, false);
                    continue;
                }
                Way::Into { .. } => continue,
            });
        }
        input
    }

    fn output(&mut self, way: &Way) -> Option<(String, bool)> {
        match way {
            Way::Into { file, adds, is_output } if *is_output => Some((self.whole(file), *adds)),
            _ => None,
        }
    }

    fn each(&mut self, name: &str, words: &[Word], list: &List, input: Option<&str>) -> String {
        let mut values: Vec<String> = words.iter().flat_map(|word| self.fields(word)).collect();
        // The names of files, or what somebody gives a script.
        if values.is_empty() || values.iter().any(|value| value.contains(['*', '?'])) {
            values = vec![OUTPUT.into()];
        }
        if values.len() > MOST_ROUNDS {
            values = vec![HIDDEN.into()];
        }
        let mut out = String::new();
        for value in values {
            self.left.names.insert(name.into(), vec![value]);
            join(&mut out, &self.list(list, input));
        }
        out
    }

    fn simple(&mut self, command: &Command, input: Option<&str>, at: At, told: &mut Vec<(String, bool)>) -> String {
        for set in &command.sets {
            self.sets(set);
        }
        let mut fields = vec![];
        for word in &command.words {
            let texts = self.fields(word);
            if texts.iter().any(|text| text.contains([CODES, JOINT])) {
                self.edit(word.at.clone(), &texts.join(" "));
            }
            let at = word.at.clone();
            fields.extend(texts.into_iter().map(|text| Field { text, at: at.clone() }));
        }
        let line = line_of(&fields);
        let is_new = command.words.iter().any(is_put_together);
        if is_new {
            self.tells(&line);
        }
        told.push((line, is_new));
        let Some(program) = fields.first() else {
            // `$(<file)`
            let is_read = command.ways.iter().any(|way| matches!(way, Way::From(_)));
            return input.filter(|_| is_read).unwrap_or_default().into();
        };
        self.looks_at(&program.text);
        if command.words.first().is_some_and(is_completed) {
            self.finds(How::Unseen);
        }
        self.run(&fields, input, at)
    }

    /// The name of a program. One that begins or ends with a name nobody knows here is ordinary: `$EDITOR`, `python$V`.
    pub(super) fn looks_at(&mut self, program: &str) {
        let last = program.rsplit(['/', '\\']).next().unwrap_or_default();
        let letters: Vec<char> = last.chars().collect();
        let parts_letters = |three: &[char]| three[1] == NAME && three[0].is_alphabetic() && three[2].is_alphabetic();
        let is_unknown = letters.windows(2).any(|two| two == [NAME, NAME]) || letters.windows(3).any(parts_letters);
        if let Some(place) = self.place_of(last) {
            // "`curl https://…` answers" is a sentence of somebody's notes, and what goes into a file may be those.
            if !self.is_script {
                self.finds(How::From(place));
            }
        } else if last.contains(HIDDEN) || is_unknown {
            self.finds(How::Unseen);
        } else if program.contains(CODES) {
            self.finds(How::Codes);
        } else if last.contains(JOINT) {
            self.finds(How::Pieces);
        }
    }

    pub(super) fn run(&mut self, fields: &[Field], input: Option<&str>, at: At) -> String {
        let Some((program, args)) = fields.split_first() else {
            return String::new();
        };
        let name = programs::name(&program.text);
        let part = program.at.start..at.end;
        if let Some(later) = self.left.functions.get(&name).cloned() {
            let given = args.iter().map(|arg| arg.text.clone()).collect();
            return self.function(&name, &later, Some(given), input, part);
        }
        self.starts_from_afar(&name, args, part.clone());
        match &*name {
            "eval" => self.runs(&line_of(args), input, part),
            "at" | "batch" => input.map_or(String::new(), |input| self.runs(input, None, at.from..at.end)),
            "trap" => args
                .first()
                .map_or(String::new(), |code| self.runs(&code.text, None, part)),
            "alias" | "tmux" | "screen" | ":::" => self.hands_on(&name, args, part),
            "ssh" => self.over_there(args, input, at),
            "xargs" => self.xargs(args, input, at),
            "source" | "." | "crontab" => self.shell(fields, input, at),
            _ if is_shell(&name) => self.shell(fields, input, at),
            // `$X -c "…"`
            "" if args.first().is_some_and(|arg| arg.text == "-c") => self.shell(fields, input, at),
            _ if code_switches(&name).is_some() => self.interpreter(&name, fields, input, at),
            "find" | "fd" => {
                let runs = args
                    .iter()
                    .position(|arg| matches!(&*arg.text, "-exec" | "-execdir" | "-ok" | "-okdir" | "-x" | "-X"));
                runs.map_or(OUTPUT.into(), |at_switch| {
                    self.wrapped(&name, &args[at_switch + 1..], None, at)
                })
            }
            _ if is_wrapper(&name) => self.wrapped(&name, args, input, at),
            _ if program.text.contains('/')
                && (self.written(&program.text).is_some() || self.of_a_clone(&program.text).is_some()) =>
            {
                let text = self.reads(&program.text, None);
                self.runs_a_file(&text, input, part)
            }
            _ => self.says(&name, args, input),
        }
    }

    /// `given`: its words, if they are known.
    fn function(
        &mut self,
        name: &str,
        later: &Later,
        given: Option<Vec<String>>,
        input: Option<&str>,
        at: Range<usize>,
    ) -> String {
        if self.running.iter().any(|running| running == name) {
            return OUTPUT.into();
        }
        self.running.push(name.into());
        let before = std::mem::replace(&mut self.arguments, given);
        let out = self.plays(later, input, at);
        self.arguments = before;
        self.running.pop();
        out
    }

    pub(super) fn later(&self, list: &List) -> Later {
        let text = self
            .pages
            .last()
            .map_or_else(|| Arc::from([]), |page| page.text.clone());
        Later {
            text,
            list: list.clone(),
        }
    }

    /// `at`: where they are called. What was hidden shows there when they stand in the text of another line.
    pub(super) fn plays(&mut self, later: &Later, input: Option<&str>, at: Range<usize>) -> String {
        if self
            .pages
            .last()
            .is_some_and(|page| Arc::ptr_eq(&page.text, &later.text))
        {
            return self.list(&later.list, input);
        }
        self.pages.push(Page::new(later.text.clone()));
        let out = self.list(&later.list, input);
        let page = self.pages.pop().expect("it was put there above");
        if page.is_edited()
            && let (Some(first), Some(last)) = (later.list.first(), later.list.last())
        {
            self.edit(at, &page.part(first.at.start..last.at.end));
        }
        out
    }
}

pub(super) fn line_of(fields: &[Field]) -> String {
    let texts: Vec<&str> = fields.iter().map(|field| &*field.text).collect();
    texts.join(" ")
}

/// Something in it is known only once the shell has put it together.
fn is_put_together(word: &Word) -> bool {
    let is_one = |piece: &Piece| match piece {
        Piece::Text { text, quoted } => text.contains(CODES) || (!quoted && text.contains('{')),
        _ => true,
    };
    word.pieces.iter().any(is_one)
}

/// Only the disk knows which program that is: `/bin/l?`. A name such as `./docs/*.md` is of files that somebody reads, and
/// `/*)` a pattern of a `case`.
fn is_completed(program: &Word) -> bool {
    let has_one = |text: &str| text.contains(['*', '?', '[']);
    let is_one = |piece: &Piece| matches!(piece, Piece::Text { text, quoted: false } if has_one(text));
    let name = shell::plain(program);
    let Some((folder, last)) = name.rsplit_once('/') else {
        return false;
    };
    let folder = folder.rsplit('/').next().unwrap_or_default();
    let is_of_programs = folder == "." || folder.ends_with("bin") || has_one(folder);
    let is_a_program = has_one(last) && !last.contains('.') && last.contains(|c: char| c == '?' || c.is_alphabetic());
    let is_a_path = name.starts_with(['/', '.', '~']) && !name.contains(['^', '\\']);
    program.pieces.iter().any(is_one) && is_a_path && is_of_programs && is_a_program
}

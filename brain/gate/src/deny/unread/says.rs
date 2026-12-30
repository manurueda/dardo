//! What a program writes, as far as that can be told without running it.

use super::codes::unescaped;
use super::marks::{CODES, HIDDEN, OUTPUT, join, letters, place};
use super::programs;
use super::run::{Field, How, Shell, line_of};

/// The format of `printf` is used again for the words that are left, but not forever.
const MOST_ROUNDS: usize = 200;

impl Shell {
    pub(super) fn says(&mut self, name: &str, args: &[Field], input: Option<&str>) -> String {
        let has_nothing = input.is_none() && files(args).next().is_none();
        match name {
            // Only named, as in "`gzip` is faster".
            _ if has_nothing && (programs::fetches(name) || programs::decodes(name)) => OUTPUT.into(),
            "echo" | "print" => echo(args),
            "printf" => match args {
                [switch, name, rest @ ..] if switch.text == "-v" => {
                    self.names(&name.text, vec![printf(rest)], false);
                    String::new()
                }
                _ => printf(args),
            },
            "cat" => self.files_or(args, input).unwrap_or(OUTPUT.into()),
            "tee" => {
                let text = input.unwrap_or(&OUTPUT.to_string()).to_owned();
                files(args).for_each(|file| self.writes(file, &text, false));
                text
            }
            "read" => self.reads_names(args, input),
            "set" => self.sets_words(args),
            "export" | "declare" | "typeset" | "local" | "readonly" => self.gives_names(args),
            "cp" | "mv" | "ln" | "install" => {
                self.moves(args);
                String::new()
            }
            "dd" => self.copies(args, input),
            "base64" | "openssl" | "xxd" | "rev" | "tr" => self.decodes(name, args, input),
            "gh" if args
                .first()
                .is_some_and(|arg| matches!(&*arg.text, "api" | "gist" | "release")) =>
            {
                self.from("github.com")
            }
            "mkfifo" | "mknod" => {
                self.pipes(args);
                String::new()
            }
            _ if programs::pastes(name) => self.from(name),
            _ if programs::fetches(name) => self.fetches(name, args),
            _ if programs::is_silent(name) => String::new(),
            _ => self.makes(name, args, input),
        }
    }

    /// The files that are named, one after the other, or else what comes through the pipe.
    pub(super) fn files_or(&mut self, args: &[Field], input: Option<&str>) -> Option<String> {
        let mut text = None;
        for file in files(args) {
            let read = self.reads(file, input);
            join(text.get_or_insert_default(), &read);
        }
        text.or(input.map(str::to_owned))
    }

    /// What nobody computes here. A text that stands in a file or that a program writes is like that file: whoever wants to can
    /// read it. A text of the line that a program changes is one that nobody has seen.
    fn makes(&mut self, name: &str, args: &[Field], input: Option<&str>) -> String {
        let mut text = input.unwrap_or_default().to_owned();
        for arg in args {
            if let Some(file) = self.written(&arg.text) {
                join(&mut text, &file);
            }
        }
        if let Some(sign) = text.chars().find(|c| place(&c.to_string()).is_some()) {
            return sign.into();
        }
        // In a file it may as well be a sentence with a link in it.
        if let Some(url) = args
            .iter()
            .find(|arg| arg.text.contains("://"))
            .filter(|_| !self.is_script)
        {
            return self.from(host(&url.text));
        }
        let only_chooses = matches!(
            name,
            "grep" | "egrep" | "fgrep" | "rg" | "sort" | "uniq" | "tac" | "shuf"
        ) || (matches!(name, "head" | "tail") && !args.iter().any(|arg| arg.text.starts_with("-c")));
        if only_chooses && !text.is_empty() {
            return text;
        }
        let spells = |arg: &Field| unescaped(&arg.text).1 || arg.text.contains("%c");
        let is_awk = matches!(name, "awk" | "mawk" | "nawk");
        let is_all_its_own = is_awk && input.is_none() && matches!(args, [code] if code.text.contains("BEGIN"));
        let is_hidden = programs::decodes(name) || text.contains([HIDDEN, CODES]) || !letters(&text).trim().is_empty();
        match is_hidden || is_all_its_own || args.iter().any(spells) {
            true => HIDDEN.into(),
            false => OUTPUT.into(),
        }
    }

    /// `read a b` gives them the words of its input.
    fn reads_names(&mut self, args: &[Field], input: Option<&str>) -> String {
        let text = input.unwrap_or(&OUTPUT.to_string()).trim_end_matches('\n').to_owned();
        let mut names = vec![];
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            match arg.text.strip_prefix('-') {
                Some(switch) if switch.ends_with(['d', 'n', 'N', 'p', 't', 'u', 'i']) => {
                    args.next();
                }
                Some(_) => {}
                None => names.push(&*arg.text),
            }
        }
        let Some((last, first)) = names.split_last() else {
            self.names("REPLY", vec![text], false);
            return String::new();
        };
        let mut rest = &*text;
        for name in first {
            let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            self.names(name, vec![word.into()], false);
            rest = after;
        }
        self.names(last, vec![rest.into()], false);
        String::new()
    }

    /// `set -- a b`
    fn sets_words(&mut self, args: &[Field]) -> String {
        let given = args.iter().skip_while(|arg| arg.text.starts_with(['-', '+']));
        let given: Vec<String> = given.map(|arg| arg.text.clone()).collect();
        // In fish the first one is a name.
        if let Some((name, values)) = given.split_first() {
            self.names(name, values.to_vec(), false);
        }
        self.arguments = Some(given);
        String::new()
    }

    /// `export x=1 y=2`. A value goes on up to the next name.
    fn gives_names(&mut self, args: &[Field]) -> String {
        let mut sets: Vec<(&str, String)> = vec![];
        for arg in args {
            match arg.text.split_once('=') {
                Some((name, value)) if name.chars().all(|c| c == '_' || c.is_alphanumeric()) => {
                    sets.push((name, value.into()));
                }
                _ => {
                    if let Some((_, value)) = sets.last_mut() {
                        value.push(' ');
                        value.push_str(&arg.text);
                    }
                }
            }
        }
        for (name, value) in sets {
            self.names(name, vec![value], false);
        }
        String::new()
    }

    /// `dd if=a of=b`
    fn copies(&mut self, args: &[Field], input: Option<&str>) -> String {
        let named = |sign: &str| args.iter().find_map(|arg| arg.text.strip_prefix(sign));
        let text = match named("if=") {
            Some(file) => self.reads(file, input),
            None => input.unwrap_or(&OUTPUT.to_string()).to_owned(),
        };
        let Some(file) = named("of=") else {
            return text;
        };
        self.writes(file, &text, false);
        String::new()
    }

    /// Curl and all that writes what comes from another computer.
    fn fetches(&mut self, name: &str, args: &[Field]) -> String {
        let words: Vec<&str> = files(args).filter(|text| !text.starts_with('+')).collect();
        let is_shell = |text: &&str| gives_a_shell(name, text);
        let mut sources: Vec<&str> = words.iter().copied().filter(|text| !is_shell(text)).collect();
        // `scp a.sh box:` sends: the last word says where it goes.
        let is_copy = matches!(name, "scp" | "rsync");
        if is_copy {
            sources.pop();
        }
        let one_with = |signs: &[char]| sources.iter().copied().find(|text| text.contains(signs));
        let named = match name {
            _ if is_copy => one_with(&[':']),
            // `TCP:box:99`
            "socat" => one_with(&[':']).and_then(|text| Some(text.split_once(':')?.1)),
            _ => sources.iter().copied().find(|text| text.contains("://")).or_else(|| {
                let is_name = || sources.iter().copied().find(|text| text.contains(char::is_alphabetic));
                one_with(&['.', ':']).or_else(is_name)
            }),
        };
        if is_copy && named.is_none() {
            self.moves(args);
            return String::new();
        }
        let text = self.from(host(named.unwrap_or(name)));
        if words.iter().any(is_shell)
            && let Some(place) = self.place_of(&text)
        {
            self.finds(How::From(place));
        }
        if is_copy && let Some(into) = words.last() {
            self.writes(into, &text, false);
        }
        match goes_into(name, args, named) {
            Some(into) => {
                self.writes(into, &text, false);
                String::new()
            }
            None => text,
        }
    }
}

/// The file that it writes. `None`: it writes to whoever is next.
fn goes_into<'a>(name: &str, args: &'a [Field], named: Option<&'a str>) -> Option<&'a str> {
    let last = named.map(|url| url.trim_end_matches('/').rsplit(['/', ':']).next().unwrap_or_default());
    let keeps_its_name = |arg: &Field| arg.text == "--remote-name" || switch(&arg.text, 'O').is_some();
    let into = match name {
        "wget" => given(args, &["--output-document"], 'O').or(last),
        "curl" if args.iter().any(keeps_its_name) => last,
        "curl" | "fetch" | "http" | "https" | "xh" => given(args, &["--output"], 'o'),
        "axel" | "aria2c" => given(args, &["--out", "--output"], 'o').or(last),
        "scp" | "rsync" | "sftp" | "ftp" => last,
        _ => None,
    };
    into.filter(|into| !matches!(*into, "-" | "/dev/stdout"))
}

/// `nc -e /bin/sh`, and `EXEC:/bin/sh` of socat: whoever is at the other end types into a shell here.
fn gives_a_shell(name: &str, word: &str) -> bool {
    let line = match name {
        "nc" | "ncat" | "netcat" => Some(word),
        "socat" => word
            .split_once(':')
            .filter(|(how, _)| matches!(&*how.to_lowercase(), "exec" | "system"))
            .map(|(_, line)| line),
        _ => None,
    };
    let program = line.and_then(|line| line.split([' ', ',']).next());
    program.is_some_and(|program| programs::is_shell(&programs::name(program)))
}

/// The words that are no switch.
pub(super) fn files(args: &[Field]) -> impl Iterator<Item = &str> {
    let is_one = |text: &&str| !text.starts_with('-') || *text == "-";
    args.iter().map(|arg| &*arg.text).filter(is_one)
}

/// The value of a switch, by its long names or its letter: `--output x`, `--output=x`, `-o x`, `-fsSLo x`, `-ox`.
pub(super) fn given<'a>(args: &'a [Field], long: &[&str], letter: char) -> Option<&'a str> {
    let mut args = args.iter().map(|arg| &*arg.text);
    while let Some(arg) = args.next() {
        let attached = long.iter().find_map(|name| arg.strip_prefix(name)?.strip_prefix('='));
        match attached.or(switch(arg, letter)) {
            Some("") => return args.next(),
            Some(value) => return Some(value),
            None if long.contains(&arg) => return args.next(),
            None => {}
        }
    }
    None
}

/// What stands behind this letter in switches such as `-fsSLo`, if it is among them.
fn switch(arg: &str, letter: char) -> Option<&str> {
    let letters = arg.strip_prefix('-').filter(|rest| !rest.starts_with('-'))?;
    let (before, after) = letters.split_once(letter)?;
    let is_bare = |c: char| "fsSLkgivNqncO#".contains(c) || c.is_ascii_digit();
    before.chars().all(is_bare).then_some(after)
}

/// The computer in an address.
pub(super) fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let rest = rest.split(['/', '?', '#', ',']).next().unwrap_or_default();
    let rest = rest.rsplit('@').next().unwrap_or_default();
    rest.split(':').next().unwrap_or_default()
}

fn echo(args: &[Field]) -> String {
    let is_switch = |arg: &&Field| {
        let letters = arg.text.strip_prefix('-').unwrap_or_default();
        !letters.is_empty() && letters.chars().all(|c| "neErl".contains(c))
    };
    let (switches, words) = args.split_at(args.iter().take_while(is_switch).count());
    let has = |letter: char| switches.iter().any(|arg| arg.text.contains(letter));
    let mut text = line_of(words);
    // zsh and the `sh` of a Mac read codes without being told to.
    if !has('E') {
        text = decoded(&text);
    }
    if !has('n') {
        text.push('\n');
    }
    text
}

fn decoded(text: &str) -> String {
    match unescaped(text) {
        (text, true) => format!("{CODES}{text}"),
        (text, false) => text,
    }
}

fn printf(args: &[Field]) -> String {
    let args = match args {
        [first, rest @ ..] if first.text == "--" => rest,
        _ => args,
    };
    let Some((format, args)) = args.split_first() else {
        return String::new();
    };
    let format: Vec<char> = decoded(&format.text).chars().collect();
    let mut args = args.iter().map(|arg| &*arg.text);
    let mut out = String::new();
    for _ in 0..MOST_ROUNDS {
        let before = args.len();
        round(&format, &mut args, &mut out);
        if args.len() == 0 || args.len() == before {
            break;
        }
    }
    out
}

/// The format once, with the next words in it.
fn round<'a>(format: &[char], args: &mut impl Iterator<Item = &'a str>, out: &mut String) {
    let mut rest = format;
    let mut is_after_a_word = false;
    while let [c, after @ ..] = rest {
        rest = after;
        if *c != '%' {
            match std::mem::take(&mut is_after_a_word) {
                true => join(out, &c.to_string()),
                false => out.push(*c),
            }
            continue;
        }
        let length = rest
            .iter()
            .take_while(|c| "-+ #.*'".contains(**c) || c.is_ascii_digit())
            .count();
        let how: String = rest[..length].iter().collect();
        let sign = rest.get(length).copied().unwrap_or('%');
        rest = &rest[(length + 1).min(rest.len())..];
        if sign == '%' {
            out.push('%');
            continue;
        }
        let word = args.next().unwrap_or_default();
        let number = |radix: fn(u32) -> String| word.parse().map_or(OUTPUT.into(), radix);
        let word = match sign {
            'b' => decoded(word),
            'c' => word.chars().take(1).collect(),
            'x' => number(|n| format!("{n:x}")),
            'X' => number(|n| format!("{n:X}")),
            'o' => number(|n| format!("{n:o}")),
            's' | 'd' | 'i' | 'u' | 'q' => match how.split_once('.').and_then(|(_, most)| most.parse().ok()) {
                Some(most) => word.chars().take(most).collect(),
                None => word.to_owned(),
            },
            _ => OUTPUT.into(),
        };
        join(out, &word);
        is_after_a_word = true;
    }
}

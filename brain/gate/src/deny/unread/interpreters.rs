//! Programs of another language, started from a line: Python, Node, PowerShell and the like.

use std::ops::Range;

use super::code::{self, Looks};
use super::codes::from_wide_base64;
use super::disk::is_input;
use super::marks::{CODES, HIDDEN, OUTPUT, has_gaps, is_unknown, letters};
use super::programs::code_switches;
use super::run::{At, Field, How, Shell};

impl Shell {
    /// Their program stands in the line, in a file, or comes through the pipe.
    pub(super) fn interpreter(&mut self, name: &str, fields: &[Field], input: Option<&str>, at: At) -> String {
        let (part, args) = (fields[0].at.start..at.end, &fields[1..]);
        if let Some(i) = args.iter().position(|arg| arg.text == "-m") {
            let module = args.get(i + 1).map_or("", |module| module.text.as_str());
            return self.says(module, &args[(i + 2).min(args.len())..], input);
        }
        let is_powershell = matches!(name, "pwsh" | "powershell");
        if is_powershell && let Some(i) = args.iter().position(|arg| is_encoded(&arg.text)) {
            self.runs_wide_codes(name, args.get(i + 1).map_or("", |code| code.text.as_str()), part);
            return OUTPUT.into();
        }
        let switches = code_switches(name).unwrap_or_default();
        let mut code = vec![];
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            let is_switch = switches.iter().any(|switch| switch.eq_ignore_ascii_case(&arg.text));
            match is_switch || is_with_others(&arg.text, switches) {
                true => code.extend(rest.next().map(|code| code.text.clone())),
                false => code.extend(arg.text.strip_prefix("--eval=").map(str::to_owned)),
            }
        }
        if !code.is_empty() {
            self.runs_code(name, &code.join("\n"), part);
            return HIDDEN.into();
        }
        let file = args
            .iter()
            .find(|arg| !arg.text.starts_with('-') || is_input(&arg.text));
        if let Some(file) = file.filter(|file| !is_input(&file.text)) {
            let text = self.reads(&file.text, None);
            self.runs_code(name, &text, part);
        } else if let Some(input) = input {
            self.runs_code(name, input, at.from..at.end);
        }
        OUTPUT.into()
    }

    fn runs_wide_codes(&mut self, name: &str, codes: &str, at: Range<usize>) {
        let read = from_wide_base64(&letters(codes)).filter(|_| !has_gaps(codes));
        let Some(text) = read else {
            return self.finds(How::Unseen);
        };
        self.runs_code(name, &format!("{CODES}{text}"), at);
    }

    /// `at`: the part of the page that the text is in, or comes out of.
    pub(super) fn runs_code(&mut self, name: &str, text: &str, at: Range<usize>) {
        self.ran.push(text.into());
        if let Some(place) = self.place_of(text) {
            return self.finds(How::From(place));
        }
        // All of it is in a name, or in codes that nobody can read here.
        if text.contains(HIDDEN) || is_unknown(text) {
            return self.finds(How::Unseen);
        }
        let (before, stands) = (self.found.len(), letters(text));
        if stands != text && !stands.trim().is_empty() {
            self.tells(text);
        }
        let mut reads = stands.clone();
        for line in code::commands(name, &stands) {
            if let Some(line_reads) = self.reads_as(&line) {
                reads = reads.replace(&line, &line_reads);
            }
        }
        if self.looks_into(name, &reads, &at) {
            return;
        }
        let was_in_codes = text.contains(CODES);
        if was_in_codes {
            self.finds(How::Codes);
        } else if self.found.len() == before || reads == stands {
            return;
        }
        let codes = if was_in_codes { CODES.to_string() } else { String::new() };
        let name = match name {
            "" => String::new(),
            _ => format!("{name}: "),
        };
        self.edit(at, &(name + &codes + &reads));
    }

    /// What the program decodes or fetches by itself. `true`: the page shows what comes out.
    fn looks_into(&mut self, name: &str, text: &str, at: &Range<usize>) -> bool {
        match code::looks(text) {
            Looks::Plain => false,
            Looks::From(place) => {
                self.finds(How::From(place));
                false
            }
            Looks::Unseen(texts) => {
                texts.iter().for_each(|text| self.tells(text));
                self.finds(How::Unseen);
                false
            }
            Looks::Codes { inside, is_for_a_shell } => {
                self.finds(How::Codes);
                self.tells(&inside);
                let codes = format!("{CODES}{inside}");
                match is_for_a_shell {
                    true => drop(self.runs(&codes, None, at.clone())),
                    false => self.runs_code(name, &codes, at.clone()),
                }
                true
            }
        }
    }
}

/// One of the many short forms of `-EncodedCommand`.
fn is_encoded(switch: &str) -> bool {
    let bare = switch.trim_start_matches(['-', '/']).to_lowercase();
    bare.len() < switch.len() && !bare.is_empty() && (bare == "ec" || "encodedcommand".starts_with(&bare))
}

/// The one for a program in the line stands last among others: `perl -lne`, `python3 -Ic`.
fn is_with_others(text: &str, switches: &[&str]) -> bool {
    let last = switches.first().and_then(|switch| switch.chars().next_back());
    let letters = text.strip_prefix('-').unwrap_or_default();
    let is_a_switch = !letters.is_empty() && letters.chars().all(|c| c.is_ascii_alphanumeric());
    let takes_more = letters.starts_with(['m', 'M', 'r', 'i', 'x']);
    is_a_switch && !takes_more && letters.len() < 6 && letters.chars().next_back() == last
}

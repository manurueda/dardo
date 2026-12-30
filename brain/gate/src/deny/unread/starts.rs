//! What runs another text or another program: `sh -c`, `env`, `xargs`, `ssh`.

use std::ops::Range;

use super::disk::is_input;
use super::marks::{CODES, HIDDEN, OUTPUT, is_hidden, is_unknown, letters};
use super::page::Page;
use super::programs;
use super::run::{At, Field, How, Shell, line_of};

impl Shell {
    /// A shell gets this text and runs it. It stands in this part of the page, or comes out of that.
    pub(super) fn runs(&mut self, text: &str, input: Option<&str>, at: Range<usize>) -> String {
        self.ran.push(text.into());
        if let Some(place) = self.place_of(text) {
            self.finds(How::From(place));
            return OUTPUT.into();
        }
        if text.contains(HIDDEN) {
            self.finds(How::Unseen);
            return OUTPUT.into();
        }
        let was_in_codes = text.contains(CODES);
        if was_in_codes {
            self.finds(How::Codes);
        }
        let bare = text.replace(CODES, "");
        if is_unknown(&bare) {
            self.finds(How::Unseen);
        }
        // What stands there as it is, the rules have read already.
        let stands_there = |page: &Page| page.has(at.clone(), letters(&bare).trim());
        if !self.pages.last().is_some_and(stands_there) {
            self.tells(&bare);
        }
        let (out, page, _) = self.text(&bare, input);
        let codes = if was_in_codes { CODES.to_string() } else { String::new() };
        if page.is_edited() || was_in_codes {
            self.edit(at, &(codes + &page.part(page.whole())));
        }
        out
    }

    /// Plays a text that stands in another one, and tells how it reads if something in it was hidden.
    pub(super) fn reads_as(&mut self, text: &str) -> Option<String> {
        let (_, page, _) = self.text(text, None);
        page.is_edited().then(|| page.part(page.whole()))
    }

    /// The same of a file. Whoever starts one gives it words that nobody knows here.
    pub(super) fn runs_a_file(&mut self, text: &str, input: Option<&str>, at: Range<usize>) -> String {
        let before = self.arguments.take();
        let out = self.runs(text, input, at);
        self.arguments = before;
        out
    }

    /// `sh -c "…"`, `sh file`, `… | sh`, and `source` with a file.
    pub(super) fn shell(&mut self, fields: &[Field], input: Option<&str>, at: At) -> String {
        let part = fields[0].at.start..at.end;
        let mut args = fields[1..].iter();
        while let Some(arg) = args.next() {
            let letters = arg.text.strip_prefix('-').filter(|rest| !rest.starts_with('-'));
            match &*arg.text {
                "-o" | "+o" | "-O" | "+O" | "--rcfile" | "--init-file" => {
                    args.next();
                }
                "-" | "-s" => break,
                _ if letters.is_some_and(|letters| letters.contains('c')) => {
                    let mut rest = args.skip_while(|arg| arg.text.starts_with('-'));
                    let Some(code) = rest.next() else {
                        return String::new();
                    };
                    let given = rest.skip(1).map(|arg| arg.text.clone()).collect();
                    let before = self.arguments.replace(given);
                    let out = self.runs(&code.text, input, part);
                    self.arguments = before;
                    return out;
                }
                text if text.starts_with(['-', '+']) => {}
                text if is_input(text) => break,
                text => {
                    let text = self.reads(text, None);
                    return self.runs_a_file(&text, input, part);
                }
            }
        }
        match input {
            Some(input) => self.runs(input, None, at.from..at.end),
            None => OUTPUT.into(),
        }
    }

    /// `env sh`, `docker exec it sh`, `find . -exec sh …`
    pub(super) fn wrapped(&mut self, name: &str, args: &[Field], input: Option<&str>, at: At) -> String {
        let is_one = |arg: &Field| arg.text != "." && programs::runs_a_text(&programs::name(&arg.text));
        let is_option = |arg: &Field| {
            let bare = arg.text.trim_end_matches(['s', 'm', 'h', 'd']);
            arg.text.starts_with(['-', '+']) || arg.text.contains('=') || bare.parse::<f64>().is_ok()
        };
        let first = args.iter().position(is_one);
        // `su -c "…"`, `env -S "…"`
        let code = args.iter().position(|arg| matches!(&*arg.text, "-c" | "-S"));
        let code = code
            .filter(|code| first.is_none_or(|first| first > *code))
            .and_then(|code| args.get(code + 1));
        let program = first.or_else(|| args.iter().position(|arg| !is_option(arg)));
        // `watch "ls | wc"`
        let code = code.or_else(|| args.get(program?).filter(|arg| arg.text.trim().contains(' ')));
        match (code, program) {
            (Some(code), _) => self.runs(&code.text, input, code.at.clone()),
            (None, Some(program)) => self.run(&args[program..], input, at),
            (None, None) => match input {
                // `… | sudo -s`
                Some(input) if matches!(name, "doas" | "parallel" | "script" | "su" | "sudo") => {
                    self.runs(input, None, at.from..at.end)
                }
                _ => OUTPUT.into(),
            },
        }
    }

    /// Another shell gets what stands in the quotes: `alias x="…"`, `tmux send-keys "…"`, `parallel ::: "…" "…"`.
    pub(super) fn hands_on(&mut self, name: &str, args: &[Field], part: Range<usize>) -> String {
        let is_a_name = |i: usize| i > 0 && matches!(&*args[i - 1].text, "-c" | "-n" | "-s" | "-S" | "-t");
        for (i, arg) in args.iter().enumerate() {
            let text = match name {
                "alias" => arg.text.split_once('=').map(|(_, text)| text),
                ":::" => Some(&*arg.text),
                // Most of theirs is for themselves.
                _ => Some(&*arg.text).filter(|text| is_hidden(text) && !is_a_name(i)),
            };
            if let Some(text) = text {
                self.runs(text, None, part.clone());
            }
        }
        OUTPUT.into()
    }

    /// Words that come through a pipe are put behind a command, or into it.
    pub(super) fn xargs(&mut self, args: &[Field], input: Option<&str>, at: At) -> String {
        let given = input.unwrap_or(&OUTPUT.to_string()).trim().to_owned();
        let (mut rest, mut sign) = (args, None);
        while let [arg, after @ ..] = rest
            && let Some(option) = arg.text.strip_prefix('-')
        {
            let takes_one = matches!(option, "I" | "J" | "n" | "P" | "L" | "s" | "d" | "E" | "R");
            if let Some(attached) = option.strip_prefix(['I', 'J']) {
                sign = Some(
                    after
                        .first()
                        .filter(|_| takes_one)
                        .map_or(attached, |sign| sign.text.as_str())
                        .to_owned(),
                );
            }
            rest = if takes_one {
                after.get(1..).unwrap_or_default()
            } else {
                after
            };
        }
        if rest.is_empty() {
            return given;
        }
        // All that is piped into it goes into the command.
        let here = at.from..at.end;
        let whole = |field: &Field| Field {
            text: field.text.clone(),
            at: here.clone(),
        };
        let mut fields: Vec<Field> = rest.iter().map(whole).collect();
        let is_code = fields.last().is_some_and(|last| last.text == "-c");
        match sign.filter(|sign| !sign.is_empty()) {
            Some(sign) => fields
                .iter_mut()
                .for_each(|field| field.text = field.text.replace(&sign, &given)),
            None if is_code => fields.push(Field { text: given, at: here }),
            None => fields.extend(given.split_whitespace().map(|text| Field {
                text: text.into(),
                at: here.clone(),
            })),
        }
        self.tells(&line_of(&fields));
        self.looks_at(&fields[0].text.clone());
        self.run(&fields, None, at)
    }

    /// `ssh host "…"`: a shell of another computer runs it, and what comes back is from there.
    pub(super) fn over_there(&mut self, args: &[Field], input: Option<&str>, at: At) -> String {
        let mut args = args.iter();
        let host = loop {
            let Some(arg) = args.next() else {
                return OUTPUT.into();
            };
            match arg.text.strip_prefix('-') {
                None => break arg,
                Some(switch) if switch.len() == 1 && "BbcDEeFIiJLlmOoPpQRSWw".contains(switch) => {
                    args.next();
                }
                Some(_) => {}
            }
        };
        let line = args.as_slice();
        match (line.first(), input) {
            (Some(first), _) => drop(self.runs(&line_of(line), input, first.at.start..at.end)),
            (None, Some(input)) => drop(self.runs(input, None, at.from..at.end)),
            (None, None) => {}
        }
        self.from(host.text.rsplit('@').next().unwrap_or_default())
    }
}

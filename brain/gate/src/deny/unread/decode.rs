//! The programs that make a text out of codes, or other letters out of a text: `base64`, `openssl`, `xxd`, `tr`, `rev`.

use super::codes::{exchanged, from_base64, from_hex};
use super::marks::{CODES, HIDDEN, OUTPUT, has_gaps, letters, place};
use super::run::{Field, Shell};
use super::says::{files, given};

impl Shell {
    pub(super) fn decodes(&mut self, name: &str, args: &[Field], input: Option<&str>) -> String {
        let has = |switches: &[&str]| args.iter().any(|arg| switches.contains(&&*arg.text));
        match name {
            "base64" => {
                let text = self.of(given(args, &["--input"], 'i'), args, input);
                let is_back = args.iter().any(|arg| {
                    let letters = arg.text.strip_prefix('-').unwrap_or_default();
                    letters.starts_with("-d") || letters.trim_end_matches(['i', 'o']).ends_with(['d', 'D'])
                });
                let out = if is_back {
                    read(&text, from_base64)
                } else {
                    HIDDEN.into()
                };
                self.goes(out, given(args, &["--output"], 'o'))
            }
            "openssl" => self.openssl(args, input),
            "xxd" => {
                let is_back = args.iter().any(|arg| arg.text.starts_with("-r"));
                let is_plain = args
                    .iter()
                    .any(|arg| arg.text.starts_with("-p") || arg.text.starts_with("-rp"));
                let text = self.of(files(args).next(), &[], input);
                let out = match is_back && is_plain {
                    true => read(&text, from_hex),
                    false => HIDDEN.into(),
                };
                self.goes(out, files(args).nth(1))
            }
            "rev" => {
                let text = self.of(None, args, input);
                changed(&text, |text| {
                    let lines = text.split('\n').map(|line| line.chars().rev().collect());
                    Some(lines.collect::<Vec<String>>().join("\n"))
                })
            }
            _ => {
                let sets: Vec<&str> = files(args).collect();
                let removes = has(&["-d"]);
                let is_known = args.iter().all(|arg| !arg.text.starts_with('-') || arg.text == "-d");
                let text = self.of(None, &[], input);
                changed(&text, |text| match sets[..] {
                    [from] if removes && is_known => exchanged(text, from, None),
                    [from, into] if !removes && is_known => exchanged(text, from, Some(into)),
                    _ => None,
                })
            }
        }
    }

    /// `openssl base64 -d` and `openssl enc -d -base64`. With a key, nobody reads it here.
    fn openssl(&mut self, args: &[Field], input: Option<&str>) -> String {
        let has = |switches: &[&str]| args.iter().any(|arg| switches.contains(&&*arg.text));
        if !args.first().is_some_and(|arg| matches!(&*arg.text, "base64" | "enc")) {
            return if has(&["-d", "-decrypt"]) { HIDDEN } else { OUTPUT }.into();
        }
        let is_plain = |arg: &Field| {
            let known = [
                "base64", "enc", "-base64", "-a", "-A", "-d", "-e", "-in", "-out", "-nosalt",
            ];
            !arg.text.starts_with('-') || known.contains(&&*arg.text)
        };
        let is_base64 = has(&["base64", "-base64", "-a", "-A"]) && args.iter().all(is_plain);
        let after = |switch: &str| {
            let mut from = args.iter().skip_while(|arg| arg.text != switch);
            from.nth(1).map(|arg| &*arg.text)
        };
        let text = self.of(after("-in"), &[], input);
        let out = match is_base64 && has(&["-d"]) {
            true => read(&text, from_base64),
            false => HIDDEN.into(),
        };
        self.goes(out, after("-out"))
    }

    /// What such a program reads.
    fn of(&mut self, file: Option<&str>, args: &[Field], input: Option<&str>) -> String {
        match file {
            Some(file) => self.reads(file, input),
            None => self.files_or(args, input).unwrap_or(OUTPUT.into()),
        }
    }

    /// Into a file, if one is named.
    fn goes(&mut self, out: String, file: Option<&str>) -> String {
        let Some(file) = file.filter(|file| *file != "-") else {
            return out;
        };
        self.writes(file, &out, false);
        String::new()
    }
}

/// The text in the codes. Of what nobody knows, only where it is from.
fn read(codes: &str, read: impl Fn(&str) -> Option<String>) -> String {
    if let Some(sign) = codes.chars().find(|c| place(&c.to_string()).is_some()) {
        return sign.into();
    }
    match read(&letters(codes)).filter(|_| !has_gaps(codes)) {
        Some(text) => format!("{CODES}{text}"),
        None => HIDDEN.into(),
    }
}

/// The text with other letters. Where its words stay the same, nothing was hidden.
fn changed(text: &str, change: impl Fn(&str) -> Option<String>) -> String {
    // Letters of a file that somebody can read.
    if letters(text).trim().is_empty() && !text.contains(HIDDEN) && place(text).is_none() {
        return text.into();
    }
    let out = read(text, change);
    let (before, after) = (letters(text).to_lowercase(), letters(&out).to_lowercase());
    match !text.contains(CODES) && !after.is_empty() && before.split_whitespace().eq(after.split_whitespace()) {
        true => out.replace(CODES, ""),
        false => out,
    }
}

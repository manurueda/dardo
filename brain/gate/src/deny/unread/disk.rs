//! The files that a text writes, and that it reads or runs then.

use super::far::begins_by_itself;
use super::marks::{CODES, JOINT, OUTPUT, join};
use super::page::Page;
use super::run::{Field, How, Shell};
use super::shell::List;

impl Shell {
    /// What is in a file, or comes through the pipe.
    pub(super) fn reads(&mut self, name: &str, input: Option<&str>) -> String {
        if is_input(name) {
            return input.map_or(OUTPUT.into(), str::to_owned);
        }
        match far_away(name).map(str::to_owned) {
            Some(place) => self.from(&place),
            None => {
                let text = self.written(name).or_else(|| self.of_a_clone(name));
                text.unwrap_or(OUTPUT.into())
            }
        }
    }

    /// What the text itself has written into this file.
    pub(super) fn written(&self, name: &str) -> Option<String> {
        self.left.files.get(&key(name)).cloned()
    }

    pub(super) fn writes(&mut self, name: &str, text: &str, adds: bool) {
        let key = key(name);
        // `>` alone, as before a quote in a letter.
        if key.is_empty() {
            return;
        }
        if let Some(later) = self.takers.get(&key).cloned() {
            let page = self.pages.last().map_or(0..0, Page::whole);
            self.plays(&later, Some(text), page);
            return;
        }
        if (self.left.pipes.contains(&key) || begins_by_itself(name))
            && let Some(place) = self.place_of(text)
        {
            self.finds(How::From(place));
        }
        let mut whole = self.left.files.remove(&key).filter(|_| adds).unwrap_or_default();
        join(&mut whole, text);
        self.left.files.insert(key, whole);
    }

    /// `mkfifo f`
    pub(super) fn pipes(&mut self, args: &[Field]) {
        self.left.pipes.extend(super::says::files(args).map(key));
    }

    /// The same file under another name.
    pub(super) fn moves(&mut self, args: &[Field]) {
        let names: Vec<&str> = super::says::files(args).collect();
        if let [from, .., into] = names[..]
            && let Some(text) = self.written(from)
        {
            // Into a folder it keeps its name.
            self.writes(into, &text, false);
        }
    }

    /// `<(…)`: the name of a file with what these write.
    pub(super) fn file_of(&mut self, list: &List) -> String {
        let text = self.list(list, None);
        let name = format!("/dev/fd/{}", 1_000 + self.left.files.len());
        self.writes(&name, &text, false);
        name
    }

    /// `>(…)`: the name of one that these read.
    pub(super) fn taker_of(&mut self, list: &List) -> String {
        let name = format!("/dev/fd/{}", 5_000 + self.takers.len());
        let later = self.later(list);
        self.takers.insert(key(&name), later);
        name
    }
}

/// The file by its last name: the folder can be written in many ways.
fn key(name: &str) -> String {
    let bare: String = name.chars().filter(|&c| c != JOINT && c != CODES).collect();
    bare.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

pub(super) fn is_input(name: &str) -> bool {
    matches!(name, "-" | "/dev/stdin" | "/dev/fd/0" | "/proc/self/fd/0")
}

/// The computer of a file such as `/dev/tcp/host/80`.
pub(super) fn far_away(name: &str) -> Option<&str> {
    let there = name.strip_prefix("/dev/tcp/").or(name.strip_prefix("/dev/udp/"))?;
    there.split('/').next()
}

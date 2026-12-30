//! What the lines of a terminal leave behind for the next ones: names with their values, functions, and files.

use std::collections::HashMap;
use std::sync::Arc;

use super::marks::{OUTPUT, from_place, is_unknown, place, unmarked};
use super::run::Shell;
use super::shell::{List, Reading};

/// What is more than this is far behind, and counts no longer.
const MOST_LETTERS: usize = 10_000;

/// Of one shell.
#[derive(Debug, Clone, Default)]
pub(crate) struct Left {
    pub(super) names: HashMap<String, Vec<String>>,
    pub(super) functions: HashMap<String, Later>,
    /// By the last part of their names: the folder can be written in many ways.
    pub(super) files: HashMap<String, String>,
    /// Made by `mkfifo`. Whoever reads there gets what somebody writes into it later.
    pub(super) pipes: Vec<String>,
    /// Where texts are from. Their signs say which one.
    pub(super) places: Vec<String>,
    /// `set -- a b`
    pub(super) given: Vec<String>,
    /// The folders of repositories that were cloned, each with a text from there.
    pub(super) clones: Vec<(String, String)>,
    /// The terminal stands in one of them.
    pub(super) inside: Option<String>,
}

/// Commands that run once they are called, maybe by another line, and the text that they stand in.
#[derive(Debug, Clone)]
pub(super) struct Later {
    pub text: Arc<[char]>,
    pub list: List,
}

impl Left {
    /// This line has run. Whoever had to be asked about it has said yes.
    pub(crate) fn follow(&mut self, line: &str) {
        let line: String = line.chars().map(unmarked).collect();
        let mut shell = Shell::new(Reading::default(), Some(std::mem::take(self)));
        shell.line(&line);
        *self = shell.left;
        self.given = shell.arguments.unwrap_or_default();
        self.knows(&shell.ran);
        self.ages();
    }

    /// They have said yes to these texts, and are not asked about them a second time.
    fn knows(&mut self, texts: &[String]) {
        for text in self.files.values_mut().filter(|text| texts.contains(text)) {
            *text = OUTPUT.into();
        }
        self.clones.retain(|(_, text)| !texts.contains(text));
        self.inside = self.inside.take().filter(|text| !texts.contains(text));
    }

    /// Only what can matter to another line.
    fn ages(&mut self) {
        self.files.retain(|_, text| *text != OUTPUT.to_string());
        self.names
            .retain(|_, values| !values.iter().all(|value| is_unknown(value)));
        let files = self.files.iter().map(|(name, text)| name.len() + text.len());
        let names = self
            .names
            .iter()
            .map(|(name, values)| name.len() + values.concat().len());
        // The last sign of all stands for a text that nobody can read, wherever it is from.
        let has_signs = place(&from_place(self.places.len()).to_string()).is_some();
        if !has_signs
            || files.chain(names).sum::<usize>() > MOST_LETTERS
            || self.functions.len() + self.pipes.len() + self.clones.len() > 100
        {
            *self = Left::default();
        }
    }
}

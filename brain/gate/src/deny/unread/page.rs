//! A text that is being read, and what stands in the place of what was hidden in it.

use std::ops::Range;
use std::sync::Arc;

use super::marks::shown;

pub(super) struct Page {
    pub text: Arc<[char]>,
    edits: Vec<(Range<usize>, String)>,
}

impl Page {
    pub(super) fn new(text: Arc<[char]>) -> Page {
        Page { text, edits: vec![] }
    }

    pub(super) fn whole(&self) -> Range<usize> {
        0..self.text.len()
    }

    pub(super) fn is_edited(&self) -> bool {
        !self.edits.is_empty()
    }

    /// Whether it stands in that part as it is.
    pub(super) fn has(&self, part: Range<usize>, text: &str) -> bool {
        let part = self.text.get(part).unwrap_or_default();
        part.iter().collect::<String>().contains(text)
    }

    /// Puts this in the place of that part. What runs more than once can be another text each time.
    pub(super) fn edit(&mut self, at: Range<usize>, text: &str) {
        let text = shown(text.trim_end());
        match self.edits.iter_mut().find(|(there, _)| *there == at) {
            Some((_, before)) if *before != text => *before = format!("{before}; {text}"),
            Some(_) => {}
            None => self.edits.push((at, text)),
        }
    }

    /// This part of the text, with what was hidden in the place of what hid it. Where one of those has another one in it, the
    /// larger one counts.
    pub(super) fn part(&self, part: Range<usize>) -> String {
        let mut edits: Vec<_> = self.edits.iter().collect();
        edits.sort_by_key(|(there, _)| (there.start, usize::MAX - there.end));
        let text = |from: usize, to: usize| shown(&self.text[from.min(to)..to].iter().collect::<String>());
        let (mut out, mut at) = (String::new(), part.start);
        for (there, edit) in edits {
            if there.start >= at && there.start < part.end {
                out.push_str(&text(at, there.start));
                out.push_str(edit);
                at = there.end;
            }
        }
        out.push_str(&text(at, part.end));
        let is_between = |c: char| c.is_whitespace() || matches!(c, ';' | '&' | '|');
        out.trim_matches(is_between).into()
    }
}

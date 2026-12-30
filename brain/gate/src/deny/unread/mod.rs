//! Commands that nobody can read where they stand: in codes, put together from pieces, or from somewhere else.
//!
//! No program runs to find that out. The text is taken apart as a shell does it, and what a shell would get from `echo`, `printf`,
//! `base64 -d` and the like is put together here. What a file holds or a program of this computer says is not hidden: it is like
//! running that file, which whoever wants to can read.

mod code;
mod codes;
mod decode;
mod disk;
mod far;
mod interpreters;
mod left;
mod marks;
mod page;
mod programs;
mod quotes;
mod run;
mod says;
mod shell;
mod starts;
mod words;

pub(crate) use left::Left;
pub(crate) use run::How;

use marks::unmarked;
use run::Shell;
use shell::Reading;

/// A command in a text that nobody can read there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unread {
    pub how: How,
    /// The text with what comes out where it was hidden. What cannot be known stands as it was typed.
    pub line: String,
    /// The same of those commands alone.
    pub part: String,
}

/// What a shell makes of a text.
#[derive(Debug, Default)]
pub(crate) struct Played {
    pub unread: Option<Unread>,
    /// The commands that stand in the text only once a shell has put them together.
    pub comes_out: Vec<String>,
}

impl Played {
    fn adds(&mut self, unread: Option<Unread>, shell: Shell) {
        self.unread = self.unread.take().or(unread);
        self.comes_out.extend(shell.comes_out);
    }
}

/// `left`: by the lines before, where a terminal gets it. `None`: it stands in a file, and whoever starts that gives it words.
pub(crate) fn played(text: &str, left: Option<&Left>) -> Played {
    let text: String = text.chars().map(unmarked).collect();
    let mut played = Played::default();
    // zsh runs what stands behind a `#`.
    for no_comments in [false, true] {
        if no_comments && !text.contains('#') {
            continue;
        }
        let new = || Shell::new(Reading { no_comments }, left.cloned());
        let mut shell = new();
        let (unread, open) = shell.line(&text);
        played.adds(unread, shell);
        // The quote may have been open before this text, and is closed in it.
        if let Some(quote) = open {
            let mut shell = new();
            let (unread, _) = shell.line(&format!("{quote}{text}"));
            played.adds(unread, shell);
        }
    }
    if code::is_code(&text) {
        let mut shell = Shell::new(Reading::default(), left.cloned());
        let unread = shell.line_of_code(&text);
        played.adds(unread, shell);
    }
    played
}

#[cfg(test)]
mod tests;

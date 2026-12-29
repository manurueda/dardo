//! What the gate says of a command that nobody can read where it stands: that it waits for a yes, and what the question shows.

use std::borrow::Cow;

use dardo_language::Texts;
use dardo_text::text::len;

use crate::deny::{How, Left, played, spelled_out, spells_command};
use crate::question::SCRIPT_CHARS;
use crate::rules::{CODES, TOO_MUCH};
use crate::verdict::Verdict;

/// For the model.
const UNREAD: &str = "runs a command that nobody can read before it runs";

pub(crate) struct Hidden {
    how: How,
    /// What comes out in the place of what hid it: the whole line, or where that is too long the command alone. `None`: the
    /// question has no room for that either.
    pub reads: Option<String>,
}

impl Hidden {
    /// `left`: by the lines before, where a terminal gets it. `None`: it goes into a file, and the names in there get their
    /// values from whoever runs that.
    pub(crate) fn found(text: &str, left: Option<&Left>) -> Option<Hidden> {
        // Those are read where they stand.
        let text = match spells_command(text) {
            true => Cow::Owned(spelled_out(text)),
            false => Cow::Borrowed(text),
        };
        let unread = played(&text, left).unread?;
        Some(Hidden {
            how: unread.how,
            reads: [unread.line, unread.part]
                .into_iter()
                .find(|text| len(text) <= SCRIPT_CHARS),
        })
    }

    /// Whatever they chose. What the question cannot show they cannot say yes to.
    pub(crate) fn verdict(&self) -> Verdict {
        let why = if self.is_read() { CODES } else { UNREAD };
        match self.reads {
            Some(_) => Verdict::confirm(why).needing_yes(),
            None => Verdict::deny(format!("{why}, and {TOO_MUCH}")),
        }
    }

    /// Before the question.
    pub(crate) fn before(&self, texts: &Texts) -> String {
        match &self.how {
            How::Codes => texts.asks.was_hidden.into(),
            How::Pieces => texts.asks.in_pieces.into(),
            How::From(place) => texts.asks.comes_from(&texts.writing.quoted(place)),
            How::Unseen => texts.asks.nobody_sees.into(),
        }
    }

    /// The question has all that it hid.
    fn is_read(&self) -> bool {
        matches!(self.how, How::Codes | How::Pieces)
    }
}

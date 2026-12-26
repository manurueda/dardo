//! What may begin while the user still talks: only what the gate lets go without
//! a question, what can be taken back, and what this file knows to be harmless.
//! Whatever nobody knows waits until they have finished.

use std::sync::Arc;

use dardo_lines::links::is_link;
use dardo_lines::paths::is_path;
use dardo_lines::{Command, Deed, Element, Verb};

use crate::keys::Held;

pub mod address;
mod said;

pub use said::of_words;

/// How a line is taken back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Way {
    /// It changes nothing.
    Looks,
    /// What was in front comes there again: an app, a window, a tab, a page.
    GoesTo,
    /// What it opened closes.
    Opens,
    /// The field holds what it held.
    Writes,
    /// The sound, the brightness or the music is as it was.
    Plays,
    /// The same press again.
    Turns,
    /// The place where they were in it.
    Scrolls,
    /// The clipboard has what it had.
    Copies,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Early {
    /// It may, and is taken back like this.
    Yes(Way),
    Waits(Why),
}

/// Why something waits until they have finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Why {
    Sends,
    Pays,
    Deletes,
    Calls,
    Publishes,
    SignsIn,
    Overwrites,
    Closes,
    Changes,
    Unknown,
}

impl Why {
    pub const ALL: &[Why] = &[
        Why::Sends,
        Why::Pays,
        Why::Deletes,
        Why::Calls,
        Why::Publishes,
        Why::SignsIn,
        Why::Overwrites,
        Why::Closes,
        Why::Changes,
        Why::Unknown,
    ];

    /// For whoever counts them, and behind the reason of a line that waits.
    pub const fn as_str(self) -> &'static str {
        match self {
            Why::Sends => "sends",
            Why::Pays => "pays",
            Why::Deletes => "deletes",
            Why::Calls => "calls",
            Why::Publishes => "publishes",
            Why::SignsIn => "signs_in",
            Why::Overwrites => "overwrites",
            Why::Closes => "closes",
            Why::Changes => "changes",
            Why::Unknown => "unknown",
        }
    }

    pub fn of(code: &str) -> Option<Why> {
        Why::ALL.iter().copied().find(|why| why.as_str() == code)
    }
}

/// What a line meets at the moment when it would go out. What nobody knows is
/// left out, and then it waits.
#[derive(Debug, Clone, Copy)]
pub struct Seen<'a> {
    /// What it lands on: what it names, what is under the pointer, what has the
    /// keys. All of them have to agree.
    pub on: &'a [Arc<Element>],
    /// The one in front, by its name.
    pub app: Option<&'a str>,
    /// The keys and buttons that are down.
    pub held: &'a Held,
    /// What went out for the same order before this one, and before its end.
    pub before: &'a [Ran],
}

/// A line that ran before they had finished.
#[derive(Debug, Clone)]
pub struct Ran {
    pub cmd: Command,
    pub on: Vec<Arc<Element>>,
}

/// Whether a text may be seen growing in a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grows {
    Here,
    /// Half of it could do harm there. Why, in a few words.
    OutOfSight(&'static str),
}

/// Whether this line may go out now. This one counts.
pub fn of_line(cmd: &Command, seen: &Seen) -> Early {
    // The few that nobody argues about. The rule for the rest is on its way.
    let into_a_text = !seen.on.is_empty() && seen.on.iter().all(|on| on.role == "AXTextArea");
    let is_empty = seen.on.iter().all(|on| on.value.trim().is_empty());
    match &cmd.verb {
        Verb::Say(_) | Verb::Wait(_) => Early::Yes(Way::Looks),
        Verb::Tab(_) => Early::Yes(Way::GoesTo),
        Verb::Open { name, .. } if !is_link(name) && !is_path(name) => Early::Yes(Way::Opens),
        Verb::Use(_, Deed::Press | Deed::Focus) if into_a_text => Early::Yes(Way::GoesTo),
        Verb::Type(_) | Verb::Use(_, Deed::Type(_)) if into_a_text && is_empty => Early::Yes(Way::Writes),
        Verb::Press(keys) if keys.contains(&"return") => Early::Waits(Why::Sends),
        _ => Early::Waits(Why::Unknown),
    }
}

pub fn may_grow(_field: &Element) -> Grows {
    Grows::OutOfSight("nobody knows what happens there")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_is_known_by_its_code() {
        for why in Why::ALL {
            assert_eq!(Why::of(why.as_str()), Some(*why));
        }
        assert_eq!(Why::of("sends: a letter"), None);
    }
}

//! What may begin while the user still talks: only what the gate lets go without
//! a question, what can be taken back, and what this file knows to be harmless.
//! Whatever nobody knows waits until they have finished. Until the rules are
//! here nobody knows anything.

use std::sync::Arc;

use dardo_lines::{Command, Element};
pub use dardo_undo::Way;
use serde_json::Value;

use crate::keys::Held;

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
    /// For whoever counts them.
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
    /// The address of the page in front.
    pub page: Option<&'a str>,
    /// The keys and buttons that are down.
    pub held: &'a Held,
    /// What went out for the same order before this one, and before its end.
    pub before: &'a [Ran],
    /// What is in the window in front.
    pub listed: &'a [Arc<Element>],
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

/// Whether a hand may try that `step` of what they `said`. Each line of it is
/// asked about again.
pub fn of_words(_said: &str, _step: &str) -> Early {
    Early::Waits(Why::Unknown)
}

/// Whether this line may go out now. This one counts.
pub fn of_line(_cmd: &Command, _seen: &Seen) -> Early {
    Early::Waits(Why::Unknown)
}

/// Whether a scout may use that tool.
pub fn of_tool(_name: &str, _input: &Value) -> Early {
    Early::Waits(Why::Unknown)
}

pub fn may_grow(_field: &Element, _app: &str, _listed: &[Arc<Element>]) -> Grows {
    Grows::OutOfSight("nobody knows what happens there")
}

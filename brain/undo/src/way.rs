//! Which lines can be taken back, and how. What nobody can promise here never
//! begins before the user has finished.

use std::sync::Arc;

use dardo_lines::{Command, Element};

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

/// How that line is taken back. `on`: what it lands on, one or several that may
/// take it, and all of them have to agree. `None`: nobody can promise it.
pub fn way(_cmd: &Command, _on: &[Arc<Element>]) -> Option<Way> {
    None
}

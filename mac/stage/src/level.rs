//! The levels of the windows over the screen.

use dardo_system::OVERLAY;

/// The level of the companion, which is over the menu bar and full-screen apps:
/// `NSScreenSaverWindowLevel`.
pub const COMPANION: i64 = OVERLAY + Level::Companion as i64;
/// The level of the list, below it and the answer.
pub const LIST: i64 = OVERLAY + Level::List as i64;

/// Which lies over which, from the bottom to the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    Drawings,
    /// What the agent goes through.
    List,
    Answer,
    Companion,
    /// What takes the user's clicks.
    Catcher,
}

//! How the key to talk goes: all that one can read in the drawing of it.

use dardo_stage::keys::Cap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lesson {
    /// Shift, Control, Option and Command, as they are on the keyboard.
    pub caps: [Cap; 4],
    /// The two keys after Shift.
    pub letters: [String; 2],
    /// What somebody says while they hold it.
    pub says: String,
    /// The small window that comes of that: its title, and the lines in it.
    pub opens: [String; 3],
    /// What one does, one after the other.
    pub steps: [String; 3],
}

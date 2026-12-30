//! Hears the user's mouse and keyboard, whatever app they are for, and
//! never touches what it hears.

#[cfg(target_os = "macos")]
mod this_mac;

use crate::twice::Twice;
#[cfg(target_os = "macos")]
pub use this_mac::Tap;

/// What the session hears of it. The hands have stopped by then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Takeover {
    /// The Esc key, each time: whatever is said or shown goes.
    Escape,
    Interrupt,
    /// The same, and they did nothing but move the pointer.
    Moves,
    StopAll,
    /// Control, for the second time in a row. This alone stops nothing.
    Control(Twice),
    /// The modifiers alone that they talk with. These stop nothing either.
    Modifiers(Twice),
    /// Control, down once and for a moment. [`Twice::Lost`]: they said nothing with it. This stops
    /// nothing either.
    Held(Twice),
}

//! What Dardo hears and says: the microphone, and who else uses one, the voice
//! of the agent, Apple's speech recognition. And the small services of a Mac
//! around them: permissions, opening at login.
//!
//! Each system has a file of its own beside the part that is plain Rust: `this_mac.rs`,
//! `this_windows.rs` and `this_linux.rs`. It is compiled there alone, and all else is
//! tested on every system. [`Microphone::open`] and [`Others::watch`] are there on all
//! three.
#![cfg_attr(not(target_os = "macos"), allow(dead_code, reason = "only a Mac calls most of it"))]

mod chunks;
mod ear;
mod headphones;
mod inputs;
mod link;
pub mod login_item;
mod microphone;
#[cfg(any(not(target_os = "macos"), test))]
mod middle;
mod mouth;
mod others;
mod permission;
mod player;
mod resample;
mod ring;
mod voices;
mod watch;
mod whom;

#[cfg(target_os = "macos")]
mod core_audio;
#[cfg(target_os = "macos")]
mod lid;
#[cfg(target_os = "macos")]
mod loudspeaker;
#[cfg(target_os = "macos")]
mod reader;
#[cfg(target_os = "macos")]
mod recognizer;
#[cfg(target_os = "macos")]
mod speaker;

pub use chunks::Samples;
pub use inputs::Input;
pub use microphone::{Heard, Lost, Microphone};
pub use mouth::Mouth;
pub use permission::{Access, Permission};
pub use voices::{Kind, Reading, Voice, choose, missing, speaking};
pub use watch::{Alarm, Watch};
pub use whom::Whom;

#[cfg(target_os = "macos")]
pub use headphones::Headphones;
#[cfg(target_os = "macos")]
pub use inputs::inputs;
pub use others::Others;
#[cfg(target_os = "macos")]
pub use player::Player;
#[cfg(target_os = "macos")]
pub use reader::{Reader, fetch, voices};
#[cfg(target_os = "macos")]
pub use recognizer::transcribe;

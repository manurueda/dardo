//! What Dardo shows over the screen: the companion with its pill and its
//! bubble, and what the agent draws. [`Stage`] knows what there is to show,
//! on the engine's thread; [`Overlay`] paints it, on the main one.
//!
//! What calls macOS is compiled there alone. All else is plain Rust, and tested
//! on a Linux, too.
#![cfg(unix)]
#![cfg_attr(not(target_os = "macos"), allow(dead_code, reason = "only a Mac calls some of it"))]

mod announcer;
mod answer;
mod board;
pub mod brand;
mod breaking;
mod bubble;
mod choices;
mod colour;
mod copied;
mod curve;
pub mod dart;
mod drawing;
mod fitting;
mod flight;
mod flow;
mod following;
mod geometry;
pub mod keys;
mod landing;
mod layout;
pub mod lettering;
mod level;
mod life;
mod list;
mod mood;
mod motion;
mod notice;
mod pace;
mod payment;
mod placing;
mod plan;
mod press;
mod progress;
mod question;
mod scene;
mod shape;
mod signs;
mod small;
mod stage;
mod standing;
mod stay;
mod stress;
mod taken;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod their_list;
mod theme;
mod to_try;
mod touch;
mod underline;
mod wait;

#[cfg(target_os = "macos")]
mod blur;
#[cfg(target_os = "macos")]
pub mod logo;
#[cfg(target_os = "macos")]
mod overlay;
#[cfg(target_os = "macos")]
mod paint;
#[cfg(target_os = "macos")]
mod reading;
#[cfg(target_os = "macos")]
pub mod shapes;
#[cfg(target_os = "macos")]
mod sheet;
#[cfg(all(target_os = "macos", any(test, feature = "testing")))]
mod shot;

pub use answer::plain;
pub use choices::{Choices, Speed, TextSize};
pub use following::{Seen, Watch};
pub use landing::Landing;
pub use level::{COMPANION, LIST};
pub use list::Talk;
pub use notice::Stops;
pub use payment::PayWords;
pub use question::Asks;
pub use scene::Scene;
pub use stage::Stage;
pub use to_try::{FirstSteps, WhatsNew};
pub use touch::{Touch, Waits};

#[cfg(target_os = "macos")]
pub use blur::Blur;
#[cfg(target_os = "macos")]
pub use overlay::{Overlay, track};
#[cfg(target_os = "macos")]
pub use paint::{Setting, Text, letters_as_they_are, mirrored, spoken, upright};
#[cfg(target_os = "macos")]
pub use reading::Scroll;

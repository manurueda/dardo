//! What Dardo shows over the screen: the companion with its pill and its
//! bubble, and what the agent draws. [`Stage`] knows what there is to show,
//! on the engine's thread; [`Overlay`] paints it, on the main one.
//!
//! What draws is compiled on a Mac alone. All else is plain Rust, and tested on a
//! Linux, too.
#![cfg(unix)]
#![cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, reason = "only what draws uses most of it")
)]

mod again;
#[cfg(target_os = "macos")]
mod announcer;
mod answer;
#[cfg(target_os = "macos")]
mod blur;
mod board;
pub mod brand;
mod breaking;
mod bubble;
mod choices;
mod colour;
mod consent;
mod copied;
mod crossing;
mod curve;
#[cfg(target_os = "macos")]
pub mod dart;
mod drawing;
mod failure;
mod far;
mod fitting;
mod flight;
mod flow;
mod following;
mod foot;
mod geometry;
pub mod keys;
mod landing;
mod layout;
#[cfg(target_os = "macos")]
pub mod lettering;
mod level;
mod life;
mod list;
#[cfg(target_os = "macos")]
pub mod logo;
mod mood;
mod motion;
mod notice;
mod offer;
#[cfg(target_os = "macos")]
mod overlay;
mod pace;
#[cfg(target_os = "macos")]
mod paint;
mod payment;
mod placing;
mod plan;
#[cfg(target_os = "macos")]
mod press;
mod progress;
mod question;
#[cfg(target_os = "macos")]
mod reading;
mod scene;
mod shape;
#[cfg(target_os = "macos")]
pub mod shapes;
#[cfg(target_os = "macos")]
mod sheet;
mod signs;
mod small;
mod stage;
mod standing;
mod stay;
#[cfg(target_os = "macos")]
mod still;
mod stress;
mod strip;
mod taken;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod their_list;
mod theme;
mod to_try;
mod touch;
mod underline;
mod unfolding;
mod wait;

pub use answer::plain;
#[cfg(target_os = "macos")]
pub use blur::Blur;
pub use choices::{Choices, Speed, TextSize};
pub use failure::{Icon, Way};
pub use following::{Seen, Watch};
pub use landing::Landing;
pub use level::{COMPANION, LIST};
pub use list::Talk;
pub use notice::Stops;
#[cfg(target_os = "macos")]
pub use overlay::{Overlay, track};
#[cfg(target_os = "macos")]
pub use paint::{Setting, Text, letters_as_they_are, mirrored, shows_all, shows_message, spoken, upright};
pub use payment::PayWords;
pub use question::Asks;
#[cfg(target_os = "macos")]
pub use reading::Scroll;
pub use scene::Scene;
pub use stage::{Asked, Stage};
#[cfg(target_os = "macos")]
pub use still::{Act, Shown, Still};
pub use to_try::{FirstSteps, WhatsNew};
pub use touch::{Touch, Waits};

/// Only a Mac measures a question with the letters of its card. What nobody can tell is no.
#[cfg(not(target_os = "macos"))]
pub fn shows_all(_about: &str) -> bool {
    false
}

/// The same of a message on a card of its own.
#[cfg(not(target_os = "macos"))]
pub fn shows_message(_message: &dardo_protocol::ToSend) -> bool {
    false
}

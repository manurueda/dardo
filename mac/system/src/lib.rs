//! What every part of the Mac app knows of the Mac: places on its screens,
//! apps, windows and what accessibility says of them. [`Desk`] is what the
//! parts ask for; [`Mac`] is the one behind it, and tests have their own.
//!
//! What calls macOS is compiled there alone. All else is plain Rust, and tested
//! on a Linux, too.
#![cfg(unix)]

mod behind;
mod desk;
mod element;
mod own;
mod place;
mod process;
mod reopen;
mod runs;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod tidy;
mod under;

#[cfg(target_os = "macos")]
mod awake;
#[cfg(target_os = "macos")]
mod ax;
#[cfg(target_os = "macos")]
mod event;
#[cfg(target_os = "macos")]
mod icon;
#[cfg(target_os = "macos")]
mod internet;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
mod main_thread;
#[cfg(target_os = "macos")]
mod others;
#[cfg(target_os = "macos")]
mod ours;
#[cfg(target_os = "macos")]
mod programs;
#[cfg(target_os = "macos")]
mod visits;

pub use behind::AROUND_A_PAGE;
pub use desk::{App, Desk, MENU, MENU_BAR, MENU_BOX, OVERLAY, Window};
pub use element::{Answer, Attribute, Element, Facts, Handle, Unanswered};
pub use own::OwnWindows;
pub use place::{Display, Mapping, Point, Rect};
pub use process::Process;
pub use reopen::Reopen;
pub use runs::{Exits, Runs};
pub use tidy::tidy_after;

#[cfg(target_os = "macos")]
pub use awake::Awake;
#[cfg(target_os = "macos")]
pub use ax::{raw_at, raw_names};
#[cfg(target_os = "macos")]
pub use event::{EVENT_TAG, address};
#[cfg(target_os = "macos")]
pub use icon::icon_of;
#[cfg(target_os = "macos")]
pub use internet::Internet;
#[cfg(target_os = "macos")]
pub use mac::{Mac, browse, clicks, has_app, has_voice_over, is_locked, open_out_of_sight, root_of};
#[cfg(target_os = "macos")]
pub use main_thread::{ask_on_main, spawn_on_main};
#[cfg(target_os = "macos")]
pub use others::{Aside, show_to_others, step_aside};
#[cfg(target_os = "macos")]
pub use ours::{OVERLAY_ID, Ours, PRIVATE_ID};
#[cfg(target_os = "macos")]
pub use programs::Programs;

//! Dardo for Linux.
//!
//! What a session is comes from `dardo-console`, and the brain is part
//! of the program. This crate adds what only Linux has, on X11 (`x11`) and on
//! Wayland (the xdg-desktop-portal: [`portal`], `portal_dbus`, `pw`):
//!
//! - its screen. The whole of a display (the default): the root window, or a
//!   monitor the user shares in the dialog of the desktop, which PipeWire
//!   delivers ([`pixels`]). In Private mode the windows of one process (its
//!   number and the moment it was made): their own pixmaps on black, and only
//!   once the app has drawn into them ([`windows`]), or the one window the
//!   user picks in the dialog.
//! - its elements, with AT-SPI ([`atspi`]), and never what a password field
//!   holds. In Private mode all of them, only of the app's own connections to
//!   the bus, checked again for every name met on the way ([`ax`]). Of the whole
//!   screen the one that a click would press and the one that has the keys,
//!   without what is written in it ([`whole_screen`]).
//! - its hands ([`hands`]), which type nothing into the terminal that Dardo
//!   runs in. In Background mode the actions of AT-SPI, and nothing else:
//!   the pointer of the user never moves. In Drive mode XTest, or the
//!   RemoteDesktop portal ([`input`], [`keysyms`]).
//! - its apps and the pages of its settings, from their `.desktop` files, its
//!   folders, and on X11 the windows that are open ([`open`]).
//! - its user: Esc twice from the raw events of XInput2, or the shortcut the
//!   user confirms for the GlobalShortcuts portal ([`monitor`]). A mode that
//!   acts does not start without one of them.
//!
//! Whatever decides something is plain Rust and tested on any system. What
//! only calls Linux (`desktop` and what it uses) is compiled there.

pub mod atspi;
pub mod ax;
pub mod display;
pub mod hands;
pub mod input;
pub mod keysyms;
pub mod monitor;
pub mod open;
pub mod pixels;
pub mod portal;
pub mod proc;
pub mod target;
pub mod whole_screen;
pub mod windows;

#[cfg(target_os = "linux")]
pub mod atspi_dbus;
#[cfg(target_os = "linux")]
pub mod desktop;
#[cfg(target_os = "linux")]
pub mod portal_dbus;
#[cfg(all(target_os = "linux", feature = "pipewire"))]
pub mod pw;
#[cfg(target_os = "linux")]
pub mod x11;

use dardo_console::runner::System;
use dardo_protocol::brain::Platform;
#[cfg(target_os = "linux")]
use desktop::open;

pub const LINUX: System = System {
    name: concat!("dardo-linux/", env!("CARGO_PKG_VERSION")),
    platform: Platform::Linux,
    how_to_stop: "On Wayland no program sees your keys: use the shortcut instead that your desktop asks you to \
                  confirm.",
    open,
};

#[cfg(not(target_os = "linux"))]
fn open(_: &dardo_console::args::Args) -> Result<dardo_console::runner::Opened, String> {
    Err("this program sees and uses the screen of Linux only; with --fake it runs here too".into())
}

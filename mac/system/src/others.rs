//! Whether anybody else finds a window of Dardo in a picture of the screen: in a
//! screenshot, a recording or a screen that is shared.

use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWindow, NSWindowSharingType};

use crate::desk::{OVERLAY, is_over_the_screen};
use crate::main_thread::ask_on_main;
use crate::own::OwnWindows;

/// A frame takes the main thread much less. When it has no time at all, the picture
/// is taken as the screen is.
const SOON: Duration = Duration::from_millis(200);

/// As one of any app, or not at all. It says nothing of what the model sees: its
/// pictures have only those of Dardo's own windows that the eyes let in.
pub fn show_to_others(window: &NSWindow, on: bool) {
    let sharing = match on {
        true => NSWindowSharingType::ReadOnly,
        false => NSWindowSharingType::None,
    };
    if window.sharingType() != sharing {
        window.setSharingType(sharing);
    }
}

/// While it is there, a picture that somebody else takes of the screen has nothing
/// that Dardo shows over it: no companion, no box and no card. The user sees them all
/// the while, and what the agent drew stays, as in its own pictures.
#[must_use = "they are back once it is dropped"]
pub struct Aside(OwnWindows);

/// Returns once it is so. Not for the main thread, which does it.
pub fn step_aside(own: &OwnWindows) -> Aside {
    own.step_aside(true);
    let its = own.clone();
    ask_on_main(SOON, move |main| show_as_it_is(&its, main));
    Aside(own.clone())
}

impl Drop for Aside {
    fn drop(&mut self) {
        let own = self.0.clone();
        own.step_aside(false);
        // Nobody waits for that.
        ask_on_main(Duration::ZERO, move |main| show_as_it_is(&own, main));
    }
}

/// Everything over the screen. What comes up meanwhile is made as it has to be.
fn show_as_it_is(own: &OwnWindows, main: MainThreadMarker) {
    let (on, drawings) = (own.are_in_pictures(), own.drawings());
    for window in NSApplication::sharedApplication(main).windows() {
        let (layer, number) = (window.level() as i64, window.windowNumber());
        let is_drawn = layer == OVERLAY && u32::try_from(number).is_ok_and(|number| drawings.contains(&number));
        if is_over_the_screen(layer) && (on || !is_drawn) {
            show_to_others(&window, on);
        }
    }
}

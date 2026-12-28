//! How the app introduces itself: as the app for the Mac does, with the settings that everybody begins with. By that
//! the brain knows what it can ask of it, and what needs their yes. It is `greeting()` in `plan.rs` of `mac/app`.

use dardo_protocol::brain::{Capture, Platform, SessionCreate};
use dardo_protocol::{CAPABILITIES, Mode};

/// What the app for the Mac can do, too, and this one as well. Not here is `ax.kept`: nothing on this Mac goes away
/// while they are asked to pay for it. Nor `ax.looks` and `repeats`, which are for what Dardo does later by itself.
const CAN: [&str; 12] = [
    "ax.at",
    "ax.focus",
    "ax.app",
    "ax.menus",
    "cancel",
    "countdown",
    "orders",
    "payments",
    "tokens",
    "undo",
    "draw",
    "draw.visible",
];

pub fn greeting() -> SessionCreate {
    let can = CAPABILITIES.into_iter().chain(CAN);
    SessionCreate {
        client: Some("Dardo.app".into()),
        modes: vec![Mode::DryRun, Mode::Background, Mode::Drive],
        mode: Mode::Drive,
        target_app: None,
        capabilities: Some(can.map(String::from).collect()),
        drive_consent: Some(true),
        capture: Some(Capture::Screen),
        confirmations: Some(false),
        platform: Some(Platform::Macos),
        app_notes: None,
        ultra_fast: Some(false),
        sends: Some(true),
        pays: Some(false),
        signs_in: Some(false),
        limits: Some(false),
    }
}

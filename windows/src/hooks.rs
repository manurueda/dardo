//! Low-level keyboard and mouse hook data to the console's user events, pure.
//! The real monitor (`win::monitor`) installs WH_KEYBOARD_LL and WH_MOUSE_LL
//! on a thread of its own, never swallows an event (always CallNextHookEx),
//! and feeds these to the session: Esc twice stops everything, other user
//! input while the agent works takes over. Control is told by itself: twice
//! in a row it is a key for the voice.
//!
//! The agent's own SendInput records carry `EVENT_TAG` in dwExtraInfo, so the
//! arbiter ignores them. Input injected by any other program has another tag
//! and counts as the user's, which is the safe side. Background mode posts
//! window messages that never pass through these hooks.

use dardo_console::safety::{EVENT_TAG, UserEvent, UserEventKind};

pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_SYSKEYUP: u32 = 0x0105;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MBUTTONDOWN: u32 = 0x0207;
pub const WM_MBUTTONUP: u32 = 0x0208;
pub const WM_MOUSEWHEEL: u32 = 0x020A;
pub const WM_XBUTTONDOWN: u32 = 0x020B;
pub const WM_XBUTTONUP: u32 = 0x020C;
pub const WM_MOUSEHWHEEL: u32 = 0x020E;
pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_LCONTROL: u32 = 0xA2;
pub const VK_RCONTROL: u32 = 0xA3;

/// In the scan code of the left Control that Windows adds to AltGr, on a
/// Spanish or a German keyboard for example: 0x21D, where the key itself has
/// 0x1D. In `kbd.h`, Microsoft calls that bit of a key message FAKE_KEYSTROKE.
/// QEMU tells it by the same one.
const ADDED_TO_ALTGR: u32 = 0x200;

/// What a GetMessageW return value means for a message loop: a message to
/// dispatch (non-zero), WM_QUIT (0), or an error (-1). Treating -1 as a
/// message, as `BOOL::as_bool` does, spins the loop forever.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pumped {
    Message,
    Quit,
    Failed,
}

pub fn pumped(get_message: i32) -> Pumped {
    match get_message {
        0 => Pumped::Quit,
        -1 => Pumped::Failed,
        _ => Pumped::Message,
    }
}

/// Input that stops a typed line in drive mode: a key or button press or a
/// scroll by the user, not the agent's own tagged input. Releases and plain
/// pointer moves do not count. Nor does Control alone, which may be for the
/// voice: with another key it is that key that counts. While it is held the line
/// waits, by `modifier_guard` of the keys: what is typed then would be a shortcut.
pub fn counts_as_user_input(e: &UserEvent) -> bool {
    e.tag != EVENT_TAG
        && matches!(
            e.kind,
            UserEventKind::KeyDown { .. } | UserEventKind::MouseDown | UserEventKind::Scroll
        )
}

/// KBDLLHOOKSTRUCT fields to an event. `scan` is scanCode, and `extra` is
/// dwExtraInfo. A key that is held goes down again and again.
pub fn keyboard(wparam: u32, vk: u32, scan: u32, extra: usize, t: f64) -> Option<UserEvent> {
    let down = match wparam {
        WM_KEYDOWN | WM_SYSKEYDOWN => true,
        WM_KEYUP | WM_SYSKEYUP => false,
        _ => return None,
    };
    let kind = match vk {
        // Nobody pressed this one. The right Alt that comes with it is told.
        VK_LCONTROL if scan & ADDED_TO_ALTGR != 0 => return None,
        VK_LCONTROL | VK_RCONTROL => UserEventKind::Control { down },
        _ if down => UserEventKind::KeyDown {
            escape: vk == VK_ESCAPE,
        },
        _ => UserEventKind::KeyUp,
    };
    Some(UserEvent {
        kind,
        tag: extra as i64,
        t,
    })
}

/// In seconds. Windows notes a key as down once the hooks of all programs have
/// seen it, and waits no longer than this for one of them.
const NOTED_WITHIN: f64 = 1.0;

/// When the user last pressed Control, for as long as they hold it. Where it goes up
/// while Windows asks something on a desktop of its own, or in the window of an
/// administrator, no hook sees that: whoever held it to say one thing would be heard
/// without an end.
#[derive(Debug, Default)]
pub struct ControlDown(Option<f64>);

impl ControlDown {
    /// That it went up, when none of the `events` tells it. `is_down`: for Windows, now.
    pub fn went_up(&mut self, events: &[UserEvent], now: f64, is_down: impl FnOnce() -> bool) -> Option<UserEvent> {
        for event in events.iter().filter(|event| event.tag != EVENT_TAG) {
            if let UserEventKind::Control { down } = event.kind {
                self.0 = down.then_some(event.t);
            }
        }
        if now < self.0? + NOTED_WITHIN || is_down() {
            return None;
        }
        self.0 = None;
        Some(UserEvent {
            kind: UserEventKind::Control { down: false },
            tag: 0,
            t: now,
        })
    }
}

/// MSLLHOOKSTRUCT fields to an event. `extra` is dwExtraInfo.
pub fn mouse(wparam: u32, extra: usize, t: f64) -> Option<UserEvent> {
    let kind = match wparam {
        WM_MOUSEMOVE => UserEventKind::MouseMove,
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN => UserEventKind::MouseDown,
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => UserEventKind::MouseUp,
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => UserEventKind::Scroll,
        _ => return None,
    };
    Some(UserEvent {
        kind,
        tag: extra as i64,
        t,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::EXTRA_INFO;
    use dardo_console::safety::{Decision, InputArbiter};

    #[test]
    fn user_escape_twice_stops_and_agent_input_is_ignored() {
        let mut a = InputArbiter::default();
        let esc = |t| keyboard(WM_KEYDOWN, VK_ESCAPE, 0x01, 0, t).unwrap();
        assert_eq!(a.observe(esc(0.0), true), Decision::Interrupt);
        assert_eq!(a.observe(esc(0.4), true), Decision::StopAll);
        // The agent's own Esc (tagged) never counts toward Esc twice.
        let mut a = InputArbiter::default();
        let ours = |t| keyboard(WM_KEYDOWN, VK_ESCAPE, 0x01, EXTRA_INFO, t).unwrap();
        assert_eq!(a.observe(ours(0.0), true), Decision::Ignore);
        assert_eq!(a.observe(ours(0.1), true), Decision::Ignore);
    }

    #[test]
    fn a_failed_message_loop_stops_instead_of_spinning() {
        assert_eq!(pumped(1), Pumped::Message);
        assert_eq!(pumped(0), Pumped::Quit);
        assert_eq!(pumped(-1), Pumped::Failed, "-1 is an error, not a message");
    }

    #[test]
    fn user_clicks_take_over_and_unknown_messages_are_skipped() {
        let mut a = InputArbiter::default();
        assert_eq!(
            a.observe(mouse(WM_LBUTTONDOWN, 0, 1.0).unwrap(), true),
            Decision::Interrupt
        );
        assert_eq!(
            a.observe(mouse(WM_LBUTTONDOWN, EXTRA_INFO, 1.1).unwrap(), true),
            Decision::Ignore
        );
        assert_eq!(
            keyboard(WM_SYSKEYDOWN, 0x12, 0x38, 0, 0.0).unwrap().kind,
            UserEventKind::KeyDown { escape: false }
        );
        assert_eq!(mouse(WM_MOUSEHWHEEL, 0, 0.0).unwrap().kind, UserEventKind::Scroll);
        assert!(mouse(0x0999, 0, 0.0).is_none());
        assert!(keyboard(0x0999, VK_ESCAPE, 0x01, 0, 0.0).is_none());
    }

    #[test]
    fn only_the_users_presses_and_scrolls_stop_a_typed_line() {
        let user = |e: Option<UserEvent>| counts_as_user_input(&e.unwrap());
        assert!(user(keyboard(WM_KEYDOWN, VK_ESCAPE, 0x01, 0, 0.0)));
        assert!(user(keyboard(WM_SYSKEYDOWN, 0x12, 0x38, 0, 0.0)));
        assert!(user(mouse(WM_RBUTTONDOWN, 0, 0.0)));
        assert!(user(mouse(WM_MOUSEWHEEL, 0, 0.0)));
        // The agent's own typing is tagged and never stops itself.
        assert!(!user(keyboard(WM_KEYDOWN, 0x41, 0x1E, EXTRA_INFO, 0.0)));
        assert!(!user(mouse(WM_LBUTTONDOWN, EXTRA_INFO, 0.0)));
        // Releases and a bumped mouse do not count.
        assert!(!user(keyboard(WM_KEYUP, 0x10, 0x2A, 0, 0.0)));
        assert!(!user(mouse(WM_LBUTTONUP, 0, 0.0)));
        assert!(!user(mouse(WM_MOUSEMOVE, 0, 0.0)));
        // Nor does Control alone. What is copied with it does.
        assert!(!user(keyboard(WM_KEYDOWN, VK_LCONTROL, 0x1D, 0, 0.0)));
        assert!(user(keyboard(WM_KEYDOWN, 0x43, 0x2E, 0, 0.0)));
    }

    #[test]
    fn each_control_is_told_when_it_goes_down_and_up_and_whose_it_is() {
        for vk in [VK_LCONTROL, VK_RCONTROL] {
            // With Alt held, Windows calls it a key of the system.
            for (message, down) in [
                (WM_KEYDOWN, true),
                (WM_KEYDOWN, true),
                (WM_SYSKEYDOWN, true),
                (WM_KEYUP, false),
                (WM_SYSKEYUP, false),
            ] {
                let told = |extra| keyboard(message, vk, 0x1D, extra, 0.0).unwrap();
                assert_eq!((told(0).kind, told(0).tag), (UserEventKind::Control { down }, 0));
                assert_eq!(told(EXTRA_INFO).tag, EVENT_TAG, "the agent's own");
            }
        }
    }

    /// As a Spanish or a German keyboard gives it.
    #[test]
    fn altgr_is_a_key_and_no_control() {
        const VK_RMENU: u32 = 0xA5;
        let told = |message, vk, scan| keyboard(message, vk, scan, 0, 0.0).map(|event| event.kind);
        assert_eq!(told(WM_KEYDOWN, VK_LCONTROL, 0x21D), None);
        let key = UserEventKind::KeyDown { escape: false };
        assert_eq!(told(WM_KEYDOWN, VK_RMENU, 0x38), Some(key));
        assert_eq!(told(WM_KEYUP, VK_LCONTROL, 0x21D), None);
        assert_eq!(told(WM_KEYUP, VK_RMENU, 0x38), Some(UserEventKind::KeyUp));
    }

    #[test]
    fn a_control_that_goes_up_unseen_is_up_a_second_later() {
        let press = |extra, t| keyboard(WM_KEYDOWN, VK_LCONTROL, 0x1D, extra, t).unwrap();
        let up = |t| keyboard(WM_KEYUP, VK_LCONTROL, 0x1D, 0, t).unwrap();
        let mut control = ControlDown::default();
        let mut told = |events: &[UserEvent], now, is_down: bool| {
            let up = control.went_up(events, now, || is_down);
            up.map(|event| (event.kind, event.tag, event.t))
        };
        let is_up = |t| Some((UserEventKind::Control { down: false }, 0, t));
        assert_eq!(told(&[press(0, 1.0)], 1.0, false), None, "not noted yet");
        assert_eq!(told(&[], 1.9, false), None);
        assert_eq!(told(&[], 5.0, true), None, "they hold it");
        assert_eq!(told(&[], 5.1, false), is_up(5.1));
        assert_eq!(told(&[], 9.0, false), None, "that is told once");
        // A keyboard says again and again that it is down.
        assert_eq!(told(&[press(0, 10.0), press(0, 11.5)], 12.0, false), None);
        assert_eq!(told(&[], 12.5, false), is_up(12.5));
        assert_eq!(told(&[press(0, 20.0), up(20.1)], 30.0, false), None);
        assert_eq!(told(&[press(EXTRA_INFO, 40.0)], 50.0, false), None);
    }
}

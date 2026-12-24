//! When Drive mode may post at all: while the user holds no modifier, never in the
//! terminal that Dardo runs in and, with one app chosen, only on that app's window.

use dardo_console::plan::{Held, PlannedEvent};

use super::{Vk, is_media, virtual_key};

/// Left and right Shift, Ctrl, Alt and Windows keys: input must not start
/// while the user holds one, or plain input would become a different
/// shortcut. Side-specific codes, so a key the agent itself holds (left
/// Ctrl for `hold control`) is told apart from the other side.
pub const MODIFIER_VKS: [u16; 8] = [0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C];

const WIN_AND_ALT: [u16; 4] = [0x5B, 0x5C, 0xA4, 0xA5];

/// Drive mode never starts while the user holds Shift, Ctrl, Alt or Win:
/// plain agent input would combine with it into another shortcut.
/// `is_down` answers GetAsyncKeyState's high bit for a virtual key, which
/// also reports keys the agent injected; `agent_holds` are those
/// ([`held_vks`]) and are left out.
pub fn modifier_guard(is_down: &dyn Fn(u16) -> bool, agent_holds: &[u16]) -> Result<(), String> {
    if MODIFIER_VKS.iter().any(|vk| !agent_holds.contains(vk) && is_down(*vk)) {
        return Err("bad_command: release Shift, Ctrl, Alt and Win before Dardo types".into());
    }
    Ok(())
}

/// The virtual keys of the keys the agent holds.
pub fn held_vks(held: &Held) -> Vec<u16> {
    held.keys()
        .iter()
        .filter_map(|k| match virtual_key(k) {
            Ok(Vk::Code(vk)) => Some(vk),
            _ => None,
        })
        .collect()
}

/// What is typed in the terminal that Dardo runs in waits there, to be the next
/// thing that the user asks for, or their yes. It is in front when a task begins.
/// Shortcuts with Win or Alt are for Windows, and the way to another window, as
/// is a click there: what comes after that is looked at while it is typed. A click
/// in the terminal itself can begin to select text, and until that ends a classic
/// console lets nobody write in it: Dardo would stand still.
pub fn keep_out_of_our_terminal(
    events: &[PlannedEvent],
    held: &Held,
    mut in_front: bool,
    mut pointer: (f64, f64),
    is_ours: &dyn Fn(f64, f64) -> bool,
) -> Result<(), String> {
    let mut down = held_vks(held);
    for event in events {
        let vk = match event {
            PlannedEvent::MouseMove { x, y } => {
                pointer = (*x, *y);
                continue;
            }
            PlannedEvent::MouseDown { .. } if is_ours(pointer.0, pointer.1) => {
                return Err(
                    "off_target_window: that is the terminal that Dardo runs in, which takes no clicks of the \
                            agent. Open the app you mean instead"
                        .into(),
                );
            }
            PlannedEvent::MouseDown { .. } => {
                in_front = false;
                continue;
            }
            PlannedEvent::KeyUp { key } => {
                if let Ok(Vk::Code(vk)) = virtual_key(key) {
                    down.retain(|held| *held != vk);
                }
                continue;
            }
            PlannedEvent::Unicode { text } if text.is_empty() => continue,
            PlannedEvent::Unicode { .. } => None,
            PlannedEvent::KeyDown { key } => match virtual_key(key)? {
                Vk::Code(vk) => Some(vk),
                Vk::NeedsLayout(_) => None,
            },
            PlannedEvent::MouseUp { .. } | PlannedEvent::Scroll { .. } | PlannedEvent::Sleep { .. } => continue,
        };
        match vk {
            Some(vk) if MODIFIER_VKS.contains(&vk) => down.push(vk),
            _ if !in_front => {}
            Some(vk) if is_media(vk) || down.iter().any(|held| WIN_AND_ALT.contains(held)) => {}
            _ => {
                return Err(
                    "off_target_window: the window in front is the terminal that Dardo runs in, which takes no \
                            keys of the agent. Click the window you mean first, or open its app"
                        .into(),
                );
            }
        }
    }
    Ok(())
}

/// Private mode in drive: every point the pointer moves to, presses or
/// scrolls at must be on the bound app's own window (`on_target`, from
/// WindowFromPoint), and keys go out only while that app is in front
/// (`keys_on_target`). Checked for the whole batch before anything is sent.
/// Releasing (key up, button up) is always allowed. `cursor` is where the
/// pointer is now.
pub fn require_on_target(
    events: &[PlannedEvent],
    cursor: (f64, f64),
    on_target: &dyn Fn(f64, f64) -> bool,
    keys_on_target: bool,
) -> Result<(), String> {
    let mut at = cursor;
    for e in events {
        match e {
            PlannedEvent::MouseMove { x, y } => {
                at = (*x, *y);
                if !on_target(*x, *y) {
                    return Err("off_target_window".into());
                }
            }
            PlannedEvent::MouseDown { .. } | PlannedEvent::Scroll { .. } if !on_target(at.0, at.1) => {
                return Err("off_target_window".into());
            }
            PlannedEvent::KeyDown { .. } | PlannedEvent::Unicode { .. } if !keys_on_target => {
                return Err("off_target_window: the target app is not in front".into());
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use dardo_console::plan::Button;

    use super::*;

    #[test]
    fn modifier_guard_refuses_while_the_user_holds_one() {
        assert!(modifier_guard(&|_| false, &[]).is_ok());
        assert!(modifier_guard(&|vk| vk == 0xA2, &[]).is_err(), "left ctrl held");
        assert!(modifier_guard(&|vk| vk == 0xA3, &[]).is_err(), "right ctrl held");
        assert!(modifier_guard(&|vk| vk == 0x5C, &[]).is_err(), "right win held");
        assert!(
            modifier_guard(&|vk| vk == 0x41, &[]).is_ok(),
            "a letter is not a modifier"
        );
    }

    #[test]
    fn keys_the_agent_holds_are_left_out_of_the_guard() {
        // `hold control` went out: GetAsyncKeyState now reports left ctrl down.
        let mut held = Held::default();
        held.apply(&PlannedEvent::KeyDown { key: "control" });
        let agent = held_vks(&held);
        assert_eq!(agent, vec![0xA2]);
        let left_ctrl_down = |vk: u16| vk == 0xA2;
        assert!(
            modifier_guard(&left_ctrl_down, &agent).is_ok(),
            "the agent's own hold does not block it"
        );
        // The user holding the other ctrl, or shift, still blocks.
        assert!(modifier_guard(&|vk| vk == 0xA2 || vk == 0xA3, &agent).is_err());
        assert!(modifier_guard(&|vk| vk == 0xA2 || vk == 0xA0, &agent).is_err());
    }

    #[test]
    fn nothing_is_typed_in_the_terminal_that_asks_the_user() {
        let press = |keys: &[&'static str]| {
            let down = keys.iter().map(|key| PlannedEvent::KeyDown { key });
            let up = keys.iter().rev().map(|key| PlannedEvent::KeyUp { key });
            down.chain(up).collect::<Vec<_>>()
        };
        let text = |text: &str| PlannedEvent::Unicode { text: text.into() };
        let elsewhere = |_: f64, _: f64| false;
        let nothing = Held::default();
        let refused =
            |events: &[PlannedEvent]| keep_out_of_our_terminal(events, &nothing, true, (0.0, 0.0), &elsewhere).is_err();
        assert!(refused(&[text("y\n")]));
        for keys in [&["return"][..], &["y"], &["control", "v"], &["shift", "a"], &[";"]] {
            assert!(refused(&press(keys)), "{keys:?}");
        }
        // A key of Windows itself, and what comes after it.
        for keys in [
            &["cmd"][..],
            &["cmd", "r"],
            &["option", "tab"],
            &["volumeup"],
            &["control"],
        ] {
            assert!(!refused(&press(keys)), "{keys:?}");
        }
        assert!(
            refused(&[press(&["cmd"]), press(&["return"])].concat()),
            "it was let go of"
        );
        // A click may bring another window to the front.
        let click = [
            PlannedEvent::MouseMove { x: 1.0, y: 1.0 },
            PlannedEvent::MouseDown { button: Button::Left },
            PlannedEvent::MouseUp { button: Button::Left },
            text("hi"),
        ];
        assert!(!refused(&click));
        // `hold option`, and then `press tab`.
        let mut held = Held::default();
        held.apply(&PlannedEvent::KeyDown { key: "option" });
        assert!(keep_out_of_our_terminal(&press(&["tab"]), &held, true, (0.0, 0.0), &elsewhere).is_ok());
        // Somebody works in another window.
        assert!(keep_out_of_our_terminal(&[text("y\n")], &nothing, false, (0.0, 0.0), &elsewhere).is_ok());
    }

    #[test]
    fn no_click_lands_in_the_terminal_that_shows_what_dardo_says() {
        let is_ours = |x: f64, _: f64| x < 400.0;
        let at = |x| PlannedEvent::MouseMove { x, y: 1.0 };
        let down = PlannedEvent::MouseDown { button: Button::Left };
        let up = PlannedEvent::MouseUp { button: Button::Left };
        let refused = |events: &[PlannedEvent], pointer| {
            keep_out_of_our_terminal(events, &Held::default(), false, (pointer, 1.0), &is_ours).is_err()
        };
        assert!(refused(&[at(399.0), down.clone(), up.clone()], 900.0));
        assert!(
            refused(std::slice::from_ref(&down), 399.0),
            "where the pointer is already"
        );
        assert!(refused(
            &[at(500.0), down.clone(), up.clone(), at(1.0), down.clone()],
            900.0
        ));
        // To pass over it, to look further up in it and to let go there is fine.
        let scroll = PlannedEvent::Scroll { dx: 0, dy: 1 };
        assert!(!refused(&[at(500.0), down, at(1.0), up, scroll], 1.0));
    }

    #[test]
    fn private_mode_drive_stays_on_the_target() {
        let on = |x: f64, _y: f64| x < 500.0; // the target's window covers x < 500
        let click = |x| {
            [
                PlannedEvent::MouseMove { x, y: 10.0 },
                PlannedEvent::MouseDown { button: Button::Left },
                PlannedEvent::MouseUp { button: Button::Left },
            ]
        };
        assert!(require_on_target(&click(100.0), (900.0, 0.0), &on, true).is_ok());
        assert_eq!(
            require_on_target(&click(800.0), (100.0, 0.0), &on, true),
            Err("off_target_window".into())
        );
        // A press where the pointer already is: checked at the cursor.
        assert!(
            require_on_target(
                &[PlannedEvent::MouseDown { button: Button::Left }],
                (900.0, 0.0),
                &on,
                true
            )
            .is_err()
        );
        assert!(require_on_target(&[PlannedEvent::Scroll { dx: 0, dy: 1 }], (100.0, 0.0), &on, true).is_ok());
        // A drag that leaves the window is refused as a whole.
        let drag = [
            PlannedEvent::MouseMove { x: 100.0, y: 10.0 },
            PlannedEvent::MouseDown { button: Button::Left },
            PlannedEvent::MouseMove { x: 700.0, y: 10.0 },
            PlannedEvent::MouseUp { button: Button::Left },
        ];
        assert!(require_on_target(&drag, (0.0, 0.0), &on, true).is_err());
        // Keys only while the target is in front; letting go always works.
        let typing = [PlannedEvent::Unicode { text: "hi".into() }];
        assert!(require_on_target(&typing, (0.0, 0.0), &on, false).is_err());
        assert!(
            require_on_target(
                &[
                    PlannedEvent::KeyUp { key: "control" },
                    PlannedEvent::MouseUp { button: Button::Left }
                ],
                (900.0, 0.0),
                &on,
                false
            )
            .is_ok()
        );
    }
}

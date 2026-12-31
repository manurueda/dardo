//! Drive mode: SendInput, every record marked as the agent's own. When and what
//! is sent is decided in [`crate::keys::Hands`].

use std::thread;
use std::time::Duration;

use dardo_console::privacy::TargetBinding;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardLayout, HKL, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS,
    KEYBDINPUT, MAPVK_VK_TO_VSC, MOUSE_EVENT_FLAGS, MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VkKeyScanExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GUITHREADINFO, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo, GetSystemMetrics, GetWindowThreadProcessId,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, WM_CHAR, WM_GETTEXTLENGTH, WM_KEYDOWN, WM_KEYUP, WindowFromPoint,
};

use super::owned_by;
use crate::background::key_lparam;
use crate::keys::{Desktop, EXTRA_INFO, Field, Record, VK_RETURN, VirtualScreen};
use crate::win::{monitor, probe, terminal};

fn input(r: &Record) -> Option<INPUT> {
    Some(match *r {
        Record::Mouse { dx, dy, data, flags } => INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: data as u32,
                    dwFlags: MOUSE_EVENT_FLAGS(flags),
                    time: 0,
                    dwExtraInfo: EXTRA_INFO,
                },
            },
        },
        Record::Key { vk, scan, flags } => INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: scan,
                    dwFlags: KEYBD_EVENT_FLAGS(flags),
                    time: 0,
                    dwExtraInfo: EXTRA_INFO,
                },
            },
        },
        Record::Sleep { .. } => return None,
    })
}

/// The text of the Notepad of Windows 11. While that is busy, as when it has just been opened, it takes several keys
/// at once from Windows before it looks at the first, and Windows gives it the last letter for each of them: "sssssss"
/// for "Windows". Now and then it loses one.
const MIXES_UP_KEYS: &str = "RichEditD2DPT";
/// Nobody waits longer for an app that stands still.
const ANSWERS_WITHIN_MS: u32 = 2_000;
/// What is selected in a field.
const EM_GETSEL: u32 = 0x00B0;

fn field_that_mixes_up_keys() -> Option<HWND> {
    let mut gui = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a plain query. 0 is the thread of the window in front.
    unsafe { GetGUIThreadInfo(0, &mut gui) }.ok()?;
    (!gui.hwndFocus.is_invalid() && probe::class_name(gui.hwndFocus) == MIXES_UP_KEYS).then_some(gui.hwndFocus)
}

/// What a window answers. `None`: it is gone, or it hangs.
fn tell(window: HWND, message: u32, first: usize, second: isize) -> Option<usize> {
    let mut answer = 0;
    // SAFETY: two numbers for a window, and its answer into one of ours.
    let answers = unsafe {
        SendMessageTimeoutW(
            window,
            message,
            WPARAM(first),
            LPARAM(second),
            SMTO_ABORTIFHUNG,
            ANSWERS_WITHIN_MS,
            Some(&mut answer),
        )
    };
    (answers.0 != 0).then_some(answer)
}

/// The computer that this program runs on.
#[derive(Default)]
pub(super) struct Real;

impl Desktop for Real {
    fn is_down(&self, vk: u16) -> bool {
        // SAFETY: only reads the state of a key.
        let state = unsafe { GetAsyncKeyState(vk.into()) };
        // Its highest bit.
        state < 0
    }

    fn front(&self) -> isize {
        // SAFETY: a plain read.
        unsafe { GetForegroundWindow() }.0 as isize
    }

    fn is_our_terminal(&self, window: isize) -> bool {
        terminal::is_ours(probe::hwnd(window))
    }

    fn pointer(&self) -> (f64, f64) {
        let mut at = POINT::default();
        // SAFETY: a plain read into a point of ours.
        let _ = unsafe { GetCursorPos(&mut at) };
        (at.x.into(), at.y.into())
    }

    fn window_at(&self, x: f64, y: f64) -> isize {
        let point = POINT {
            x: x.floor() as i32,
            y: y.floor() as i32,
        };
        // SAFETY: a plain query.
        unsafe { WindowFromPoint(point) }.0 as isize
    }

    fn is_of(&self, window: isize, target: TargetBinding) -> bool {
        owned_by(probe::hwnd(window), target)
    }

    fn above_us(&self, window: isize) -> Option<String> {
        probe::above_us(probe::pid_of(probe::hwnd(window)))
    }

    fn screen(&self) -> VirtualScreen {
        let sides = [
            SM_XVIRTUALSCREEN,
            SM_YVIRTUALSCREEN,
            SM_CXVIRTUALSCREEN,
            SM_CYVIRTUALSCREEN,
        ];
        // SAFETY: plain reads.
        sides.map(|side| unsafe { GetSystemMetrics(side) })
    }

    fn layout(&self, window: isize) -> isize {
        // SAFETY: plain reads. A window that is gone has the thread 0, and with that
        // the layout of this one.
        unsafe { GetKeyboardLayout(GetWindowThreadProcessId(probe::hwnd(window), None)) }.0 as isize
    }

    fn key_for(&self, c: char, layout: isize) -> Option<i16> {
        let mut units = [0u16; 2];
        // SAFETY: only looks it up in a layout that Windows gave.
        (c.encode_utf16(&mut units).len() == 1).then(|| unsafe { VkKeyScanExW(units[0], HKL(layout as *mut _)) })
    }

    fn user_input(&self) -> u64 {
        monitor::user_input_count()
    }

    fn send(&self, records: &[Record]) -> usize {
        let inputs: Vec<INPUT> = records.iter().filter_map(input).collect();
        if inputs.is_empty() {
            return records.len();
        }
        // SAFETY: a slice of fully initialized INPUT records.
        unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) as usize }
    }

    fn field(&self) -> Option<Field> {
        let window = field_that_mixes_up_keys()?;
        let selected = tell(window, EM_GETSEL, 0, 0)?;
        Some(Field {
            window: window.0 as isize,
            length: tell(window, WM_GETTEXTLENGTH, 0, 0)?,
            selected: [selected & 0xFFFF, selected >> 16 & 0xFFFF],
        })
    }

    fn hands_over(&self, letter: u16) {
        let Some(window) = field_that_mixes_up_keys() else {
            return;
        };
        if letter != VK_RETURN {
            tell(window, WM_CHAR, letter.into(), 1);
            return;
        }
        // It breaks a line for the key, and not for the letter.
        // SAFETY: a pure mapping call.
        let scan = unsafe { MapVirtualKeyW(VK_RETURN.into(), MAPVK_VK_TO_VSC) };
        for message in [WM_KEYDOWN, WM_KEYUP] {
            tell(window, message, VK_RETURN.into(), key_lparam(message, scan, false));
        }
    }

    fn now(&self) -> u64 {
        (monitor::now() * 1000.0) as u64
    }

    fn sleep(&self, ms: u64) {
        thread::sleep(Duration::from_millis(ms));
    }
}

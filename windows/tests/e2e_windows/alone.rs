//! One element told alone on a real desktop: what a click there would press,
//! and what has the keys.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use dardo_console::backend::{Answer, Backends, One, SAYS_WITHIN, last_word};
use dardo_console::plan::{Button, Mapping, PlannedEvent};
use dardo_console::privacy::AxNode;
use dardo_protocol::Mode;
use dardo_windows::win;
use windows::Win32::Foundation::{LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::LoadLibraryW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CWPSTRUCT, CallNextHookEx, CreateWindowExW, DispatchMessageW, ES_MULTILINE, FindWindowW, GetDlgItem, GetMessageW,
    GetWindowRect, IDOK, MB_OKCANCEL, MB_SETFOREGROUND, MB_TOPMOST, MSG, MessageBoxW, PostMessageW, SetWindowsHookExW,
    TranslateMessage, WH_CALLWNDPROC, WINDOW_STYLE, WM_CLOSE, WM_GETOBJECT, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, w};

use crate::desktop::{SECRET, enabled};
use crate::opened::{Fixture, bring, wait_for};

/// In the window of the test: the middle of its fields and of its button, and
/// of a text that takes no click.
const FIELD: [f64; 2] = [371.0, 146.0];
const PASSWORD: [f64; 2] = [371.0, 186.0];
const BUTTON: [f64; 2] = [291.0, 248.0];
const TEXT: [f64; 2] = [173.0, 147.0];

/// The main display, in a picture of half its size. Places are its own pixels.
pub struct Screen {
    pub backends: Backends,
    pub picture: Mapping,
}

impl Screen {
    pub fn open() -> Screen {
        win::init().unwrap();
        let backends = win::backends(None).unwrap();
        let region = backends.capture.displays()[0];
        let frame = [region[2], region[3]].map(|side| (side / 2.0) as u32);
        let picture = Mapping { region, frame };
        Screen { backends, picture }
    }

    pub fn at(&mut self, place: [f64; 2]) -> Option<AxNode> {
        last_word(&self.asks_at(place), SAYS_WITHIN)
    }

    fn asks_at(&mut self, place: [f64; 2]) -> Answer {
        let place = place.map(|side| side / 2.0);
        self.backends.ax.one(One::At(place), &self.picture)
    }

    pub fn focus(&mut self) -> Option<AxNode> {
        self.backends.ax.focus(&self.picture).unwrap()
    }

    pub fn post(&mut self, events: &[PlannedEvent]) {
        self.backends.input.post(events, Mode::Drive, None).unwrap();
    }

    pub fn click(&mut self, [x, y]: [f64; 2]) {
        let button = Button::Left;
        self.post(&[
            PlannedEvent::MouseMove { x, y },
            PlannedEvent::MouseDown { button },
            PlannedEvent::MouseUp { button },
        ]);
    }
}

/// Where a window of [`open_window`] is.
pub const THERE: [f64; 2] = [700.0, 530.0];

/// The next question finds the app of [`open_window`] in the middle of something, as one that saves a file: it tells
/// that it has the question, and goes on once it hears.
static SAVES: Mutex<Option<(Sender<()>, Receiver<()>)>> = Mutex::new(None);

/// Windows calls it for all that is sent to a window of that app.
unsafe extern "system" fn is_sent(code: i32, what: WPARAM, how: LPARAM) -> LRESULT {
    // SAFETY: that is what Windows hands it, for as long as this takes.
    let sent = unsafe { &*(how.0 as *const CWPSTRUCT) };
    let saves = (sent.message == WM_GETOBJECT).then(|| SAVES.lock().unwrap().take());
    if let Some((tell, goes_on)) = saves.flatten() {
        let _ = tell.send(());
        let _ = goes_on.recv_timeout(SAYS_WITHIN);
    }
    // SAFETY: as it came.
    unsafe { CallNextHookEx(None, code, what, how) }
}

/// In front of all others, until the test ends.
fn open_window(class: &'static str, text: &'static str, style: i32) {
    let (tell, opened) = channel();
    thread::spawn(move || {
        let [class, text] = [class, text].map(HSTRING::from);
        let style = WS_POPUP | WS_VISIBLE | WINDOW_STYLE(style as u32);
        // SAFETY: a window of this thread, and its messages.
        unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST,
                &class,
                &text,
                style,
                600,
                500,
                300,
                100,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            SetWindowsHookExW(WH_CALLWNDPROC, Some(is_sent), None, GetCurrentThreadId()).unwrap();
            tell.send(()).unwrap();
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    });
    opened.recv().unwrap();
}

#[test]
fn a_click_is_told_by_what_it_would_press() {
    if !enabled() {
        return;
    }
    let mut screen = Screen::open();
    let _fixture = Fixture::open();
    let button = wait_for("button", || screen.at(BUTTON));
    assert_eq!((&*button.role, button.title.as_deref()), ("button", Some("Press me")));
    // Half of 221, 231, 140 and 34.
    assert_eq!(button.rect, [111, 116, 70, 17]);
    assert_eq!((button.enabled, button.in_dialog), (true, None));

    assert_eq!(screen.at(TEXT), None);
    let password = wait_for("password", || screen.at(PASSWORD));
    assert!(password.secure && password.value.is_none(), "{password:?}");
    assert!(!format!("{password:?}").contains(SECRET), "{password:?}");
}

#[test]
fn what_has_the_keys_is_told_without_what_is_written_there() {
    if !enabled() {
        return;
    }
    let mut screen = Screen::open();
    let _fixture = Fixture::open();
    screen.click(FIELD);
    screen.post(&[PlannedEvent::Unicode { text: "trains".into() }]);
    let is_plain = |node: &AxNode| node.role == "field" && !node.secure;
    let field = wait_for("field with the keys", || screen.focus().filter(is_plain));
    assert!(!format!("{field:?}").contains("trains"), "{field:?}");

    screen.click(PASSWORD);
    let password = wait_for("password with the keys", || screen.focus().filter(|node| node.secure));
    assert!(!format!("{password:?}").contains(SECRET), "{password:?}");
}

/// As WordPad has it, and the Notepad of Windows 11.
#[test]
fn a_rich_text_says_that_a_text_goes_into_it() {
    if !enabled() {
        return;
    }
    let mut screen = Screen::open();
    // SAFETY: a part of Windows, which has that text.
    unsafe { LoadLibraryW(w!("Msftedit.dll")) }.unwrap();
    open_window("RICHEDIT50W", "Trains", ES_MULTILINE);
    screen.click(THERE);
    let is_there = |node: &AxNode| node.role == "document";
    let keys = wait_for("text with the keys", || screen.focus().filter(is_there));
    assert_eq!(keys.takes_text, Some(true), "{keys:?}");
    assert_eq!(screen.at(THERE), Some(keys));
}

#[test]
fn the_ok_of_a_dialog_is_told_with_what_it_asks() {
    if !enabled() {
        return;
    }
    let mut screen = Screen::open();
    let answered = thread::spawn(|| {
        let how = MB_OKCANCEL | MB_TOPMOST | MB_SETFOREGROUND;
        // SAFETY: a dialog of this test, until it is closed below.
        unsafe { MessageBoxW(None, w!("This cannot be undone."), w!("Delete the note?"), how) }
    });
    // SAFETY: a plain query.
    let dialog = wait_for("dialog", || {
        unsafe { FindWindowW(w!("#32770"), w!("Delete the note?")) }.ok()
    });
    // Once somebody has clicked, Windows leaves what another program opens behind.
    bring(dialog.0 as isize);
    let ok = wait_for("OK", || {
        let mut area = RECT::default();
        // SAFETY: plain queries. The rectangle outlives them.
        unsafe { GetWindowRect(GetDlgItem(Some(dialog), IDOK.0).ok()?, &mut area) }.ok()?;
        let middle = [area.left + area.right, area.top + area.bottom].map(|both| f64::from(both / 2));
        screen.at(middle).filter(|node| node.title.as_deref() == Some("OK"))
    });
    assert_eq!(ok.role, "button");
    assert_eq!(ok.in_dialog.as_deref(), Some("Delete the note? This cannot be undone."));
    // SAFETY: closes the dialog of this test.
    unsafe { PostMessageW(Some(dialog), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
    answered.join().unwrap();
}

/// A "Delete" without its name would go without a question.
#[test]
fn a_busy_app_is_heard_once_it_goes_on_and_nobody_stands_still_for_it() {
    if !enabled() {
        return;
    }
    let mut screen = Screen::open();
    open_window("BUTTON", "Delete", 0);
    let says = wait_for("answer while the brain waits", || {
        let ((tell, has_it), (go_on, goes_on)) = (channel(), channel());
        *SAVES.lock().unwrap() = Some((tell, goes_on));
        let asked = Instant::now();
        let answer = screen.asks_at(THERE);
        // The app goes on only when it hears below. Whoever stood still for it would be too late here.
        has_it.recv_timeout(SAYS_WITHIN).ok()?;
        thread::sleep(Duration::from_millis(400));
        go_on.send(()).ok()?;
        let says = answer.recv().unwrap();
        // The brain waits no longer. A computer that was too slow says nothing of the app, so it is asked again.
        (asked.elapsed() < SAYS_WITHIN).then_some(says)
    });
    assert_eq!(says.and_then(|node| node.title).as_deref(), Some("Delete"));
}

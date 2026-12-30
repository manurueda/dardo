//! Whoever comes back to their Mac finds it as they left it: everything of the test goes away at once when somebody
//! touches anything, when macOS asks something, and when it takes too long.

use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::{fs, process, thread};

use dardo_system::{App, Attribute, Desk, Handle, Point, Window};
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};

use crate::chat;

/// It takes a minute, and four on a slow Mac.
const LONGEST: Duration = Duration::from_secs(420);
const LOOKS_EVERY: Duration = Duration::from_millis(40);
/// Who shows what macOS has to say, such as that an app cannot be opened.
const MACOS: [&str; 4] = [
    "CoreServicesUIAgent",
    "UserNotificationCenter",
    "SecurityAgent",
    "universalAccessAuthWarn",
];

/// The programs that the test has opened, but for the chat, which macOS opens.
static OPEN: Mutex<Vec<u32>> = Mutex::new(vec![]);

pub fn ends_with_us(pid: u32) {
    OPEN.lock().unwrap().push(pid);
}

/// How often a hand did anything with the mouse, the trackpad or the keyboard, also what is no click: it moved, let go or
/// turned the volume down. What a program sends to one app is not in it, though it is in `HIDIdleTime`.
fn touched() -> u32 {
    // Clicks, moves and drags. Keys, those with a sign on them, the wheel. Other buttons, gestures.
    let kinds = (1..=7)
        .chain(10..=12)
        .chain([14, 22])
        .chain(25..=27)
        .chain(18..=20)
        .chain(29..=31);
    let how_often =
        |kind| CGEventSource::counter_for_event_type(CGEventSourceStateID::HIDSystemState, CGEventType(kind));
    kinds.map(how_often).fold(0, u32::wrapping_add)
}

struct Guard {
    desk: Arc<dyn Desk>,
    /// Everything that the test writes is in it.
    home: PathBuf,
    /// Where the eyes note down what they switched on in other apps.
    note: PathBuf,
    /// Where pictures go.
    pictures: Option<PathBuf>,
    front: Option<App>,
    pointer: Point,
    touched: u32,
    /// The numbers of the windows that macOS showed before.
    asked: Vec<u32>,
}

/// However the test ends, all is put back when this is dropped.
pub struct PutsBack(Arc<Guard>);

impl PutsBack {
    pub fn begin(desk: Arc<dyn Desk>, home: PathBuf, note: PathBuf, pictures: Option<PathBuf>) -> PutsBack {
        let guard = Arc::new(Guard {
            front: desk.active(),
            pointer: desk.pointer(),
            touched: touched(),
            asked: questions(&*desk).iter().map(|window| window.id).collect(),
            desk,
            home,
            note,
            pictures,
        });
        let watching = guard.clone();
        thread::spawn(move || watching.watch());
        PutsBack(guard)
    }
}

impl Drop for PutsBack {
    fn drop(&mut self) {
        self.0.end("it is over");
    }
}

impl Guard {
    fn watch(&self) {
        let start = Instant::now();
        let (why, code) = loop {
            thread::sleep(LOOKS_EVERY);
            if self.desk.pointer() != self.pointer {
                break ("the pointer moved".into(), 3);
            }
            if touched() != self.touched {
                break ("somebody touched the mouse, the trackpad or the keyboard".into(), 3);
            }
            let asks = questions(&*self.desk);
            if let Some(new) = asks.iter().find(|window| !self.asked.contains(&window.id)) {
                self.shows(new);
                break (format!("macOS says something, as {}", new.owner), 4);
            }
            if start.elapsed() > LONGEST {
                break ("it takes too long".into(), 5);
            }
        };
        self.end(&why);
        process::exit(code);
    }

    /// A picture of what macOS says, and of nothing else. Nobody has to answer it when it is about our own app.
    fn shows(&self, question: &Window) {
        // It comes up in some steps.
        thread::sleep(Duration::from_millis(400));
        if let Some(folder) = &self.pictures {
            let mut takes = Command::new("/usr/sbin/screencapture");
            takes.args(["-x", "-o", "-l", &question.id.to_string()]);
            let _ = takes.arg(folder.join("macos-says.png")).status();
        }
        for window in self.desk.elements(question.pid).windows() {
            let is_ours = names_the_chat(&window, 4);
            let no = window.element("AXCancelButton").filter(|_| is_ours);
            let is_gone = no.is_some_and(|no| no.perform("AXPress"));
            println!("macOS says something about our app: {is_ours}, and it is closed: {is_gone}");
        }
    }

    fn end(&self, why: &str) {
        let start = Instant::now();
        let is_back = self.puts_back();
        let took = start.elapsed().as_secs_f64();
        println!(
            "{why}. All of it went away in {took:.2} s, and the front and the pointer are as they were: {is_back}"
        );
        // Nobody sees this.
        dardo_eyes::undo_a_crash(&self.note);
        chat::forget(&self.home);
        let _ = fs::remove_dir_all(&self.home);
    }

    /// Ends the programs, and brings to the front what was there.
    fn puts_back(&self) -> bool {
        let mut open: Vec<String> = OPEN.lock().unwrap().iter().map(u32::to_string).collect();
        open.extend(chat::pid(&self.home).map(|pid| pid.to_string()));
        let _ = Command::new("/bin/kill").arg("-9").args(&open).output();
        let is_of_the_test = |window: &Window| open.contains(&window.pid.to_string());
        let Some(front) = &self.front else { return false };
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(2) {
            let is_in_front = self.desk.active().is_some_and(|app| app.pid == front.pid);
            if is_in_front && !self.desk.windows().iter().any(is_of_the_test) {
                return self.desk.pointer() == self.pointer;
            }
            self.desk.elements(front.pid).set("AXFrontmost", Attribute::Flag(true));
            thread::sleep(Duration::from_millis(30));
        }
        false
    }
}

fn names_the_chat(part: &Handle, depth: usize) -> bool {
    let is_named = part.value().is_some_and(|text| text.contains(chat::NAME));
    is_named || depth > 0 && part.children().iter().any(|inside| names_the_chat(inside, depth - 1))
}

fn questions(desk: &dyn Desk) -> Vec<Window> {
    let is_one = |window: &Window| {
        MACOS.contains(&&*window.owner) && window.alpha > 0.0 && window.area.w > 100.0 && window.area.h > 50.0
    };
    desk.windows().into_iter().filter(is_one).collect()
}

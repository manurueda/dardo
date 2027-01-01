//! On a virtual X server, with at-spi2-core and two small GTK windows, one of
//! the app it may see and one of another app that lies on top of it: the
//! screen, the elements, the user and the hands, and then the whole program
//! with its real brain, whose model plays a script. Once without a window
//! manager and once with one.
//!
//! `linux/scripts/e2e.sh` starts all of that on a Linux machine, sets
//! DARDO_LINUX_E2E=1 and runs these one after the other. Nothing of a real
//! screen is looked at, and nothing is typed anywhere else.

#![cfg(target_os = "linux")]

use std::process::{Child, Command, Stdio};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use dardo_console::backend::{Accessibility, Capture, Deed, Frame, Input, One, SAYS_WITHIN, last_word};
use dardo_console::plan::{Mapping, plan};
use dardo_console::privacy::{AxNode, CaptureScope, ProcessProbe, TargetBinding, element_table, plan_capture};
use dardo_console::safety::{EVENT_TAG, UserEventKind};
use dardo_console::testing::{Computer, Home, Script};
use dardo_lines::testing::line;
use dardo_linux::LINUX;
use dardo_linux::atspi_dbus::DbusSource;
use dardo_linux::ax::AtspiAx;
use dardo_linux::desktop::whole_screen;
use dardo_linux::display::DisplayServer;
use dardo_linux::hands::{Hands, Locks, Server};
use dardo_linux::keysyms;
use dardo_linux::monitor::{Monitor, Touched};
use dardo_linux::proc::ProcProbe;
use dardo_linux::x11::{Seat, X11, X11Capture, start_monitor};
use dardo_protocol::Mode;
use dardo_protocol::brain::AxElement;
use serde_json::Value;
use x11rb::protocol::xkb::{ConnectionExt as _, Group};
use x11rb::protocol::xproto::ModMask;

/// The app it may see: a blue window.
const APP: &str = "DARDO_FIXTURE_STATUS";
const NAME: &str = "dardo-fixture";
/// The other one is red.
const OTHER: &str = "DARDO_OTHER_STATUS";
/// What is in the password field of both.
const SECRET: &str = "hunter2";
/// How long an app has to answer.
const PATIENCE: Duration = Duration::from_millis(1500);
/// All of the screen, pixel for pixel.
const SCREEN: Mapping = Mapping {
    region: [0.0, 0.0, 1280.0, 800.0],
    frame: [1280, 800],
};

fn enabled() -> bool {
    let enabled = env::var("DARDO_LINUX_E2E").as_deref() == Ok("1");
    if !enabled {
        eprintln!("skipped: run linux/scripts/e2e.sh");
    }
    enabled
}

/// What a window says of itself: its process, and what was done to it.
fn status(window: &str) -> Value {
    let file = env::var(window).unwrap_or_else(|_| panic!("{window} is not set"));
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

fn presses(window: &str) -> u64 {
    status(window)["pressed"].as_u64().unwrap()
}

fn typed(text: &str) -> bool {
    status(APP)["name"].as_str().is_some_and(|name| name.contains(text))
}

/// What is in the field.
fn name_in(window: &str) -> String {
    status(window)["name"].as_str().unwrap().into()
}

/// Where a hand finds it, as a line says it.
fn place(window: &str, title: &str) -> String {
    let at = &status(window)["places"][title];
    format!("{} {}", at[0], at[1])
}

/// The same field or button of the other app, but as far to the right as
/// nothing of the first one lies on it, whichever is on top.
fn beside_the_app(title: &str) -> String {
    let at = &status(OTHER)["places"][title];
    format!("{} {}", at[0].as_i64().unwrap() + 300, at[1])
}

fn seat() -> Seat {
    Seat::new(X11::connect().unwrap(), Touched::default(), None).unwrap()
}

/// Lines of a model that sees the whole screen.
fn post(hands: &mut Hands<Seat>, lines: &str, target: Option<TargetBinding>) -> Result<(), String> {
    lines.lines().try_for_each(|text| {
        let events = plan(&line(text), Some(&SCREEN), &hands.held()).unwrap();
        hands.post(&events, Mode::Drive, target)
    })
}

/// The other app lies on the one it may see. A window manager brings the last
/// one that was clicked to the front.
fn cover_the_app() {
    let mut hands = Hands::new(seat()).unwrap();
    post(&mut hands, &format!("click {}", place(OTHER, "Name")), None).unwrap();
    thread::sleep(Duration::from_millis(300));
}

fn binding(window: &str) -> TargetBinding {
    let pid = status(window)["pid"].as_u64().unwrap() as u32;
    TargetBinding {
        pid,
        start_time: ProcProbe.start_time(pid).expect("the window is open"),
    }
}

fn wait_for(what: &str, mut happened: impl FnMut() -> bool) {
    let too_late = Instant::now() + Duration::from_secs(20);
    while !happened() {
        assert!(Instant::now() < too_late, "still waiting for {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

fn count(frame: &Frame, color: fn(&[u8]) -> bool) -> usize {
    frame.picture.rgb.chunks_exact(3).filter(|pixel| color(pixel)).count()
}

fn red(pixel: &[u8]) -> bool {
    pixel[0] > 150 && pixel[1] < 100 && pixel[2] < 100
}

fn blue(pixel: &[u8]) -> bool {
    pixel[2] > 150 && pixel[0] < 100
}

/// The app alone, and where its picture is.
fn app_alone() -> (Frame, Mapping) {
    let target = binding(APP);
    let mut capture = X11Capture::new(X11::connect().unwrap(), Some(target)).unwrap();
    let bounds = capture.displays()[0];
    let scope = CaptureScope::Private {
        display: 1,
        binding: target,
        name: NAME.into(),
    };
    // It is there once the app has drawn all of it again.
    let mut plan = None;
    wait_for("the app to draw its window", || {
        plan = plan_capture(&scope, bounds, &capture.windows());
        plan.is_some()
    });
    let plan = plan.unwrap();
    assert_eq!(plan.windows, Some(1));
    let frame = capture.grab(1, &plan).unwrap().unwrap();
    let size = [frame.picture.width as u32, frame.picture.height as u32];
    let mapping = Mapping {
        region: plan.region,
        frame: size,
    };
    (frame, mapping)
}

/// What a session would list of the app.
fn elements(ax: &mut AtspiAx<DbusSource>, picture: &Mapping) -> Vec<AxElement> {
    let target = binding(APP);
    let tree = ax.tree(target, picture).unwrap();
    assert!(!format!("{tree:?}").contains(SECRET), "{tree:?}");
    element_table(&tree, target, picture.frame).0
}

fn buttons(tree: &[AxNode]) -> usize {
    let of = |node: &AxNode| usize::from(node.role == "button") + buttons(&node.children);
    tree.iter().map(of).sum()
}

fn named(elements: &[AxElement], title: &str) -> AxElement {
    let found = elements.iter().find(|element| element.title.as_deref() == Some(title));
    found.unwrap_or_else(|| panic!("no {title}: {elements:?}")).clone()
}

/// Asks until it is that one: an app can be busy.
fn asked_for(title: &str, mut ask: impl FnMut() -> Result<Option<AxNode>, String>) -> AxNode {
    let mut told = None;
    wait_for(title, || {
        told = ask().unwrap();
        told.as_ref().is_some_and(|node| node.title.as_deref() == Some(title))
    });
    let told = told.unwrap();
    assert!(!format!("{told:?}").contains(SECRET), "{told:?}");
    told
}

#[test]
fn the_whole_screen_shows_every_app() {
    if !enabled() {
        return;
    }
    cover_the_app();
    let mut capture = X11Capture::new(X11::connect().unwrap(), None).unwrap();
    let bounds = [0.0, 0.0, 1280.0, 800.0];
    assert_eq!(capture.displays(), [bounds]);
    let windows = capture.windows();
    let place = |window| {
        let owner = binding(window);
        let place = windows
            .iter()
            .position(|window| window.owner == owner && window.on_screen);
        place.unwrap_or_else(|| panic!("no {window}: {windows:?}"))
    };
    assert!(place(OTHER) < place(APP), "the topmost first: {windows:?}");

    let plan = plan_capture(&CaptureScope::FullScreen { display: 1 }, bounds, &windows).unwrap();
    let frame = capture.grab(1, &plan).unwrap().unwrap();
    assert_eq!(
        (frame.picture.width, frame.picture.height, frame.owner),
        (1280, 800, None)
    );
    assert!(count(&frame, red) > 1000 && count(&frame, blue) > 1000);
}

#[test]
fn the_whole_screen_tells_what_a_click_would_press_and_what_has_the_keys() {
    if !enabled() {
        return;
    }
    cover_the_app();
    let mut ax = whole_screen(DisplayServer::X11);
    for (window, title, role, is_password) in [
        (APP, "Press me", "button", false),
        (APP, "Password", "field", true),
        // It lies on the first one there.
        (OTHER, "Press me", "button", false),
    ] {
        let there = middle_of(window, title);
        let node = asked_for(title, || Ok(last_word(&ax.one(there, &SCREEN), SAYS_WITHIN)));
        let owner = Some(binding(window));
        assert_eq!(
            (&*node.role, node.secure, node.owner),
            (role, is_password, owner),
            "{title}"
        );
    }
    let mut hands = Hands::new(seat()).unwrap();
    for (title, is_password) in [("Name", false), ("Password", true)] {
        post(&mut hands, &format!("click {}", place(APP, title)), None).unwrap();
        let node = asked_for(title, || ax.focus(&SCREEN));
        let owner = Some(binding(APP));
        assert_eq!(
            (&*node.role, node.secure, node.owner),
            ("field", is_password, owner),
            "{title}"
        );
    }
    // Who begins to listen after that hears of nothing, and has the app look for it.
    let mut late = whole_screen(DisplayServer::X11);
    let node = asked_for("Password", || Ok(last_word(&late.one(One::Keys, &SCREEN), SAYS_WITHIN)));
    assert_eq!(
        (&*node.role, node.secure, node.owner),
        ("field", true, Some(binding(APP)))
    );
}

fn middle_of(window: &str, title: &str) -> One {
    let place = &status(window)["places"][title];
    One::At([0, 1].map(|side| place[side].as_f64().unwrap() + 0.5))
}

/// Halted, it answers nobody, as when it saves a file or loads a page.
fn signal(window: &str, name: &str) {
    let pid = status(window)["pid"].to_string();
    let done = Command::new("kill").args([name, &pid]).status();
    assert!(done.expect("kill").success());
}

/// A "Delete" without its name would go without a question.
#[test]
fn a_busy_app_is_heard_once_it_goes_on_and_nobody_stands_still_for_it() {
    if !enabled() {
        return;
    }
    cover_the_app();
    let mut ax = whole_screen(DisplayServer::X11);
    let there = middle_of(APP, "Press me");
    asked_for("Press me", || Ok(last_word(&ax.one(there, &SCREEN), SAYS_WITHIN)));

    signal(APP, "-STOP");
    let asked = Instant::now();
    let answer = ax.one(there, &SCREEN);
    let waited = asked.elapsed();
    thread::sleep(Duration::from_millis(400));
    let soon = answer.try_recv();
    signal(APP, "-CONT");
    assert_eq!(soon, Err(TryRecvError::Empty));
    assert!(waited < Duration::from_millis(100), "{waited:?}");
    let says = answer
        .recv_timeout(SAYS_WITHIN)
        .map(|says| says.and_then(|node| node.title));
    assert_eq!(says, Ok(Some("Press me".into())), "after {:?}", asked.elapsed());
}

#[test]
fn of_one_app_nothing_else_is_seen_even_where_another_lies_on_it() {
    if !enabled() {
        return;
    }
    cover_the_app();
    let (frame, _) = app_alone();
    assert_eq!(frame.owner, Some(binding(APP)));
    assert_eq!(count(&frame, red), 0);
    assert!(count(&frame, blue) > 1000);
    assert_eq!(frame.picture.rgb[..3], [0, 0, 0], "around the window it is black");
}

#[test]
fn its_elements_are_used_without_the_pointer() {
    if !enabled() {
        return;
    }
    let x = X11::connect().unwrap();
    let (pointer, pressed, others) = (x.pointer().unwrap(), presses(APP), presses(OTHER));
    let target = binding(APP);
    let mut ax = AtspiAx::new(DbusSource::connect(PATIENCE).unwrap(), Box::new(ProcProbe));
    let elements = elements(&mut ax, &app_alone().1);
    assert!(
        elements
            .iter()
            .all(|element| element.title.as_deref() != Some("Password")),
        "{elements:?}"
    );
    ax.act(target, &named(&elements, "Press me"), &Deed::Press).unwrap();
    wait_for("the press", || presses(APP) == pressed + 1);
    ax.act(target, &named(&elements, "Name"), &Deed::Focus).unwrap();
    ax.act(target, &named(&elements, "Name"), &Deed::Type("Ada".into()))
        .unwrap();
    wait_for("the text", || typed("Ada"));
    assert_eq!(presses(OTHER), others);
    assert_eq!(x.pointer().unwrap(), pointer);
}

/// A window of one test alone. It goes when that is over, and when it fails.
struct OwnWindow(Child);

impl Drop for OwnWindow {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// With one app a session reads all of it for each picture, and the brain waits
/// 0.3 s for the list when it looks for a button by its name. How long it takes is
/// for whoever reads the log.
#[test]
fn a_window_with_many_buttons_is_listed() {
    if !enabled() {
        return;
    }
    let fixture = env::var("DARDO_FIXTURE").expect("the program that opens a window");
    let mut ax = AtspiAx::new(DbusSource::connect(PATIENCE).unwrap(), Box::new(ProcProbe));
    for more in [0, 60, 240] {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("status.json");
        let window = Command::new(&fixture)
            .arg(&file)
            .args(["dardo-many", "#2050c0", "10", "10", &more.to_string()])
            .spawn();
        let window = OwnWindow(window.unwrap());
        wait_for("the window", || file.exists());
        let pid = window.0.id();
        let start_time = ProcProbe.start_time(pid).unwrap();
        let mut took = vec![];
        wait_for("all of its buttons", || {
            let since = Instant::now();
            let tree = ax.tree(TargetBinding { pid, start_time }, &SCREEN).unwrap();
            let is_all = buttons(&tree) == more + 2;
            took.extend(is_all.then(|| since.elapsed()));
            took.len() == 5
        });
        println!("A window with {} buttons is listed in {took:?}", more + 2);
    }
}

#[test]
fn what_the_agent_types_is_not_taken_for_the_user() {
    if !enabled() {
        return;
    }
    // Where it does not use the keyboard, somebody else sent it.
    for (drives, tag) in [(true, EVENT_TAG), (false, 0)] {
        let mut monitor = Monitor::start(|sender| start_monitor(sender, Touched::default(), drives)).unwrap();
        thread::sleep(Duration::from_millis(200));
        let mut hands = Hands::new(seat()).unwrap();
        post(&mut hands, "press escape", None).unwrap();
        let mut seen = vec![];
        wait_for("Escape", || {
            seen.extend(monitor.drain().unwrap());
            seen.iter()
                .any(|event| event.kind == UserEventKind::KeyDown { escape: true })
        });
        assert!(seen.iter().all(|event| event.tag == tag), "{drives}: {seen:?}");
    }
}

/// It is for the voice, on the left and on the right, and stops nothing.
#[test]
fn control_is_told_by_itself() {
    if !enabled() {
        return;
    }
    let touched = Touched::default();
    let mut monitor = Monitor::start(|sender| start_monitor(sender, touched.clone(), false)).unwrap();
    thread::sleep(Duration::from_millis(200));
    let mut hands = Hands::new(seat()).unwrap();
    post(&mut hands, "press control\npress rightcontrol", None).unwrap();
    let mut seen = vec![];
    wait_for("Control twice", || {
        seen.extend(monitor.drain().unwrap().into_iter().map(|event| event.kind));
        seen.len() >= 4
    });
    let press = [true, false].map(|down| UserEventKind::Control { down });
    assert_eq!(seen, [press, press].concat());
    assert!(!touched.take());
    post(&mut hands, "press control+a", None).unwrap();
    wait_for("another key", || touched.take());
}

/// As the user does to mute Dardo. With it, a letter would be a shortcut.
#[test]
fn a_text_waits_while_somebody_else_holds_control() {
    if !enabled() {
        return;
    }
    let mut hands = Hands::new(seat()).unwrap();
    post(
        &mut hands,
        &format!("click {}\npress control+a", place(APP, "Name")),
        None,
    )
    .unwrap();
    // It takes two seconds. None of these letters opens something with Control, which would be in the way of
    // the tests after this one: a dot does, for the small pictures.
    let text = "wait for me ".repeat(20);
    let mut user = seat();
    let control = user.keyboard().unwrap().strokes(keysyms::CONTROL[1])[0].key;
    let somebody = thread::spawn(move || {
        user.rest(Duration::from_millis(700)).unwrap();
        user.key(control, true).unwrap();
        // The app can be behind with what came before that.
        let mut written = vec![0];
        wait_for("the text to stand still", || {
            user.rest(Duration::from_secs(1)).unwrap();
            written.push(name_in(APP).chars().count());
            matches!(written[..], [.., before, now] if 0 < now && now == before)
        });
        user.key(control, false).unwrap();
        user.rest(Duration::ZERO).unwrap();
        written
    });
    let end = post(&mut hands, &format!("type \"{text}\""), None);
    let written = somebody.join().unwrap();
    assert!(written.last().unwrap() < &text.chars().count(), "{written:?}");
    match end {
        Ok(()) => wait_for("the rest of it", || name_in(APP) == text),
        // Their finger came down together with a letter: X11 has nothing against that, and the line says so.
        Err(why) => assert!(why.starts_with("not_seen: the user pressed Ctrl"), "{why}"),
    }
}

/// Sticky keys do that when it is pressed twice, and then nobody holds it.
fn control_stays(stays: bool) {
    let (conn, _) = x11rb::connect(None).unwrap();
    conn.xkb_use_extension(1, 0).unwrap().reply().unwrap();
    let (none, control) = (ModMask::from(0u16), ModMask::CONTROL);
    let locked = if stays { control } else { none };
    let set = conn.xkb_latch_lock_state(256, control, locked, false, Group::M1, none, false, 0);
    set.unwrap().check().unwrap();
}

#[test]
fn a_text_waits_while_control_stays_without_a_finger() {
    if !enabled() {
        return;
    }
    let mut hands = Hands::new(seat()).unwrap();
    post(
        &mut hands,
        &format!("click {}\npress control+a", place(APP, "Name")),
        None,
    )
    .unwrap();
    control_stays(true);
    let somebody = thread::spawn(|| {
        thread::sleep(Duration::from_millis(700));
        control_stays(false);
    });
    assert_eq!(post(&mut hands, "type \"Wait for me.\"", None), Ok(()));
    somebody.join().unwrap();
    wait_for("all of it", || name_in(APP) == "Wait for me.");
}

fn use_layouts(names: &str) {
    let done = Command::new("setxkbmap").args(["-layout", names]).status();
    assert!(done.expect("setxkbmap").success());
}

#[test]
fn the_hands_write_and_click_whatever_the_keyboard_is() {
    if !enabled() {
        return;
    }
    let (name, button) = (place(APP, "Name"), place(APP, "Press me"));
    let mut user = seat();
    for (layouts, layout) in [("us", 0), ("es", 0), ("us,ru", 1), ("ru", 0)] {
        use_layouts(layouts);
        let locks = Locks { layout, caps: true };
        user.set_locks(locks).unwrap();
        user.rest(Duration::from_millis(100)).unwrap();
        let (keyboard, pressed) = (user.keyboard().unwrap(), presses(APP));

        let mut hands = Hands::new(seat()).unwrap();
        let text = format!("{layouts}: ¿Qué tal, Ñu? 13 € @ 😀");
        let lines = format!("click {name}\npress control+a\ntype \"{text}\"\nclick {button}");
        post(&mut hands, &lines, None).unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while (name_in(APP), presses(APP)) != (text.clone(), pressed + 1) {
            assert!(
                Instant::now() < until,
                "{:?} for {text:?}, {} for {}",
                name_in(APP),
                presses(APP),
                pressed + 1
            );
            thread::sleep(Duration::from_millis(50));
        }
        drop(hands);
        assert_eq!(user.locks(), Ok(locks), "{layouts}");
        assert_eq!(user.keyboard(), Ok(keyboard), "{layouts}");
    }
    use_layouts("us");
    user.set_locks(Locks::default()).unwrap();
    user.rest(Duration::ZERO).unwrap();
}

#[test]
fn the_hands_stay_on_the_app_and_leave_nothing_down() {
    if !enabled() {
        return;
    }
    let (pressed, target) = (presses(OTHER), Some(binding(APP)));
    let mut hands = Hands::new(seat()).unwrap();
    let there = format!("click {}", beside_the_app("Press me"));
    assert_eq!(post(&mut hands, &there, target), Err("off_target_window".into()));
    assert_eq!(
        post(&mut hands, &format!("click {}\nhold shift", place(APP, "Name")), target),
        Ok(())
    );
    assert_eq!(seat().modifiers_down().unwrap().len(), 1);
    drop(hands);
    assert_eq!(seat().modifiers_down(), Ok(vec![]));
    assert_eq!(presses(OTHER), pressed);
}

/// The terminal is closed in the middle of it.
#[test]
fn a_text_that_ends_with_the_terminal_leaves_the_keyboard_as_it_was() {
    if !enabled() {
        return;
    }
    use_layouts("us,ru");
    let mut user = seat();
    let locks = Locks { layout: 1, caps: true };
    user.set_locks(locks).unwrap();
    user.rest(Duration::from_millis(100)).unwrap();
    let keyboard = user.keyboard().unwrap();

    // It takes many seconds, and needs letters that no key here has.
    let text = "The train to Ávila 😀 ".repeat(90);
    let fill = format!(
        "click {}\npress control+a\nhold shift\ntype \"{text}\"",
        place(APP, "Name")
    );
    let home = Home::new(
        env!("CARGO_BIN_EXE_dardo-linux-fixture-claude"),
        &[&fill, "done \"Typed\""],
    );
    let mut dardo = Command::new(env!("CARGO_BIN_EXE_dardo-linux"))
        .args(["--yes", "--decider", "local", "--text", "try it"])
        .env("HOME", home.path())
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    wait_for("the text to begin", || name_in(APP).to_lowercase().contains("ávila 😀"));
    let hung_up = Command::new("kill").args(["-HUP", &dardo.id().to_string()]).status();
    assert!(hung_up.unwrap().success());
    dardo.wait().unwrap();

    assert!(
        name_in(APP).chars().count() < text.chars().count(),
        "it was over before"
    );
    assert_eq!(user.modifiers_down(), Ok(vec![]));
    assert_eq!(user.locks(), Ok(locks));
    assert_eq!(user.keyboard(), Ok(keyboard));
    use_layouts("us");
    user.set_locks(Locks::default()).unwrap();
    user.rest(Duration::ZERO).unwrap();
}

/// The model would say that this is all. In the list of the app the button is
/// called "Save", and its underlined letter is no part of that.
#[test]
fn the_name_of_a_button_is_enough_with_one_app() {
    if !enabled() {
        return;
    }
    let saved = || status(APP)["saved"].as_u64().unwrap();
    let before = saved();
    let claude_code = env!("CARGO_BIN_EXE_dardo-linux-fixture-claude");
    let home = Home::new(claude_code, &["done \"Nobody had to ask me\""]);
    // The brain waits 0.3 s for the list, and a busy computer can take longer.
    let mut told = vec![];
    let is_pressed = (0..3).any(|_| {
        told.push(home.run(&LINUX, Mode::Drive, &["--private", NAME, "--text", "press Save"]));
        thread::sleep(Duration::from_secs(1));
        saved() == before + 1
    });
    assert!(is_pressed, "{told:?}");
}

#[test]
fn the_whole_program_works_with_the_mouse_and_the_keyboard() {
    if !enabled() {
        return;
    }
    let (name, button, pressed) = (place(APP, "Name"), place(APP, "Press me"), presses(APP));
    let fill = format!("click {name}\npress control+a\ntype \"Ada Lovelace\"\nclick {button}");
    let claude_code = env!("CARGO_BIN_EXE_dardo-linux-fixture-claude");
    let home = Home::new(claude_code, &[&fill, "done \"Typed and clicked\""]);
    let told = home.run(&LINUX, Mode::Drive, &[]);
    wait_for(&format!("the form: {told:?}"), || {
        typed("Ada Lovelace") && presses(APP) == pressed + 1
    });
}

#[test]
fn the_whole_program_fills_in_a_form() {
    if !enabled() {
        return;
    }
    // By which numbers it will know the elements.
    let mut ax = AtspiAx::new(DbusSource::connect(PATIENCE).unwrap(), Box::new(ProcProbe));
    let elements = elements(&mut ax, &app_alone().1);
    let number = |title| named(&elements, title).n.unwrap();
    let fill = format!("type #{} \"Grace\"\npress #{}", number("Name"), number("Press me"));
    drop(ax);

    let pressed = presses(APP);
    let computer = Computer::new(&[&fill, "done \"Typed and pressed\""]);
    let given = [
        "--yes",
        "--mode",
        "background",
        "--private",
        NAME,
        "--text",
        "fill in the form",
    ];
    let mut user = Script::new([]);
    let end = computer.run(&LINUX, &given, &mut user);
    let told = format!("{end:?} {:?}", user.told);
    wait_for(&format!("the form: {told}"), || {
        typed("Grace") && presses(APP) == pressed + 1
    });
}

//! What is typed right after an app was told to end is for the one that comes then, and is written
//! as that one takes it.
use super::closes::TERMINAL;
use super::*;
use crate::menus::testing::{app_with, item, menu};

/// The terminal under Notes.
const UNDER: i32 = 700;
/// So long Notes takes to end, and macOS to name the next one.
const SOON: Duration = Duration::from_millis(60);
/// The keys that go down and up again for a shortcut.
const EVENTS: usize = 4;

fn with_a_terminal() -> World {
    let world = world();
    world.desk.open_app(UNDER, "Terminal", TERMINAL);
    world.desk.open_window(3, UNDER, WINDOW);
    world.desk.bring_forward(NOTES);
    world
}

/// Notes has ended already, and macOS is late to say so.
fn ends(desk: &FakeDesk) {
    desk.end(NOTES);
    thread::sleep(SOON);
    desk.quit(NOTES);
    desk.bring_forward(UNDER);
}

fn press(key: &'static str) -> Action {
    Action::Press(vec!["cmd", key])
}

impl World {
    /// Whether the terminal gets a text and its Return as it sends them: one after the other.
    fn is_written_in_the_terminal(&mut self) -> bool {
        self.sent.sent();
        assert!(self.act(text("hi\n"), &everywhere(Mode::Drive)).is_ok());
        let sent = self.sent.sent().into_iter().map(|(input, _)| input);
        let apart = [
            Input::Text("hi".into()),
            Input::KeyDown("return"),
            Input::KeyUp("return"),
        ];
        sent.eq(apart) && self.front() == Some(UNDER)
    }
}

#[test]
fn what_is_typed_after_an_app_was_quit_is_for_the_next_one() {
    type Quits = fn(&mut World);
    let ways: [(&str, Quits); 3] = [
        ("with a window", |world| {
            world.later(EVENTS, SOON, ends);
            assert!(world.act(press("q"), &everywhere(Mode::Drive)).is_ok());
        }),
        ("without a window it is asked, and that is all", |world| {
            world.desk.close_window(1);
            world.later(EVENTS, SOON, ends);
            assert!(world.act(press("q"), &everywhere(Mode::Drive)).is_ok());
        }),
        ("with its last window", |world| {
            world.later(EVENTS, SOON, |desk| {
                desk.close_window(1);
                thread::sleep(2 * SOON);
                ends(desk);
            });
            assert!(world.act(press("w"), &everywhere(Mode::Drive)).is_ok());
        }),
    ];
    let mut wrong = vec![];
    for (why, quits) in ways {
        let mut world = with_a_terminal();
        quits(&mut world);
        if !world.is_written_in_the_terminal() {
            wrong.push(why);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Whatever its language calls that command.
#[test]
fn a_menu_can_quit_it_too() {
    let quit = item("Salir de Notas").with("AXMenuItemCmdChar", Attribute::Text("Q".into()));
    let quit = quit.with("AXMenuItemCmdModifiers", Attribute::Number(0.0));
    let mut world = with_a_terminal();
    let app = app_with(&[menu("Notas", &[quit])]);
    world.desk.describe(NOTES, app);
    let chosen = world.run(Order::Choose("Notas > Salir de Notas".into()), &everywhere(Mode::Drive));
    assert!(chosen.is_ok());
    let desk = world.desk.clone();
    thread::spawn(move || {
        thread::sleep(SOON);
        ends(&desk);
    });
    assert!(world.is_written_in_the_terminal());
}

/// It has no window any more and answers nobody, as Chrome for eleven seconds.
#[test]
fn one_that_takes_long_to_end_is_waited_for() {
    for keys in ["q", "w"] {
        let mut world = with_a_terminal();
        world.later(EVENTS, Duration::ZERO, |desk| desk.close_window(1));
        assert!(world.act(press(keys), &everywhere(Mode::Drive)).is_ok());
        let app = FakeElement::new("AXApplication").of(NOTES);
        let app = app.silent_on("AXRole", Unanswered::NoReply);
        world.desk.describe(NOTES, app);
        let desk = world.desk.clone();
        thread::spawn(move || {
            thread::sleep(2 * SHOWS_WITHIN);
            ends(&desk);
        });
        assert!(world.is_written_in_the_terminal(), "{keys}");
    }
}

/// Nobody loses a key, and nobody waits a second time.
#[test]
fn one_that_stays_gets_its_keys() {
    for (keys, next) in [("w", "n"), ("q", "n"), ("w", "q"), ("w", "w"), ("q", "q")] {
        let why = format!("{keys}, {next}");
        let mut world = with_a_terminal();
        world.desk.close_window(1);
        let drive = everywhere(Mode::Drive);
        assert!(world.act(press(keys), &drive).is_ok());
        world.sent.sent();
        let start = Instant::now();
        assert!(world.act(press(next), &drive).is_ok(), "{why}");
        assert!(start.elapsed() < 3 * SHOWS_WITHIN, "{why}");
        assert_eq!(world.sent.sent().len(), EVENTS, "{why}");
        if next == "n" {
            let start = Instant::now();
            assert!(world.act(text("hi"), &drive).is_ok());
            assert!(start.elapsed() < SHOWS_WITHIN, "{why}: it waited already");
        }
    }
}

/// Another app would lose a window, or end: a terminal with all that runs in it.
#[test]
fn what_has_ended_with_its_window_has_nothing_left_to_close() {
    type Ends = fn(&FakeDesk);
    let window_first: Ends = |desk| {
        desk.close_window(1);
        thread::sleep(2 * SOON);
        ends(desk);
    };
    // The app has none any more, and everybody sees it still.
    let window_last: Ends = |desk| {
        desk.describe(NOTES, FakeElement::new("AXApplication").of(NOTES));
        thread::sleep(2 * SOON);
        ends(desk);
    };
    for (ends, why) in [(window_first, "first"), (window_last, "last")] {
        for (keys, done) in [("q", Ok(())), ("w", Err("stale_target"))] {
            let why = format!("its window goes {why}, {keys}");
            let mut world = with_a_terminal();
            has_the_keys(&world.desk, "Plan");
            world.later(EVENTS, SOON, ends);
            let drive = everywhere(Mode::Drive);
            assert!(world.act(press("w"), &drive).is_ok(), "{why}");
            world.sent.sent();
            assert_eq!(world.act(press(keys), &drive).map(drop), done, "{why}");
            assert_eq!(world.sent.sent(), [], "{why}");
            // Whoever means the one behind says so again.
            assert!(world.act(press("t"), &drive).is_ok());
            assert_eq!(world.sent.sent().len(), EVENTS, "{why}");
        }
    }
}

/// By then they see the next one, and it is still there: nobody says that it was quit. They write it again.
#[test]
fn what_is_to_close_later_is_not_said_to_be_done() {
    for keys in ["q", "w"] {
        let mut world = with_a_terminal();
        world.later(EVENTS, SOON, ends);
        let drive = everywhere(Mode::Drive);
        assert!(world.act(press("w"), &drive).is_ok(), "{keys}");
        world.sent.sent();
        thread::sleep(SHOWS_WITHIN);
        assert_eq!(world.act(press(keys), &drive).map(drop), Err("stale_target"), "{keys}");
        assert_eq!(world.sent.sent(), [], "{keys}");
        world.later(EVENTS, Duration::ZERO, |desk| desk.close_window(3));
        assert!(world.act(press(keys), &drive).is_ok(), "{keys}");
        assert_eq!(world.sent.sent().len(), EVENTS, "{keys}");
    }
}

/// One of the menu bar goes on without a window, and so does one that hides.
#[test]
fn one_that_goes_behind_has_nothing_left_to_close() {
    for keys in ["q", "w"] {
        let mut world = with_a_terminal();
        world.later(EVENTS, SOON, |desk| {
            desk.close_window(1);
            desk.bring_forward(UNDER);
        });
        let drive = everywhere(Mode::Drive);
        assert!(world.act(press("w"), &drive).is_ok(), "{keys}");
        world.sent.sent();
        assert_eq!(world.act(press(keys), &drive).map(drop), Err("stale_target"), "{keys}");
        assert_eq!(world.sent.sent(), [], "{keys}");
        // Whoever means the one in front says so again.
        world.later(EVENTS, Duration::ZERO, |desk| desk.close_window(3));
        assert!(world.act(press(keys), &drive).is_ok(), "{keys}");
        assert_eq!(world.sent.sent().len(), EVENTS, "{keys}");
    }
}

#[test]
fn nobody_waits_when_nothing_ends_or_the_line_says_where() {
    type Closes = fn(&mut World);
    let one_of_two: Closes = |world| {
        world.desk.open_window(8, NOTES, WINDOW);
        has_the_keys(&world.desk, "Plan");
        world.later(EVENTS, Duration::ZERO, |desk| desk.close_window(8));
        assert!(world.act(press("w"), &everywhere(Mode::Drive)).is_ok());
    };
    let others: Closes = |world| {
        world.desk.close_window(1);
        assert!(world.act(press("t"), &everywhere(Mode::Drive)).is_ok());
    };
    let quits: Closes = |world| {
        quits_bare(world);
        world.desk.quit(NOTES);
        world.desk.bring_forward(UNDER);
    };
    let ways: [(&str, Closes, Order); 5] = [
        ("it has another window", one_of_two, Order::Act(text("hi"))),
        ("these keys end nothing", others, Order::Act(text("hi"))),
        ("the next one is there", quits, Order::Act(press("n"))),
        ("a click", quits_bare, Order::Act(click(INSIDE))),
        ("another app", quits_bare, Order::Open("chat".into())),
    ];
    for (why, closes, order) in ways {
        let mut world = with_a_terminal();
        world.chat_opens();
        let desk = world.desk.clone();
        world.mac.then(move || {
            desk.open_window(CHATS, CHAT, WINDOW);
            desk.bring_forward(CHAT);
        });
        closes(&mut world);
        let start = Instant::now();
        assert!(world.run(order, &everywhere(Mode::Drive)).is_ok(), "{why}");
        assert!(start.elapsed() < 4 * SOON, "{why}: {:?}", start.elapsed());
    }
}

/// Notes says that this window has the keys.
fn has_the_keys(desk: &FakeDesk, title: &str) {
    let window = FakeElement::new("AXWindow").of(NOTES).titled(title);
    let app = FakeElement::new("AXApplication").of(NOTES);
    desk.describe(NOTES, app.with("AXFocusedWindow", Attribute::Element(window)));
}

/// It has no window, and is asked to end.
fn quits_bare(world: &mut World) {
    world.desk.close_window(1);
    assert!(world.act(press("q"), &everywhere(Mode::Drive)).is_ok());
}

/// Also while that app stands still, and macOS is slow to say who has the keys.
#[test]
fn a_stop_ends_the_wait() {
    for late in [Duration::ZERO, SHOWS_WITHIN] {
        let mut world = with_a_terminal();
        quits_bare(&mut world);
        world.sent.sent();
        world.desk.say_late_who_types(late);
        let (brake, ticket) = (world.brake.clone(), world.brake.ticket());
        let stop = thread::spawn(move || {
            thread::sleep(SOON);
            brake.pull();
        });
        let start = Instant::now();
        let order = Order::Act(text("hi"));
        let typed = world.runner.run(&order, &everywhere(Mode::Drive), &ticket);
        assert_eq!(code(typed), Err("interrupted"), "{late:?}");
        assert!(start.elapsed() < 8 * SOON, "{late:?}: {:?}", start.elapsed());
        assert_eq!(world.sent.sent(), [], "{late:?}");
        stop.join().unwrap();
    }
}

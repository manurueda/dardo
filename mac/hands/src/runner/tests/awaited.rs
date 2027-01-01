//! An app that comes late to the front. What is typed next is for that one, and goes to
//! nobody else: often a terminal is there still, with an agent in it that takes a text
//! for an order.

use super::again::{BROWSER, NEWS, PLAN, browsing, drive};
use super::*;

const TERMINAL: i32 = 700;
/// What some apps start, before they end.
const SECOND: i32 = 701;
/// It has no place in the Dock, and no window.
const HELPER: i32 = 900;
/// macOS asks in its windows.
const ASKS: i32 = 901;
const FINDER: i32 = 902;
const LOGIN_WINDOW: i32 = 903;

type Happens = fn(&FakeDesk);

/// The terminal is in front. Chat runs behind it, and can open.
fn with_a_terminal() -> World {
    let world = world();
    world.desk.open_app(TERMINAL, "Terminal", "com.apple.Terminal");
    world.desk.open_window(3, TERMINAL, WINDOW);
    world.chat_opens();
    world
}

/// A line has opened Chat, and this happened as soon as it did.
fn opened(happens: Happens) -> World {
    let mut world = with_a_terminal();
    let desk = world.desk.clone();
    let mut happens = Some(happens);
    world.mac.then(move || match happens.take() {
        Some(happens) => happens(&desk),
        None => desk.bring_forward(CHAT),
    });
    assert!(world.open("Chat", &drive()).is_ok());
    world
}

/// The same, and the terminal has the front again.
fn lost() -> World {
    let world = opened(comes);
    world.desk.bring_forward(TERMINAL);
    world
}

fn comes(desk: &FakeDesk) {
    desk.open_window(CHATS, CHAT, WINDOW);
    desk.bring_forward(CHAT);
}

/// macOS can be a second late to say who is in front.
fn has_the_keys(desk: &FakeDesk) {
    desk.open_window(CHATS, CHAT, WINDOW);
    desk.say_who_types(Ok(Some(CHAT)));
}

fn starts(desk: &FakeDesk) {
    desk.quit(CHAT);
    desk.open_app(CHAT, "Chat", "org.example.chat");
}

/// It has the front, and no place in the Dock yet.
fn shows_nothing(desk: &FakeDesk) {
    desk.leave_the_dock(CHAT);
    desk.bring_forward(CHAT);
}

fn starts_another(desk: &FakeDesk) {
    desk.quit(CHAT);
    desk.open_app(SECOND, "Second", "org.example.second");
}

fn hands_over(desk: &FakeDesk) {
    desk.quit(CHAT);
    desk.bring_forward(NOTES);
}

fn nobody_sees_who_is_in_front(desk: &FakeDesk) {
    desk.open_app(HELPER, "Mouse", "org.example.mouse");
    desk.leave_the_dock(HELPER);
}

fn names_nobody_yet(desk: &FakeDesk) {
    desk.open_app(LOGIN_WINDOW, "loginwindow", "com.apple.loginwindow");
    desk.leave_the_dock(LOGIN_WINDOW);
    desk.bring_forward(LOGIN_WINDOW);
}

/// Each goes to the app in front.
fn keys() -> [Action; 4] {
    [
        text("Call the plumber"),
        Action::Press(vec!["return"]),
        Action::Press(vec!["cmd", "n"]),
        Action::Hold("shift"),
    ]
}

/// All at the same time, for some have to wait.
fn each<T: Copy + Send>(ways: &[T], check: impl Fn(T) + Sync) {
    let check = &check;
    thread::scope(|all| {
        for way in ways {
            let way = *way;
            all.spawn(move || check(way));
        }
    });
}

fn who_gets_the_keys(world: &World) -> Option<i32> {
    crate::echo::app_of(&*world.desk, To::System)
}

impl World {
    fn goes_at_once(&mut self, order: Order, scope: &Scope, why: &str) {
        let start = Instant::now();
        let done = self.run(order, scope);
        assert!(done.is_ok(), "{why}: {done:?}");
        assert!(start.elapsed() < SHOWS_WITHIN, "{why}: {:?}", start.elapsed());
    }

    /// Nothing goes out, and nobody waits any more.
    fn refuses(&mut self, action: Action, why: &str) {
        self.refuses_for("Chat is not in front", Order::Act(action), why);
    }

    fn refuses_for(&mut self, reason: &str, order: Order, why: &str) {
        let start = Instant::now();
        let refused = self.run(order, &drive()).unwrap_err();
        let expected = format!("open_timeout: {reason}");
        assert!(refused.error.starts_with(&expected), "{why}: {refused:?}");
        assert_eq!(self.sent.sent(), [], "{why}");
        assert!(start.elapsed() < SHOWS_WITHIN, "{why}: {:?}", start.elapsed());
    }
}

#[test]
fn an_app_has_opened_once_the_keys_go_there() {
    let nothing: Happens = |_| {};
    let ways: [(&str, Happens, Happens); 5] = [
        ("it runs", nothing, comes),
        ("it shows no window", nothing, |desk| desk.bring_forward(CHAT)),
        ("it starts", starts_behind, comes),
        ("macOS is late to say so", nothing, has_the_keys),
        ("it had no place in the Dock yet", shows_nothing, comes),
    ];
    each(&ways, |(why, before, then)| {
        let mut world = with_a_terminal();
        let desk = world.desk.clone();
        world.mac.then(move || before(&desk));
        let desk = world.desk.clone();
        let came = thread::spawn(move || {
            // Until then an app was open, whether it was there or not.
            thread::sleep(SHOWS_WITHIN + 10 * LOOK);
            then(&desk);
            Instant::now()
        });
        let start = Instant::now();
        let done = world.open("Chat", &drive()).unwrap();
        assert_eq!(
            (who_gets_the_keys(&world), done.stayed_behind),
            (Some(CHAT), false),
            "{why}"
        );
        assert!(
            done.at > start + SHOWS_WITHIN,
            "{why}: an older picture does not show it"
        );
        assert!(done.at < came.join().unwrap(), "{why}: a newer one does");
        world.goes_at_once(Order::Act(text("Call the plumber")), &drive(), why);
    });
}

fn starts_behind(desk: &FakeDesk) {
    starts(desk);
    desk.bring_forward(TERMINAL);
}

#[test]
fn nothing_is_typed_when_it_does_not_come() {
    let mut world = with_a_terminal();
    let start = Instant::now();
    // The brain looks for no name of the next line then.
    assert!(world.open("Chat", &drive()).unwrap().stayed_behind);
    assert!(start.elapsed() > 5 * SHOWS_WITHIN, "it could still come");
    for key in keys() {
        world.refuses(key, "it did not come");
    }
    let menu = Order::Choose("File > New".into());
    world.refuses_for("Chat is not in front", menu, "a menu of the terminal");
    comes(&world.desk);
    world.goes_at_once(Order::Act(text("Call the plumber")), &drive(), "now it has");
}

/// A panel had the keys, such as one that opens apps by their names.
#[test]
fn what_was_under_a_panel_gets_nothing_that_is_for_an_app_that_ended() {
    let mut world = with_a_terminal();
    world.desk.open_app(HELPER, "Launcher", "org.example.launcher");
    world.desk.leave_the_dock(HELPER);
    world.desk.say_who_types(Ok(Some(HELPER)));
    let desk = world.desk.clone();
    world.mac.then(move || {
        desk.quit(CHAT);
        desk.say_who_types(Ok(Some(TERMINAL)));
    });
    assert!(world.open("Chat", &drive()).is_ok());
    for key in keys() {
        world.refuses(key, "it ended");
    }
}

/// macOS gives its place to the one before, or to the Finder. Nobody hands over to that.
#[test]
fn the_finder_gets_nothing_that_is_for_an_app_that_broke() {
    let mut world = with_a_terminal();
    world.desk.open_app(FINDER, "Finder", "com.apple.finder");
    world.desk.bring_forward(TERMINAL);
    let desk = world.desk.clone();
    world.mac.then(move || {
        desk.quit(CHAT);
        desk.bring_forward(FINDER);
    });
    assert!(world.open("Chat", &drive()).is_ok());
    for key in keys() {
        world.refuses(key, "it broke");
    }
}

/// A line has opened Chat, and that ended. This happened too, and then a helper that nobody sees
/// took the front: who types gives it back to the app that they see.
fn ended_under_a_helper(front: i32, happens: Happens) -> World {
    let mut world = with_a_terminal();
    world.desk.open_app(FINDER, "Finder", "com.apple.finder");
    world.desk.bring_forward(front);
    let desk = world.desk.clone();
    let mut has_ended = false;
    world.mac.then(move || {
        if has_ended {
            let seen = (&*desk as &dyn Desk).front().unwrap();
            return desk.bring_forward(seen.pid);
        }
        has_ended = true;
        desk.quit(CHAT);
        happens(&desk);
        nobody_sees_who_is_in_front(&desk);
    });
    assert!(world.open("Chat", &drive()).is_ok());
    world
}

#[test]
fn nothing_goes_to_the_app_before_by_way_of_a_helper() {
    // The Finder has no window, so they see the terminal there as well.
    each(&[TERMINAL, FINDER], |front| {
        let mut world = ended_under_a_helper(front, |_| {});
        for key in keys() {
            world.refuses(key, "nothing has come");
        }
    });
    for key in keys() {
        let mut world = ended_under_a_helper(TERMINAL, |desk| desk.open_window(4, NOTES, WINDOW));
        world.goes_at_once(Order::Act(key), &drive(), "it handed over to one that runs");
    }
}

/// macOS has not said yet who is in front when the second one is asked for.
#[test]
fn what_was_there_before_two_that_ended_gets_nothing() {
    let ways: [(&str, Happens); 3] = [
        ("macOS still names the first one", |desk| {
            desk.say_who_types(Ok(Some(CHAT)));
        }),
        ("macOS names nobody", |_| {}),
        ("macOS names its login window", names_nobody_yet),
    ];
    each(&ways, |(why, first)| {
        let mut world = with_a_terminal();
        let desk = world.desk.clone();
        let mut first = Some(first);
        world.mac.then(move || {
            desk.bring_forward(CHAT);
            desk.quit(CHAT);
            match first.take() {
                Some(first) => first(&desk),
                None => {
                    desk.bring_forward(TERMINAL);
                    desk.say_who_types(Ok(Some(TERMINAL)));
                }
            }
        });
        for _ in 0..2 {
            assert!(world.open("Chat", &drive()).is_ok(), "{why}");
        }
        for key in keys() {
            world.refuses(key, why);
        }
    });
}

#[test]
fn nothing_is_typed_once_it_has_left_the_front() {
    let ways: [(&str, Happens); 8] = [
        ("the one before is there again", |desk| desk.bring_forward(TERMINAL)),
        ("and macOS is late to say so", |desk| {
            desk.say_who_types(Ok(Some(TERMINAL)))
        }),
        ("it has ended", |desk| {
            desk.quit(CHAT);
            desk.bring_forward(TERMINAL);
        }),
        ("it has ended, and macOS still names it", |desk| {
            desk.quit(CHAT);
            desk.say_who_types(Ok(Some(CHAT)));
        }),
        ("it has ended, and nobody is in front yet", |desk| {
            desk.quit(CHAT);
            names_nobody_yet(desk);
        }),
        ("another app has come", |desk| desk.bring_forward(NOTES)),
        ("the one before has the keys", |desk| {
            desk.bring_forward(TERMINAL);
            desk.say_who_types(Ok(Some(TERMINAL)));
        }),
        ("it shows nothing any more", |desk| {
            desk.close_window(CHATS);
            shows_nothing(desk);
        }),
    ];
    each(&ways, |(why, happens)| {
        let mut world = opened(comes);
        happens(&world.desk);
        for key in keys() {
            world.refuses(key, why);
        }
        starts(&world.desk);
        comes(&world.desk);
        world.desk.say_who_types(Ok(Some(CHAT)));
        world.goes_at_once(Order::Act(text("Call the plumber")), &drive(), why);
    });
}

/// Whether the app may use the microphone, for one.
#[test]
fn no_key_answers_what_macos_asks() {
    let ways: [(&str, Happens); 4] = [
        ("over its window", comes),
        ("before it has one", |desk| desk.bring_forward(CHAT)),
        ("before it is there", |desk| desk.bring_forward(TERMINAL)),
        ("under a helper", nobody_sees_who_is_in_front),
    ];
    each(&ways, |(why, front)| {
        let mut world = with_a_terminal();
        let desk = world.desk.clone();
        world.mac.then(move || {
            desk.open_app(ASKS, "UserNotificationCenter", "com.apple.UserNotificationCenter");
            desk.leave_the_dock(ASKS);
            // The question has the keys, and not the front.
            front(&desk);
            desk.open_window(4, ASKS, WINDOW);
            desk.say_who_types(Ok(Some(ASKS)));
        });
        let start = Instant::now();
        assert!(world.open("Chat", &drive()).is_ok());
        assert!(
            start.elapsed() < 2 * SHOWS_WITHIN,
            "{why}: nothing comes before the answer"
        );
        for key in keys() {
            let key = Order::Act(key);
            world.refuses_for("macOS asks the user something first", key, why);
        }
        world.desk.quit(ASKS);
        comes(&world.desk);
        world.desk.say_who_types(Ok(Some(CHAT)));
        world.goes_at_once(Order::Act(text("Call the plumber")), &drive(), why);
    });
}

/// As before there was anything to wait for.
#[test]
fn what_is_there_gets_its_keys_at_once() {
    let ways: [(&str, Happens); 13] = [
        ("it has a window", comes),
        ("it has none", |desk| desk.bring_forward(CHAT)),
        ("it starts", |desk| {
            starts(desk);
            comes(desk);
        }),
        ("macOS is late to say so", has_the_keys),
        ("it starts another", |desk| {
            desk.open_app(SECOND, "Second", "org.example.second")
        }),
        ("it starts another and ends", starts_another),
        ("it starts again as another user", |desk| {
            starts_another(desk);
            desk.run_as_another_user(SECOND);
        }),
        ("it hands over to one that runs", hands_over),
        ("nobody sees who took the front from it", |desk| {
            comes(desk);
            nobody_sees_who_is_in_front(desk);
        }),
        ("it asks something over its window", |desk| {
            comes(desk);
            desk.open_window(4, CHAT, WINDOW);
        }),
        ("a panel over it has the keys", |desk| {
            desk.open_app(HELPER, "Launcher", "org.example.launcher");
            desk.leave_the_dock(HELPER);
            comes(desk);
            desk.say_who_types(Ok(Some(HELPER)));
        }),
        ("it brings itself up to date and starts again", |desk| {
            comes(desk);
            starts(desk);
            comes(desk);
        }),
        ("the one before has ended", |desk| {
            comes(desk);
            desk.quit(TERMINAL);
        }),
    ];
    each(&ways, |(why, happens)| {
        for key in keys() {
            let mut world = opened(happens);
            world.goes_at_once(Order::Act(key), &drive(), why);
            assert!(world.sent.sent().iter().all(|(_, to)| *to == To::System), "{why}");
        }
    });
    let was_in_front: [(&str, Happens); 2] = [
        ("it was in front", |_| {}),
        ("it was in front, and a helper took that", nobody_sees_who_is_in_front),
    ];
    each(&was_in_front, |(why, happens)| {
        for key in keys() {
            let mut world = with_a_terminal();
            let desk = world.desk.clone();
            world.mac.opens_in(TERMINAL, "Terminal");
            world.mac.then(move || desk.bring_forward(TERMINAL));
            world.goes_at_once(Order::Open("Chat".into()), &drive(), why);
            happens(&world.desk);
            world.goes_at_once(Order::Act(key), &drive(), why);
        }
    });
}

/// It ran before, and its windows are those of the app. It can be in front already.
#[test]
fn a_program_in_the_folder_of_the_app_is_the_app() {
    let ways = [(TERMINAL, false), (HELPER, false), (TERMINAL, true)];
    each(&ways, |(front, is_an_app_by_itself)| {
        let mut world = with_a_terminal();
        let desk = world.desk.clone();
        desk.open_app(HELPER, "Chat Windows", "org.example.chat.windows");
        desk.lies_at(HELPER, "/Applications/Chat.app/Contents/Chat Windows.app".as_ref());
        desk.open_window(4, HELPER, WINDOW);
        if !is_an_app_by_itself {
            desk.leave_the_dock(HELPER);
        }
        desk.bring_forward(front);
        world.mac.then(move || desk.bring_forward(HELPER));
        let start = Instant::now();
        let done = world.open("Chat", &drive()).unwrap();
        assert_eq!(done.stayed_behind, is_an_app_by_itself);
        if is_an_app_by_itself {
            return world.refuses(text("Call the plumber"), "it is not the app that was opened");
        }
        assert!(start.elapsed() < 2 * SHOWS_WITHIN, "{:?}", start.elapsed());
        world.goes_at_once(Order::Act(text("Call the plumber")), &drive(), "it is there");
    });
}

/// The browser is in front already, with another page that may have the caret.
#[test]
fn the_page_before_gets_nothing_that_is_typed_after_a_link() {
    let ways = [(0, NEWS), (30, NEWS), (0, PLAN)];
    each(&ways, |(slow, link)| {
        for key in keys() {
            let (mut world, web) = browsing();
            world.desk.bring_forward(BROWSER);
            web.inside().slow = slow;
            assert!(world.open(link, &drive()).is_ok());
            let on = Arc::new(OnceLock::new());
            let (told, browser) = (on.clone(), web.clone());
            world.sent.after(1, move || {
                let _ = told.set(browser.shows());
            });
            world.goes_at_once(Order::Act(key), &drive(), link);
            assert_eq!(on.get().map(String::as_str), Some(link));
        }
    });
}

/// The window of Chat with the keys, which says that it has this file.
fn has_file(desk: &FakeDesk, path: &str) {
    let window = FakeElement::new("AXWindow").of(CHAT);
    let window = window.with("AXDocument", Attribute::Text(format!("file://{path}")));
    let app = FakeElement::new("AXApplication").of(CHAT);
    desk.describe(CHAT, app.with("AXFocusedWindow", Attribute::Element(window)));
}

/// Chat shows another file, and is in front or comes there. This happens a moment later.
fn opened_over_another(is_in_front: bool, happens: Happens) -> World {
    let mut world = with_a_terminal();
    world.desk.open_window(CHATS, CHAT, WINDOW);
    world.desk.bring_forward(if is_in_front { CHAT } else { TERMINAL });
    has_file(&world.desk, "/Users/me/notes/old.pdf");
    world.opens_late(|desk| desk.bring_forward(CHAT), SHOWS_WITHIN / 4, happens);
    world
}

impl World {
    /// A file, with something that happens at once and something that happens later.
    fn opens_late(&mut self, at_once: Happens, after: Duration, happens: Happens) {
        self.mac.knows(PDF, pdf());
        let desk = self.desk.clone();
        self.mac.then(move || {
            at_once(&desk);
            let desk = desk.clone();
            thread::spawn(move || {
                thread::sleep(after);
                happens(&desk);
            });
        });
        assert!(self.open(PDF, &drive()).is_ok());
    }

    /// The next keys go out once this is so.
    fn gets_keys_once(&mut self, is_so: fn(&FakeDesk) -> bool, key: Action, why: &str) {
        let was_so = Arc::new(OnceLock::new());
        let (told, desk) = (was_so.clone(), self.desk.clone());
        self.sent.after(1, move || {
            let _ = told.set(is_so(&desk));
        });
        assert!(self.act(key, &drive()).is_ok(), "{why}");
        assert_eq!(was_so.get(), Some(&true), "{why}");
    }
}

fn says_it_has_the_plan(desk: &FakeDesk) -> bool {
    let window = desk.elements(CHAT).element("AXFocusedWindow");
    let document = window.and_then(|window| window.text("AXDocument"));
    document.is_some_and(|document| document.ends_with("plan.pdf"))
}

/// It opens late, and the other one is there with its caret meanwhile.
#[test]
fn the_file_before_gets_nothing_that_is_typed_after_another() {
    let same_window: Happens = |desk| has_file(desk, "/Users/me/notes/plan.pdf");
    let other_window: Happens = |desk| desk.open_window(12, CHAT, WINDOW);
    let has_come = |desk: &FakeDesk| says_it_has_the_plan(desk) || desk.windows().iter().any(|window| window.id == 12);
    let ways = [
        ("in the same window", true, same_window),
        ("in one of its own", true, other_window),
        ("its app was behind", false, other_window),
    ];
    each(&ways, |(why, is_in_front, happens)| {
        for key in keys() {
            let mut world = opened_over_another(is_in_front, happens);
            world.gets_keys_once(has_come, key, why);
        }
    });
}

/// Safari shows a new window or tab a moment before the page is in it, and what is typed there is
/// lost. When it has to start as well that takes longer than a second.
#[test]
fn a_browser_shows_the_file_before_anything_is_typed() {
    let no_window: Happens = |desk| desk.close_window(CHATS);
    let not_there: Happens = |desk| desk.quit(CHAT);
    let ways = [
        ("it has no window", no_window, SHOWS_WITHIN / 4),
        ("it has to start", not_there, SHOWS_WITHIN + SHOWS_WITHIN / 4),
    ];
    each(&ways, |(why, before, after)| {
        let mut world = with_a_terminal();
        world.mac.browses_with("/Applications/Chat.app");
        before(&world.desk);
        let empty: Happens = |desk| {
            if desk.apps().iter().all(|app| app.pid != CHAT) {
                desk.open_app(CHAT, "Chat", "org.example.chat");
            }
            comes(desk);
        };
        world.opens_late(empty, after, |desk| has_file(desk, "/Users/me/notes/plan.pdf"));
        world.gets_keys_once(says_it_has_the_plan, text("hi"), why);
    });
}

/// Nobody loses a key where nobody says which file is there, and nobody waits for what is.
#[test]
fn a_file_that_nobody_tells_of_is_waited_for_a_second() {
    let nothing: Happens = |_| {};
    let mut world = opened_over_another(true, nothing);
    let start = Instant::now();
    assert!(world.act(text("hi"), &drive()).is_ok());
    assert!(start.elapsed() < 2 * SHOWS_WITHIN);
    assert_eq!(world.sent.sent(), [(Input::Text("hi".into()), To::System)]);

    let mut world = opened_over_another(true, nothing);
    has_file(&world.desk, "/Users/me/notes/plan.pdf");
    let start = Instant::now();
    assert!(world.act(text("hi"), &drive()).is_ok());
    assert!(start.elapsed() < SHOWS_WITHIN / 2, "it is there already");
}

/// It lives in the menu bar, or shows a panel that nobody can tell from others. What is typed
/// can be for the app in front.
#[test]
fn nobody_waits_for_an_app_without_a_place_in_the_dock() {
    let ways: [Happens; 2] = [|_| {}, |desk| desk.say_who_types(Ok(Some(HELPER)))];
    each(&ways, |happens| {
        let mut world = with_a_terminal();
        world.desk.open_app(HELPER, "Launcher", "org.example.launcher");
        world.desk.leave_the_dock(HELPER);
        world.desk.bring_forward(TERMINAL);
        world.mac.opens(Opened {
            pid: HELPER,
            name: "Launcher".into(),
            in_dock: false,
            window: None,
        });
        let desk = world.desk.clone();
        world.mac.then(move || happens(&desk));
        let start = Instant::now();
        assert!(world.open("Chat", &drive()).is_ok());
        assert!(start.elapsed() < 2 * SHOWS_WITHIN, "nothing comes");
        for key in keys() {
            world.goes_at_once(Order::Act(key), &drive(), "nothing comes");
        }
    });
}

#[test]
fn what_is_not_for_the_app_in_front_goes_out_all_the_same() {
    let press = |keys: &[Key]| Order::Act(Action::Press(keys.to_vec()));
    let click = |button, count| {
        let at = INSIDE;
        Order::Act(Action::Click { at, button, count })
    };
    let drag = Action::Drag {
        from: INSIDE,
        to: OUTSIDE,
    };
    let scroll = Action::Scroll {
        at: INSIDE,
        by: (0.0, 30.0),
        reach: None,
    };
    // Whether the next keys are for what the line has brought to the front.
    let lines = [
        (click(Button::Left, 1), true),
        (click(Button::Left, 2), true),
        (click(Button::Right, 1), true),
        (Order::Act(drag), true),
        (press(&["cmd", "space"]), true),
        (press(&["rightcmd", "tab"]), true),
        (press(&["cmd", "shift", "tab"]), true),
        (press(&["volumeup"]), false),
        (press(&["cmd", "shift", "3"]), false),
        (Order::Act(Action::Move(INSIDE)), false),
        (Order::Act(scroll), false),
        (Order::Act(Action::Release("shift")), false),
        (Order::Act(Action::ReleaseAll), false),
        (Order::Copy(PNG.into()), false),
    ];
    for (nth, (line, leads_there)) in lines.into_iter().enumerate() {
        let mut world = lost();
        let why = format!("line {nth}");
        world.goes_at_once(line, &drive(), &why);
        world.sent.sent();
        match leads_there {
            true => world.goes_at_once(Order::Act(text("hi")), &drive(), &why),
            false => world.refuses(text("hi"), &why),
        }
    }
}

/// The user has stopped it or asks for something else, or its keys go to no app in front.
#[test]
fn what_opened_before_is_nothing_to_wait_for() {
    type Then = fn(&mut World) -> Scope;
    let ways: [(&str, Then); 6] = [
        ("a stop", |world| {
            world.brake.pull();
            drive()
        }),
        ("another request", |world| {
            world.runner.forget();
            drive()
        }),
        ("another app has opened", |world| {
            world.mac.opens_in(TERMINAL, "Terminal");
            world.mac.then(|| {});
            assert!(world.open("Chat", &drive()).is_ok());
            drive()
        }),
        ("only one app", |world| {
            world.desk.bring_forward(NOTES);
            only_notes(Mode::Drive)
        }),
        ("behind the windows", |_| everywhere(Mode::Background)),
        ("a dry run", |_| everywhere(Mode::DryRun)),
    ];
    each(&ways, |(why, then)| {
        for key in keys() {
            // As if nothing had opened.
            let mut world = lost();
            let scope = then(&mut world);
            world.runner.forget();
            let expected = world.act(key.clone(), &scope).map(drop);
            let mut world = lost();
            let scope = then(&mut world);
            let start = Instant::now();
            let done = world.act(key.clone(), &scope).map(drop);
            assert_eq!(done, expected, "{why}: {key:?}");
            assert!(start.elapsed() < SHOWS_WITHIN, "{why}: {key:?}");
        }
    });
}

#[test]
fn whatever_has_opened_gets_the_next_keys_or_nobody_does() {
    let names = [
        "chat",
        "https://example.org/plan",
        PDF,
        "sound settings",
        "dardo history",
    ];
    each(&names, |name| {
        let mut world = with_a_terminal();
        world
            .desk
            .open_app(SETTINGS, "System Settings", "com.apple.systempreferences");
        settings_at(&world.desk, "Sound");
        world.dardo_runs();
        world.desk.bring_forward(TERMINAL);
        world.mac.knows(PDF, pdf());
        world.mac.knows("sound settings", Place::Page(page("Sound", "Sound")));
        let (pid, window) = match name {
            "sound settings" => (SETTINGS, None),
            "dardo history" => (own(), Some(12)),
            _ => (CHAT, None),
        };
        world.mac.opens(Opened {
            pid,
            name: "Chat".into(),
            in_dock: pid == CHAT,
            window,
        });
        let desk = world.desk.clone();
        world.mac.then(move || {
            desk.open_window(12, pid, WINDOW);
            desk.bring_forward(pid);
        });
        assert!(world.open(name, &drive()).is_ok(), "{name}");
        world.desk.bring_forward(TERMINAL);
        world.refuses(text("Call the plumber"), name);
        world.desk.bring_forward(pid);
        let scope = Scope { own: true, ..drive() };
        world.goes_at_once(Order::Act(text("Call the plumber")), &scope, name);
    });
}

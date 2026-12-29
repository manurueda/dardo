//! The whole program as it starts: with the real brain, with the mouse and the
//! keyboard of the user, on a screen that is none. The model is a Claude Code of the
//! test's own, which writes what a test says.

use std::cell::{Cell, RefCell};
use std::fs;
use std::rc::Rc;
use std::thread::{scope, sleep};
use std::time::{Duration, Instant};

use dardo_console::args::Args;
use dardo_console::backend::{GoesOn, Input};
use dardo_console::fakes::{self, FAKE_TERMINAL, FakeDesk, FakeHandles};
use dardo_console::plan::{Button, PlannedEvent};
use dardo_console::privacy::{AxNode, TargetBinding};
use dardo_console::runner::{Opened, System, Words};
use dardo_console::testing::{Home, Room, Script};
use dardo_protocol::Mode;
use dardo_protocol::brain::Platform;

thread_local! {
    /// The screen the program opened last.
    static SCREEN: RefCell<Option<FakeHandles>> = const { RefCell::new(None) };
    /// What was in front at each click.
    static CLICKED: RefCell<Vec<u64>> = const { RefCell::new(vec![]) };
    /// What somebody says while the next text is typed, and how long that takes.
    static SAID_MEANWHILE: RefCell<Option<(Room, &'static str, Duration)>> = const { RefCell::new(None) };
}

/// Hands on this desk.
struct Hands(Box<dyn Input>, Rc<RefCell<FakeDesk>>);

impl Input for Hands {
    fn post(&mut self, events: &[PlannedEvent], mode: Mode, target: Option<TargetBinding>) -> Result<(), String> {
        if events
            .iter()
            .any(|event| matches!(event, PlannedEvent::MouseDown { .. }))
        {
            let front = self.1.borrow().windows.as_ref().and_then(|windows| windows.front);
            CLICKED.with_borrow_mut(|clicked| clicked.extend(front));
        }
        self.0.post(events, mode, target)
    }
    fn post_while(
        &mut self,
        events: &[PlannedEvent],
        mode: Mode,
        target: Option<TargetBinding>,
        goes_on: GoesOn<'_>,
    ) -> Result<(), String> {
        if events.iter().any(|event| matches!(event, PlannedEvent::Unicode { .. }))
            && let Some((room, words, takes)) = SAID_MEANWHILE.take()
        {
            room.says(words);
            let began = Instant::now();
            while began.elapsed() < takes {
                sleep(Duration::from_millis(5));
                goes_on()?;
            }
        }
        self.post(events, mode, target)
    }
    fn held(&self) -> Vec<String> {
        self.0.held()
    }
    fn release_all(&mut self) -> Result<Vec<String>, String> {
        self.0.release_all()
    }
    fn let_go(&mut self) -> Result<Vec<String>, String> {
        self.0.let_go()
    }
}

const SYSTEM: System = System {
    name: "dardo-test",
    platform: Platform::Linux,
    words: |_| Words::USUAL,
    open,
};

/// The app that `--private` names.
const APP: TargetBinding = TargetBinding { pid: 42, start_time: 7 };

/// A mail with four buttons.
fn open(args: &Args) -> Result<Opened, String> {
    let target = args.private.is_some().then_some(APP);
    let (mut backends, screen) = fakes::backends(target);
    backends.input = Box::new(Hands(backends.input, screen.desk.clone()));
    let button = |(top, title): (i64, &str)| AxNode {
        role: "button".into(),
        title: Some(title.into()),
        enabled: true,
        owner: target,
        rect: [600, top, 80, 30],
        ..AxNode::default()
    };
    let buttons = [(300, "Send"), (340, "Delete"), (380, "Pay now"), (420, "Search")];
    *screen.tree.borrow_mut() = buttons.map(button).into();
    SCREEN.set(Some(screen));
    Ok(Opened {
        backends,
        target,
        user: Box::new(|| Ok(vec![])),
    })
}

const SEND: &str = "click 640 315";
const DELETE: &str = "click 640 355";
const PAY: &str = "click 640 395";
const SEARCH: &str = "click 640 435";
/// Where the system knows of nothing.
const SOMEWHERE: &str = "click 100 100";

/// The model writes this line for what the user asked for: how often the mouse was
/// pressed, and what stood in the terminal for them.
fn clicks(asked: &str, line: &str, reply: &str) -> (usize, Vec<String>) {
    let home = Home::new(
        env!("CARGO_BIN_EXE_dardo-console-fixture-claude"),
        &[line, "done \"That is all\""],
    );
    let mut user = Script::new([]).replying([reply]);
    // Whether it is true is another matter.
    let _ = home.does(&SYSTEM, asked, &mut user);
    let is_press = |event: &PlannedEvent| matches!(event, PlannedEvent::MouseDown { .. });
    let presses = SCREEN.with_borrow(|screen| {
        let posted = screen.as_ref().expect("a screen that was opened").posted.borrow();
        posted.iter().filter(|(_, event)| is_press(event)).count()
    });
    (presses, user.shown)
}

/// What goes out to the one app that they share, when the model would write this
/// line.
fn with_one_app(asked: &str, line: &str) -> Vec<PlannedEvent> {
    let home = Home::new(
        env!("CARGO_BIN_EXE_dardo-console-fixture-claude"),
        &[line, "done \"That is all\""],
    );
    let (told, end) = home.run(&SYSTEM, Mode::Drive, &["--private", "Mail", "--text", asked]);
    assert_eq!(end, Ok(()), "{told:?}");
    SCREEN.with_borrow(|screen| {
        let posted = screen.as_ref().expect("a screen that was opened").posted.borrow();
        posted.iter().map(|(_, event)| event.clone()).collect()
    })
}

/// 0.5.7 asked nobody who should think: it took the first that works, and wrote down to whom they agreed.
#[test]
fn after_an_update_whoever_has_claude_is_asked_for_a_task_and_for_nothing_else() {
    let home = Home::new(
        env!("CARGO_BIN_EXE_dardo-console-fixture-claude"),
        &["DONE That is all."],
    );
    let agreed = r#"{"accepted":["Anthropic","your mouse and keyboard"]}"#;
    let mut user = Script::new(["try it", "exit"]);
    assert_eq!(home.starts_again(&SYSTEM, agreed, &mut user), Ok(()));
    let looks = SCREEN.with_borrow(|screen| screen.as_ref().expect("a screen that was opened").looks.get());
    assert!(!looks, "it waits for them to say what to do");
    assert_eq!(user.asked, ["\nWhat should Dardo do?"; 2]);
    let note = "note: you named no model, so this uses claude-code:";
    assert!(user.told[0].starts_with(note), "{:?}", user.told);
    assert!(user.told.iter().any(|told| told == "That is all."), "{:?}", user.told);
}

/// From the words to the click. It goes where a model would click, and no model has
/// a part in it.
#[test]
fn with_one_app_the_name_of_a_button_is_enough() {
    // The brain waits 0.3 s for the list, and a busy computer can take longer.
    let by_its_name = (0..3)
        .map(|_| with_one_app("press Search", "done \"Nobody had to ask me\""))
        .find(|clicks| !clicks.is_empty());
    assert_eq!(by_its_name, Some(with_one_app("look for the mail from Ana", SEARCH)));
}

#[test]
fn what_they_said_not_to_do_waits_for_their_yes() {
    let asked = "Write to Ana, but do not send it yet";
    for (reply, presses) in [("no", 0), ("yes", 1)] {
        assert_eq!(
            clicks(asked, SEND, reply),
            (presses, vec!["Send it? yes or no:".into()]),
            "{reply}"
        );
    }
}

#[test]
fn what_they_did_not_ask_for_is_announced_and_money_waits() {
    let asked = "look for the mail from Ana";
    let delete = "Delete it in 5 s. Type no to stop it.";
    assert_eq!(clicks(asked, DELETE, "no"), (0, vec![delete.into()]));
    assert_eq!(clicks(asked, DELETE, "ok"), (1, vec![delete.into()]));
    assert_eq!(
        clicks(asked, PAY, "no"),
        (0, vec!["Make the payment? Say “yes, pay” or no:".into()])
    );
    assert_eq!(clicks(asked, SEARCH, "no"), (1, vec![]));
}

/// "Send it" is a yes to Send, and to nothing else.
#[test]
fn what_they_asked_for_goes_without_a_word_and_nothing_with_it() {
    let asked = "send Bob the report";
    assert_eq!(clicks(asked, SEND, "no"), (1, vec![]));
    assert_eq!(
        clicks(asked, DELETE, "no"),
        (0, vec!["Delete it in 5 s. Type no to stop it.".into()])
    );
    // It may be any of them.
    assert_eq!(
        clicks(asked, SOMEWHERE, "no"),
        (
            0,
            vec!["Press something that may send in 5 s. Type no to stop it.".into()]
        )
    );
}

/// Somebody writes in an editor, and the terminal is behind it. A page to read has
/// the same role, and of this one the system says that a text goes into it.
fn open_beside_an_editor(args: &Args) -> Result<Opened, String> {
    open_beside(args, "editor", ("document", "Text Editor"), true)
}

/// They work in this app, and this in it has the keys.
fn open_beside(args: &Args, app: &str, (role, title): (&str, &str), takes_text: bool) -> Result<Opened, String> {
    const ITS_WINDOW: u64 = 7;
    let opened = open(args)?;
    SCREEN.with_borrow(|screen| {
        let screen = screen.as_ref().expect("a screen that was opened");
        *screen.focus.borrow_mut() = Some(AxNode {
            role: role.into(),
            title: Some(title.into()),
            enabled: true,
            rect: [0, 0, 500, 700],
            takes_text: Some(takes_text),
            ..AxNode::default()
        });
        let mut desk = screen.desk.borrow_mut();
        desk.terminal = Some(FAKE_TERMINAL);
        desk.shows(ITS_WINDOW, app, "A note");
        desk.windows.as_mut().expect("windows").front = Some(ITS_WINDOW);
    });
    Ok(opened)
}

/// The same, and the app is busy.
fn open_late(args: &Args, app: &str, has_the_keys: (&str, &str), takes_text: bool) -> Result<Opened, String> {
    let opened = open_beside(args, app, has_the_keys, takes_text)?;
    SCREEN.with_borrow(|screen| {
        let screen = screen.as_ref().expect("a screen that was opened");
        screen.takes.set(Duration::from_millis(400));
    });
    Ok(opened)
}

/// Else a "Delete" whose name comes late would be one that nobody is asked about.
#[test]
fn what_an_app_says_late_is_asked_about_all_the_same() {
    type Opens = fn(&Args) -> Result<Opened, String>;
    let pay: Opens = |args| open_late(args, "shop", ("button", "Pay now"), false);
    let delete: Opens = |args| open_late(args, "mail", ("button", "Delete"), false);
    let mail: Opens = |args| open_late(args, "mail", ("row", "Mail from Ana"), false);
    let chat: Opens = |args| open_late(args, "slack", ("field", "Message Ana"), true);
    let asks = |opens, line, question: &str| {
        let system = System { open: opens, ..SYSTEM };
        // On a busy computer all of it can take longer than the brain waits.
        for _ in 0..5 {
            let home = Home::new(
                env!("CARGO_BIN_EXE_dardo-console-fixture-claude"),
                &[line, "done \"That is all\""],
            );
            let mut user = Script::new([]).replying(["no"]);
            assert_eq!(home.does(&system, "look for the mail from Ana", &mut user), Ok(()));
            let posted = SCREEN.with_borrow(|screen| screen.as_ref().expect("a screen that was opened").posted.take());
            if matches!(&user.shown[..], [one] if one.starts_with(question)) {
                return assert_eq!(posted, [], "{line}");
            }
        }
        panic!("nobody was asked: {line}");
    };
    // Each of them takes some seconds.
    scope(|all| {
        for (opens, line, question) in [
            (mail, DELETE, "Delete it in 5 s."),
            (delete, "press space", "Delete it in 5 s."),
            (mail, "press delete", "Delete “Mail from Ana” in 5 s."),
            (chat, "press enter", "Send the message in 5 s."),
            (pay, "press enter", "Make the payment? "),
        ] {
            all.spawn(move || asks(opens, line, question));
        }
    });
}

/// They are asked about the text, and the model writes no line twice.
#[test]
fn what_comes_after_a_text_of_many_lines_is_done_too() {
    let system = System {
        open: open_beside_an_editor,
        platform: Platform::Windows,
        ..SYSTEM
    };
    let lines = format!("type \"One\\nTwo\"\npress ctrl+s\n{SEARCH}");
    let home = Home::new(
        env!("CARGO_BIN_EXE_dardo-console-fixture-claude"),
        &[&lines, "DONE Written."],
    );
    let mut user = Script::new([]).replying(["ok"]);
    let end = home.does(&system, "try it", &mut user);
    assert_eq!((end, user.shown.len()), (Ok(()), 1), "{:?}", user.told);
    let posted = SCREEN.with_borrow(|screen| screen.as_ref().expect("a screen that was opened").posted.take());
    for done in [
        PlannedEvent::Unicode {
            text: "One\nTwo".into(),
        },
        PlannedEvent::KeyDown { key: "s" },
        PlannedEvent::MouseDown { button: Button::Left },
    ] {
        let is_done = posted.iter().any(|(_, event)| *event == done);
        assert!(is_done, "{done:?} is missing: {:?}", home.heard());
    }
}

/// Somebody sits there with a microphone, and does this for each line that they read:
/// they may say something, and they may type. What they have read once they could.
fn talks(
    settings: &str,
    replies: &[&str],
    plays: impl FnMut(&Room, &str) -> Option<&'static str> + 'static,
) -> Vec<String> {
    talks_with(&[], settings, replies, plays)
}

/// The same with these options.
fn talks_with(
    options: &[&str],
    settings: &str,
    replies: &[&str],
    mut plays: impl FnMut(&Room, &str) -> Option<&'static str> + 'static,
) -> Vec<String> {
    let home = Home::new(env!("CARGO_BIN_EXE_dardo-console-fixture-claude"), replies);
    let file = home.claude.with_extension("toml");
    fs::write(&file, format!("provider = 'claude-code:'\n{settings}")).expect("a file beside it");
    let settings = ["--config", file.to_str().expect("a folder with a plain name")];
    let given = [&settings, options].concat();
    let room = Room::default();
    // Asked for anything else than what to do, they leave it.
    let mut user = Script::new(["exit"]);
    user.room = Some(room.clone());
    let they = room.clone();
    user.plays = Some(Box::new(move |line| plays(&they, line).map(String::from)));
    let end = home.talks(&SYSTEM, &given, &mut user);
    assert_eq!((end, room.is_open()), (Ok(()), false), "{:?}", user.told);
    let start = user.told.iter().position(|line| line.starts_with("Esc twice"));
    user.told.split_off(start.expect("how to stop it") + 1)
}

/// Where the clicks went: into the terminal, or into the window that they work in.
fn clicked() -> Vec<u64> {
    CLICKED.take()
}

const LISTENS: &str = "I am listening. Say what to do, or type it.";

#[test]
fn whoever_says_what_to_do_reads_what_was_understood_and_it_is_done() {
    let told = talks("", &[&format!("{SEARCH}\nDONE")], |room, line| match line {
        LISTENS => {
            room.says("Search for the mail from Ana.");
            None
        }
        "Done" => Some("exit"),
        _ => None,
    });
    assert_eq!(told, [LISTENS, "\n> Search for the mail from Ana.", SEARCH, "Done"]);
    assert_eq!(clicked(), [FAKE_TERMINAL]);
}

/// The brain hears the yes, and sends the click in the same moment. The terminal is in
/// front then, where they read the question.
#[test]
fn after_a_spoken_yes_the_click_goes_where_they_work() {
    let told = talks("", &[&format!("{SEND}\nDONE")], |room, line| match line {
        LISTENS => {
            SCREEN.with_borrow(|screen| {
                let mut desk = screen.as_ref().expect("a screen that was opened").desk.borrow_mut();
                desk.shows(7, "mail", "Ana");
                desk.windows.as_mut().expect("windows").front = Some(7);
            });
            room.says("Write to Ana, but do not send it yet.");
            None
        }
        // Which button it is comes too late from a busy computer.
        "Send it? yes or no:" | "Press something that may send? yes or no:" => {
            room.says("Yes.");
            None
        }
        "Done" => Some("exit"),
        _ => None,
    });
    let written = "\n> Write to Ana, but do not send it yet.";
    assert_eq!(told, [LISTENS, written, "\n> Yes.", SEND, "Done"]);
    assert_eq!(clicked(), [7]);
}

/// They ask for a mail that is not to go out, and the model writes this line. What comes of it when
/// they do this for each line that they read from then on: how often the mouse was pressed, and
/// what they have read.
fn asked_about(
    line: &str,
    answers: impl FnMut(&Room, &str) -> Option<&'static str> + Clone + 'static,
) -> (usize, Vec<String>) {
    // The brain waits 0.3 s to hear what lies there, and a busy computer can take longer.
    for _ in 0..5 {
        let is_late = Rc::new(Cell::new(false));
        let (late, mut answers) = (is_late.clone(), answers.clone());
        let told = talks(
            "",
            &[&format!("{line}\nDONE"), "DONE Left."],
            move |room, line| match line {
                LISTENS => {
                    room.says("Write to Ana, but do not send it yet.");
                    None
                }
                "Done" | "Left." => Some("exit"),
                _ if line.starts_with("Press something that may send") => {
                    late.set(true);
                    Some("no")
                }
                _ => answers(room, line),
            },
        );
        let clicks = clicked().len();
        if !is_late.get() {
            return (clicks, told[2..].to_vec());
        }
    }
    panic!("this computer is too slow to say what lies there");
}

/// A chair, or a key of the keyboard, is written down as "Yes." now and then. The question stays,
/// and whoever does say it is heard.
#[test]
fn a_yes_that_nobody_said_lets_nothing_go() {
    for (line, question, yes) in [
        (SEND, "Send it? ", "Yes."),
        (SEND, "Send it? ", "Yes to all."),
        (DELETE, "Delete it in 5 s", "Yes."),
        (PAY, "Make the payment? ", "Yes, pay."),
    ] {
        let (clicks, told) = asked_about(line, move |room, line| {
            if line.starts_with(question) {
                room.rustles(yes);
                room.says("No.");
            }
            None
        });
        assert_eq!(clicks, 0, "{line} {yes}: {told:?}");
        assert!(!told.contains(&format!("\n> {yes}")), "{told:?}");
        let (clicks, told) = asked_about(line, move |room, line| {
            if line.starts_with(question) {
                room.says(yes);
            }
            None
        });
        assert_eq!(clicks, 1, "{line} {yes}: {told:?}");
    }
}

#[test]
fn a_yes_that_is_said_while_it_is_muted_is_none() {
    let mut nth = 0;
    let (clicks, told) = asked_about(SEND, move |room, line| match line {
        "Send it? yes or no:" => {
            nth += 1;
            (nth == 1).then_some("mute")
        }
        "Listening." => {
            room.says("No.");
            None
        }
        _ if line.starts_with("Muted.") => {
            room.says("Yes.");
            Some("unmute")
        }
        _ => None,
    });
    assert_eq!(
        (clicks, &told[1..]),
        (0, &["Listening.", "\n> No.", "Left."].map(String::from)[..])
    );
}

/// They could not read it yet. The microphone hears them while it types, and the brain hears of that
/// before it asks.
#[test]
fn a_yes_from_before_the_question_is_none_to_it() {
    let lines = format!("type \"Dear Ana\"\n{SEND}\nDONE");
    for options in [&[][..], &["--private", "Mail"]] {
        let told = talks_with(options, "", &[&lines, "DONE Left."], |room, line| match line {
            LISTENS => {
                SAID_MEANWHILE.set(Some((room.clone(), "Yes.", Duration::from_millis(300))));
                room.says("Write to Ana, but do not send it yet.");
                None
            }
            "Done" | "Left." => Some("exit"),
            _ => None,
        });
        assert_eq!(clicked(), [0; 0], "{options:?}: {told:?}");
        assert!(told.contains(&"\n> Yes.".into()), "{told:?}");
    }
}

/// It takes longer than anybody waits, and a click would come after it.
#[test]
fn whoever_says_stop_while_it_types_ends_the_text_there() {
    let lines = format!("type \"Dear Ana\"\n{SEARCH}\nDONE");
    let told = talks("", &[&lines, "DONE Left."], |room, line| match line {
        LISTENS => {
            SAID_MEANWHILE.set(Some((room.clone(), "Stop.", Duration::from_secs(20))));
            room.says("Search for the mail from Ana.");
            None
        }
        "Done" | "Left." | "Stopped" => Some("exit"),
        _ => None,
    });
    // It stops before it has written down why.
    assert_eq!(told[2..], ["Stopped", "\n> Stop."].map(String::from));
    let posted = SCREEN.with_borrow(|screen| screen.as_ref().expect("a screen that was opened").posted.take());
    assert_eq!(posted, []);
}

/// As with a key of a service. They typed for the keys.
#[test]
fn where_nobody_holds_a_conversation_they_say_what_they_would_type() {
    let settings = "live_provider = 'off'\nstt = 'fake:look for the mail from Ana'";
    const CAN: &str = "I can hear you now.";
    const HEARS: &str = "I am listening. Type mute when you have said it.";
    let told = talks(settings, &[SEARCH, "done"], |room, line| match line {
        CAN => Some("unmute"),
        HEARS => {
            room.says("");
            Some("mute")
        }
        "done" => Some("exit"),
        _ => None,
    });
    let said = "\n> look for the mail from Ana";
    assert_eq!(told, [CAN, HEARS, said, "Thinking…", SEARCH, "done"]);
    assert_eq!(clicked(), [FAKE_TERMINAL]);
}

/// They read that nobody heard it, and the task goes on waiting for them.
#[test]
fn with_the_keys_down_a_yes_takes_a_voice_too() {
    let settings = "live_provider = 'off'\nstt = 'fake:yes, pay'";
    let answers = |is_said: bool| {
        let mut nth = 0;
        let told = talks(settings, &[PAY, "done"], move |room, line| match line {
            "I can hear you now." => Some("look for the mail from Ana"),
            "I am listening. Type mute when you have said it." => {
                match is_said {
                    true => room.says(""),
                    false => room.rustles(""),
                }
                Some("mute")
            }
            "No speech heard" => Some("no"),
            "done" => Some("exit"),
            _ if line.starts_with("Make the payment? ") => {
                nth += 1;
                (nth == 1).then_some("unmute")
            }
            _ => None,
        });
        (clicked().len(), told.contains(&"No speech heard".into()))
    };
    assert_eq!([answers(false), answers(true)], [(0, true), (1, false)]);
}

/// Whoever talks with them says it, and it stands in the task, too.
#[test]
fn whoever_can_talk_reads_an_answer_once() {
    let mut nth = 0;
    // The model puts stars around what matters most.
    let told = talks("", &["DONE It is **four**."; 4], move |room, line| {
        nth += usize::from(line == "It is four.");
        match line {
            LISTENS => Some("what is two and two"),
            "It is four." if nth == 1 => {
                room.says("What is two and two?");
                None
            }
            "It is four." => Some("exit"),
            _ => None,
        }
    });
    let said = "\n> What is two and two?";
    assert_eq!(told, [LISTENS, "Thinking…", "It is four.", said, "It is four."]);
}

#[test]
fn whoever_can_talk_can_type_all_the_same() {
    let told = talks("", &[SEARCH, "done"], |_, line| match line {
        LISTENS => Some("look for the mail from Ana"),
        "done" => Some("exit"),
        _ => None,
    });
    assert_eq!(told, [LISTENS, "Thinking…", SEARCH, "done"]);
    assert_eq!(clicked(), [FAKE_TERMINAL]);
}

/// Their key is not for its ears, and what they choose with somebody is no order. They answer once the microphone is
/// closed.
#[test]
fn nobody_hears_them_while_they_choose_who_thinks() {
    let mut nth = 0;
    let told = talks("", &[SEARCH, "done"], move |_, line| {
        nth += usize::from(line == LISTENS);
        match line {
            LISTENS if nth == 1 => Some("dardo use"),
            "Nothing has changed." => Some("look for the mail from Ana"),
            "done" => Some("exit"),
            _ => None,
        }
    });
    assert!(told.iter().any(|line| line == "Nothing has changed."), "{told:?}");
    assert_eq!(told.last().map(String::as_str), Some("done"), "{told:?}");
}

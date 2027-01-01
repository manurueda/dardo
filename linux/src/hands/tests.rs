use std::ops::Range;

use dardo_console::plan::{Mapping, plan};
use dardo_lines::testing::line;

use super::fake::{ALT, CONTROL, ES, Fake, RIGHT_CONTROL, RU, SHIFT, State, US, Window, keyboard};
use super::*;

/// Of the three windows, by where they are: the editor from 0 on, another app
/// from 100 on, and the terminal that Dardo runs in from 200 on.
const EDITOR: u32 = 1;
const OTHER: u32 = 2;
const TERMINAL: u32 = 3;
const SHELL: u32 = 30;

const MILLISECOND: Duration = Duration::from_millis(1);

fn desk() -> Fake {
    let window = |left, pid| Window {
        area: [left, 0, 100, 100],
        pid,
        is_a_terminal: pid == 13,
        read: String::new(),
    };
    let desk = Fake::default();
    desk.0.replace(State {
        keyboard: keyboard([US, ""]),
        front: EDITOR,
        windows: [
            (EDITOR, window(0, 11)),
            (OTHER, window(100, 12)),
            (TERMINAL, window(200, 13)),
        ]
        .into(),
        started_by: Some(vec![SHELL, 13]),
        comes_after: MILLISECOND,
        ..State::default()
    });
    desk
}

fn hands(desk: &Fake) -> Hands<Fake> {
    Hands::new(desk.clone()).unwrap()
}

fn post_to(hands: &mut Hands<Fake>, target: Option<u32>, text: &str) -> Result<(), String> {
    let picture = Mapping {
        region: [0.0, 0.0, 300.0, 100.0],
        frame: [300, 100],
    };
    let target = target.map(|pid| TargetBinding { pid, start_time: 1 });
    let events = plan(&line(text), Some(&picture), &hands.held()).unwrap();
    hands.post(&events, Mode::Drive, target)
}

fn post(hands: &mut Hands<Fake>, text: &str) -> Result<(), String> {
    post_to(hands, None, text)
}

fn code<T>(done: &Result<T, String>) -> Option<NotDone> {
    done.as_ref().err().and_then(|why| NotDone::of(why))
}

#[test]
fn a_text_arrives_as_it_was_written_whatever_the_keyboard_is() {
    let text = "Hola, tú. ¿Año 2? 13 € @ 😀";
    let ru = Locks { layout: 1, caps: false };
    let caps = Locks { layout: 0, caps: true };
    for (layouts, locks) in [
        ([US, ""], Locks::default()),
        ([ES, ""], caps),
        ([US, RU], ru),
        ([RU, US], Locks { layout: 1, caps: true }),
    ] {
        let desk = desk();
        desk.0.borrow_mut().keyboard = keyboard(layouts);
        desk.0.borrow_mut().locks = locks;
        let mut hands = hands(&desk);
        assert_eq!(post(&mut hands, &format!("type \"{text}\\n\"")), Ok(()));
        assert_eq!(desk.text(EDITOR), format!("{text}\n"), "{layouts:?}");
        // And the keyboard is the user's again, once the task is over.
        assert_eq!(desk.0.borrow().locks, locks);
        assert_eq!(hands.let_go(), Ok(vec![]));
        assert_eq!(desk.0.borrow().keyboard, keyboard(layouts));
        // The next one gets its own keys, of the three that are free.
        assert_eq!(post(&mut hands, "type \"€ñ😀\""), Ok(()));
        assert_eq!(desk.text(EDITOR), format!("{text}\n€ñ😀"), "{layouts:?}");
    }
}

#[test]
fn a_shortcut_does_not_depend_on_the_layout() {
    let desk = desk();
    desk.0.borrow_mut().keyboard = keyboard([US, RU]);
    desk.0.borrow_mut().locks.layout = 1;
    assert_eq!(post(&mut hands(&desk), "press control+a"), Ok(()));
    assert_eq!(desk.text(EDITOR), "a");
}

#[test]
fn what_the_agent_holds_is_not_the_users_and_goes_up_again() {
    let desk = desk();
    let mut hands = hands(&desk);
    assert_eq!(post(&mut hands, "hold control"), Ok(()));
    assert_eq!(post(&mut hands, "press a"), Ok(()));
    assert_eq!(post(&mut hands, "hold mouse"), Ok(()));
    assert_eq!(hands.held(), ["control", "mouse_left"]);
    // The user presses Shift, too: that is for them.
    desk.0.borrow_mut().down.push(SHIFT);
    let why = post(&mut hands, "press b");
    assert_eq!(code(&why), Some(NotDone::BadCommand));
    assert_eq!(desk.0.borrow().down, [SHIFT]);
    assert!(desk.0.borrow().buttons.is_empty() && hands.held().is_empty());
    assert_eq!(desk.text(EDITOR), "a");
}

#[test]
fn shift_stays_down_for_whoever_holds_it() {
    let desk = desk();
    let mut hands = hands(&desk);
    assert_eq!(post(&mut hands, "hold shift"), Ok(()));
    assert_eq!(post(&mut hands, "type \"AB\""), Ok(()));
    assert_eq!(desk.0.borrow().down, [SHIFT]);
    assert_eq!(desk.text(EDITOR), "AB");
}

#[test]
fn a_held_key_goes_up_as_it_went_down() {
    let desk = desk();
    let mut hands = hands(&desk);
    assert_eq!(post(&mut hands, "hold a"), Ok(()));
    desk.0.borrow_mut().keyboard = keyboard([RU, ""]);
    assert_eq!(post(&mut hands, "press 1"), Ok(()));
    assert_eq!(hands.release_all(), Ok(vec!["a".into()]));
    assert!(desk.0.borrow().down.is_empty());
}

#[test]
fn a_drag_goes_in_steps_and_back_if_the_user_takes_over() {
    let desk = desk();
    let mut hands = hands(&desk);
    assert_eq!(post(&mut hands, "drag 10 10 90 50"), Ok(()));
    let path = desk.0.borrow_mut().path.split_off(1);
    assert_eq!(path.len(), STEPS as usize);
    assert_eq!((path[0], path[7]), ((20, 15), (90, 50)));

    let soon = desk.0.borrow().clock + STEP * 3;
    desk.0.borrow_mut().user.push(soon);
    assert_eq!(code(&post(&mut hands, "drag 10 10 90 50")), Some(NotDone::Interrupted));
    assert_eq!(desk.0.borrow().pointer, (10, 10), "it drops nothing");
    assert!(desk.0.borrow().buttons.is_empty());
}

#[test]
fn a_text_ends_when_the_user_or_another_window_comes_in_between() {
    let text = "type \"abcdefghilmnopqrstuyz\"";
    for (user, comes, why) in [
        (vec![BETWEEN_CHARACTERS * 4], vec![], NotDone::Interrupted),
        (vec![], vec![(BETWEEN_CHARACTERS * 4, OTHER)], NotDone::OffTargetWindow),
    ] {
        let desk = desk();
        desk.0.borrow_mut().user = user;
        desk.0.borrow_mut().comes = comes;
        let mut hands = hands(&desk);
        assert_eq!(code(&post(&mut hands, text)), Some(why));
        assert_eq!(desk.text(EDITOR), "abcd");
        assert_eq!(desk.text(OTHER), "");
        assert!(desk.0.borrow().down.is_empty());
    }
}

const TEXT: &str = "type \"abcdefgh\"";
/// Three letters of it are out by then, and the fourth is not.
const AFTER_THREE: Duration = Duration::from_millis(17);
const SECOND: Duration = Duration::from_secs(1);

/// The user holds a key for the voice, and maybe another one.
fn holding(holds: &[(u8, Range<Duration>)]) -> Fake {
    let desk = desk();
    desk.0.borrow_mut().holds = holds.to_vec();
    desk
}

/// They say stop, and somebody has to hear that before the text is over.
#[test]
fn a_text_ends_between_two_letters_or_while_it_waits_once_nobody_wants_it() {
    for (holds, typed) in [(vec![], "abcd"), (vec![(CONTROL, Duration::ZERO..SECOND * 5)], "")] {
        let desk = holding(&holds);
        let (mut asked, text) = (
            0,
            PlannedEvent::Unicode {
                text: "abcdefgh".into(),
            },
        );
        let end = hands(&desk).post_while(&[text], Mode::Drive, None, &mut || {
            asked += 1;
            (asked < 5).then_some(()).ok_or("nobody wants it".into())
        });
        assert_eq!((end, desk.text(EDITOR)), (Err("nobody wants it".into()), typed.into()));
        let state = desk.0.borrow();
        assert!(state.down.is_empty() && state.clock < SECOND, "{:?}", state.clock);
    }
}

#[test]
fn a_line_waits_while_the_user_holds_control() {
    for keys in [&[CONTROL][..], &[RIGHT_CONTROL], &[CONTROL, RIGHT_CONTROL]] {
        for down in [Duration::ZERO..SECOND * 5, AFTER_THREE..SECOND * 5] {
            let holds: Vec<_> = keys.iter().map(|key| (*key, down.clone())).collect();
            let desk = holding(&holds);
            assert_eq!(post(&mut hands(&desk), TEXT), Ok(()));
            assert_eq!(desk.text(EDITOR), "abcdefgh");
            assert_eq!(
                desk.0.borrow().with_control,
                [""; 0],
                "none of it goes out as a shortcut"
            );
            let over = desk.0.borrow().clock - down.end;
            assert!(over < SETTLES * 2, "and it goes on at once: {over:?}");
        }
    }
    // Control that the agent itself holds is nothing to wait for.
    let desk = desk();
    let mut hands = hands(&desk);
    assert_eq!(post(&mut hands, "hold control"), Ok(()));
    assert_eq!(post(&mut hands, "press a"), Ok(()));
    assert_eq!(desk.0.borrow().clock, Duration::ZERO);
}

/// The answer that nobody holds it is a moment old when the letter goes out,
/// and a finger can come down just then. Whatever the letter did, the line
/// that had it does not count as done.
#[test]
fn a_letter_that_went_out_with_control_is_told() {
    let mut told = vec![];
    for from in (0..90).map(Duration::from_millis) {
        let desk = holding(&[(CONTROL, from..SECOND)]);
        desk.0.borrow_mut().answers_after = MILLISECOND;
        let end = post(&mut hands(&desk), TEXT);
        let text = desk.text(EDITOR);
        let state = desk.0.borrow();
        match end {
            Ok(()) => assert_eq!((&*text, state.with_control.len()), ("abcdefgh", 0), "{from:?}"),
            Err(why) => {
                assert_eq!(
                    (why, state.with_control.len()),
                    (format!("interrupted: {WITH_CONTROL}"), 1)
                );
                assert!(
                    "abcdefgh".starts_with(&text) && state.down.is_empty(),
                    "{from:?}: {text}"
                );
                told.push(text.len());
            }
        }
    }
    assert_eq!(told, [1, 2, 3, 4, 5, 6, 7, 8], "each of them can be that one");
}

/// Three keys are free here, so the fourth letter has to wait for one of them.
#[test]
fn control_that_comes_while_a_key_is_lent_is_waited_for_too() {
    let desk = holding(&[(CONTROL, BETWEEN_CHARACTERS * 3 + MILLISECOND..SECOND)]);
    assert_eq!(post(&mut hands(&desk), "type \"€ñ😀ü\""), Ok(()));
    assert_eq!(desk.text(EDITOR), "€ñ😀ü");
    assert_eq!(desk.0.borrow().with_control, [""; 0]);
}

#[test]
fn a_drag_waits_too_and_drops_it_where_it_was_to_go() {
    let steps = STEP * u32::from(STEPS);
    // In the second step, and when all that is left is to let go.
    for from in [STEP, steps + TAKES_THE_DROP / 2] {
        let desk = holding(&[(CONTROL, from..SECOND * 5)]);
        // Nobody keeps their hand still meanwhile.
        desk.0.borrow_mut().then = vec![(SECOND, |state| state.pointer = (3, 3))];
        assert_eq!(post(&mut hands(&desk), "drag 10 10 90 50"), Ok(()));
        let state = desk.0.borrow();
        assert_eq!((state.pointer, state.clock > SECOND * 5), ((90, 50), true));
        assert_eq!(state.with_control, [""; 0], "with it the drop makes a copy");
        assert!(state.buttons.is_empty());
    }
}

#[test]
fn a_line_waits_ten_seconds_in_all() {
    let desk = holding(&[(CONTROL, Duration::ZERO..WAITS - LOOKS)]);
    assert_eq!(post(&mut hands(&desk), TEXT), Ok(()));
    // Three times of four seconds: before it begins, and in the middle of it.
    let times = [
        Duration::ZERO..SECOND * 4,
        SECOND * 4 + AFTER_THREE..SECOND * 8,
        SECOND * 8 + AFTER_THREE..SECOND * 12,
    ];
    let desk = holding(&times.map(|time| (CONTROL, time)));
    let mut hands = hands(&desk);
    assert_eq!(post(&mut hands, TEXT), Err(format!("bad_command: {RELEASE}")));
    let (text, clock) = (desk.text(EDITOR), desk.0.borrow().clock);
    assert!("abcdefgh".starts_with(&text) && text.len() < 8, "{text}");
    assert!((WAITS..WAITS + SECOND).contains(&clock), "{clock:?}");
    // The next line has its own.
    desk.0.borrow_mut().holds = vec![(CONTROL, clock..clock + SECOND * 9)];
    assert_eq!(post(&mut hands, "press i"), Ok(()));
}

#[test]
fn whatever_else_the_user_does_ends_a_line_that_waits() {
    for (from, typed) in [(Duration::ZERO, ""), (AFTER_THREE, "abc")] {
        let desk = holding(&[(CONTROL, from..SECOND * 5)]);
        desk.0.borrow_mut().user = vec![SECOND];
        assert_eq!(code(&post(&mut hands(&desk), TEXT)), Some(NotDone::Interrupted));
        assert!(desk.0.borrow().clock < SECOND + SETTLES, "at once");
        assert_eq!(desk.text(EDITOR), typed);
    }
}

#[test]
fn with_another_modifier_nothing_waits() {
    for other in [SHIFT, ALT] {
        // From the start, in the middle of the text, and while it waits
        // already.
        for (from, typed) in [(Duration::ZERO, ""), (AFTER_THREE, "abc"), (SECOND, "abc")] {
            let control = (CONTROL, from.min(AFTER_THREE)..SECOND * 5);
            let desk = holding(&[control, (other, from..SECOND * 5)]);
            assert_eq!(post(&mut hands(&desk), TEXT), Err(format!("bad_command: {RELEASE}")));
            assert!(desk.0.borrow().clock < from + SETTLES, "{other} {from:?}");
            assert_eq!(desk.text(EDITOR), typed);
        }
    }
}

#[test]
fn what_was_written_for_one_window_goes_to_no_other_after_a_wait() {
    for (line, from, typed) in [
        (TEXT, Duration::ZERO, ""),
        (TEXT, AFTER_THREE, "abc"),
        ("click 10 10", Duration::ZERO, ""),
        ("drag 10 10 90 50", STEP, ""),
    ] {
        let desk = holding(&[(CONTROL, from..SECOND * 5)]);
        desk.0.borrow_mut().comes = vec![(SECOND, OTHER)];
        let refused = Err(format!("off_target_window: {ANOTHER_WINDOW}"));
        assert_eq!(post(&mut hands(&desk), line), refused, "{line}");
        assert_eq!((desk.text(EDITOR), desk.text(OTHER)), (typed.into(), "".into()));
        assert!(desk.0.borrow().buttons.is_empty());
    }
    // One that the agent itself has clicked is no other one.
    let desk = holding(&[(CONTROL, MILLISECOND..SECOND)]);
    desk.0.borrow_mut().comes_after = SETTLES / 2;
    let mut hands = hands(&desk);
    assert_eq!(post(&mut hands, "click 110 10"), Ok(()));
    desk.0.borrow_mut().clock = MILLISECOND;
    assert_eq!(post(&mut hands, "click 120 20"), Ok(()));
}

/// What was under it before the wait can be somewhere else after it.
#[test]
fn a_click_that_waited_does_not_go_to_the_own_terminal_either() {
    let desk = holding(&[(CONTROL, Duration::ZERO..SECOND * 5)]);
    let change_places = |state: &mut State| {
        for (window, left) in [(EDITOR, 200), (TERMINAL, 0)] {
            state.windows.get_mut(&window).unwrap().area[0] = left;
        }
    };
    desk.0.borrow_mut().then = vec![(SECOND, change_places)];
    let refused = Err(format!("off_target_window: {NO_CLICKS}"));
    assert_eq!(post(&mut hands(&desk), "click 10 10"), refused);
    assert!(desk.0.borrow().clicks.is_empty());
}

#[test]
fn a_button_is_not_pressed_where_the_user_has_moved_the_pointer() {
    let moved = "interrupted: the user moved the pointer while Dardo waited";
    for (line, ends) in [
        ("hold mouse", Err(moved.into())),
        ("click 10 10", Ok(())),
        (TEXT, Ok(())),
    ] {
        let desk = holding(&[(CONTROL, Duration::ZERO..SECOND * 5)]);
        desk.0.borrow_mut().then = vec![(SECOND, |state| state.pointer = (50, 50))];
        assert_eq!(post(&mut hands(&desk), line), ends, "{line}");
        assert!(!desk.0.borrow().clicks.contains(&(1, (50, 50))));
    }
    let desk = holding(&[(CONTROL, Duration::ZERO..SECOND * 5)]);
    assert_eq!(post(&mut hands(&desk), "hold mouse"), Ok(()), "it stayed there");
}

#[test]
fn keys_wait_for_the_window_that_was_clicked() {
    let desk = desk();
    desk.0.borrow_mut().comes_after = SETTLES / 2;
    let mut hands = hands(&desk);
    assert_eq!(post(&mut hands, "click 110 10"), Ok(()));
    assert_eq!(post(&mut hands, "press a"), Ok(()));
    // One key after another goes at once, but a text waits for what they open.
    let before = desk.0.borrow().clock;
    assert_eq!(post(&mut hands, "press b"), Ok(()));
    assert_eq!(desk.0.borrow().clock, before);
    assert_eq!(post(&mut hands, "type \"c\""), Ok(()));
    assert_eq!(desk.0.borrow().clock, before + SETTLES);
    assert_eq!((desk.text(EDITOR), desk.text(OTHER)), ("".into(), "abc".into()));
}

#[test]
fn keys_wait_for_a_window_manager_that_is_busy() {
    let desk = desk();
    desk.0.borrow_mut().manager_is_busy = SETTLES * 3;
    let mut hands = hands(&desk);
    assert_eq!(post(&mut hands, "click 110 10"), Ok(()));
    assert_eq!(post(&mut hands, "press a"), Ok(()));
    assert_eq!((desk.text(EDITOR), desk.text(OTHER)), ("".into(), "a".into()));
}

#[test]
fn in_private_mode_nothing_reaches_another_app() {
    let desk = desk();
    let mut hands = hands(&desk);
    for line in ["click 110 10", "scroll 110 10 down", "drag 10 10 110 10"] {
        assert_eq!(
            post_to(&mut hands, Some(11), line),
            Err("off_target_window".into()),
            "{line}"
        );
    }
    for line in ["click 10 10", "type \"a\"", "press b"] {
        assert_eq!(post_to(&mut hands, Some(11), line), Ok(()), "{line}");
    }
    desk.0.borrow_mut().front = OTHER;
    for line in ["type \"a\"", "press b"] {
        assert_eq!(
            code(&post_to(&mut hands, Some(11), line)),
            Some(NotDone::OffTargetWindow)
        );
    }
    assert_eq!((desk.text(EDITOR), desk.text(OTHER)), ("ab".into(), "".into()));
    assert_eq!(desk.0.borrow().clicks, [(1, (10, 10))]);
}

#[test]
fn a_mode_without_hands_has_none() {
    let desk = desk();
    let events = [PlannedEvent::Unicode { text: "a".into() }];
    let done = hands(&desk).post(&events, Mode::Background, None);
    assert_eq!(code(&done), Some(NotDone::NotInBackground));
}

/// With this window in front: which of a click there, a text and a key alone do
/// not go out. The words say why.
fn refused(desk: &Fake, hands: &mut Hands<Fake>, window: u32) -> Vec<&'static str> {
    let place = (window - 1) * 100 + 10;
    let there = [
        format!("click {place} 10"),
        "type \"yes\"".into(),
        "press return".into(),
    ];
    desk.0.borrow_mut().front = window;
    let lines = ["click", "type", "press"].into_iter().zip(there);
    let refused = lines.filter(|(_, line)| match post(hands, line) {
        Ok(()) => false,
        Err(why) => {
            let words = if line.starts_with("click") { NO_CLICKS } else { NO_KEYS };
            assert_eq!(why, format!("off_target_window: {words}"));
            true
        }
    });
    refused.map(|(name, _)| name).collect()
}

const ALL: [&str; 3] = ["click", "type", "press"];

#[test]
fn nothing_goes_to_the_terminal_that_dardo_runs_in() {
    let desk = desk();
    let mut hands = hands(&desk);
    assert_eq!(refused(&desk, &mut hands, TERMINAL), ALL);
    assert_eq!(
        code(&post(&mut hands, "drag 10 10 210 10")),
        Some(NotDone::OffTargetWindow)
    );
    assert!(desk.0.borrow().clicks.is_empty() && desk.text(TERMINAL).is_empty());
    // To look further up in it does no harm.
    assert_eq!(post(&mut hands, "scroll 210 10 up"), Ok(()));
    assert_eq!(refused(&desk, &mut hands, EDITOR), [""; 0]);
}

#[test]
fn a_shortcut_of_the_desktop_leads_out_of_the_own_terminal() {
    let desk = desk();
    desk.0.borrow_mut().front = TERMINAL;
    let mut hands = hands(&desk);
    for line in ["press control", "press cmd", "press option+a", "press volumeup"] {
        assert_eq!(post(&mut hands, line), Ok(()), "{line}");
    }
    for line in ["press control+a", "press shift+a", "press escape"] {
        assert_eq!(code(&post(&mut hands, line)), Some(NotDone::OffTargetWindow), "{line}");
    }
    // With one that is held it is a shortcut, too, and without it no more.
    assert_eq!(post(&mut hands, "hold option"), Ok(()));
    assert_eq!(post(&mut hands, "press tab"), Ok(()));
    assert_eq!(post(&mut hands, "release option"), Ok(()));
    assert_eq!(code(&post(&mut hands, "press tab")), Some(NotDone::OffTargetWindow));
}

#[test]
fn another_terminal_is_an_app_like_any_other() {
    let desk = desk();
    desk.0.borrow_mut().windows.get_mut(&OTHER).unwrap().is_a_terminal = true;
    let mut hands = hands(&desk);
    assert_eq!(refused(&desk, &mut hands, OTHER), [""; 0]);
    assert_eq!(refused(&desk, &mut hands, TERMINAL), ALL);
}

#[test]
fn the_panel_that_opened_the_terminal_is_not_it() {
    let desk = desk();
    desk.0.borrow_mut().started_by = Some(vec![SHELL, 13, 12]);
    let mut hands = hands(&desk);
    assert_eq!(refused(&desk, &mut hands, OTHER), [""; 0]);
    assert_eq!(refused(&desk, &mut hands, TERMINAL), ALL);
}

/// Below tmux no program above Dardo has a window.
#[test]
fn the_environment_tells_it_when_no_program_above_does() {
    let desk = desk();
    desk.0.borrow_mut().started_by = Some(vec![SHELL]);
    desk.0.borrow_mut().named = Some(TERMINAL);
    assert_eq!(refused(&desk, &mut hands(&desk), TERMINAL), ALL);
    // It can be an old one, and by now that of another app.
    desk.0.borrow_mut().named = Some(OTHER);
    assert_eq!(refused(&desk, &mut hands(&desk), OTHER), [""; 0]);
}

#[test]
fn when_nobody_tells_it_is_the_terminal_that_was_in_front() {
    let desk = desk();
    desk.0.borrow_mut().started_by = Some(vec![]);
    desk.0.borrow_mut().front = TERMINAL;
    let mut hands = hands(&desk);
    for (window, lines) in [(TERMINAL, &ALL[..]), (EDITOR, &[]), (OTHER, &[]), (TERMINAL, &ALL)] {
        assert_eq!(refused(&desk, &mut hands, window), lines);
    }
    // An app in front is no terminal, so it is usable from the start.
    desk.0.borrow_mut().front = EDITOR;
    assert_eq!(refused(&desk, &mut self::hands(&desk), EDITOR), [""; 0]);
}

#[test]
fn without_a_terminal_there_is_none_to_protect() {
    let desk = desk();
    desk.0.borrow_mut().started_by = None;
    desk.0.borrow_mut().front = TERMINAL;
    assert_eq!(refused(&desk, &mut hands(&desk), TERMINAL), [""; 0]);
}

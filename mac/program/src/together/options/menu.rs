//! What opens under the icon.

use dardo_app::{Fix, Missing, Talk, Way, Wish};
use dardo_kernel::ModelError;
use dardo_kernel::testing::Reply;
use dardo_language::ENGLISH;
use dardo_protocol::brain::End;
use dardo_ui::testing::options::Is;
use dardo_ui::testing::{Shown, Todo, Window};
use dardo_voice::{Access, Heard, Permission};
use futures_util::FutureExt;

use super::{Proof, THEIRS, Windows, at_home};
use crate::together::world::{NOTE, World, lines};

const MUTES: &str = ENGLISH.keys.mutes;
const HOLDS: &str = ENGLISH.keys.holds;
const OTHERS: &str = ENGLISH.keys.others;
const CANCEL: &str = ENGLISH.keys.cancel;
const LIVE: &str = ENGLISH.menu_box.live;
const OPTIONS: &str = ENGLISH.menu_box.see_options;
const QUIT: &str = ENGLISH.menu.quit;
const MICROPHONE: &str = ENGLISH.menu_box.change_microphone;
const AGAIN: &str = ENGLISH.menu_box.try_again;
const CHOOSE: &str = ENGLISH.who_thinks.choose_one;
const CHOOSE_FIRST: &str = "Choose, Who thinks";
const READ: &str = "Read, What is sent";
const ALLOW: &str = ENGLISH.first_steps.allow;

pub(super) const PROOFS: &[Proof] = &[
    (
        &[
            (Is::Choice, MUTES, "Those mute it and unmute it from now on"),
            (Is::Button, OTHERS, "The next keys that they press are the ones"),
            (Is::Button, CANCEL, "The keys stay as they were"),
        ],
        || which_keys_mute().boxed_local(),
    ),
    (&[(Is::Choice, HOLDS, "It hears them while they hold those")], || {
        which_keys_are_held().boxed_local()
    }),
    (
        &[(Is::Switch, LIVE, "Off, nobody hears them. On, it does what they say")],
        || whether_it_hears().boxed_local(),
    ),
    (
        &[
            (Is::Row, THEIRS, "All there is to know of what they asked for last"),
            (Is::Button, OPTIONS, "The settings open"),
            (Is::Button, QUIT, "Dardo ends"),
        ],
        || where_it_leads().boxed_local(),
    ),
    (
        &[(
            Is::Choice,
            MICROPHONE,
            "With the lid closed it hears them with the other one",
        )],
        || with_the_lid_closed().boxed_local(),
    ),
    (&[(Is::Button, AGAIN, "What had stopped goes on")], || {
        once_more().boxed_local()
    }),
    (
        &[
            (Is::Button, READ, "The first window, which says who gets what"),
            (Is::Button, "Allow, {}", "macOS asks for that"),
            (Is::Button, "Restart Dardo, {}", "It quits and comes back"),
        ],
        || what_macos_has_to_allow().boxed_local(),
    ),
    (
        &[(Is::Button, ALLOW, "The settings of macOS open where that is")],
        || only_some_apps().boxed_local(),
    ),
    (
        &[
            (Is::Button, CHOOSE_FIRST, "The first window, with who can think"),
            (
                Is::Button,
                "Sign in, {}",
                "The page to sign in opens, and then it thinks",
            ),
        ],
        || nobody_thinks().boxed_local(),
    ),
    (&[(Is::Button, CHOOSE, "The settings, with who can think")], || {
        whoever_thinks_has_no_key().boxed_local()
    }),
];

impl Windows {
    fn is_heard(&self) -> bool {
        matches!(self.view().talk, Talk::Live { .. })
    }

    /// A tap of their own keys, which macOS tells the windows of.
    async fn taps_their_keys(&self) {
        for is_down in [true, false] {
            self.wishes.send(Wish::Talk(is_down)).unwrap();
            self.pass(0.1).await;
        }
        self.pass(1.0).await;
    }
}

async fn which_keys_mute() {
    let mut windows = Windows::new(at_home(), []).await;
    let page = windows.page();
    assert_eq!(
        page.options(MUTES),
        (vec!["Control twice", OTHERS], Some("Control twice"))
    );
    windows.control_twice();
    windows.pass(1.0).await;
    assert!(!windows.is_heard());
    windows.control_twice();
    windows.hears_them().await;

    windows.choose(MUTES, OTHERS).await;
    windows.press(CANCEL).await;
    assert_eq!(windows.page().options(MUTES).1, Some("Control twice"));
    windows.choose(MUTES, OTHERS).await;
    let settings = windows.view().settings;
    windows.own.pressed("option+cmd+k".parse().unwrap(), &settings);
    windows.comes_of_it().await;
    let theirs = "Option, Command and K";
    assert_eq!(windows.page().options(MUTES).1, Some(theirs));
    windows.control_twice();
    windows.pass(1.0).await;
    assert!(windows.is_heard(), "these are not the keys any more");
    windows.taps_their_keys().await;
    assert!(!windows.is_heard());
    windows.taps_their_keys().await;
    windows.hears_them().await;

    let mut windows = windows.again([]).await;
    windows.choose(MUTES, theirs).await;
    assert_eq!(windows.page().options(MUTES).1, Some(theirs));
    windows.choose(MUTES, "Control twice").await;
    windows.control_twice();
    windows.pass(1.0).await;
    assert!(!windows.is_heard());

    // macOS dictates with these.
    windows.own.keyboard.dictates = true;
    windows.press(OTHERS).await;
    assert!(windows.page().has(CANCEL));
}

async fn which_keys_are_held() {
    let mut settings = at_home();
    settings.hold_to_talk(true);
    let click = || lines(0.6, 0.1, ["click 40 20", "DONE It is there."]);
    let mut windows = Windows::new(settings, [click()]).await;
    let (usual, theirs) = ("Control", "Option, Command and K");
    assert_eq!(windows.page().options(HOLDS).1, Some(usual));
    windows.choose(HOLDS, OTHERS).await;
    let settings = windows.view().settings;
    windows.own.pressed("option+cmd+k".parse().unwrap(), &settings);
    windows.comes_of_it().await;
    let mut windows = windows.again([click(), click()]).await;
    windows.choose(HOLDS, theirs).await;
    assert_eq!(windows.page().options(HOLDS).1, Some(theirs));
    windows.wishes.send(Wish::Talk(true)).unwrap();
    windows.says(NOTE).await;
    windows.wishes.send(Wish::Talk(false)).unwrap();
    assert_eq!(windows.does().await, ["click"]);
    windows.ends(1).await;

    windows.choose(HOLDS, usual).await;
    assert_eq!(windows.page().options(HOLDS).1, Some(usual));
    windows.holds_and_says(NOTE).await;
    assert_eq!(windows.does().await, ["click"]);
}

async fn whether_it_hears() {
    let click = || lines(0.6, 0.1, ["click 40 20", "DONE It is there."]);
    let mut windows = Windows::new(at_home(), [click()]).await;
    windows.turn(LIVE, false).await;
    assert!(!windows.sound.is_open());
    windows.says(NOTE).await;
    windows.pass(10.0).await;
    assert!(windows.did().is_empty() && windows.orders().is_empty());

    let mut windows = windows.again([click()]).await;
    windows.pass(5.0).await;
    assert!(!windows.page().is_on(LIVE));
    assert!(windows.sound.opened.borrow().is_empty(), "nor does the next one listen");
    windows.turn(LIVE, true).await;
    windows.hears_them().await;
    windows.says(NOTE).await;
    assert_eq!(windows.does().await, ["click"]);
}

async fn where_it_leads() {
    let fails = Reply {
        error: Some(ModelError::other("Claude Code ended without an answer")),
        ..lines(0.6, 0.1, ["click 40 20"])
    };
    let mut windows = Windows::new(at_home(), [fails]).await;
    windows.says(NOTE).await;
    windows.ends(1).await;
    assert_eq!(windows.orders()[0].1, End::Failed);
    windows.pass(1.0).await;
    windows.press(NOTE).await;
    assert_eq!(windows.shown, Shown::Window(Window::History));
    let words = windows.page().words().join("\n");
    assert!(words.contains(NOTE) && words.contains("Took"), "{words}");

    windows.shown = Shown::Box;
    windows.press(OPTIONS).await;
    assert_eq!(windows.shown, Shown::Window(Window::General));
    windows.shown = Shown::Box;
    windows.press(QUIT).await;
    assert!(matches!(windows.asked[..], [Todo::Quit]));
}

async fn with_the_lid_closed() {
    let mut windows = Windows::new(at_home(), []).await;
    // Nothing comes from behind the lid, not even the room.
    windows.voice.is_lost.set(true);
    windows.sound.tell(Heard::Shut);
    windows.pass(1.0).await;
    assert!(windows.view().is_shut);
    windows.own.microphones[0].is_shut = true;
    windows.choose(MICROPHONE, "Studio Display Microphone").await;
    windows.voice.is_lost.set(false);
    windows.hears_them().await;
    assert_eq!(
        windows.sound.opened.borrow().last().cloned().flatten().as_deref(),
        Some("2")
    );
    assert!(!windows.page().has(MICROPHONE));
    let windows = windows.again([]).await;
    assert_eq!(windows.view().settings.microphone.as_deref(), Some("2"));
}

async fn once_more() {
    let click = || lines(0.6, 0.1, ["click 40 20", "DONE It is there."]);
    let mut windows = Windows::new(at_home(), [click()]).await;
    for _ in 0..200 {
        windows.breaks.notify_waiters();
        windows.pass(0.5).await;
        if windows.view().problem.is_some_and(|problem| problem.fix == Fix::Again) {
            break;
        }
    }
    windows.press(AGAIN).await;
    windows.hears_them().await;
    assert!(!windows.page().has(AGAIN));
    windows.says(NOTE).await;
    assert_eq!(windows.does().await, ["click"]);
}

async fn what_macos_has_to_allow() {
    let mut windows = Windows::of(World::new_here(None).await);
    windows.own.change(|settings| settings.use_it(false));
    windows.comes_of_it().await;
    windows.shown = Shown::Box;
    windows.press(READ).await;
    assert_eq!(windows.shown, Shown::Window(Window::FirstSteps));
    windows.wishes.send(Wish::Agree(true)).unwrap();
    windows.pass(1.0).await;

    let allows = |windows: &Windows, permission, access| {
        windows.mac.access.borrow_mut().insert(permission, access);
        windows.wishes.send(Wish::SeePermissions).unwrap();
    };
    windows.shown = Shown::Box;
    windows.press("Allow, Hear you").await;
    assert_eq!(windows.mac.allowed.take(), [Permission::Microphone]);
    allows(&windows, Permission::Microphone, Access::Allowed);
    allows(&windows, Permission::Accessibility, Access::Allowed);
    windows.pass(60.0).await;
    windows
        .until(|view| matches!(view.asked, Some((_, Way::Settings))))
        .await;
    windows.press("Allow, See your screen").await;
    assert_eq!(windows.mac.opened.take(), [Permission::Screen]);
    // They have the settings of macOS in front of them, and come back.
    windows
        .mac
        .desk
        .open_app(77, "System Settings", "com.apple.systempreferences");
    windows.pass(3.0).await;
    windows.mac.desk.quit(77);
    windows
        .until(|view| matches!(view.asked, Some((_, Way::Restart))))
        .await;
    windows.press("Restart Dardo, See your screen").await;
    assert!(matches!(windows.asked.last(), Some(Todo::Restart)));
}

async fn only_some_apps() {
    let mut windows = Windows::new(at_home(), []).await;
    windows
        .mac
        .access
        .borrow_mut()
        .insert(Permission::Accessibility, Access::SomeApps);
    windows.wishes.send(Wish::SeePermissions).unwrap();
    windows.pass(1.0).await;
    windows.press(ALLOW).await;
    assert_eq!(windows.mac.opened.take(), [Permission::Accessibility]);
    windows
        .mac
        .access
        .borrow_mut()
        .insert(Permission::Accessibility, Access::Allowed);
    windows.pass(3.0).await;
    assert!(!windows.page().has(ALLOW));
}

async fn nobody_thinks() {
    let mut windows = Windows::of(World::new_here(Some(Missing::Program)).await);
    windows.shown = Shown::Box;
    windows.press(CHOOSE_FIRST).await;
    assert_eq!(windows.shown, Shown::Window(Window::FirstSteps));

    let windows = Windows::new(at_home(), []).await;
    windows.lacks.set(Some(Missing::SignIn));
    let mut windows = windows.again([]).await;
    assert!(!matches!(windows.view().talk, Talk::Live { .. }), "nobody thinks");
    windows.press("Sign in, Signed out of Claude").await;
    windows.pass(5.0).await;
    assert_eq!(windows.lacks.get(), None);
    windows.hears_them().await;
}

async fn whoever_thinks_has_no_key() {
    let mut windows = Windows::new(at_home(), []).await;
    windows
        .own
        .change(|settings| settings.model = Some("openai:gpt-6-luna".into()));
    windows.comes_of_it().await;
    windows.pass(5.0).await;
    windows.shown = Shown::Box;
    windows.press(CHOOSE).await;
    assert_eq!(windows.shown, Shown::Window(Window::General));
}

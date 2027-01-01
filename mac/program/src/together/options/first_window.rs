//! The first window: where they use it, who thinks, and what macOS has to allow.

use dardo_app::Wish;
use dardo_language::ENGLISH;
use dardo_ui::testing::options::Is;
use dardo_ui::testing::{Shown, Todo, Window};
use dardo_voice::{Access, Permission};
use futures_util::FutureExt;

use super::{Proof, SIX_KEYS, Windows};
use crate::together::world::World;

const WHERE: &str = ENGLISH.first_steps.where_used;
const HOME: &str = ENGLISH.first_steps.at_home;
const PEOPLE: &str = ENGLISH.first_steps.around_people;
const CONTINUE: &str = ENGLISH.first_steps.go_on;
const BACK: &str = ENGLISH.window.back;
const ALLOW: &str = ENGLISH.first_steps.allow;
const SETTINGS: &str = ENGLISH.first_steps.open_system_settings;
const RESTART: &str = ENGLISH.first_steps.restart;

const LEAVES: &str = "Something can be read under it, and a second press leaves it as it was";

pub(super) const PROOFS: &[Proof] = &[
    (
        &[
            (
                Is::Choice,
                WHERE,
                "At home it always listens. Around people it hears them while they hold the key",
            ),
            (Is::Button, CONTINUE, "On to what it needs"),
            (Is::Button, BACK, "To the question again"),
        ],
        || where_they_use_it().boxed_local(),
    ),
    (
        &[
            (Is::Button, SIX_KEYS[0], "It thinks, and goes on thinking"),
            (Is::Button, SIX_KEYS[1], LEAVES),
            (Is::Button, SIX_KEYS[2], LEAVES),
            (Is::Button, SIX_KEYS[3], LEAVES),
            (Is::Button, SIX_KEYS[4], LEAVES),
            (Is::Button, SIX_KEYS[5], LEAVES),
        ],
        || each_key_can_be_left_again().boxed_local(),
    ),
    (
        &[
            (
                Is::Button,
                ALLOW,
                "They agree, and macOS asks for one thing after the other",
            ),
            (Is::Button, SETTINGS, "The settings of macOS open where that is"),
            (Is::Button, RESTART, "It quits and comes back"),
        ],
        || what_macos_has_to_allow().boxed_local(),
    ),
];

impl Windows {
    /// The window has come by itself.
    async fn new_here() -> Windows {
        let mut windows = Windows::of(World::new_here(None).await);
        for _ in 0..3 {
            windows.comes_of_it().await;
        }
        assert_eq!(windows.shown, Shown::Window(Window::FirstSteps));
        windows
    }

    /// As the window does while it is there.
    async fn looks_for(&mut self, seconds: u32) {
        for _ in 0..seconds {
            self.wishes.send(Wish::SeePermissions).unwrap();
            self.pass(1.0).await;
            self.comes_of_it().await;
        }
    }
}

async fn where_they_use_it() {
    let mut windows = Windows::new_here().await;
    assert_eq!(windows.page().options(WHERE), (vec![HOME, PEOPLE], None));
    windows.choose(WHERE, PEOPLE).await;
    assert!(windows.view().settings.holds_to_talk);
    windows.press(CONTINUE).await;
    assert!(windows.page().has(ALLOW));
    windows.press(BACK).await;
    windows.choose(WHERE, HOME).await;
    assert!(!windows.view().settings.holds_to_talk);
    assert!(windows.page().has(ALLOW), "there is no key to learn");
    windows.press(BACK).await;
    windows.choose(WHERE, PEOPLE).await;
    assert!(windows.view().settings.holds_to_talk);
}

async fn each_key_can_be_left_again() {
    let mut windows = Windows::new_here().await;
    windows.choose(WHERE, HOME).await;
    let before = windows.whole();
    for key in &SIX_KEYS[1..] {
        windows.press(key).await;
        assert_ne!(windows.whole(), before, "{key}: there is nothing under it");
        windows.press(key).await;
        assert_eq!(windows.whole(), before, "{key}");
    }
    windows.press(SIX_KEYS[0]).await;
    windows.pass(5.0).await;
    let thinker = windows.view().thinker.expect("somebody thinks");
    assert_eq!((thinker.provider.id, thinker.can), ("claude-code", true));
}

async fn what_macos_has_to_allow() {
    let mut windows = Windows::new_here().await;
    windows.choose(WHERE, HOME).await;
    let allows = |windows: &Windows, permission| {
        windows.mac.access.borrow_mut().insert(permission, Access::Allowed);
    };
    windows.press(ALLOW).await;
    assert!(!windows.view().asks, "they have agreed");
    assert_eq!(windows.mac.allowed.take(), [Permission::Microphone]);
    windows
        .mac
        .access
        .borrow_mut()
        .insert(Permission::Microphone, Access::Denied);
    windows.looks_for(3).await;
    windows.press(SETTINGS).await;
    assert_eq!(windows.mac.opened.take(), [Permission::Microphone]);
    allows(&windows, Permission::Microphone);
    windows.looks_for(3).await;
    assert_eq!(windows.mac.allowed.take(), [Permission::Accessibility], "by itself");
    allows(&windows, Permission::Accessibility);
    windows.looks_for(3).await;
    assert_eq!(windows.mac.allowed.take(), [Permission::Screen]);
    assert_eq!(windows.view().lacks.len(), 1);
    windows
        .mac
        .desk
        .open_app(77, "System Settings", "com.apple.systempreferences");
    windows.looks_for(3).await;
    windows.mac.desk.quit(77);
    windows.looks_for(30).await;
    windows.press(RESTART).await;
    assert!(matches!(windows.asked.last(), Some(Todo::Restart)));

    // The next one may look at the screen, and has nothing more to ask.
    let mut windows = windows.again([]).await;
    windows.shown = Shown::Box;
    windows.looks_for(3).await;
    assert_eq!(windows.shown, Shown::Box);
    windows.hears_them().await;
}

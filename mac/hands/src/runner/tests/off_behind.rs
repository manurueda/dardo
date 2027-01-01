//! A command that is for the window with the user's keys: behind the windows of another app its
//! menu shows it dim. The line said that it was done, and a text was not saved.

use super::*;
use crate::menus::testing::{app_with, item, menu};

const SAVE: [Key; 2] = ["cmd", "s"];

/// As `at_keys` has them.
fn command(title: &str, sign: &str, modifiers: u8, is_on: bool) -> Arc<FakeElement> {
    item(title)
        .with("AXMenuItemCmdChar", Attribute::Text(sign.into()))
        .with("AXMenuItemCmdModifiers", Attribute::Number(modifiers.into()))
        .with("AXEnabled", Attribute::Flag(is_on))
}

/// Chat is in front of Notes, which has these in two of its menus and in one inside of them.
fn behind(commands: [&[Arc<FakeElement>]; 3]) -> (World, Arc<FakeElement>) {
    let world = world();
    let [file, edit, find] = commands;
    let edit = [edit, &[menu("Find", find)]].concat();
    let app = app_with(&[menu("Notes", &[]), menu("File", file), menu("Edit", &edit)]);
    world.desk.describe(NOTES, app.clone());
    world.desk.bring_forward(CHAT);
    (world, app)
}

impl World {
    /// What the line said, and the keys that went out.
    fn says(&mut self, keys: &[Key]) -> (Result<bool, String>, Vec<Key>) {
        let order = Order::Act(Action::Press(keys.to_vec()));
        let done = self.run(order, &only_notes(Mode::Background));
        let said = done.map(|done| done.only_page).map_err(|no| no.error.into_owned());
        (said, self.keys().into_iter().map(|(key, _)| key).collect())
    }
}

#[test]
fn a_command_that_is_off_behind_the_windows_is_not_said_to_be_done() {
    let save = |is_on| command("Save…", "S", 0, is_on);
    let sent = (Ok(false), SAVE.to_vec());
    let (mut world, _) = behind([&[save(false)], &[], &[]]);
    let (said, keys) = world.says(&SAVE);
    let why = said.unwrap_err();
    assert!(
        why.starts_with("not_in_background: its app has that command off"),
        "{why}"
    );
    assert!(keys.is_empty(), "{keys:?}");
    for (commands, what) in [
        ([&[save(true)][..], &[], &[]], "it is on"),
        ([&[save(false)], &[save(true)], &[]], "another one has the same keys"),
        ([&[command("Duplicate", "S", 1, false)], &[], &[]], "it has other keys"),
        ([&[], &[], &[]], "no menu has them"),
    ] {
        assert_eq!(behind(commands).0.says(&SAVE), sent, "{what}");
    }
    // In a menu of a menu, and with the keys in any order.
    let find = command("Find…", "F", 3, false);
    let (mut world, _) = behind([&[], &[], &[find]]);
    assert!(world.says(&["shift", "option", "cmd", "f"]).0.is_err());
    // What needs no cmd is asked of nobody.
    let (mut world, _) = behind([&[command("Next", "\t", 12, false)], &[], &[]]);
    assert_eq!(world.says(&["control", "tab"]), (Ok(false), vec!["control", "tab"]));
}

/// There it is dim when it has nothing to do.
#[test]
fn in_front_the_keys_go_out_as_ever() {
    let (mut world, _) = behind([&[command("Save…", "S", 0, false)], &[], &[]]);
    world.desk.bring_forward(NOTES);
    assert_eq!(world.says(&SAVE), (Ok(false), SAVE.to_vec()));
}

/// It hears them before the menus do: some pages save what is in them.
#[test]
fn a_page_gets_the_keys_and_the_line_says_that_nobody_else_did() {
    let off = || behind([&[command("Save Page As…", "S", 0, false)], &[], &[]]);
    let sent = (Ok(true), SAVE.to_vec());
    let (mut world, _) = off();
    world.mac.browses_with("/Applications/Notes.app");
    assert_eq!(world.says(&SAVE), sent, "a browser");
    let (mut world, app) = off();
    let _ = app.with("AXManualAccessibility", Attribute::Flag(true));
    assert_eq!(world.says(&SAVE), sent, "an app that is made of a page");
    let (mut world, app) = off();
    let field = FakeElement::new("AXTextArea").of(NOTES);
    let _page = FakeElement::new("AXWebArea")
        .of(NOTES)
        .around(std::slice::from_ref(&field));
    let _ = app.with("AXFocusedUIElement", Attribute::Element(field));
    assert_eq!(world.says(&SAVE), sent, "one that shows a page");
    let (mut world, _) = behind([&[command("Open…", "S", 0, true)], &[], &[]]);
    world.mac.browses_with("/Applications/Notes.app");
    assert_eq!(world.says(&SAVE), (Ok(false), SAVE.to_vec()), "the browser does it");
}

/// A press in the menu says yes there, and nothing happens either.
#[test]
fn nor_is_it_chosen_in_the_menu() {
    let (mut world, _) = behind([&[command("Save…", "S", 0, false)], &[], &[]]);
    let mut choose = |mode| {
        let done = world.run(Order::Choose("File > Save…".into()), &only_notes(mode));
        done.map(drop).map_err(|no| no.error.into_owned())
    };
    let why = choose(Mode::Background).unwrap_err();
    assert!(why.starts_with("not_in_background: "), "{why}");
    assert_eq!(choose(Mode::Drive), Err("element_disabled".into()));
}

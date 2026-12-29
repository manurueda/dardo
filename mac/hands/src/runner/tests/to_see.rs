//! What Dardo has done behind the windows of the user comes before them when they want to see it: the window in which it
//! worked, and the tab.

use dardo_undo::Stays;

use super::again::{BROWSER, NEWS, browsing};
use super::tab::{comes_forward, has, window};
use super::their_tab::{Browser, NORA, TRIPS};
use super::theirs::both;
use super::*;
use crate::menus::testing::{app_with, item, menu};

const FINDER: i32 = 800;

impl World {
    /// The app of what is there to see since somebody asked last.
    fn where_to_look(&mut self) -> Option<String> {
        self.runner.to_see().map(|it| it.name)
    }

    fn shows(&mut self, it: &ToSee) -> Result<(), Stays> {
        self.runner.shows_them(it, &self.brake.ticket())
    }
}

fn done_by(window: &Handle) -> Vec<String> {
    window.as_any().downcast_ref::<FakeElement>().unwrap().done()
}

#[test]
fn the_tab_where_it_worked_comes_before_them() {
    for front in [BROWSER, NOTES] {
        let mut browser = Browser::at_work(front);
        // It is through with that, and they go to another tab of the same window.
        browser.world.runner.forget();
        browser.user_goes_to(NORA);
        let it = browser.world.runner.to_see().expect("it worked there");
        assert_eq!((&*it.name, browser.windows[0].is_on()), ("Browser", NORA));
        comes_forward(&browser.world, BROWSER);
        assert_eq!(browser.world.shows(&it), Ok(()));
        let now = (browser.world.front(), browser.windows[0].is_on());
        assert_eq!(now, (Some(BROWSER), TRIPS), "{front}");
        assert_eq!(browser.world.where_to_look(), None, "somebody has asked");
    }
}

#[test]
fn what_they_have_before_them_is_not_told() {
    let mut there = Browser::at_work(BROWSER);
    assert_eq!(there.world.where_to_look(), None);
    let mut came = Browser::at_work(NOTES);
    came.world.desk.bring_forward(BROWSER);
    assert_eq!(came.world.where_to_look(), None);
}

/// They write in one window of the app, and it worked in the other.
#[test]
fn of_two_windows_of_an_app_it_is_the_one_where_it_worked() {
    let mut both = both();
    both.goes_to_ours();
    let it = both.world.runner.to_see().unwrap();
    assert!(both.windows[1].done().is_empty(), "nobody has touched it");
    assert_eq!(both.world.shows(&it), Ok(()));
    assert_eq!(both.windows[1].done(), ["AXMain = true", "AXRaise"]);
    assert!(both.windows[0].done().is_empty() && both.world.mac.opened().is_empty());
}

#[test]
fn what_the_lines_have_opened_is_what_they_want_to_see() {
    const TO_ADA: u32 = 8;
    let mut both = both();
    both.world.desk.bring_forward(CHAT);
    both.goes_to_ours();
    let field: Handle = both.opens(TO_ADA, NOTES);
    let to_ada = field.element("AXWindow").unwrap();
    let focused = Attribute::Element(to_ada.clone());
    let _ = both.notes.clone().with("AXFocusedWindow", focused);
    let it = both.world.runner.to_see().unwrap();
    comes_forward(&both.world, NOTES);
    assert_eq!(both.world.shows(&it), Ok(()));
    assert_eq!(both.world.front(), Some(NOTES));
    assert!(!done_by(&to_ada).is_empty() && both.windows[1].done().is_empty());
}

#[test]
fn a_window_a_tab_or_an_app_that_has_closed_since_is_said_to_be_gone() {
    let mut both = both();
    both.goes_to_ours();
    let window = both.world.runner.to_see().unwrap();
    both.windows[1].forget();
    assert_eq!(both.world.shows(&window), Err(Stays::IsGone));

    for ends in [false, true] {
        let mut browser = Browser::at_work(NOTES);
        let tab = browser.world.runner.to_see().unwrap();
        match ends {
            true => browser.world.desk.quit(BROWSER),
            false => browser.windows[0].closes(),
        }
        assert_eq!(browser.world.shows(&tab), Err(Stays::IsGone), "{ends}");
        assert_eq!(
            (browser.world.front(), browser.world.mac.opened()),
            (Some(NOTES), vec![])
        );
    }
}

/// It was sent, and its window has closed with that.
#[test]
fn when_the_lines_have_closed_their_window_it_is_the_app() {
    let mut both = both();
    both.world.desk.bring_forward(CHAT);
    both.goes_to_ours();
    both.windows[1].forget();
    both.world.desk.close_window(1);
    let it = both.world.runner.to_see().unwrap();
    comes_forward(&both.world, NOTES);
    assert_eq!((both.world.shows(&it), both.world.front()), (Ok(()), Some(NOTES)));
}

#[test]
fn a_page_that_only_the_agent_reads_is_not_for_them() {
    let behind = everywhere(Mode::Background);
    for (order, wanted) in [
        (Order::Read(NEWS.into()), None),
        (Order::Open(NEWS.into()), Some("Browser".into())),
    ] {
        let (mut world, _web) = browsing();
        world.desk.bring_forward(NOTES);
        // It opens where it was asked to, and that is not in front.
        world.mac.then(|| {});
        world.run(order, &behind).unwrap();
        assert_eq!(world.where_to_look(), wanted);
    }
}

#[test]
fn a_folder_and_a_command_of_a_menu_are_for_them_as_well() {
    let behind = everywhere(Mode::Background);
    let mut world = world();
    world.desk.open_app(FINDER, "Finder", "com.apple.finder");
    world.desk.open_window(CHATS, FINDER, WINDOW);
    has(&world, FINDER, &[window("Photos", &[])]);
    world.desk.bring_forward(NOTES);
    world.mac.knows("photos", Place::Folder("/Volumes/Photos".into()));
    world.mac.opens_in(FINDER, "Finder");
    world.open("photos", &behind).unwrap();
    assert_eq!(world.where_to_look(), Some("Finder".into()));

    let chat = app_with(&[menu("Chat", &[]), menu("File", &[item("New")])]);
    world.desk.describe(CHAT, chat);
    let only_chat = Scope {
        app: Some(Target {
            name: "Chat".into(),
            shared: None,
        }),
        ..behind
    };
    world.run(Order::Choose("File > New".into()), &only_chat).unwrap();
    assert_eq!(world.where_to_look(), Some("Chat".into()));
}

#[test]
fn what_was_done_before_their_eyes_is_not_told() {
    let mut both = both();
    both.world.desk.bring_forward(CHAT);
    both.goes_to_ours();
    let drive = everywhere(Mode::Drive);
    both.world.act(Action::Move(OUTSIDE), &drive).unwrap();
    assert_eq!(both.world.where_to_look(), None);
    // Nor what goes to no app at all.
    let louder = Action::Press(vec!["volumeup"]);
    both.world.act(louder, &everywhere(Mode::Background)).unwrap();
    assert_eq!(both.world.where_to_look(), None);
}

/// The lines go on in another app while they look.
#[test]
fn the_next_lines_go_on_where_they_were() {
    let mut browser = Browser::at_work(NOTES);
    let it = browser.world.runner.to_see().unwrap();
    comes_forward(&browser.world, BROWSER);
    let before = browser.world.runner.app();
    assert_eq!(browser.world.shows(&it), Ok(()));
    assert_eq!(browser.world.runner.app(), before);
    assert_eq!(browser.world.where_to_look(), None, "it was no line");
}

#[test]
fn after_a_stop_nothing_comes_before_them() {
    let mut browser = Browser::at_work(NOTES);
    let it = browser.world.runner.to_see().unwrap();
    let ticket = browser.world.brake.ticket();
    browser.world.brake.pull();
    assert_eq!(browser.world.runner.shows_them(&it, &ticket), Err(Stays::Stopped));
    assert_eq!(
        (browser.world.front(), browser.world.mac.opened()),
        (Some(NOTES), vec![])
    );
}

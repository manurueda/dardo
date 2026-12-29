//! While Dardo works behind the windows, the user may write in another window of the same app. No key is for that one.

use std::slice::from_ref;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize};

use super::tab::{bar, has, window};
use super::undo_opened::{Hidden, WithHidden};
use super::undo_shown::{look, put};
use super::*;
use crate::menus::testing::{app_with, item, menu};
use crate::runner::send::FORWARD;
use crate::runner::undo::One;

/// The window of the user. That of the lines is 1, with [`INSIDE`] in it.
const THEIRS: u32 = 3;
const BESIDE: Rect = Rect::new(600.0, 100.0, 400.0, 300.0);
const LIES: Rect = Rect::new(100.0, 100.0, 400.0, 300.0);
/// Where another one opens.
const NEW: Rect = Rect::new(200.0, 450.0, 400.0, 300.0);
const IN_NEW: Point = Point::new(250.0, 500.0);
/// It has no place in the Dock.
const HELPER: i32 = 900;
const REFUSED: Result<(), &str> = Err("not_in_background");
const SAVE: &[Key] = &["cmd", "s"];

/// Notes is in front with two windows, and a field in each. The user writes in theirs.
pub(super) struct Both {
    pub(super) world: World,
    pub(super) notes: Arc<FakeElement>,
    ours: Arc<FakeElement>,
    theirs: Arc<FakeElement>,
    /// Theirs and ours.
    pub(super) windows: [Arc<FakeElement>; 2],
}

/// It takes a text by keys alone.
fn field_for_keys() -> Arc<FakeElement> {
    FakeElement::new("AXTextArea").of(NOTES).taking(&["AXFocused"])
}

/// A window with this in it.
fn window_of(inside: &Arc<FakeElement>, title: &str, area: Rect) -> Arc<FakeElement> {
    let _ = inside
        .clone()
        .placed(Rect::new(area.x + 40.0, area.y + 40.0, 100.0, 20.0));
    let window = window(title, from_ref(inside)).of(NOTES).placed(area);
    let _ = inside.clone().with("AXWindow", Attribute::Element(window.clone()));
    window
}

fn gives_the_keys(app: &Arc<FakeElement>, to: &Arc<FakeElement>) {
    let _ = app.clone().with("AXFocusedUIElement", Attribute::Element(to.clone()));
}

fn press(keys: &[Key]) -> Action {
    Action::Press(keys.to_vec())
}

pub(super) fn both() -> Both {
    both_with(field_for_keys())
}

fn both_with(ours: Arc<FakeElement>) -> Both {
    let (world, theirs) = (world(), field_for_keys().holding("Dear Nora"));
    world.desk.open_window(THEIRS, NOTES, BESIDE);
    let windows = [window_of(&theirs, "Nora", BESIDE), window_of(&ours, "Trips", LIES)];
    let notes = has(&world, NOTES, &windows);
    gives_the_keys(&notes, &theirs);
    Both {
        world,
        notes,
        ours,
        theirs,
        windows,
    }
}

impl Both {
    fn run(&mut self, order: Order) -> Result<(), &'static str> {
        code(self.world.run(order, &only_notes(Mode::Background))).map(drop)
    }

    fn act(&mut self, action: Action) -> Result<(), &'static str> {
        self.run(Order::Act(action))
    }

    /// Another window of Notes comes up, and this field in it has the keys.
    pub(super) fn opens(&self, number: u32, drawn_by: i32) -> Arc<FakeElement> {
        let [theirs, ours] = self.windows.clone();
        let field = field_for_keys();
        let _ = self
            .notes
            .clone()
            .around(&[theirs, ours, window_of(&field, "To Ada", NEW)]);
        self.world.desk.open_window(number, drawn_by, NEW);
        gives_the_keys(&self.notes, &field);
        field
    }

    /// Theirs lies in the same place as that of the lines and over it, as when both fill the screen.
    fn theirs_lies_over_ours(&self) {
        let [theirs, ours] = self.windows.clone();
        let _ = self.theirs.clone().placed(Rect::new(140.0, 140.0, 100.0, 20.0));
        let _ = self.notes.clone().around(&[ours, theirs.placed(LIES)]);
        self.world.desk.close_window(THEIRS);
        self.world.desk.open_window(THEIRS, NOTES, LIES);
    }

    /// The user is there for a moment, or goes on there if they were in it.
    fn user_comes(&self) {
        let desk = &self.world.desk;
        let from = self.world.front().filter(|front| *front != NOTES);
        from.iter().for_each(|_| desk.bring_forward(NOTES));
        desk.touch();
        from.into_iter().for_each(|from| desk.bring_forward(from));
    }

    /// The window of the lines takes them as soon as a line makes it the main one.
    fn keys_come_with_ours(&self) {
        let (notes, ours) = (Arc::downgrade(&self.notes), self.ours.clone());
        let (window, has_come) = (self.windows[1].clone(), AtomicBool::new(false));
        let main = Attribute::Element(self.windows[0].clone());
        let _ = self.notes.clone().with("AXMainWindow", main).meanwhile(move || {
            if !window.done().is_empty() && !has_come.swap(true, Ordering::SeqCst) {
                let notes = notes.upgrade().unwrap();
                gives_the_keys(&notes, &ours);
                let _ = notes.with("AXMainWindow", Attribute::Element(window.clone()));
            }
        });
    }

    /// Dardo is about to work in its window, whoever has the keys.
    pub(super) fn goes_to_ours(&mut self) {
        self.act(Action::Move(INSIDE)).unwrap();
        self.world.sent.sent();
    }
}

#[test]
fn no_key_goes_into_the_window_where_the_user_writes() {
    let mut both = both();
    // It would do as much without a key.
    let _ = both
        .theirs
        .clone()
        .doing(&["AXConfirm"])
        .taking(&["AXSelectedTextRange"]);
    both.act(click(INSIDE)).unwrap();
    for action in [
        text("Hi Ada"),
        press(&["cmd", "a"]),
        press(&["delete"]),
        press(&["return"]),
        Action::Hold("shift"),
    ] {
        assert_eq!(both.act(action.clone()), REFUSED, "{action:?}");
    }
    assert!(both.world.sent.sent().is_empty() && both.theirs.done().is_empty());
}

/// A line in another app in between, such as to look something up there, makes it no window of the lines.
#[test]
fn nor_after_a_line_in_another_app() {
    let actions = [text("Hi Ada"), press(SAVE), press(&["return"]), click(BESIDE.center())];
    for (action, is_theirs) in actions
        .into_iter()
        .flat_map(|action| [(action.clone(), true), (action, false)])
    {
        let mut both = both();
        both.goes_to_ours();
        both.world.desk.touch();
        let chat = window("Ada", &[]).of(CHAT).placed(NEW);
        let _ = has(&both.world, CHAT, from_ref(&chat));
        both.world.desk.open_window(CHATS, CHAT, NEW);
        let behind = everywhere(Mode::Background);
        both.world.act(Action::Move(IN_NEW), &behind).unwrap();
        both.world.sent.sent();
        if !is_theirs {
            // It is one of Dardo from then on.
            both.run(using(use_of(&both.theirs, Deed::Focus))).unwrap();
            both.world.act(Action::Move(IN_NEW), &behind).unwrap();
            both.world.desk.touch();
        }
        let answer = if is_theirs { REFUSED } else { Ok(()) };
        assert_eq!(both.act(action.clone()), answer, "{action:?}");
        assert!(!is_theirs || both.world.sent.sent().is_empty(), "{action:?}");
    }
}

#[test]
fn nor_into_the_program_that_they_run_in_another_window_of_a_terminal() {
    const TERMINAL: i32 = 703;
    let mut world = world();
    world.desk.open_app(TERMINAL, "Ghostty", "com.mitchellh.ghostty");
    let [ours, theirs] = [(4, NEW), (THEIRS, BESIDE)].map(|(id, area)| {
        world.desk.open_window(id, TERMINAL, area);
        let screen = field_for_keys().holding("$ ").of(TERMINAL);
        let window = window_of(&screen, "~", area).of(TERMINAL);
        (window, screen)
    });
    let app = has(&world, TERMINAL, &[theirs.0, ours.0]);
    gives_the_keys(&app, &theirs.1);
    let behind = everywhere(Mode::Background);
    world.act(click(IN_NEW), &behind).unwrap();
    for action in [text("ls"), press(&["return"])] {
        assert_eq!(world.act(action, &behind).map(drop), REFUSED);
    }
    assert!(world.sent.sent().is_empty());
}

/// A place is chosen from a picture, and that shows the window of before.
#[test]
fn no_click_at_a_place_lands_in_the_window_that_lies_over_it() {
    let lines = [click(INSIDE), scroll(INSIDE, Reach::Bottom), Action::Move(INSIDE)];
    for (front, action) in [NOTES, CHAT]
        .into_iter()
        .flat_map(|front| lines.clone().map(|line| (front, line)))
    {
        let mut both = both();
        both.world.desk.bring_forward(front);
        both.goes_to_ours();
        both.theirs_lies_over_ours();
        both.user_comes();
        assert_eq!(both.act(action.clone()), REFUSED, "{front} {action:?}");
        assert_eq!(
            (both.theirs.done(), both.world.sent.sent()),
            (vec![], vec![]),
            "{front} {action:?}"
        );
        // Whoever names what is in one of them means that window.
        both.run(using(use_of(&both.ours, Deed::Focus))).unwrap();
        both.run(using(use_of(&both.theirs, Deed::Focus))).unwrap();
        both.user_comes();
        assert_eq!(both.act(action.clone()), Ok(()), "{front} {action:?}");
    }
}

/// As it was before the user came. A line that has just begun has no window yet.
#[test]
fn a_place_in_another_window_is_fine_while_nobody_is_there() {
    let away: fn(&mut Both) = |both| {
        both.world.desk.bring_forward(CHAT);
        both.goes_to_ours();
        both.world.desk.touch();
    };
    let untouched: fn(&mut Both) = |both| both.goes_to_ours();
    let first: fn(&mut Both) = |both| both.user_comes();
    let in_another_app: fn(&mut Both) = |both| {
        let chat = window("Ada", &[]).of(CHAT).placed(NEW);
        let _ = has(&both.world, CHAT, from_ref(&chat));
        both.world.desk.open_window(CHATS, CHAT, NEW);
        let behind = everywhere(Mode::Background);
        both.world.act(Action::Move(IN_NEW), &behind).unwrap();
        both.user_comes();
    };
    let cases = [
        ("away", away),
        ("untouched", untouched),
        ("first", first),
        ("in another app", in_another_app),
    ];
    for (what, goes_before) in cases {
        let mut both = both();
        goes_before(&mut both);
        both.theirs_lies_over_ours();
        assert_eq!(both.act(click(INSIDE)), Ok(()), "{what}");
    }
}

#[test]
fn whatever_a_line_names_says_where_the_next_keys_belong() {
    type Line = fn(&Both) -> Order;
    let lines: [Line; 5] = [
        |_| Order::Act(Action::Move(INSIDE)),
        |_| Order::Act(scroll(INSIDE, Reach::Bottom)),
        |both| using(use_of(&both.ours, Deed::Focus)),
        |_| Order::Tab(Tab::Named("Trips".into())),
        |_| Order::Open("Notes".into()),
    ];
    for line in lines {
        let mut both = both();
        let ours = both.windows[1].clone();
        both.world
            .mac
            .knows("notes", Place::App("/Applications/Notes.app".into()));
        both.world.mac.opens_in(NOTES, "Notes");
        both.world.mac.then(move || {
            ours.set("AXMain", Attribute::Flag(true));
        });
        let line = line(&both);
        both.run(line).unwrap();
        // No field was clicked that could take it.
        let refused = [both.act(text("Hi")), both.act(press(SAVE))];
        assert_eq!((refused, both.world.keys()), ([REFUSED; 2], vec![]));
    }
}

/// It needs no key for that, and what goes back later is in the same field.
#[test]
fn a_field_that_was_clicked_takes_its_text_while_they_write_elsewhere() {
    let mut both = both_with(long_field());
    let _ = both.theirs.clone().writing();
    both.act(click(INSIDE)).unwrap();
    let line = || "1".to_owned();
    both.world.runner.keeps(Keeping {
        line: line(),
        all: false,
    });
    both.act(text("Hi Ada")).unwrap();
    let holds = |field: &Arc<FakeElement>| (field.clone() as Handle).value().unwrap();
    assert_eq!(
        (holds(&both.ours), holds(&both.theirs)),
        ("Hi Ada".into(), "Dear Nora".into())
    );
    let ticket = both.world.brake.ticket();
    both.world.runner.take_back(&[line()], Mode::Background, &ticket);
    assert_eq!(
        (holds(&both.ours), holds(&both.theirs)),
        (String::new(), "Dear Nora".into())
    );
    assert!(both.world.sent.sent().is_empty());
}

/// No line has chosen that field.
#[test]
fn once_the_caret_is_back_in_the_field_of_the_user_no_text_goes_there() {
    for front in [NOTES, CHAT] {
        let mut both = both_with(long_field());
        let _ = both.theirs.clone().writing();
        both.world.desk.bring_forward(front);
        // The one that was last told to have the keys has them.
        let fields = [both.theirs.clone(), both.ours.clone()];
        let (notes, known) = (Arc::downgrade(&both.notes), Mutex::new([0, 0]));
        let _ = both.notes.clone().meanwhile(move || {
            for (field, known) in fields.iter().zip(&mut *known.lock().unwrap()) {
                let is_focus = |done: &&String| done.starts_with("AXFocused");
                let told = field.done().iter().filter(is_focus).count();
                if std::mem::replace(known, told) < told {
                    gives_the_keys(&notes.upgrade().unwrap(), field);
                }
            }
        });
        let line = || "1".to_owned();
        both.world.runner.keeps(Keeping {
            line: line(),
            all: false,
        });
        both.run(using(use_of(&both.ours, Deed::Focus))).unwrap();
        let ticket = both.world.brake.ticket();
        both.world.runner.take_back(&[line()], Mode::Background, &ticket);
        assert!(
            both.theirs.done().iter().any(|done| done.starts_with("AXFocused")),
            "{front}"
        );
        let _ = both.act(text("Hi Ada"));
        assert_eq!((both.theirs.clone() as Handle).value().unwrap(), "Dear Nora", "{front}");
        assert!(both.world.sent.sent().is_empty(), "{front}");
    }
}

/// The text of the user stays where it is. Whoever waited for that would say that nothing was sent.
#[test]
fn what_leaves_is_the_text_of_the_line() {
    let mut both = both_with(long_field());
    let send = button().placed(Rect::new(300.0, 300.0, 50.0, 20.0));
    let _ = both.windows[1].clone().around(&[both.ours.clone(), send.clone()]);
    both.act(click(INSIDE)).unwrap();
    both.act(text("Hi Ada")).unwrap();
    let (ours, pressed) = (Arc::downgrade(&both.ours), send.clone());
    let _ = both.ours.clone().meanwhile(move || {
        if !pressed.done().is_empty() {
            let _ = ours.upgrade().unwrap().holding("");
        }
    });
    let order = using(use_of(&send, Deed::Press));
    let ticket = both.world.brake.ticket();
    let sent = both
        .world
        .runner
        .run_to_send(&order, &only_notes(Mode::Background), &ticket);
    assert_eq!(code(sent).map(drop), Ok(()));
}

#[test]
fn the_keys_may_come_a_moment_after_the_line() {
    let mut both = both();
    both.goes_to_ours();
    let (notes, ours) = (both.notes.clone(), both.ours.clone());
    let came = later(&both.world, move |_| gives_the_keys(&notes, &ours));
    assert_eq!(both.act(press(SAVE)), Ok(()));
    came.join().unwrap();
}

/// The one that a line opens has the keys at once, and once it has closed they are in an older one. Another process
/// draws it when it is there to pick a file in. While the user is at it, too, nobody knows whose doing that is.
#[test]
fn the_keys_move_with_a_window_that_the_lines_open_and_close() {
    for (pid, is_touched) in [(NOTES, false), (NOTES, true), (HELPER, false), (HELPER, true)] {
        let mut both = both();
        let touches = |both: &Both| (0..u8::from(is_touched)).for_each(|_| both.world.desk.touch());
        let answer = if is_touched { REFUSED } else { Ok(()) };
        gives_the_keys(&both.notes, &both.ours);
        both.goes_to_ours();
        let field = both.opens(4, pid);
        touches(&both);
        assert_eq!(both.act(text("Hi")), answer, "opened by {pid}");
        assert_eq!(both.act(click(IN_NEW)), answer, "opened by {pid}");
        both.run(using(use_of(&field, Deed::Focus))).unwrap();
        both.world.desk.close_window(4);
        gives_the_keys(&both.notes, &both.ours);
        touches(&both);
        assert_eq!(both.act(text("Hi")), answer, "closed by {pid}");
    }
}

/// An app hides some of its windows and shows them again. They keep their numbers.
#[test]
fn one_that_a_line_shows_again_is_as_good_as_new() {
    let mut both = both();
    let World {
        desk, own, sent, mac, ..
    } = &both.world;
    let desk = WithHidden(desk.clone(), Hidden::new(vec![4].into()));
    both.world.runner = Runner::new(
        Arc::new(desk),
        own.clone(),
        Box::new(sent.clone()),
        Box::new(mac.clone()),
    );
    both.goes_to_ours();
    both.opens(4, NOTES);
    assert_eq!(both.act(text("Hi")), Ok(()));
}

/// Nobody has touched anything. But the user was writing there all the time, or until a tab or a question of Dardo took
/// the keys.
#[test]
fn once_the_window_of_dardo_has_closed_theirs_stays_theirs() {
    let clicks: fn(&mut Both) = |both| both.goes_to_ours();
    let opens_a_tab = |both: &mut Both| {
        both.world.desk.bring_forward(CHAT);
        both.keys_come_with_ours();
        both.run(Order::Tab(Tab::Named("Trips".into()))).unwrap();
        both.act(press(SAVE)).unwrap();
        both.goes_to_ours();
    };
    let closes_it_by_a_key = |both: &mut Both| {
        both.world.desk.bring_forward(CHAT);
        both.keys_come_with_ours();
        both.run(Order::Tab(Tab::Named("Trips".into()))).unwrap();
        both.act(press(&["cmd", "w"])).unwrap();
    };
    let is_asked = |both: &mut Both| {
        both.goes_to_ours();
        both.opens(4, NOTES);
        both.act(click(IN_NEW)).unwrap();
        both.world.desk.close_window(4);
    };
    for (way, works) in [
        ("click", clicks),
        ("tab", opens_a_tab),
        ("cmd+w", closes_it_by_a_key),
        ("question", is_asked),
    ] {
        let mut both = both();
        works(&mut both);
        both.world.desk.close_window(1);
        gives_the_keys(&both.notes, &both.theirs);
        assert_eq!(both.act(press(SAVE)), REFUSED, "{way}");
    }
}

/// It is theirs no more: what opens there gives the keys back when it closes.
#[test]
fn a_window_of_the_user_that_a_line_goes_to_is_one_of_dardo() {
    let mut both = both();
    both.goes_to_ours();
    both.act(Action::Move(BESIDE.center())).unwrap();
    both.opens(4, NOTES);
    both.act(click(IN_NEW)).unwrap();
    both.world.desk.close_window(4);
    gives_the_keys(&both.notes, &both.theirs);
    assert_eq!(both.act(press(SAVE)), Ok(()));
}

/// Its app can still say that another window is before it.
#[test]
fn what_opens_for_a_line_has_the_keys_of_the_next() {
    let mut both = both();
    let field = field_for_keys();
    let _window = window_of(&field, "To Ada", NEW);
    let (desk, notes, new) = (both.world.desk.clone(), both.notes.clone(), field.clone());
    both.world
        .mac
        .knows("notes", Place::App("/Applications/Notes.app".into()));
    both.world.mac.opens_in(NOTES, "Notes");
    both.world.mac.then(move || {
        desk.open_window(4, NOTES, NEW);
        gives_the_keys(&notes, &new);
    });
    both.run(Order::Open("Notes".into())).unwrap();
    assert_eq!(both.act(text("Hi")), Ok(()));
}

/// The window that comes before its others then can be that of the user. Without a line before, that one is meant.
#[test]
fn an_app_that_opens_by_its_name_leaves_the_lines_in_their_window() {
    for front in [NOTES, CHAT] {
        let mut both = both();
        both.world
            .mac
            .knows("notes", Place::App("/Applications/Notes.app".into()));
        both.world.mac.opens_in(NOTES, "Notes");
        both.world.desk.bring_forward(front);
        both.run(Order::Open("Notes".into())).unwrap();
        assert_eq!(both.act(press(SAVE)), Ok(()));
        both.keys_come_with_ours();
        both.goes_to_ours();
        both.run(Order::Open("Notes".into())).unwrap();
        // Behind the others they come with it.
        let (answer, keys) = if front == NOTES { (REFUSED, 0) } else { (Ok(()), 2) };
        assert_eq!((both.act(press(SAVE)), both.world.keys().len()), (answer, keys));
        assert_eq!(both.windows[1].done().len(), usize::from(front == CHAT));
    }
}

/// It can be busy, and each question would take its time then.
#[test]
fn the_app_that_the_user_is_in_is_asked_nothing_for_a_line_in_another() {
    let mut both = both();
    let chat = FakeElement::new("AXApplication").of(CHAT);
    both.world.desk.describe(CHAT, chat.clone());
    both.world.desk.bring_forward(CHAT);
    gives_the_keys(&both.notes, &both.ours);
    for action in [Action::Move(INSIDE), click(INSIDE), press(&["left"]), text("Hi")] {
        both.act(action.clone()).unwrap();
        assert_eq!(chat.reads(), 0, "{action:?}");
    }
}

/// Its app is busy, or hangs.
fn falls_silent(app: &Arc<FakeElement>) {
    for name in ["AXFocusedUIElement", "AXFocusedWindow", "AXMainWindow"] {
        let _ = app.clone().silent_on(name, Unanswered::NoReply);
    }
}

/// Nobody knows then which window has the keys. With nobody else in there they are where the last ones went.
#[test]
fn an_app_that_does_not_answer_gets_a_key_only_where_the_last_ones_went() {
    let names: fn(&mut Both) = |both| both.goes_to_ours();
    let types: fn(&mut Both) = |both| both.act(press(&["left"])).unwrap();
    for (front, line, is_there, answer) in [
        (CHAT, types, false, Ok(())),
        (CHAT, types, true, REFUSED),
        (CHAT, names, false, REFUSED),
        (NOTES, types, false, Ok(())),
        (NOTES, types, true, REFUSED),
        (NOTES, names, false, REFUSED),
    ] {
        let mut both = both();
        both.world.desk.bring_forward(front);
        gives_the_keys(&both.notes, &both.ours);
        line(&mut both);
        if is_there {
            both.world.desk.bring_forward(NOTES);
            both.world.desk.touch();
            both.world.desk.bring_forward(front);
        }
        falls_silent(&both.notes);
        assert_eq!(both.act(press(&["return"])), answer, "{front} {is_there}");
    }
}

/// Each question can take a second then.
#[test]
fn an_app_that_hangs_is_asked_no_more() {
    let mut both = both();
    both.goes_to_ours();
    falls_silent(&both.notes);
    let _ = both.notes.clone().meanwhile(|| thread::sleep(FORWARD));
    let asked = both.notes.reads();
    assert_eq!(both.act(press(&["return"])), REFUSED);
    assert_eq!(both.notes.reads() - asked, 2);
}

#[test]
fn a_key_waits_a_moment_for_the_answer() {
    let mut both = both();
    gives_the_keys(&both.notes, &both.ours);
    both.goes_to_ours();
    falls_silent(&both.notes);
    let (notes, looks) = (Arc::downgrade(&both.notes), AtomicUsize::new(0));
    let _ = both.notes.clone().meanwhile(move || {
        if looks.fetch_add(1, Ordering::SeqCst) == 3 {
            let _ = notes.upgrade().unwrap().answering();
        }
    });
    assert_eq!(both.act(press(&["return"])), Ok(()));
}

/// Where the lines have no window it is as good as its word that it has none.
#[test]
fn an_app_that_has_no_window_with_the_keys_gets_them() {
    let silent: fn(&mut Both) = |both| falls_silent(&both.notes);
    let has_none: fn(&mut Both) = |both| {
        both.goes_to_ours();
        both.notes.forget();
    };
    for (what, is_so) in [("silent", silent), ("has none", has_none)] {
        let mut both = both();
        is_so(&mut both);
        both.world.desk.touch();
        assert_eq!(both.act(press(&["return"])), Ok(()), "{what}");
    }
}

/// A link opens in the window that the user is in, and takes its time. What they press elsewhere moves nothing.
#[test]
fn who_leaves_the_window_that_a_link_opens_in_takes_no_key_along() {
    // Which apps they go to meanwhile.
    for (front, is_touched, visits, goes) in [
        (NOTES, false, &[][..], Ok(())),
        (NOTES, true, &[], REFUSED),
        (NOTES, true, &[CHAT], REFUSED),
        (CHAT, false, &[], Ok(())),
        (CHAT, true, &[], Ok(())),
    ] {
        let mut both = both();
        both.world.mac.browses_with("/Applications/Notes.app");
        both.world.mac.opens_in(NOTES, "Notes");
        both.world.desk.bring_forward(front);
        let main = |notes: &Arc<FakeElement>, window: &Arc<FakeElement>| {
            let _ = notes.clone().with("AXMainWindow", Attribute::Element(window.clone()));
        };
        let _ = both.notes.clone().meanwhile(|| ());
        main(&both.notes, &both.windows[1]);
        gives_the_keys(&both.notes, &both.ours);
        let (desk, notes) = (both.world.desk.clone(), both.notes.clone());
        let (theirs, window) = (both.theirs.clone(), both.windows[0].clone());
        both.world.mac.then(move || {
            (0..u8::from(is_touched)).for_each(|_| desk.touch());
            main(&notes, &window);
            gives_the_keys(&notes, &theirs);
            visits.iter().for_each(|app| desk.bring_forward(*app));
        });
        both.run(Order::Open("https://trips.example.com".into())).unwrap();
        let answer = [text("Hi"), press(&["return"])].map(|action| both.act(action));
        assert_eq!(answer, [goes, goes], "{front} {is_touched} {visits:?}");
        if goes.is_err() {
            gives_the_keys(&both.notes, &both.ours);
            assert_eq!(both.act(press(&["return"])), Ok(()), "it opened there");
        }
    }
}

/// Such as below a question of the app. A press on its button leaves the keys where the last line had them.
#[test]
fn nor_is_one_that_the_last_keys_went_to() {
    for (typed, is_touched) in [(true, false), (true, true), (false, false)] {
        let mut both = both();
        gives_the_keys(&both.notes, &both.ours);
        both.goes_to_ours();
        if typed {
            both.act(text("Hi")).unwrap();
        }
        let field = both.opens(4, NOTES);
        gives_the_keys(&both.notes, &both.ours);
        if is_touched {
            both.world.desk.touch();
        }
        both.run(using(use_of(&field, Deed::Focus))).unwrap();
        both.world.desk.close_window(4);
        let answer = if typed && !is_touched { Ok(()) } else { REFUSED };
        assert_eq!(both.act(text(" Ada")), answer, "typed: {typed}, touched: {is_touched}");
    }
}

/// A task can have hundreds of lines.
#[test]
fn a_window_of_the_user_is_noted_once() {
    let mut both = both();
    both.goes_to_ours();
    let held = Arc::strong_count(&both.windows[0]);
    both.goes_to_ours();
    assert_eq!(Arc::strong_count(&both.windows[0]), held);
}

/// The window of the lines is on no screen then, and no key and no button went with it.
#[test]
fn who_swipes_to_a_desktop_with_their_window_gets_no_key() {
    for is_named in [true, false] {
        let mut both = both();
        both.goes_to_ours();
        if !is_named {
            gives_the_keys(&both.notes, &both.ours);
            both.act(text("Hi Ada")).unwrap();
            gives_the_keys(&both.notes, &both.theirs);
        }
        both.world.desk.close_window(1);
        both.world.desk.swipe();
        assert_eq!(both.act(press(&["return"])), REFUSED, "named: {is_named}");
    }
}

/// Such as cmd+` to the next one.
#[test]
fn the_keys_stay_where_those_of_dardo_led_them() {
    let mut both = both();
    gives_the_keys(&both.notes, &both.ours);
    both.goes_to_ours();
    both.act(press(&["cmd", "`"])).unwrap();
    gives_the_keys(&both.notes, &both.theirs);
    assert_eq!(both.act(text("Hi")), Ok(()), "nobody else can have done it");
    both.world.desk.touch();
    assert_eq!(both.act(text("Hi")), Ok(()), "they did something elsewhere");
    both.world.desk.touch();
    gives_the_keys(&both.notes, &both.ours);
    assert_eq!(both.act(text("Hi")), REFUSED, "they came there");
}

/// One with tools or colours stands beside the window that it is for, and leaves the keys to that.
#[test]
fn a_press_on_a_panel_leaves_the_keys_where_they_were() {
    let some = |layer, subrole: &str, height| (layer, subrole.to_owned(), height);
    for (layer, subrole, height) in [
        some(3, "AXStandardWindow", 200.0),
        some(0, "AXFloatingWindow", 200.0),
        some(0, "AXStandardWindow", 30.0),
    ] {
        let mut both = both();
        gives_the_keys(&both.notes, &both.ours);
        both.goes_to_ours();
        let area = Rect::new(200.0, 450.0, 200.0, height);
        both.world.desk.show(Window {
            id: 5,
            pid: NOTES,
            owner: "Notes".into(),
            layer,
            area,
            alpha: 1.0,
        });
        let colour = button().placed(Rect::new(210.0, 455.0, 20.0, 20.0));
        let panel = window("Colours", from_ref(&colour)).of(NOTES).placed(area);
        let panel = panel.with("AXSubrole", Attribute::Text(subrole));
        let [theirs, ours] = both.windows.clone();
        let _ = both.notes.clone().around(&[theirs, ours, panel]);
        both.act(click(Point::new(215.0, 460.0))).unwrap();
        assert_eq!(colour.done(), ["AXPress"]);
        assert_eq!(both.act(press(SAVE)), Ok(()), "for the window below");
        gives_the_keys(&both.notes, &colour);
        assert_eq!(both.act(press(SAVE)), Ok(()), "for the panel");
    }
}

/// A sheet hangs on its window, and what has the keys can be a window itself.
#[test]
fn the_window_with_the_keys_is_found_from_wherever_they_are() {
    for in_ours in [true, false] {
        let mut both = both();
        both.goes_to_ours();
        both.world.desk.touch();
        let window = both.windows[usize::from(in_ours)].clone();
        let name = field_for_keys();
        let sheet = FakeElement::new("AXSheet").of(NOTES).around(from_ref(&name));
        let _ = window.clone().around(from_ref(&sheet));
        let _ = name.clone().with("AXWindow", Attribute::Element(sheet));
        for has_the_keys in [&name, &window] {
            gives_the_keys(&both.notes, has_the_keys);
            assert_eq!(both.act(press(SAVE)), if in_ours { Ok(()) } else { REFUSED });
        }
    }
}

#[test]
fn an_app_that_does_not_say_where_the_keys_are_gets_them() {
    let silent = || FakeElement::new("AXApplication").of(NOTES);
    let nowhere = FakeElement::new("AXGroup").of(NOTES);
    let of_no_window = silent().with("AXFocusedUIElement", Attribute::Element(nowhere));
    for (app, answer) in [
        (silent(), Ok(())),
        (of_no_window, Ok(())),
        // It names no element, and still the window.
        (
            silent().with("AXFocusedWindow", Attribute::Element(both().windows[0].clone())),
            REFUSED,
        ),
    ] {
        let mut both = both();
        both.goes_to_ours();
        both.world.desk.describe(NOTES, app);
        assert_eq!(both.act(press(SAVE)), answer);
    }
}

/// Nor does every app say what is at a place. Its window is there all the same.
#[test]
fn the_window_of_a_place_is_known_without_the_app() {
    let mut both = both();
    let _ = both.notes.clone().answering_for_all();
    both.goes_to_ours();
    assert_eq!(both.act(press(SAVE)), REFUSED);
}

/// They have left the app with their caret in theirs, and nobody sees it move. A look moves nothing.
#[test]
fn behind_the_others_the_window_of_the_lines_gets_the_keys() {
    for action in [text("Hi"), press(SAVE), Action::Hold("shift")] {
        let mut both = both();
        both.world.desk.bring_forward(CHAT);
        both.keys_come_with_ours();
        both.goes_to_ours();
        assert!(both.windows[1].done().is_empty());
        assert_eq!(both.act(action.clone()), Ok(()), "{action:?}");
        both.goes_to_ours();
        assert_eq!(both.act(action), Ok(()));
        assert_eq!(both.windows[1].done(), ["AXMain = true"]);
    }
}

/// Their app can take a second to say which window is the main one.
#[test]
fn who_comes_in_while_a_line_asks_keeps_the_keys() {
    let mut both = both();
    let desk = both.world.desk.clone();
    desk.bring_forward(CHAT);
    let theirs = Attribute::Element(both.windows[0].clone());
    let notes = Arc::downgrade(&both.notes);
    let _ = both.notes.clone().with("AXFocusedWindow", theirs).meanwhile(move || {
        // It has none, so the one with the keys is asked for next.
        if notes.upgrade().unwrap().was_asked("AXMainWindow") {
            desk.bring_forward(NOTES);
        }
    });
    let _ = both.run(using(use_of(&both.ours, Deed::Focus)));
    assert_eq!((both.world.front(), both.windows[1].done()), (Some(NOTES), vec![]));
}

/// An app brings its main window over those of the other apps as well, but for the one in front. It says that it is the
/// main one before it has come up.
#[test]
fn what_they_read_beside_it_stays_over_the_window_of_dardo() {
    let clicks: fn(&mut Both) = |both| {
        both.act(click(INSIDE)).unwrap();
        both.act(text("Hi")).unwrap();
    };
    let goes_there: fn(&mut Both) = |both| both.run(Order::Tab(Tab::Named("Trips".into()))).unwrap();
    // It was the main one before a line, and is so again.
    let goes_back: fn(&mut Both) = |both| {
        let shown = One::Shown(both.world.desk.process(NOTES).unwrap());
        let notes = both.notes.clone();
        let main = |window: Handle| drop(notes.clone().with("AXMainWindow", Attribute::Element(window)));
        main(both.windows[1].clone());
        let before = look(&mut both.world, &shown);
        main(both.windows[0].clone());
        assert!(put(&mut both.world, &shown, &before).is_ok());
    };
    let names: fn(&mut Both) = |both| both.run(using(use_of(&both.ours, Deed::Focus))).unwrap();
    for (what, line) in [("a click", clicks), ("its name", goes_there), ("an undo", goes_back)] {
        stays_over_it(what, line, true, false);
        // It stays where it is, and nothing has to go over it.
        stays_over_it(what, line, false, false);
    }
    // One of theirs lies over it in the same place, as when both fill the screen.
    for (what, line) in [("a field", names), ("its name", goes_there)] {
        stays_over_it(what, line, true, true);
        stays_over_it(what, line, false, true);
    }
}

fn stays_over_it(what: &str, line: fn(&mut Both), comes_up: bool, in_one_place: bool) {
    const READER: i32 = 700;
    let mut both = both();
    let desk = both.world.desk.clone();
    desk.open_app(READER, "Reader", "org.example.reader");
    desk.bring_forward(CHAT);
    let at = |x, y| Rect::new(x, y, 200.0, 200.0);
    // Each over the ones before it. The last but one does not touch the window of Dardo.
    let lie = [
        ("under", READER, at(0.0, 0.0)),
        ("ours", NOTES, Rect::new(100.0, 100.0, 400.0, 300.0)),
        ("page", READER, at(300.0, 200.0)),
        ("letter", READER, at(50.0, 50.0)),
        ("far", READER, at(900.0, 600.0)),
        ("front", CHAT, at(120.0, 120.0)),
    ];
    desk.close_window(1);
    let number = |place: usize| if place == 1 { 1 } else { 10 + place as u32 };
    let windows: Vec<_> = lie
        .iter()
        .enumerate()
        .map(|(place, &(name, pid, area))| {
            desk.open_window(number(place), pid, area);
            if in_one_place && place == 1 {
                both.theirs_lies_over_ours();
            }
            window(name, &[]).of(pid).placed(area)
        })
        .collect();
    let is_up = move |desk: &FakeDesk| {
        let place = |number: u32| desk.windows().iter().position(|window| window.id == number);
        place(1) < place(12)
    };
    // What was raised, and whether the window of Dardo was over it by then.
    let raised = Arc::new(Mutex::new(vec![]));
    let (listed, seen, on) = (windows.clone(), raised.clone(), desk.clone());
    let look = move || {
        let mut seen = seen.lock().unwrap();
        for ((name, ..), window) in lie.iter().zip(&listed) {
            if window.done() == ["AXRaise"] && !seen.iter().any(|(known, _)| known == name) {
                seen.push((*name, is_up(&on)));
            }
        }
    };
    let _ = has(&both.world, CHAT, from_ref(&windows[5]));
    let its = windows.iter().filter(|window| window.pid() == READER);
    let fronts = its.rev().map(|window| window.clone() as Handle).collect();
    let reader = FakeElement::new("AXApplication")
        .of(READER)
        .with("AXWindows", Attribute::Elements(fronts));
    desk.describe(READER, reader.meanwhile(look.clone()));
    both.keys_come_with_ours();
    let ours = both.windows[1].clone();
    let comes = thread::spawn(move || {
        for _ in 0..1000 {
            if !ours.done().is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
        thread::sleep(Duration::from_millis(30));
        for place in [1, 5].into_iter().filter(|_| comes_up) {
            desk.close_window(number(place));
            desk.open_window(number(place), lie[place].1, lie[place].2);
        }
    });
    line(&mut both);
    comes.join().unwrap();
    look();
    let over = if comes_up {
        vec![("page", true), ("letter", true)]
    } else {
        vec![]
    };
    assert_eq!(*raised.lock().unwrap(), over, "{what} {comes_up} {in_one_place}");
    assert!(windows[5].done().is_empty(), "{what} {:?}", windows[5].done());
    // Once more would bring it over them again.
    assert_eq!(both.windows[1].done(), ["AXMain = true"], "{what}");
}

/// The field gets the caret only in the window that has the keys.
#[test]
fn a_click_into_a_field_makes_its_window_the_main_one_before() {
    let mut both = both();
    both.world.desk.bring_forward(CHAT);
    let (notes, window, field) = (Arc::downgrade(&both.notes), both.windows[1].clone(), both.ours.clone());
    let had_caret = Arc::new(AtomicBool::new(true));
    let (has, main) = (had_caret.clone(), Attribute::Element(both.windows[0].clone()));
    let _ = both.notes.clone().with("AXMainWindow", main).meanwhile(move || {
        if !window.done().is_empty() {
            has.fetch_and(!field.done().is_empty(), Ordering::SeqCst);
            let _ = notes
                .upgrade()
                .unwrap()
                .with("AXMainWindow", Attribute::Element(window.clone()));
        }
    });
    both.act(click(INSIDE)).unwrap();
    assert!(!had_caret.load(Ordering::SeqCst) && !both.ours.done().is_empty());
}

/// An app can say yes to that and leave them where they are. And in front it takes them away from the user.
#[test]
fn where_that_gives_no_keys_nothing_goes_out() {
    for front in [CHAT, NOTES] {
        let mut both = both();
        // It would do as much without a key.
        let _ = both
            .theirs
            .clone()
            .doing(&["AXConfirm"])
            .taking(&["AXSelectedText", "AXSelectedTextRange"]);
        both.world.desk.bring_forward(front);
        both.goes_to_ours();
        for action in [
            text("Hi Ada"),
            press(&["cmd", "a"]),
            press(&["delete"]),
            press(&["return"]),
        ] {
            assert_eq!(both.act(action.clone()), REFUSED, "{action:?}");
        }
        assert!(both.world.sent.sent().is_empty() && both.theirs.done().is_empty());
        assert_eq!(both.windows[1].done().is_empty(), front == NOTES);
    }
}

#[test]
fn a_helper_that_nobody_sees_is_not_in_front() {
    let mut both = both();
    both.goes_to_ours();
    both.world.desk.open_app(HELPER, "Mouse", "org.example.mouse");
    both.world.desk.leave_the_dock(HELPER);
    assert_eq!(both.act(press(SAVE)), REFUSED);
    assert!(both.windows[1].done().is_empty());
}

/// What the user presses then is for the app in front. Once Dardo closes its window again, the one that they left is
/// theirs as before.
#[test]
fn behind_the_others_a_new_window_is_the_doing_of_the_lines() {
    let mut both = both();
    both.world.desk.bring_forward(CHAT);
    both.keys_come_with_ours();
    both.goes_to_ours();
    both.act(press(&["cmd", "n"])).unwrap();
    both.opens(4, NOTES);
    both.world.desk.touch();
    assert_eq!(both.act(text("Hi")), Ok(()));
    both.act(press(&["cmd", "w"])).unwrap();
    both.world.desk.close_window(4);
    gives_the_keys(&both.notes, &both.theirs);
    both.world.desk.touch();
    assert_eq!(both.act(press(&["return"])), REFUSED);
}

/// They were there between two lines, and left again. What they press elsewhere moves nothing there.
#[test]
fn who_was_there_meanwhile_gets_no_key_in_theirs() {
    let goes_to: fn(&Both) = |both| gives_the_keys(&both.notes, &both.theirs);
    let opens: fn(&Both) = |both| drop(both.opens(4, NOTES));
    // Or it is on another desktop.
    let closes_ours: fn(&Both) = |both| {
        both.world.desk.close_window(1);
        gives_the_keys(&both.notes, &both.theirs);
    };
    for (what, does) in [
        ("an older one", goes_to),
        ("a new one", opens),
        ("ours is gone", closes_ours),
    ] {
        for (front, is_there) in [(CHAT, false), (CHAT, true), (NOTES, true)] {
            let mut both = both();
            both.world.desk.bring_forward(front);
            gives_the_keys(&both.notes, &both.ours);
            both.act(text("Hi")).unwrap();
            if is_there && front == CHAT {
                both.world.desk.bring_forward(NOTES);
            }
            does(&both);
            both.world.desk.touch();
            // Who was there from the start came no more.
            both.world.desk.bring_forward(CHAT);
            let answer = if is_there { REFUSED } else { Ok(()) };
            let done = [text(" Ada"), press(&["return"])].map(|action| both.act(action));
            assert_eq!(done, [answer, answer], "{what} {front} {is_there}");
        }
    }
}

/// "Write hello here" is for where the user is.
#[test]
fn what_is_asked_anew_goes_where_they_are() {
    let mut both = both();
    assert_eq!(both.act(text("Hi")), Ok(()));
    both.goes_to_ours();
    both.world.runner.forget();
    assert_eq!(both.act(text("Hi")), Ok(()));
    both.goes_to_ours();
    let notes = both.world.desk.process(NOTES);
    both.world.runner.stay(notes, Instant::now());
    assert_eq!(both.act(text("Hi")), Ok(()));
}

#[test]
fn who_goes_to_another_window_gets_nothing_of_the_text_under_way() {
    for (leaves, front) in [(true, NOTES), (false, NOTES), (true, CHAT), (false, CHAT)] {
        let mut both = both();
        gives_the_keys(&both.notes, &both.ours);
        both.world.desk.bring_forward(front);
        let (desk, notes, theirs) = (both.world.desk.clone(), both.notes.clone(), both.theirs.clone());
        both.world.sent.after(1, move || {
            desk.touch();
            if leaves {
                desk.bring_forward(NOTES);
                gives_the_keys(&notes, &theirs);
            }
        });
        let done = both.act(text("Hi Ada, the boat leaves at nine and the train at ten"));
        let came = both.world.sent.sent().len();
        assert_eq!((done, came), if leaves { (Err("not_seen"), 1) } else { (Ok(()), 3) });
    }
}

/// Where nothing in it has the keys, the window itself has them.
#[test]
fn nor_does_what_is_typed_into_a_named_field_go_there() {
    let mut both = both();
    gives_the_keys(&both.notes, &both.windows[0]);
    let named = using(use_of(&both.ours, Deed::Type("Hi".into())));
    assert_eq!((both.run(named), both.world.sent.sent()), (REFUSED, vec![]));
}

/// The look at the panels comes after that at the window, and before the first letter.
#[test]
fn nor_who_goes_there_right_before_it() {
    let mut both = both();
    gives_the_keys(&both.notes, &both.ours);
    let (desk, notes, theirs) = (
        both.world.desk.clone(),
        Arc::downgrade(&both.notes),
        both.theirs.clone(),
    );
    let _ = both.notes.clone().meanwhile(move || {
        let notes = notes.upgrade().unwrap();
        if desk.touches() == 0 && notes.was_asked("AXFocusedWindow") {
            desk.touch();
            gives_the_keys(&notes, &theirs);
        }
    });
    let named = using(use_of(&both.ours, Deed::Type("Hi".into())));
    assert_eq!((both.run(named), both.world.sent.sent()), (Err("not_seen"), vec![]));
}

/// Whoever puts it back sees for itself where the keys are. The next line goes on in the window of the last one.
#[test]
fn what_goes_back_does_so_in_its_own_window() {
    let rich = long_field().around(&[FakeElement::new("AXStaticText")]);
    let mut both = both_with(rich);
    let page = FakeElement::new("AXWebArea").of(NOTES).around(from_ref(&both.ours));
    let _ = both.windows[1].clone().around(&[page]);
    gives_the_keys(&both.notes, &both.ours);
    let writes = |both: &Both, words: &'static str| {
        let field = both.ours.clone();
        both.world.sent.after(1, move || drop(field.clone().holding(words)));
    };
    let line = "1".to_owned();
    both.world.runner.keeps(Keeping {
        line: line.clone(),
        all: false,
    });
    writes(&both, "Hi");
    both.act(text("Hi")).unwrap();
    both.act(Action::Move(BESIDE.center())).unwrap();
    both.world.sent.sent();
    writes(&both, "");
    let ticket = both.world.brake.ticket();
    both.world.runner.take_back(&[line], Mode::Background, &ticket);
    assert_eq!(both.world.keys(), [("delete", To::Process(NOTES))]);
    assert_eq!(both.act(press(SAVE)), REFUSED);
}

#[test]
fn a_command_is_not_chosen_for_their_window() {
    let mut both = both();
    let save = item("Save");
    let menus: Handle = app_with(&[menu("Notes", &[]), menu("File", from_ref(&save))]);
    let bar = menus.element("AXMenuBar").unwrap();
    let _ = both.notes.clone().with("AXMenuBar", Attribute::Element(bar));
    both.goes_to_ours();
    let choose = || Order::Choose("File > Save".into());
    assert_eq!((both.run(choose()), save.done().len()), (REFUSED, 0));
    // It is done in the main window.
    both.world.desk.bring_forward(CHAT);
    both.keys_come_with_ours();
    assert_eq!((both.run(choose()), save.done().len()), (Ok(()), 1));
}

/// With the tabs of macOS each has a window of its own, and the one of before says nothing any more.
#[test]
fn a_tab_that_is_a_window_of_its_own_is_the_one_for_the_next_keys() {
    let mut world = world();
    let ((old, tabs), (new, _)) = (bar(&["Audio", "Invoices"], 1), bar(&["Audio", "Invoices"], 0));
    let [old, new] = [("Invoices", old), ("Audio", new)].map(|(name, bar)| window(name, &[bar]).of(NOTES));
    let app = has(&world, NOTES, &[old]);
    let (me, pressed) = (Arc::downgrade(&app), tabs[0].clone());
    let app = app.meanwhile(move || {
        if !pressed.done().is_empty() {
            let _ = me
                .upgrade()
                .unwrap()
                .with("AXMainWindow", Attribute::Element(new.clone()));
        }
    });
    let behind = only_notes(Mode::Background);
    world.run(Order::Tab(Tab::Named("Audio".into())), &behind).unwrap();
    world.desk.touch();
    let shown = (app.clone() as Handle).element("AXMainWindow").unwrap();
    let _ = app.with("AXFocusedWindow", Attribute::Element(shown));
    world.act(press(SAVE), &behind).unwrap();
}

/// There a click brings its window to the front.
#[test]
fn who_drives_goes_by_what_is_in_front() {
    let mut both = both();
    both.goes_to_ours();
    both.world.desk.touch();
    assert!(both.world.act(text("Hi"), &only_notes(Mode::Drive)).is_ok());
}

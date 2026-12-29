//! A browser has many pages in one window. While Dardo works in one tab the user may go to another, and no key is for
//! that one.

use std::slice::from_ref;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, Weak};

use super::again::BROWSER;
use super::*;

/// Where the first window lies, and another one.
const LIES: Rect = Rect::new(100.0, 100.0, 400.0, 300.0);
const BESIDE: Rect = Rect::new(600.0, 100.0, 400.0, 300.0);
/// The page of the first one, below its tabs.
const BELOW: Rect = Rect::new(100.0, 130.0, 400.0, 270.0);
const REFUSED: Result<(), &str> = Err("not_in_background");
/// The tab that the user writes in, and that of the lines.
pub(super) const NORA: usize = 0;
pub(super) const TRIPS: usize = 1;
/// On the button of that one.
const ON_TRIPS: Point = Point::new(180.0, 110.0);

struct Page {
    name: String,
    button: Arc<FakeElement>,
    page: Arc<FakeElement>,
    field: Arc<FakeElement>,
    /// How often somebody had pressed the button at the last look.
    pressed: usize,
}

/// A window with tabs, each with a field in its page. The one that was pressed last is on, and nobody finds the page of
/// another.
pub(super) struct Tabbed {
    window: Arc<FakeElement>,
    bar: Arc<FakeElement>,
    pages: Mutex<(Vec<Page>, usize)>,
    /// It has no bar while there is only one, as Safari.
    hides_its_bar: bool,
    /// A press on a button puts nothing on.
    is_deaf: AtomicBool,
}

impl Tabbed {
    /// The first one is on.
    fn with(names: &[&str], area: Rect, hides_its_bar: bool) -> Arc<Tabbed> {
        let window = FakeElement::new("AXWindow").of(BROWSER).placed(area);
        let tabbed = Arc::new(Tabbed {
            window: window.taking(&["AXMain", "AXMinimized"]).doing(&["AXRaise"]),
            bar: FakeElement::new("AXTabGroup").of(BROWSER),
            pages: Mutex::default(),
            hides_its_bar,
            is_deaf: AtomicBool::new(false),
        });
        tabbed.settles_when_asked(&tabbed.window);
        tabbed.settles_when_asked(&tabbed.bar);
        names.iter().for_each(|name| tabbed.opens(name));
        tabbed.shows(0);
        tabbed
    }

    fn settles_when_asked(self: &Arc<Self>, element: &Arc<FakeElement>) {
        let me: Weak<Tabbed> = Arc::downgrade(self);
        let _ = element
            .clone()
            .meanwhile(move || me.upgrade().iter().for_each(|me| me.settle()));
    }

    fn settle(&self) {
        let (pages, on) = &mut *self.pages.lock().unwrap();
        for (i, page) in pages.iter_mut().enumerate() {
            let pressed = page.button.done().len();
            let is_new = std::mem::replace(&mut page.pressed, pressed) != pressed;
            if is_new && !self.is_deaf.load(Ordering::Relaxed) {
                *on = i;
            }
        }
        for (i, page) in pages.iter().enumerate() {
            let _ = page.button.clone().with("AXValue", Attribute::Flag(i == *on));
            page.page.leave();
        }
        let Some(shown) = pages.get(*on) else { return };
        let inside = [&self.bar, &shown.page].map(Arc::clone);
        let has_bar = !self.hides_its_bar || pages.len() > 1;
        let _ = self.window.clone().around(if has_bar { &inside } else { &inside[1..] });
        let _ = self.window.clone().titled(&format!("{} - Browser", shown.name));
    }

    /// In a tab of its own, which is on then.
    fn opens(self: &Arc<Self>, name: &str) {
        self.settle();
        let button = FakeElement::new("AXRadioButton")
            .of(BROWSER)
            .titled(name)
            .doing(&["AXPress"]);
        let nth = self.pages.lock().unwrap().0.len() as f64;
        let button = button.placed(Rect::new(110.0 + 60.0 * nth, 105.0, 50.0, 20.0));
        self.settles_when_asked(&button);
        let field = field().of(BROWSER).doing(&["AXConfirm"]);
        let page = FakeElement::new("AXWebArea")
            .of(BROWSER)
            .placed(BELOW)
            .around(from_ref(&field));
        let (pages, on) = &mut *self.pages.lock().unwrap();
        *on = pages.len();
        pages.push(Page {
            name: name.into(),
            button,
            page,
            field,
            pressed: 0,
        });
        let buttons: Vec<_> = pages.iter().map(|page| page.button.clone()).collect();
        let _ = self.bar.clone().around(&buttons);
    }

    /// The one that is on closes, and the first one is on then.
    pub(super) fn closes(&self) {
        self.settle();
        let (pages, on) = &mut *self.pages.lock().unwrap();
        pages.remove(*on).button.forget();
        *on = 0;
        let buttons: Vec<_> = pages.iter().map(|page| page.button.clone()).collect();
        let _ = self.bar.clone().around(&buttons);
    }

    fn shows(&self, tab: usize) {
        self.settle();
        self.pages.lock().unwrap().1 = tab;
    }

    /// A link leads to another page in the same tab.
    fn goes_on(&self) {
        let field = field().of(BROWSER);
        let page = FakeElement::new("AXWebArea")
            .of(BROWSER)
            .placed(BELOW)
            .around(from_ref(&field));
        let (pages, on) = &mut *self.pages.lock().unwrap();
        pages[*on].page.leave();
        (pages[*on].page, pages[*on].field) = (page, field);
    }

    fn button(&self, tab: usize) -> Arc<FakeElement> {
        self.pages.lock().unwrap().0[tab].button.clone()
    }

    fn field(&self, tab: usize) -> Arc<FakeElement> {
        self.pages.lock().unwrap().0[tab].field.clone()
    }

    pub(super) fn is_on(&self) -> usize {
        self.settle();
        self.pages.lock().unwrap().1
    }

    /// How often all those buttons were asked something.
    fn asked(&self) -> usize {
        self.pages
            .lock()
            .unwrap()
            .0
            .iter()
            .map(|page| page.button.reads())
            .sum()
    }
}

/// A browser with these windows. The one that was made the main one last has the keys, and there the page that is on.
pub(super) struct Browser {
    pub(super) world: World,
    app: Arc<FakeElement>,
    pub(super) windows: Vec<Arc<Tabbed>>,
}

impl Browser {
    fn with(windows: Vec<Arc<Tabbed>>) -> Browser {
        let world = world();
        world.desk.open_app(BROWSER, "Browser", "org.example.browser");
        world.mac.browses_with("/Applications/Browser.app");
        for (number, area) in [(6, BESIDE), (5, LIES)] {
            if windows.len() > number as usize - 5 {
                world.desk.open_window(number, BROWSER, area);
            }
        }
        let elements: Vec<_> = windows.iter().map(|tabbed| tabbed.window.clone()).collect();
        let app = FakeElement::new("AXApplication").of(BROWSER).around(&elements);
        let listed = elements.into_iter().map(|window| window as Handle).collect();
        let app = app.with("AXWindows", Attribute::Elements(listed));
        let (me, all, told) = (
            Arc::downgrade(&app),
            windows.clone(),
            Mutex::new((vec![0; windows.len()], 0)),
        );
        let app = app.meanwhile(move || {
            let (told, main) = &mut *told.lock().unwrap();
            for (i, tabbed) in all.iter().enumerate() {
                let times = tabbed
                    .window
                    .done()
                    .iter()
                    .filter(|done| *done == "AXMain = true")
                    .count();
                if std::mem::replace(&mut told[i], times) != times {
                    *main = i;
                }
            }
            let window: Handle = all[*main].window.clone();
            let field: Handle = all[*main].field(all[*main].is_on());
            let app = me.upgrade().unwrap().with("AXMainWindow", Attribute::Element(window));
            let _ = app.with("AXFocusedUIElement", Attribute::Element(field));
        });
        world.desk.describe(BROWSER, app.clone());
        Browser { world, app, windows }
    }

    /// The user writes in one tab, and Dardo has begun to work in the other. This app is in front.
    pub(super) fn at_work(front: i32) -> Browser {
        let mut browser = Browser::with(vec![Tabbed::with(&["Nora", "Trips"], LIES, false)]);
        let _ = browser.windows[0].field(NORA).holding("Dear Nora");
        browser.windows[0].shows(TRIPS);
        browser.world.desk.bring_forward(front);
        browser.goes_to_ours();
        browser
    }

    /// Dardo is about to work in the tab that is on, and nothing in it has the caret for that.
    fn goes_to_ours(&mut self) {
        self.act(Action::Move(INSIDE)).unwrap();
        self.world.sent.sent();
    }

    /// The user is there for a moment, or goes on there if they were in it.
    fn user_comes(&self, does: impl FnOnce(&Arc<Tabbed>)) {
        let desk = &self.world.desk;
        let from = self.world.front().filter(|front| *front != BROWSER);
        from.iter().for_each(|_| desk.bring_forward(BROWSER));
        does(&self.windows[0]);
        desk.touch();
        from.into_iter().for_each(|from| desk.bring_forward(from));
    }

    /// The user puts that tab on.
    pub(super) fn user_goes_to(&self, tab: usize) {
        self.user_comes(|tabbed| tabbed.shows(tab));
    }

    fn run(&mut self, order: Order) -> Result<(), &'static str> {
        let app = Some(Target {
            name: "Browser".into(),
            shared: None,
        });
        let scope = Scope {
            app,
            ..everywhere(Mode::Background)
        };
        code(self.world.run(order, &scope)).map(drop)
    }

    fn act(&mut self, action: Action) -> Result<(), &'static str> {
        self.run(Order::Act(action))
    }

    /// Dardo closes the tab that is on.
    fn takes_cmd_w(&mut self) {
        let tabbed = self.windows[0].clone();
        self.world.sent.after(1, move || tabbed.closes());
        self.act(press(&["cmd", "w"])).unwrap();
        self.world.sent.sent();
    }

    fn tab(&mut self, name: &str) -> Result<(), &'static str> {
        self.run(Order::Tab(Tab::Named(name.into())))
    }

    fn holds(&self, tab: usize) -> String {
        (self.windows[0].field(tab) as Handle).value().unwrap()
    }
}

fn press(keys: &[Key]) -> Action {
    Action::Press(keys.to_vec())
}

fn return_key() -> Action {
    press(&["return"])
}

#[test]
fn no_key_goes_into_the_tab_that_the_user_went_to() {
    for front in [BROWSER, NOTES] {
        let mut browser = Browser::at_work(front);
        browser.user_goes_to(NORA);
        // The field there would take the text and the Return without a key.
        for action in [
            text("Hi Ada"),
            press(&["cmd", "a"]),
            press(&["delete"]),
            return_key(),
            Action::Hold("shift"),
        ] {
            assert_eq!(browser.act(action.clone()), REFUSED, "{action:?}");
        }
        assert!(browser.world.sent.sent().is_empty() && browser.windows[0].field(NORA).done().is_empty());
        assert_eq!(browser.holds(NORA), "Dear Nora");
    }
}

/// A place is chosen from a picture, and that shows the page of before.
#[test]
fn no_click_at_a_place_lands_in_another_tab() {
    let older: fn(&Arc<Tabbed>) = |tabbed| tabbed.shows(NORA);
    let new: fn(&Arc<Tabbed>) = |tabbed| tabbed.opens("Theo");
    let closes: fn(&Arc<Tabbed>) = |tabbed| tabbed.closes();
    for (what, does) in [("older", older), ("new", new), ("ours has closed", closes)] {
        for front in [BROWSER, NOTES] {
            let mut browser = Browser::at_work(front);
            browser.user_comes(does);
            let theirs = browser.windows[0].is_on();
            let had = browser.windows[0].field(theirs).done().len();
            assert_eq!(browser.act(click(INSIDE)), REFUSED, "{what} {front}");
            assert_eq!(browser.windows[0].field(theirs).done().len(), had, "{what} {front}");
            // Whoever names what is in it means that page.
            let field = use_of(&browser.windows[0].field(theirs), Deed::Focus);
            assert_eq!(
                (browser.run(using(field)), browser.act(return_key())),
                (Ok(()), Ok(())),
                "{what} {front}"
            );
        }
    }
}

#[test]
fn the_field_of_the_last_click_takes_its_text_all_the_same() {
    let mut browser = Browser::at_work(BROWSER);
    browser.act(click(INSIDE)).unwrap();
    browser.user_goes_to(NORA);
    assert_eq!(browser.act(text("Hi Ada")), Ok(()));
    assert_eq!([NORA, TRIPS].map(|tab| browser.holds(tab)), ["Dear Nora", "Hi Ada"]);
}

#[test]
fn who_goes_to_another_tab_gets_nothing_of_the_text_under_way() {
    let mut browser = Browser::at_work(BROWSER);
    let keys_only = FakeElement::new("AXTextArea").of(BROWSER).taking(&["AXFocused"]);
    browser.windows[0].pages.lock().unwrap().0[TRIPS].field = keys_only;
    let (desk, tabbed) = (browser.world.desk.clone(), browser.windows[0].clone());
    browser.world.sent.after(1, move || {
        desk.touch();
        tabbed.shows(NORA);
    });
    let done = browser.act(text("Hi Ada, the boat leaves at nine and the train at ten"));
    assert_eq!((done, browser.world.sent.sent().len()), (Err("not_seen"), 1));
}

#[test]
fn the_keys_go_with_a_page_that_goes_on_in_its_tab() {
    for front in [BROWSER, NOTES] {
        let mut browser = Browser::at_work(front);
        for _ in 0..2 {
            browser.windows[0].goes_on();
            browser.world.desk.touch();
            assert_eq!(browser.act(return_key()), Ok(()));
        }
    }
}

/// Such as after cmd+t or ctrl+tab. While the user is in the browser, too, or was, nobody knows whose doing it is.
#[test]
fn another_tab_is_the_doing_of_the_lines_until_the_user_has_been_there() {
    let new: fn(&Arc<Tabbed>) = |tabbed| tabbed.opens("New Tab");
    let older: fn(&Arc<Tabbed>) = |tabbed| tabbed.shows(NORA);
    for (what, turns) in [("new", new), ("older", older)] {
        for (front, is_touched) in [(NOTES, false), (NOTES, true), (BROWSER, false), (BROWSER, true)] {
            for action in [return_key(), click(INSIDE)] {
                let mut browser = Browser::at_work(front);
                browser.act(press(&["cmd", "t"])).unwrap();
                turns(&browser.windows[0]);
                (0..u8::from(is_touched)).for_each(|_| browser.world.desk.touch());
                let answer = if front == BROWSER && is_touched {
                    REFUSED
                } else {
                    Ok(())
                };
                assert_eq!(browser.act(action), answer, "{what} {front} {is_touched}");
            }
        }
        for front in [NOTES, BROWSER] {
            let mut browser = Browser::at_work(front);
            browser.act(press(&["cmd", "t"])).unwrap();
            browser.user_comes(turns);
            // Whoever was in it from the start came no more, and has been there all the same.
            browser.world.desk.bring_forward(NOTES);
            for action in [return_key(), text("Hi Ada")] {
                assert_eq!(browser.act(action), REFUSED, "{what} {front}, and they left");
            }
        }
    }
}

/// The browser goes back to another tab then. Only one that a line was about is as good as new.
#[test]
fn once_the_tab_of_dardo_has_closed_the_keys_are_for_none_of_the_user() {
    for (was_there, is_touched) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut browser = Browser::at_work(NOTES);
        if was_there {
            browser.tab("Nora").unwrap();
            browser.tab("Trips").unwrap();
        }
        browser.takes_cmd_w();
        (0..u8::from(is_touched)).for_each(|_| browser.world.desk.touch());
        let answer = if was_there { Ok(()) } else { REFUSED };
        assert_eq!(browser.act(return_key()), answer, "{was_there} {is_touched}");
    }
    // They close it, and go on in the other one.
    let mut browser = Browser::at_work(NOTES);
    browser.tab("Nora").unwrap();
    browser.tab("Trips").unwrap();
    browser.user_comes(|tabbed| tabbed.closes());
    assert_eq!(browser.act(return_key()), REFUSED);
}

/// A link opens in the window of the user, and its tab can come a moment later than the answer.
#[test]
fn the_tab_that_a_link_took_the_place_of_is_theirs() {
    for is_late in [false, true] {
        let mut browser = Browser::with(vec![Tabbed::with(&["Nora"], LIES, false)]);
        browser.world.desk.bring_forward(NOTES);
        browser.world.mac.opens_in(BROWSER, "Browser");
        let tabbed = browser.windows[0].clone();
        if !is_late {
            browser.world.mac.then(move || tabbed.opens("Trips"));
        }
        browser.run(Order::Open("https://trips.example.com".into())).unwrap();
        if is_late {
            browser.windows[0].opens("Trips");
        }
        browser.world.desk.touch();
        browser.takes_cmd_w();
        assert_eq!(browser.act(press(&["cmd", "w"])), REFUSED, "late: {is_late}");
    }
}

/// Behind the windows a browser takes its time. Until then the tab of before is on, whoever writes there.
#[test]
fn a_key_right_after_a_link_waits_for_its_tab() {
    let comes_in = |ms| Some(Duration::from_millis(ms));
    for (what, after, answer) in [
        ("in time", comes_in(0), Ok(())),
        ("later", comes_in(100), Ok(())),
        ("never", None, REFUSED),
    ] {
        for (front, hides_its_bar) in [(NOTES, false), (BROWSER, false), (NOTES, true)] {
            let mut browser = Browser::with(vec![Tabbed::with(&["Nora"], LIES, hides_its_bar)]);
            browser.world.desk.bring_forward(front);
            browser.world.mac.opens_in(BROWSER, "Browser");
            let tabbed = browser.windows[0].clone();
            browser.world.mac.then(move || {
                let tabbed = tabbed.clone();
                match after {
                    Some(Duration::ZERO) => tabbed.opens("Trips"),
                    Some(after) => drop(thread::spawn(move || {
                        thread::sleep(after);
                        tabbed.opens("Trips");
                    })),
                    None => {}
                }
            });
            browser.world.runner.keeps(Keeping {
                line: "1".into(),
                all: false,
            });
            browser.run(Order::Open("https://trips.example.com".into())).unwrap();
            let there = (browser.act(return_key()), browser.windows[0].is_on());
            let on = if answer.is_ok() { TRIPS } else { NORA };
            assert_eq!(there, (answer, on), "{what} {front} {hides_its_bar}");
            // Whoever names what is in that page means it.
            let field = use_of(&browser.windows[0].field(on), Deed::Focus);
            assert_eq!(
                (browser.run(using(field)), browser.act(return_key())),
                (Ok(()), Ok(())),
                "{what}"
            );
        }
    }
}

/// By its name, or by a click on its button, which is in no page.
#[test]
fn behind_the_others_a_line_goes_back_to_its_tab() {
    type Way = fn(&mut Browser) -> Result<(), &'static str>;
    let ways: [Way; 2] = [|browser| browser.tab("Trips"), |browser| browser.act(click(ON_TRIPS))];
    for way in ways {
        let mut browser = Browser::at_work(NOTES);
        browser.user_goes_to(NORA);
        assert_eq!((way(&mut browser), browser.windows[0].is_on()), (Ok(()), TRIPS));
        browser.world.desk.touch();
        assert_eq!(browser.act(return_key()), Ok(()));
    }
}

/// By its name, or by a press on its button.
#[test]
fn nobody_takes_the_page_from_the_user_who_is_at_work_in_it() {
    type Way = fn(&mut Browser) -> Result<(), &'static str>;
    let ways: [Way; 3] = [
        |browser| browser.tab("Trips"),
        |browser| {
            let button = use_of(&browser.windows[0].button(TRIPS), Deed::Press);
            browser.run(using(button))
        },
        |browser| browser.act(click(ON_TRIPS)),
    ];
    for way in ways {
        let mut browser = Browser::at_work(BROWSER);
        browser.user_goes_to(NORA);
        assert_eq!((way(&mut browser), browser.windows[0].is_on()), (REFUSED, NORA));
        // It goes there while they do nothing, and as the first thing that they asked for.
        browser.tab("Nora").unwrap();
        assert_eq!((way(&mut browser), browser.windows[0].is_on()), (Ok(()), TRIPS));
        browser.user_goes_to(NORA);
        browser.world.runner.forget();
        assert_eq!((way(&mut browser), browser.windows[0].is_on()), (Ok(()), TRIPS));
    }
}

/// The press puts it on a moment later, whatever the user does elsewhere. No key is for the one that is on until then.
#[test]
fn a_press_on_the_button_of_a_tab_goes_there() {
    for (is_deaf, there) in [(false, (Ok(()), NORA)), (true, (REFUSED, TRIPS))] {
        let mut browser = Browser::at_work(NOTES);
        browser.windows[0].is_deaf.store(is_deaf, Ordering::Relaxed);
        let button = use_of(&browser.windows[0].button(NORA), Deed::Press);
        browser.run(using(button)).unwrap();
        browser.world.desk.touch();
        assert_eq!((browser.act(return_key()), browser.windows[0].is_on()), there);
    }
}

/// The main one would take the keys from the window that they write in.
#[test]
fn a_tab_of_another_window_comes_on_there_and_the_keys_stay_with_the_user() {
    let windows = || {
        let ours = Tabbed::with(&["News", "Trips"], BESIDE, false);
        Browser::with(vec![Tabbed::with(&["Nora"], LIES, false), ours])
    };
    let mut browser = windows();
    assert_eq!((browser.tab("Trips"), browser.windows[1].is_on()), (Ok(()), TRIPS));
    // The window that is there already is only named.
    assert_eq!(browser.tab("Trips"), Ok(()));
    assert!(browser.windows[1].window.done().is_empty() && browser.windows[0].window.done().is_empty());
    assert_eq!(browser.act(return_key()), REFUSED);

    // While it is busy nobody knows whose window is the main one.
    let mut browser = windows();
    for name in ["AXMainWindow", "AXFocusedWindow"] {
        let _ = browser.app.clone().silent_on(name, Unanswered::NoReply);
    }
    assert_eq!((browser.tab("Trips"), browser.windows[1].is_on()), (Ok(()), TRIPS));
    assert!(browser.windows[1].window.done().is_empty());

    // It would come out of the Dock before theirs.
    let mut browser = windows();
    let _ = browser.windows[1]
        .window
        .clone()
        .with("AXMinimized", Attribute::Flag(true));
    assert_eq!(browser.tab("Trips"), REFUSED);
    assert!(browser.windows[1].window.done().is_empty() && browser.windows[1].is_on() != TRIPS);

    let mut browser = windows();
    browser.world.desk.bring_forward(NOTES);
    assert_eq!((browser.tab("Trips"), browser.act(return_key())), (Ok(()), Ok(())));
    assert_eq!(browser.windows[1].window.done(), ["AXMain = true"]);
}

#[test]
fn a_browser_without_a_bar_has_one_once_there_is_another_tab() {
    for (front, answer) in [(NOTES, Ok(())), (BROWSER, REFUSED)] {
        let mut browser = Browser::with(vec![Tabbed::with(&["Trips"], LIES, true)]);
        browser.world.desk.bring_forward(front);
        browser.goes_to_ours();
        browser.world.desk.touch();
        assert_eq!(browser.act(return_key()), Ok(()));
        browser.windows[0].opens("Nora");
        browser.world.desk.touch();
        assert_eq!(browser.act(return_key()), answer);
    }
}

/// To look for the tab takes some fifty questions, and more of a window with many.
#[test]
fn the_other_tabs_are_not_asked_again() {
    let names: Vec<String> = (0..60).map(|nth| format!("Page {nth}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut browser = Browser::with(vec![Tabbed::with(&names, LIES, false)]);
    browser.goes_to_ours();
    let asked = browser.windows[0].asked();
    for _ in 0..3 {
        browser.act(click(INSIDE)).unwrap();
        browser.act(text("Hi")).unwrap();
        browser.act(return_key()).unwrap();
    }
    let by_a_line = (browser.windows[0].asked() - asked) / 9;
    assert!((asked, by_a_line) <= (120, 3), "{asked} {by_a_line}");
    // Nor while a line waits for its tab.
    browser.user_goes_to(1);
    let asked = browser.windows[0].asked();
    assert_eq!(browser.act(return_key()), REFUSED);
    let waiting = browser.windows[0].asked() - asked;
    assert!(waiting < 300, "{waiting}");
}

/// Its settings can have tabs, and a button leads from one to the next.
#[test]
fn the_tabs_of_an_app_that_is_no_browser_say_nothing() {
    let mut world = world();
    let (bar, tabs) = tab::bar(&["General", "Shortcuts"], 0);
    let field = field();
    let window = tab::window("Settings", &[bar, field.clone()]).of(NOTES).placed(LIES);
    let app = tab::has(&world, NOTES, from_ref(&window));
    let _ = app.with("AXFocusedUIElement", Attribute::Element(field));
    let behind = only_notes(Mode::Background);
    world.act(Action::Move(INSIDE), &behind).unwrap();
    assert!((tabs[1].clone() as Handle).perform("AXPress"));
    world.desk.touch();
    world.act(return_key(), &behind).unwrap();
    assert_eq!(tabs.iter().map(|tab| tab.reads()).sum::<usize>(), 0);
}

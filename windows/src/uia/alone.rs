//! One element told alone, of whatever app: what a click would press, and what
//! has the keys. The brain asks the user before it presses "Delete", and nobody
//! lists the elements of a whole screen.

use dardo_console::backend::NoAnswer;
use dardo_console::privacy::{AxNode, dialog_text};
use dardo_lines::boxes::{self, App, Kind, Named, Shown};

use super::{UiaElement, control, is_dialog, non_empty, role, to_ax};

/// How far out from what is at a place the one that takes a click there is: an
/// icon in a button, a text in a link.
const TAKES: usize = 4;
/// How far out from a control without a name the group that names it is.
const NAMES: usize = 12;
/// The window class of the desktop, which every window is in.
const DESKTOP_CLASS: &str = "#32769";
/// That of Chrome, of Edge and of each app that is one inside.
const CHROME_CLASS: &str = "Chrome_WidgetWin_1";
const FIREFOX_CLASS: &str = "MozillaWindowClass";

/// An element and all that it is in, from the inside out, as far as a password field.
pub trait Outwards {
    /// What each of them is, and no word of it: of a text in a password field
    /// that may be the password.
    fn kinds(&self) -> &[UiaElement];
    /// One of them with its names. `None`: it is gone.
    fn named(&self, nth: usize) -> Option<UiaElement>;
    /// The same with what is in it, as much of it as says what a dialog asks.
    fn whole(&self, nth: usize) -> Option<UiaElement>;
    /// The first of them and the boxes that it is in, with their names. A page has more of these than whoever looks
    /// for controls hears of: `<p>` is one.
    fn boxes(&self, most: usize) -> Vec<UiaElement>;
    /// One of those with what is in it.
    fn in_box(&self, nth: usize) -> Option<UiaElement>;
    /// So many pixels of the screen are one point.
    fn dense(&self) -> f64;
    /// What is first in the first of them, wherever it is.
    fn inside(&self) -> Option<UiaElement>;
    /// One of these got no answer, or not all of it: more may be there than anybody was told.
    fn is_cut(&self) -> bool;
    /// Its app was first asked about a page a moment ago.
    fn is_new(&self) -> bool;
    /// Only since a moment ago it has the keys, as its app says it in these words.
    fn has_just_got_them(&self, says: &str) -> bool;
}

/// What a click on the first of them presses, and no word of what is written in
/// it. `None`: nothing there takes one, or nothing says what it is. `first`
/// hears what is known before more is asked: an app can hang.
pub fn clicked(
    around: &dyn Outwards,
    start_time: &dyn Fn(u32) -> Option<u64>,
    first: &dyn Fn(&AxNode),
) -> Result<Option<AxNode>, NoAnswer> {
    if is_before_its_page(around) {
        return Err(NoAnswer);
    }
    // All of it is asked, or it is never got ready.
    let is_new = is_getting_ready(around);
    let first = |node: &AxNode| {
        if !is_new {
            first(node);
        }
    };
    let found = pressed(around, start_time, &first);
    if is_new {
        return Err(NoAnswer);
    }
    unless_cut(around, found)
}

/// A browser shows a page before it tells of it. Until then it says at once that its own window is there, or the frame
/// where a shop has the card paid, and nothing in it. On a heavy page, where "Pay 40 €" stood, Chrome did so for ten
/// seconds. Some pages hold nothing for good: a blank one, a game of boxes without a word.
fn is_before_its_page(around: &dyn Outwards) -> bool {
    let kinds = around.kinds();
    let Some(first) = kinds.first() else { return false };
    let is_in = |class: &str| kinds.iter().any(|kind| kind.class_name == class);
    let is_firefox = is_in(FIREFOX_CLASS);
    let is_page = |kind: &UiaElement| kind.control_type == control::DOCUMENT;
    let is_pane = |kind: &UiaElement| matches!(kind.control_type, control::WINDOW | control::PANE);
    if !(is_firefox || is_in(CHROME_CLASS)) || !(is_page(first) || is_pane(first)) {
        return false;
    }
    let inside = around.inside();
    if !is_firefox {
        return match is_page(first) {
            // A page takes the keys, and a frame is one that does not.
            true => inside.is_none() && !first.takes_keys,
            // Its window holds the page, which has no place on the screen yet.
            false => inside.as_ref().is_some_and(is_page),
        };
    }
    if kinds.iter().any(is_page) {
        return is_pane(first) && inside.is_none();
    }
    // Its window takes a click, it says, and so do the buttons around the page.
    let is_on_one = takes_a_click(kinds).is_some_and(|nth| !is_pane(&kinds[nth]));
    inside.is_some() && !is_on_one
}

/// Where the page is that this is in, when Chrome shows it, or an app that is one inside.
pub fn page_of_chrome(kinds: &[UiaElement]) -> Option<[i32; 4]> {
    let page = kinds.iter().find(|kind| kind.control_type == control::DOCUMENT)?;
    let is_chrome = kinds.iter().any(|kind| kind.class_name == CHROME_CLASS);
    is_chrome.then(|| page.rect.map(|side| side as i32))
}

/// Firefox gets ready what it says of its pages once somebody asks it. The first time a "Pay 40 €" had no name yet, or the
/// page had nothing in it there: 28 times of 28, and for 60 ms or so.
fn is_getting_ready(around: &dyn Outwards) -> bool {
    let has = |is_one: &dyn Fn(&UiaElement) -> bool| around.kinds().iter().any(is_one);
    let is_on_a_page = has(&|kind| kind.control_type == control::DOCUMENT);
    is_on_a_page && has(&|kind| kind.class_name == FIREFOX_CLASS) && around.is_new()
}

/// Where somebody gave no answer, that nothing was found does not say that nothing is there.
fn unless_cut(around: &dyn Outwards, found: Option<AxNode>) -> Result<Option<AxNode>, NoAnswer> {
    match found {
        None if around.is_cut() => Err(NoAnswer),
        found => Ok(found),
    }
}

fn pressed(around: &dyn Outwards, start_time: &dyn Fn(u32) -> Option<u64>, first: &dyn Fn(&AxNode)) -> Option<AxNode> {
    let kinds = around.kinds();
    let nth = password(kinds).or_else(|| takes_a_click(kinds));
    // First what is said of what says itself that it takes one: a slow app may say no more in time.
    let told = nth.and_then(|nth| {
        let is_known = |node: &AxNode| node.title.is_some() || node.label.is_some() || is_written_in(&kinds[nth]);
        let first = |node: &AxNode| {
            if is_known(node) {
                first(node);
            }
        };
        tell(around, nth, start_time, &first).filter(is_known)
    });
    if nth.is_some_and(|nth| kinds[nth].is_password || !is_a_box(&kinds[nth])) {
        return told;
    }
    let Some((named, of)) = boxed(around) else {
        return told;
    };
    let node = match told {
        Some(node) => node,
        None => AxNode {
            in_dialog: dialog_around(around, 0, start_time)?,
            ..to_ax(&of, start_time)
        },
    };
    Some(goes_by(named, node))
}

/// What a page made a button and its browser calls a box, a picture or a text:
/// `<div onclick>Delete</div>`.
fn boxed(around: &dyn Outwards) -> Option<(Named, UiaElement)> {
    let mut found = around.boxes(TAKES);
    let boxes = found.iter().take_while(|one| is_a_box(one)).count();
    found.truncate(boxes);
    let dense = around.dense();
    let shown = |of: &UiaElement| Shown {
        kind: match role(of.control_type) {
            _ if of.is_heading => Kind::Heading,
            "text" => Kind::Text,
            "row" | "cell" => Kind::Row,
            _ => Kind::Other,
        },
        size: Some([of.rect[2], of.rect[3]].map(|side| side as f64 / dense)),
        // A text is called what is written in it.
        names: match role(of.control_type) {
            "text" => vec![of.help_text.clone()],
            _ => vec![of.name.clone(), of.help_text.clone()],
        },
    };
    let shown: Vec<Shown> = found.iter().map(shown).collect();
    let named = boxes::name_of(&shown, &mut Asked { around, found: &found })?;
    let of = found.swap_remove(named.nth);
    Some((named, of))
}

/// The brain hears of a box as a button: it asks before it presses one of [this name](boxes::name_of).
fn goes_by(named: Named, node: AxNode) -> AxNode {
    let [title, label, placeholder] = named.names([node.title, node.label, node.placeholder]);
    AxNode {
        role: "button".into(),
        title,
        label,
        placeholder,
        boxed: true,
        ..node
    }
}

/// Its app does not say what a click on it does.
fn is_a_box(kind: &UiaElement) -> bool {
    matches!(role(kind.control_type), "group" | "image" | "text") || is_a_row(kind)
}

/// Of a list or a table, or a cell of one.
fn is_a_row(kind: &UiaElement) -> bool {
    matches!(role(kind.control_type), "row" | "cell")
}

fn does_something(kind: &UiaElement) -> bool {
    let does = kind.patterns;
    does.invoke || does.toggle || does.selection_item
}

struct Asked<'a> {
    around: &'a dyn Outwards,
    found: &'a [UiaElement],
}

impl App for Asked<'_> {
    fn text(&mut self, nth: usize) -> Option<String> {
        non_empty(&self.found[nth].name)
    }

    /// Firefox says it of all that is in a box that waits for the click, too.
    fn can_press(&mut self, nth: usize) -> bool {
        let is_so = |nth: usize, is: &dyn Fn(&UiaElement) -> bool| self.found.get(nth).is_some_and(is);
        let is_nameless = |of: &UiaElement| of.control_type == control::TEXT || of.name.is_empty();
        let is_a_part = nth == 0 && is_so(nth, &is_nameless) || is_so(nth, &is_a_row) && is_so(nth + 1, &is_a_row);
        is_so(nth, &does_something) && !(is_a_part && is_so(nth + 1, &does_something))
    }

    fn texts(&mut self, nth: usize) -> Vec<String> {
        let mut texts = vec![];
        let mut left = Vec::from_iter(self.around.in_box(nth));
        while let Some(part) = left.pop() {
            match role(part.control_type) {
                _ if part.is_password => {}
                // What has nothing in it is called what is written there.
                "text" | "row" | "cell" if part.children.is_empty() => texts.push(part.name),
                "text" | "row" | "cell" | "group" | "image" => left.extend(part.children),
                // What is on a control in it is about that one.
                _ => {}
            }
        }
        texts
    }
}

/// What has the keys, whatever it is. The first of them says that it has: a
/// browser that has not told of its page says it of its window, and a "Pay 40 €"
/// on the page was pressed by a Return.
pub fn focused(around: &dyn Outwards, start_time: &dyn Fn(u32) -> Option<u64>) -> Result<Option<AxNode>, NoAnswer> {
    if is_before_its_page(around) {
        return Err(NoAnswer);
    }
    let kinds = around.kinds();
    let nth = password(kinds).unwrap_or(0);
    let found = tell(around, nth, start_time, &|_| ());
    // So it does for a third of a second of each page that opens, and Firefox
    // has no name for the button at first.
    let is_browser = |kind: &UiaElement| matches!(&*kind.class_name, CHROME_CLASS | FIREFOX_CLASS);
    if let Some(node) = found.as_ref().filter(|_| kinds.iter().any(is_browser)) {
        let is_new = around.has_just_got_them(&format!("{} {:?}", node.role, node.title));
        let is_a_place = matches!(&*node.role, "document" | "window" | "group");
        // A password is covered at once.
        if is_new && !node.secure && (is_a_place || node.title.is_none()) {
            return Err(NoAnswer);
        }
    }
    unless_cut(around, found)
}

/// Whatever is in a password field counts as that field.
fn password(kinds: &[UiaElement]) -> Option<usize> {
    kinds.iter().position(|kind| kind.is_password)
}

/// The first of them is something to press itself, or on one: a button, a link, a field.
pub fn is_pressed(kinds: &[UiaElement]) -> bool {
    takes_a_click(kinds).is_some_and(|nth| !is_a_box(&kinds[nth]))
}

/// The nearest that is a control, or says that a click does something.
fn takes_a_click(kinds: &[UiaElement]) -> Option<usize> {
    let near = || kinds.iter().take(TAKES);
    let is_control = |kind: &UiaElement| match role(kind.control_type) {
        // A page is under everything on it. One to write in takes the caret.
        "document" => kind.patterns.value,
        "window" | "group" | "image" | "text" => false,
        _ => true,
    };
    let control = near().position(is_control);
    let inside = near().take(control.unwrap_or(TAKES)).position(does_something);
    match control.map(|nth| role(kinds[nth].control_type)) {
        // A row has buttons of its own in it. What is in any other is a part of it.
        Some("row" | "cell") | None => inside.or(control),
        Some(_) => control,
    }
}

fn is_written_in(kind: &UiaElement) -> bool {
    kind.is_password || matches!(role(kind.control_type), "field" | "combobox" | "document")
}

/// A text of many lines, as the one of Notepad. Its role is that of a page to read,
/// too, and the brain looks after every text whether such a page has taken it.
fn is_open(kind: &UiaElement) -> bool {
    role(kind.control_type) == "document" && kind.patterns.value
}

fn tell(
    around: &dyn Outwards,
    nth: usize,
    start_time: &dyn Fn(u32) -> Option<u64>,
    first: &dyn Fn(&AxNode),
) -> Option<AxNode> {
    let kinds = around.kinds();
    let mut node = to_ax(&around.named(nth)?, start_time);
    // That it is one is enough, and a picture waits to have it black: nobody asks
    // what is around it.
    if node.secure {
        return Some(node);
    }
    node.takes_text = is_open(&kinds[nth]).then_some(true);
    // The brain goes by every name that it is told: the bin on the row of a mail does something else than the row.
    let has_label = node.label.is_some();
    let [inside, mut help] = if has_label {
        [None, None]
    } else {
        names_inside(around, nth)
    };
    say(&mut node, inside);
    if node.title.is_none() && node.label.is_none() {
        let [group, its_help] = names_around(around, nth);
        say(&mut node, group);
        help = help.or(its_help);
    }
    if !is_written_in(&kinds[nth]) {
        say(&mut node, help);
    }
    node.in_dialog = dialog_around(around, nth, start_time)?;
    first(&node);
    if has_label {
        for name in names_inside(around, nth) {
            say(&mut node, name);
        }
    }
    Some(node)
}

/// An "OK" means what the dialog around it asks. `None`: one that does not answer is no reason to tell of the "OK"
/// alone.
fn dialog_around(around: &dyn Outwards, nth: usize, start_time: &dyn Fn(u32) -> Option<u64>) -> Option<Option<String>> {
    let kinds = around.kinds();
    for outer in (nth..kinds.len()).filter(|outer| is_dialog(&kinds[*outer])) {
        let dialog = to_ax(&around.whole(outer)?, start_time);
        let text = dialog_text(&dialog, dialog.owner?);
        if !text.is_empty() {
            return Some(Some(text));
        }
    }
    Some(None)
}

/// In a place that is free, unless it is said already.
fn say(node: &mut AxNode, name: Option<String>) {
    let is_told = [&node.title, &node.label, &node.placeholder].contains(&&name);
    let mut places = [&mut node.label, &mut node.placeholder].into_iter();
    if let Some(place) = places.find(|place| place.is_none() && !is_told) {
        *place = name;
    }
}

/// What the pointer is on says what a row or a button is about. Not of a field:
/// the text in one is what somebody wrote.
fn names_inside(around: &dyn Outwards, nth: usize) -> [Option<String>; 2] {
    if is_written_in(&around.kinds()[nth]) {
        return [None, None];
    }
    names_among(around, 0..nth)
}

/// Of the nearest group with one. The title of a window or of a page says
/// nothing of what is in it.
fn names_around(around: &dyn Outwards, nth: usize) -> [Option<String>; 2] {
    let kinds = around.kinds();
    let is_title = |outer: usize| {
        let next = kinds.get(outer + 1);
        matches!(role(kinds[outer].control_type), "window" | "document")
            || next.is_none_or(|next| next.class_name == DESKTOP_CLASS)
    };
    let groups = (nth + 1..kinds.len()).take(NAMES);
    names_among(around, groups.take_while(|outer| !is_title(*outer)))
}

/// The nearest name, and the nearest title of one without a name, as pictures have it. The name counts first: that title
/// would hide what the box around the picture is called.
fn names_among(around: &dyn Outwards, mut some: impl Iterator<Item = usize>) -> [Option<String>; 2] {
    let mut help = None;
    let name = some.find_map(|nth| {
        let named = around.named(nth)?;
        let name = non_empty(&named.name);
        help = help
            .take()
            .or_else(|| non_empty(&named.help_text).filter(|_| name.is_none()));
        name
    });
    [name, help]
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::slice;

    use super::super::control::*;
    use super::super::{DIALOG_CLASS, Patterns};
    use super::*;

    /// As a pane, no more than a group to this program.
    const GROUP: i32 = 50026;
    const APP: u32 = 10;

    fn some(control_type: i32, name: &str) -> UiaElement {
        UiaElement {
            control_type,
            name: name.into(),
            process_id: APP,
            is_enabled: true,
            ..UiaElement::default()
        }
    }

    fn pressable(of: UiaElement) -> UiaElement {
        UiaElement {
            patterns: Patterns {
                invoke: true,
                ..Patterns::default()
            },
            ..of
        }
    }

    fn password_field(name: &str) -> UiaElement {
        UiaElement {
            is_password: true,
            ..some(EDIT, name)
        }
    }

    fn dialog(title: &str, says: &str) -> UiaElement {
        UiaElement {
            class_name: DIALOG_CLASS.into(),
            children: vec![some(TEXT, says), some(BUTTON, "OK")],
            ..some(WINDOW, title)
        }
    }

    /// What an app shows, from the inside out. It tells what it was asked for.
    struct App {
        all: Vec<UiaElement>,
        kinds: Vec<UiaElement>,
        named: RefCell<Vec<usize>>,
        /// It does not say what is in anything.
        hangs: bool,
        /// Once it is asked about boxes, it says nothing more.
        tires: bool,
        is_tired: Cell<bool>,
        is_cut: Cell<bool>,
        is_new: bool,
        /// What was known before more was asked.
        first: RefCell<Vec<AxNode>>,
    }

    impl App {
        /// In a window.
        fn new(all: impl IntoIterator<Item = UiaElement>) -> App {
            App::on_the_desktop(all.into_iter().chain([some(WINDOW, "Delete it all")]))
        }

        fn on_the_desktop(all: impl IntoIterator<Item = UiaElement>) -> App {
            let desktop = UiaElement {
                class_name: DESKTOP_CLASS.into(),
                ..some(PANE, "Desktop 1")
            };
            let all: Vec<UiaElement> = all.into_iter().chain([desktop]).collect();
            let without_words = |of: &UiaElement| UiaElement {
                name: String::new(),
                help_text: String::new(),
                automation_id: String::new(),
                children: vec![],
                ..of.clone()
            };
            App {
                kinds: all.iter().map(without_words).collect(),
                all,
                named: RefCell::default(),
                hangs: false,
                tires: false,
                is_tired: Cell::default(),
                is_cut: Cell::default(),
                is_new: false,
                first: RefCell::default(),
            }
        }

        fn says(&self) -> Result<Option<AxNode>, NoAnswer> {
            let first = |node: &AxNode| self.first.borrow_mut().push(node.clone());
            clicked(self, &|pid| Some(pid.into()), &first)
        }

        fn clicked(&self) -> Option<AxNode> {
            self.says().ok().flatten()
        }

        fn focused(&self) -> Option<AxNode> {
            focused(self, &|pid| Some(pid.into())).ok().flatten()
        }

        fn answers(&self, hangs: bool, one: UiaElement) -> Option<UiaElement> {
            let hangs = hangs || self.is_tired.get();
            self.is_cut.set(self.is_cut.get() || hangs);
            (!hangs).then_some(one)
        }
    }

    impl Outwards for App {
        fn kinds(&self) -> &[UiaElement] {
            &self.kinds
        }
        fn named(&self, nth: usize) -> Option<UiaElement> {
            self.named.borrow_mut().push(nth);
            self.answers(
                false,
                UiaElement {
                    children: vec![],
                    ..self.all[nth].clone()
                },
            )
        }
        fn whole(&self, nth: usize) -> Option<UiaElement> {
            self.answers(self.hangs, self.all[nth].clone())
        }
        fn boxes(&self, most: usize) -> Vec<UiaElement> {
            self.is_tired.set(self.tires);
            let boxes = self.all.iter().take(most).cloned();
            self.named.borrow_mut().extend(0..boxes.len());
            boxes.map(|of| UiaElement { children: vec![], ..of }).collect()
        }

        fn in_box(&self, nth: usize) -> Option<UiaElement> {
            self.whole(nth)
        }

        fn dense(&self) -> f64 {
            1.0
        }

        fn inside(&self) -> Option<UiaElement> {
            self.all[0].children.first().cloned()
        }

        fn is_cut(&self) -> bool {
            self.is_cut.get()
        }

        fn is_new(&self) -> bool {
            self.is_new
        }

        fn has_just_got_them(&self, _: &str) -> bool {
            self.is_new
        }
    }

    /// Its role and the first of its names.
    fn is(node: Option<AxNode>) -> Option<(String, String)> {
        node.map(|node| (node.role, node.title.or(node.label).unwrap_or_default()))
    }

    fn told(role: &str, name: &str) -> Option<(String, String)> {
        Some((role.into(), name.into()))
    }

    #[test]
    fn a_click_on_the_text_of_a_button_is_for_the_button() {
        let app = App::new([some(TEXT, "Send"), some(BUTTON, "Send the note")]);
        assert_eq!(is(app.clicked()), told("button", "Send the note"));
        for control in [HYPERLINK, TAB_ITEM, MENU_ITEM, LIST_ITEM, CHECK_BOX, EDIT, SLIDER] {
            let app = App::new([some(IMAGE, ""), some(GROUP, ""), some(control, "Trains")]);
            let clicked = app.clicked().expect("one that takes it");
            assert_eq!(clicked.title.as_deref(), Some("Trains"));
        }
    }

    #[test]
    fn what_no_click_is_for_is_told_by_nobody() {
        let delete = || some(TEXT, "Delete");
        let heading = |of: UiaElement| UiaElement { is_heading: true, ..of };
        let high = |of: UiaElement| UiaElement {
            rect: [0, 0, 300, 200],
            ..of
        };
        let holds = |inside: &[&str]| UiaElement {
            children: inside.iter().map(|text| some(TEXT, text)).collect(),
            ..some(GROUP, "")
        };
        for nothing in [
            vec![some(TEXT, "Report 12")],
            vec![heading(delete())],
            vec![delete(), heading(some(GROUP, ""))],
            vec![high(some(IMAGE, "Delete"))],
            // The words of a sentence, and a row with more to read in it.
            vec![some(TEXT, "delete the old files")],
            vec![delete(), holds(&["Do not", "Delete", "the old files yet"])],
        ] {
            let told = format!("{nothing:?}");
            assert_eq!(App::new(nothing).clicked(), None, "{told}");
        }
        // A page is under all that is on it, and its title is not what is there.
        let page = some(DOCUMENT, "How to delete a note");
        assert_eq!(App::new([some(TEXT, "Notes"), page.clone()]).clicked(), None);
        let mut to_write_in = page;
        to_write_in.patterns.value = true;
        let app = App::new([some(TEXT, "Notes"), to_write_in]);
        assert_eq!(is(app.clicked()), told("document", "How to delete a note"));
        // Far out it is something else.
        let far = (0..TAKES).map(|_| some(GROUP, "")).chain([some(BUTTON, "Delete")]);
        assert_eq!(App::new(far).clicked(), None);
    }

    #[test]
    fn what_a_page_made_a_button_is_one() {
        let around = |inside: UiaElement| UiaElement {
            children: vec![inside],
            ..some(GROUP, "")
        };
        let on_it = |inside: UiaElement| vec![inside.clone(), around(inside)];
        for (app, name, does) in [
            (vec![some(TEXT, "Delete")], "Delete", None),
            (on_it(some(TEXT, "Delete")), "Delete", None),
            // Beside the text, in the same box.
            (vec![around(some(TEXT, "Pay 40 €"))], "Pay 40 €", Some("Pay €")),
            (on_it(some(IMAGE, "Send")), "Send", None),
            (vec![some(IMAGE, ""), some(GROUP, "Delete")], "Delete", None),
        ] {
            let node = App::new(app).clicked().expect(name);
            assert_eq!(
                (&*node.role, node.title.as_deref(), node.boxed),
                ("button", Some(name), true)
            );
            assert_eq!(node.placeholder.as_deref(), does, "{name}");
        }
        // A button says itself that it is one.
        assert!(!App::new([some(BUTTON, "Delete")]).clicked().unwrap().boxed);
    }

    /// What a browser says of a place, from the inside out: "Group+=Delete 70x20" is a group that a click does
    /// something to, with its name and its size. After `?` stands its help, and in brackets what else is written there.
    fn recorded(chain: &str) -> App {
        let mut all: Vec<UiaElement> = vec![];
        for one in chain.split(" < ") {
            let (one, beside) = one.trim_end_matches(']').split_once(" [").unwrap_or((one, ""));
            let (one, size) = one.rsplit_once(' ').unwrap();
            let (wide, high) = size.split_once('x').unwrap();
            let (one, help) = one.split_once('?').unwrap_or((one, ""));
            let (kind, name) = one.split_once('=').unwrap_or((one, ""));
            let control_type = match kind.trim_end_matches('+') {
                "Text" | "Heading" => TEXT,
                "Image" => IMAGE,
                "Cell" => DATA_ITEM,
                "Item" => LIST_ITEM,
                "Link" => HYPERLINK,
                _ => GROUP,
            };
            let beside = beside.split(" / ").filter(|text| !text.is_empty());
            let beside = beside.map(|text| some(TEXT, text));
            let of = UiaElement {
                help_text: help.into(),
                is_heading: kind.starts_with("Heading"),
                rect: [0, 0, wide.parse().unwrap(), high.parse().unwrap()],
                children: all.last().cloned().into_iter().chain(beside).collect(),
                ..some(control_type, name)
            };
            all.push(if kind.ends_with('+') { pressable(of) } else { of });
        }
        App::new(all)
    }

    /// A page with each of these in Chrome 158, where what listens for the click says that it does something.
    #[test]
    fn what_chrome_says_of_a_page() {
        for button in [
            "Text=Delete 38x15 < Group+ 70x20 < Group 124x92",
            "Image 20x20 < Group+?Delete 70x20 < Group 124x92",
            "Image 20x20 < Group+=Delete 70x20 < Group 124x92",
            "Image+=Delete 70x20 < Group 124x92",
            "Text=Delete 38x15 < Group+ 70x20 < Group+ 320x24 [The report of last year] < Group 124x92",
            "Text=Delete 38x15 < Group+ 70x20 < Group 124x40 [Edit] < Group 124x92",
            // All of the page listens at its root.
            "Text=Delete 38x15 < Group 70x20 < Group 124x92 < Group+ 1024x300",
            "Image 20x20 < Group?Delete 70x20 < Group 124x92 < Group+ 1024x300",
            "Image=Delete 70x20 < Group 124x92 < Group+ 1024x300",
        ] {
            let node = recorded(button).clicked().expect(button);
            assert_eq!((node.title.as_deref(), node.boxed), (Some("Delete"), true), "{button}");
        }
        for nothing in [
            "Text=Delete the old files before noon. 184x15 < Group 300x20 < Group 124x92",
            "Text=Delete 40x15 < Group 300x20 [ the old files.] < Group 124x92",
            "Heading=Delete 124x20 < Group 124x92",
        ] {
            assert_eq!(recorded(nothing).clicked(), None, "{nothing}");
        }
        // The title of a mail looks just as the first line of "Delete / Removes it for everyone". What says that a click
        // does something is told as it is, and "Delete" asks.
        for title in [
            "Heading=Delete 124x20 < Group 124x92 < Group+ 1024x300",
            "Text=Delete 38x15 < Group+ 320x24 [Ana / The plan for the noon] < Group 124x92",
            "Text=Delete 38x15 < Group 320x24 [Ana / The plan for the noon] < Group 124x92 < Group+ 1024x300",
            "Text=Delete 38x15 < Group=Delete 40x17 < Group+ 191x17 [Ana / The plan for the noon] < Group 191x17",
        ] {
            let node = recorded(title).clicked().expect(title);
            assert!(!node.boxed, "{title}");
            assert_eq!(is(Some(node)), told("group", "Delete"), "{title}");
        }
        // The bin on the row of a mail, which is a link.
        let bin = "Image 20x20 < Group+?Delete 20x20 < Link+=Report 12 81x20 < Group 124x92";
        let node = recorded(bin).clicked().unwrap();
        assert_eq!(
            [node.title.as_deref(), node.label.as_deref()],
            [Some("Report 12"), Some("Delete")]
        );
    }

    /// The same in Firefox 161, where all that is in what listens for the click says it, too.
    #[test]
    fn what_firefox_says_of_a_page() {
        for button in [
            "Text+=Delete 38x15 < Group+ 70x20 < Group 124x92",
            "Image+ 20x20 < Group+=Delete 70x20 < Group 124x92",
            "Image+=Delete 20x20 < Group 124x92",
            "Text+=Delete 38x15 < Group+ 70x20 < Group+ 320x24 [The report of last year] < Group 124x92",
            "Text+=Delete 38x15 < Group+ 70x20 < Group 124x40 [Edit] < Group 124x92",
            "Text+=Delete 38x15 < Group+ 70x20 < Group+ 124x92 < Group+ 1024x300",
            "Image+ 20x20 < Group+=Delete 70x20 < Group+ 124x92 < Group+ 1024x300",
        ] {
            let node = recorded(button).clicked().expect(button);
            assert_eq!((node.title.as_deref(), node.boxed), (Some("Delete"), true), "{button}");
        }
        for nothing in [
            "Text=Delete 39x15 < Text 300x20 [ the old files.] < Group 124x92",
            "Heading=Delete 124x20 < Group 124x92",
        ] {
            assert_eq!(recorded(nothing).clicked(), None, "{nothing}");
        }
        for (title, role) in [
            ("Heading+=Delete 124x20 < Group+ 124x92 < Group+ 1024x300", "text"),
            (
                "Text+=Delete 38x15 < Group+ 320x24 [Ana / The plan for the noon] < Group 124x92",
                "text",
            ),
            (
                "Text+=Delete 38x15 < Group+ 320x24 [Ana / The plan for the noon] < Group+ 124x92 < Group+ 1024x300",
                "text",
            ),
            (
                "Cell+=Delete 40x18 < Cell+ 190x18 [Ana / The plan for the noon] < Group 190x18",
                "cell",
            ),
        ] {
            let node = recorded(title).clicked().expect(title);
            assert!(!node.boxed, "{title}");
            assert_eq!(is(Some(node)), told(role, "Delete"), "{title}");
        }
        assert_eq!(
            is(recorded("Item=Ana 124x16 < Group 124x32 [Theo]").clicked()),
            told("row", "Ana")
        );
    }

    /// The picture "Send" in a box "Delete": the brain hears of both.
    #[test]
    fn a_picture_in_a_box_of_another_name_says_both() {
        let node = App::new([some(IMAGE, "Send"), some(GROUP, "Delete")])
            .clicked()
            .unwrap();
        assert_eq!(
            [node.title.as_deref(), node.label.as_deref()],
            [Some("Send"), Some("Delete")]
        );
    }

    /// What its app calls it stays, beside what is written there.
    #[test]
    fn a_box_keeps_its_own_name() {
        let pays = pressable(some(GROUP, "Pay €20 to Ana"));
        let node = App::new([some(TEXT, "Send"), pays]).clicked().unwrap();
        assert_eq!(
            (node.title.as_deref(), node.label.as_deref(), node.boxed),
            (Some("Send"), Some("Pay €20 to Ana"), true)
        );
    }

    #[test]
    fn the_title_of_a_picture_hides_no_name() {
        let picture = UiaElement {
            help_text: "Send".into(),
            ..some(IMAGE, "")
        };
        let says = |around: &[UiaElement]| {
            let all = [slice::from_ref(&picture), around].concat();
            let node = App::new(all).clicked().expect("a button");
            [node.title, node.label, node.placeholder].map(Option::unwrap_or_default)
        };
        let group = some(GROUP, "Delete");
        assert_eq!(says(&[group.clone(), some(BUTTON, "")]), ["", "Delete", "Send"]);
        assert_eq!(
            says(&[group.clone(), some(BUTTON, "Report 12")]),
            ["Report 12", "Delete", "Send"]
        );
        assert_eq!(says(&[some(BUTTON, ""), group]), ["", "Delete", "Send"]);
        assert_eq!(says(&[some(BUTTON, "")]), ["", "Send", ""]);
    }

    /// An app can hang before it has said the rest.
    #[test]
    fn what_it_is_called_is_known_first() {
        let keys = UiaElement {
            help_text: "Ctrl+D".into(),
            ..some(BUTTON, "Report 12")
        };
        let bin = some(IMAGE, "Delete");
        let pays = pressable(some(GROUP, "Pay €20 to Ana"));
        for (all, known, last) in [
            (
                vec![bin.clone(), keys],
                ["Report 12", "Ctrl+D", ""],
                ["Report 12", "Ctrl+D", "Delete"],
            ),
            (
                vec![some(TEXT, "Send"), pays],
                ["Pay €20 to Ana", "Send", ""],
                ["Send", "Pay €20 to Ana", "Pay"],
            ),
        ] {
            let app = App::new(all);
            let names = |node: AxNode| [node.title, node.label, node.placeholder].map(Option::unwrap_or_default);
            assert_eq!(app.clicked().map(names).unwrap(), last);
            let first = Vec::from_iter(app.first.take().into_iter().map(names));
            assert_eq!(first, [known]);
        }
        let nameless = App::new([some(BUTTON, "")]);
        assert_eq!((nameless.clicked(), nameless.first.take()), (None, vec![]));
    }

    #[test]
    fn where_a_page_of_chrome_is() {
        let page = UiaElement {
            rect: [10, 20, 800, 600],
            ..some(control::DOCUMENT, "Tickets")
        };
        let window = |class: &str| UiaElement {
            class_name: class.into(),
            ..some(control::WINDOW, "")
        };
        for (class, is_one) in [(CHROME_CLASS, true), (FIREFOX_CLASS, false)] {
            let kinds = [some(control::BUTTON, "Next"), page.clone(), window(class)];
            let shown = is_one.then_some([10, 20, 800, 600]);
            assert_eq!(page_of_chrome(&kinds), shown, "{class}");
        }
        let own = [some(control::BUTTON, "Close"), window(CHROME_CLASS)];
        assert_eq!(page_of_chrome(&own), None, "a button of its window");
    }

    /// All else may have a button in it that the page has not found yet.
    #[test]
    fn what_is_something_to_press_itself() {
        let page = || some(DOCUMENT, "Tickets");
        for (kinds, is_one) in [
            (vec![some(TEXT, "Pay 40 €"), some(BUTTON, "Pay 40 €"), page()], true),
            (vec![some(BUTTON, "Pay 40 €"), page()], true),
            (vec![pressable(some(GROUP, "")), page()], false),
            (vec![some(TEXT, "Your tickets"), some(GROUP, ""), page()], false),
            (vec![page()], false),
            (vec![], false),
        ] {
            assert_eq!(is_pressed(&kinds), is_one, "{kinds:?}");
        }
    }

    /// Firefox gave no answer about a "Pay 40 €", which went as a place with nothing in it.
    #[test]
    fn what_gave_no_answer_is_no_empty_place() {
        let report = || some(TEXT, "Report 12");
        let app = |tires, hangs, all: Vec<UiaElement>| App {
            tires,
            hangs,
            ..App::new(all)
        };
        assert_eq!(app(false, false, vec![report()]).says(), Ok(None));
        assert_eq!(app(true, false, vec![report()]).says(), Err(NoAnswer));
        // "OK" may be that to a dialog that says nothing.
        let ok = || vec![some(BUTTON, "OK"), dialog("Delete Report 12?", "It is gone then.")];
        assert_eq!(app(false, true, ok()).says(), Err(NoAnswer));
        // What it has said counts, whatever comes of the rest.
        let row = vec![report(), pressable(some(LIST_ITEM, "Trains"))];
        assert!(app(true, false, row).says().is_ok_and(|row| row.is_some()));
    }

    /// What each says, as measured, of the place of a "Pay 40 €" that is on the screen.
    #[test]
    fn a_browser_that_has_not_told_of_its_page_yet_gives_no_answer() {
        let of = |class: &str, inside: &[UiaElement], what: UiaElement| UiaElement {
            class_name: class.into(),
            children: inside.to_vec(),
            ..what
        };
        let pane = |class: &str, inside: &[UiaElement]| of(class, inside, some(PANE, ""));
        let text = || some(TEXT, "Report 12");
        let told = |inside: &[UiaElement]| UiaElement {
            takes_keys: true,
            ..of("", inside, some(DOCUMENT, "Tickets"))
        };
        let (page, frame) = (told(&[some(GROUP, "")]), some(DOCUMENT, "Payment"));
        let bar = pane("TopContainerView", &[text()]);
        let window = |class: &str| of(class, slice::from_ref(&bar), some(WINDOW, "Tickets"));
        let (chrome, firefox) = (window(CHROME_CLASS), pressable(window(FIREFOX_CLASS)));
        let says = |on_it: &[UiaElement], around: &[UiaElement]| {
            let app = App::on_the_desktop([on_it, around].concat());
            app.says().map(|found| found.and_then(|node| node.title))
        };
        // Chrome holds it, without a place on the screen. Firefox tells of its window alone.
        for class in [CHROME_CLASS, "View"] {
            let holds_it = pane(class, slice::from_ref(&frame));
            assert_eq!(says(&[holds_it], slice::from_ref(&chrome)), Err(NoAnswer), "{class}");
        }
        assert_eq!(says(slice::from_ref(&firefox), &[]), Err(NoAnswer));
        for (window, frame) in [(&chrome, &frame), (&firefox, &pane("", &[]))] {
            let between = [(); 3].map(|()| pane("", &[]));
            let says = |on_it: &[UiaElement]| says(on_it, &[&between[..], slice::from_ref(window)].concat());
            // The frame of another site, where the card is paid.
            assert_eq!(says(&[frame.clone(), page.clone()]), Err(NoAnswer));
            // Some pages hold nothing for good, also in a frame.
            assert_eq!(says(&[told(&[])]), Ok(None));
            assert_eq!(says(&[told(&[]), page.clone()]), Ok(None));
            // Once it is told, an empty place on it is one.
            for on_it in [&[][..], &[some(GROUP, "")], &[text()]] {
                assert_eq!(says(&[on_it, slice::from_ref(&page)].concat()), Ok(None), "{on_it:?}");
            }
            // And until then a browser has buttons of its own, and a strip beside its tabs.
            let reload = || some(BUTTON, "Reload");
            for on_it in [vec![reload()], vec![pane("", &[text()]), reload()]] {
                assert_eq!(says(&on_it), Ok(Some("Reload".into())), "{on_it:?}");
            }
            assert_eq!(says(&[pane("", &[])]), Ok(None));
        }
        assert_eq!(
            says(&[pane("BrowserView", slice::from_ref(&bar))], slice::from_ref(&chrome)),
            Ok(None)
        );
        assert_eq!(
            says(slice::from_ref(&chrome), &[]),
            Ok(None),
            "the title of an app that is one inside"
        );
        // Most windows say so little at any time.
        for on_it in [pane("TkChild", &[text()]), frame] {
            assert_eq!(says(&[on_it], &[window("TkTopLevel")]), Ok(None));
        }
    }

    /// Firefox tells of a page, and gets the names on it ready only once it is asked for them.
    #[test]
    fn what_firefox_says_of_a_page_at_first_does_not_count() {
        let pay = Ok(Some("Pay 40 €".into()));
        for (class, is_new, what) in [
            (FIREFOX_CLASS, true, Err(NoAnswer)),
            (FIREFOX_CLASS, false, pay.clone()),
            (CHROME_CLASS, true, pay),
        ] {
            let window = UiaElement {
                class_name: class.into(),
                ..some(WINDOW, "Tickets")
            };
            let all = [some(BUTTON, "Pay 40 €"), some(DOCUMENT, "Tickets"), window.clone()];
            let app = App {
                is_new,
                ..App::on_the_desktop(all)
            };
            assert_eq!(
                app.says().map(|found| found.and_then(|node| node.title)),
                what,
                "{class}"
            );
            assert!(!app.named.borrow().is_empty(), "nobody asked for a name");
            assert_eq!(app.first.borrow().is_empty(), what.is_err());
            // What is no part of a page is there at once.
            let app = App {
                is_new,
                ..App::on_the_desktop([some(BUTTON, "Reload"), window])
            };
            assert!(app.says().is_ok_and(|found| found.is_some()), "{class}");
        }
    }

    /// First it says what it always did, and then what more there is.
    #[test]
    fn an_app_that_says_no_more_in_time_has_said_what_its_dialog_asks() {
        let row = pressable(some(LIST_ITEM, "Report 12"));
        for inside in [some(TEXT, "Delete"), some(IMAGE, "Delete"), some(TEXT, "Ana")] {
            let mut app = App::new([inside, row.clone(), dialog("Delete Report 12?", "It is gone then.")]);
            app.tires = true;
            let node = app.clicked().expect("the row");
            assert!(node.in_dialog.is_some_and(|asks| asks.contains("Delete Report 12?")));
        }
    }

    #[test]
    fn a_document_to_write_in_says_that_a_text_goes_into_it() {
        let to_read = some(DOCUMENT, "Text Editor");
        let mut to_write_in = to_read.clone();
        to_write_in.patterns.value = true;
        for (of, says) in [(to_write_in, Some(true)), (to_read, None), (some(EDIT, "To"), None)] {
            let node = App::new([of]).focused().expect("what has the keys");
            assert_eq!(node.takes_text, says, "{node:?}");
        }
    }

    #[test]
    fn what_says_that_a_click_does_something_takes_one() {
        let app = App::new([some(TEXT, "Delete"), pressable(some(GROUP, ""))]);
        let says_it = "the text in it says what it is";
        assert_eq!(is(app.clicked()), told("button", "Delete"), "{says_it}");
        // In a row it is not the row that is pressed.
        let delete = pressable(some(GROUP, "Delete"));
        let app = App::new([some(IMAGE, ""), delete.clone(), some(LIST_ITEM, "Bob: Trains")]);
        assert_eq!(is(app.clicked()), told("button", "Delete"));
        // One that says something else is told as what it is.
        let app = App::new([some(TEXT, "Report 12"), pressable(some(GROUP, ""))]);
        assert_eq!(is(app.clicked()), told("group", "Report 12"));
        // In a button or a link it is. Both names are told: nobody knows which
        // of them says what it does.
        for control in [BUTTON, HYPERLINK, TAB_ITEM] {
            let app = App::new([delete.clone(), some(control, "Bob")]);
            let node = app.clicked().expect("the outer one");
            let names = [node.title.as_deref(), node.label.as_deref()];
            assert_eq!(names, [Some("Bob"), Some("Delete")]);
        }
    }

    #[test]
    fn what_is_in_a_password_field_is_that_field_and_no_word_of_it_is_asked_for() {
        let eye = pressable(some(BUTTON, "hunter2"));
        for inner in [some(TEXT, "hunter2"), eye] {
            let app = App::new([inner, password_field("Password"), some(GROUP, "Sign in")]);
            for node in [app.clicked(), app.focused()] {
                let node = node.expect("the field");
                assert!(node.secure && node.value.is_none(), "{node:?}");
                assert_eq!(node.title.as_deref(), Some("Password"));
                assert!(!format!("{node:?}").contains("hunter2"), "{node:?}");
            }
            assert!(!app.named.borrow().contains(&0), "asked for what is in it");
        }
    }

    /// Else the next picture would show what is written in it.
    #[test]
    fn a_password_field_is_told_whatever_is_around_it() {
        let around = [
            some(TEXT, "hunter2"),
            password_field(""),
            dialog("Sign in", "Who are you?"),
        ];
        let mut app = App::new(around);
        app.hangs = true;
        for node in [app.clicked(), app.focused()] {
            assert!(node.is_some_and(|node| node.secure));
        }
        assert_eq!(*app.named.borrow(), [1, 1], "asked for something else");
    }

    #[test]
    fn a_control_without_a_name_goes_by_what_is_nearest_to_it() {
        let icon = || some(IMAGE, "");
        let named = App::new([icon(), some(BUTTON, " "), some(GROUP, ""), some(GROUP, "Actions")]);
        assert_eq!(is(named.clicked()), told("button", "Actions"));
        // The window is called "Delete it all", and a page has a title too.
        assert_eq!(App::new([icon(), some(BUTTON, "")]).clicked(), None);
        let page = some(DOCUMENT, "How to delete a note");
        assert_eq!(App::new([some(BUTTON, ""), page]).clicked(), None);
        let calls_itself_a_pane = App::on_the_desktop([some(BUTTON, ""), some(PANE, "Delete it all")]);
        assert_eq!(calls_itself_a_pane.clicked(), None);
        // A number that an app gives it is no name.
        let numbered = UiaElement {
            automation_id: "3".into(),
            ..some(BUTTON, "")
        };
        assert_eq!(App::new([numbered]).clicked(), None);
        // Of a field it is enough that it is one, and what is written in it is
        // not its name.
        let field = App::new([some(TEXT, "Dear Bob"), some(EDIT, "")]);
        assert_eq!(is(field.clicked()), told("field", ""));
    }

    #[test]
    fn what_has_the_keys_is_told_whatever_it_is() {
        assert_eq!(is(App::new([some(EDIT, "To")]).focused()), told("field", "To"));
        let page = some(DOCUMENT, "News");
        assert_eq!(is(App::new([page]).focused()), told("document", "News"));
        assert_eq!(is(App::new([]).focused()), told("window", "Delete it all"));
        let nameless = App::new([some(BUTTON, "")]).focused();
        assert_eq!(is(nameless), told("button", ""));
    }

    /// What each says that has the keys, as measured, when it is a "Pay 40 €" on the page.
    #[test]
    fn a_browser_says_nothing_of_the_keys_until_it_has_told_of_its_page() {
        let of = |class: &str, children: Vec<UiaElement>, what: UiaElement| UiaElement {
            class_name: class.into(),
            children,
            ..what
        };
        let page = |takes_keys: bool, on_it: Vec<UiaElement>| UiaElement {
            takes_keys,
            ..of("", on_it, some(DOCUMENT, "Tickets"))
        };
        let pay = || some(BUTTON, "Pay 40 €");
        let (pays, tells_page) = (Ok(Some("Pay 40 €".into())), Ok(Some("Tickets".into())));
        let silent = Err(NoAnswer);
        let holds_it = || of(CHROME_CLASS, vec![page(false, vec![])], some(PANE, ""));
        for (class, is_new, all, what) in [
            (CHROME_CLASS, true, vec![holds_it()], silent.clone()),
            (CHROME_CLASS, false, vec![holds_it()], silent.clone()),
            (CHROME_CLASS, true, vec![pay(), page(true, vec![pay()])], pays.clone()),
            (CHROME_CLASS, true, vec![page(true, vec![pay()])], silent.clone()),
            // Nothing on the page has them, or it is blank for good.
            (CHROME_CLASS, false, vec![page(true, vec![pay()])], tells_page.clone()),
            (CHROME_CLASS, false, vec![page(true, vec![])], tells_page.clone()),
            (FIREFOX_CLASS, true, vec![some(PANE, "")], silent.clone()),
            (FIREFOX_CLASS, true, vec![page(true, vec![pay()])], silent.clone()),
            (FIREFOX_CLASS, true, vec![some(BUTTON, ""), page(true, vec![])], silent),
            (FIREFOX_CLASS, true, vec![pay(), page(true, vec![pay()])], pays.clone()),
            (FIREFOX_CLASS, false, vec![pay(), page(true, vec![pay()])], pays),
            (FIREFOX_CLASS, false, vec![page(true, vec![pay()])], tells_page),
            (
                FIREFOX_CLASS,
                true,
                vec![password_field(""), page(true, vec![])],
                Ok(None),
            ),
            // No other app is waited for.
            ("Notepad", true, vec![some(DOCUMENT, "Notes")], Ok(Some("Notes".into()))),
        ] {
            let window = of(class, vec![], some(WINDOW, "Tickets"));
            let app = App {
                is_new,
                ..App::on_the_desktop(all.iter().cloned().chain([window]))
            };
            let found = focused(&app, &|pid| Some(pid.into()));
            let found = found.map(|found| found.and_then(|node| node.title));
            assert_eq!(found, what, "{class}, {is_new}: {all:?}");
        }
    }

    #[test]
    fn an_ok_says_what_its_dialog_asks() {
        let ask = "Delete report? This cannot be undone.";
        let around = || [some(BUTTON, "OK"), dialog("Delete report?", "This cannot be undone.")];
        let app = App::new(around());
        for node in [app.clicked(), app.focused()] {
            assert_eq!(node.expect("the button").in_dialog.as_deref(), Some(ask));
        }
        // Return there presses its first button.
        let itself = App::new([dialog("Delete report?", "This cannot be undone.")]);
        let node = itself.focused().expect("the dialog");
        assert_eq!(node.in_dialog.as_deref(), Some(ask));
        // One that says nothing is in another one.
        let [ok, outer] = around();
        let silent = dialog("", "");
        let app = App::new([ok, silent, outer]);
        assert_eq!(app.clicked().expect("the button").in_dialog.as_deref(), Some(ask));
        // It is no OK to nothing when its dialog does not answer.
        let mut hangs = App::new(around());
        hangs.hangs = true;
        assert_eq!(hangs.clicked(), None);
        // An ordinary window asks nothing.
        let app = App::new([some(BUTTON, "OK")]);
        assert_eq!(app.clicked().expect("the button").in_dialog, None);
    }
}

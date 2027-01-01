//! What a click at a place would press.

use dardo_console::anew::{Page, newest};
use dardo_console::backend::NoAnswer;
use dardo_console::plan::Mapping;
use dardo_console::privacy::{AxNode, ProcessProbe, TargetBinding};
use dardo_lines::boxes::Named;

use super::around::{outwards, tell};
use super::boxed;
use super::roles::{ROLE_INTERNAL_FRAME, ROLE_PAGE_TAB_LIST, ROLE_PANEL, has_state, is_document, state};
use super::{MAX_DEPTH, NodeInfo, ObjRef, Source, role_of};

/// How far out from what is at a place the one that takes a click there is: an
/// icon in a button, a text in a link.
const TAKES: usize = 4;
/// By how many pixels an app can be wrong about its own window: a border.
const BORDER: i64 = 4;

/// A window as the screen has it, each `[x, y, w, h]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    pub owner: TargetBinding,
    /// What its app draws in it, without the frame and the shadow.
    pub inside: [i32; 4],
    /// All of it.
    pub whole: [i32; 4],
}

/// A place as an app says it: on the screen, or in its window when it does not
/// know where that is.
struct Said {
    place: [i32; 2],
    in_window: bool,
}

impl Shown {
    fn said(&self, [x, y]: [i32; 2], top: &NodeInfo) -> Said {
        let [left, top_edge, ..] = self.inside;
        match top.in_window {
            Some(_) => Said {
                place: [x - left, y - top_edge],
                in_window: true,
            },
            None => Said {
                place: [x, y],
                in_window: false,
            },
        }
    }

    /// Where on the screen an element of it is.
    pub fn place_of(&self, info: &NodeInfo) -> Option<[i32; 4]> {
        let [left, top, ..] = self.inside;
        match info.in_window {
            Some([x, y, w, h]) => Some([left.saturating_add(x), top.saturating_add(y), w, h]),
            None => info.extents,
        }
    }

    /// Whether an app means this window: all that is in the frame, and nothing
    /// beyond it. One that counts in larger pixels than the screen does not,
    /// and what it says of a place is about another one.
    fn is_meant(&self, info: &NodeInfo) -> bool {
        let told = self.place_of(info);
        told.is_some_and(|told| holds(told, self.inside) && holds(self.whole, told))
    }
}

/// Whether all of the second lies in the first, but for a border.
fn holds(outer: [i32; 4], inner: [i32; 4]) -> bool {
    let ends = |area: [i32; 4]| {
        let [x, y, w, h] = area.map(i64::from);
        [x, y, x + w, y + h]
    };
    let ([left, top, right, bottom], [x, y, end, floor]) = (ends(outer), ends(inner));
    left - BORDER <= x && top - BORDER <= y && end <= right + BORDER && floor <= bottom + BORDER
}

fn is_in([x, y]: [i32; 2], area: [i32; 4]) -> bool {
    let ([x, y], [left, top, w, h]) = ([x, y].map(i64::from), area.map(i64::from));
    (left..left + w).contains(&x) && (top..top + h).contains(&y)
}

/// The control or the field that takes a click at a place of a window, without
/// what is written in it. What only [goes by the name](boxed::name_of) of a
/// button is one, too. `apps`: the connections of the program whose window it
/// is. `None`: there is none, or nobody can say which one it is. An error: the app
/// has not said it. `first` hears what is known before more is asked.
pub fn under(
    src: &mut dyn Source,
    probe: &dyn ProcessProbe,
    apps: &[ObjRef],
    window: &Shown,
    place: [i32; 2],
    picture: &Mapping,
    first: &dyn Fn(&AxNode),
) -> Result<Option<AxNode>, NoAnswer> {
    let Some((top, told)) = window_of(src, apps, window) else {
        return Ok(None);
    };
    let from = on_top(src, apps, window, place).unwrap_or(top);
    let there = innermost(src, from.clone(), &window.said(place, &told));
    let Some(mut chain) = outwards(src, &there)? else {
        return Ok(None);
    };
    if let Some(shown) = page_of_chrome(src, apps, window, &chain) {
        let mut page = Asked {
            src: &mut *src,
            from,
            window,
            top: &told,
        };
        let now = newest(&mut page, shown, place, &there)?;
        if now != there {
            let Some(new) = outwards(src, &now)? else {
                return Ok(None);
            };
            chain = new;
        }
    }
    let near = &chain[..chain.len().min(TAKES)];
    let taker = near.iter().position(|(_, info)| takes_a_click(info));
    let is_waking = chain.len() > 1 && src.is_waking(&there);
    if taker.is_none() && is_in(place, window.inside) && is_before_its_page(src, apps, &chain, is_waking) {
        return Err(NoAnswer);
    }
    // All of it is asked, or it is never got ready.
    let is_new = is_getting_ready(src, apps, &chain);
    let nothing = if is_new { Err(NoAnswer) } else { Ok(None) };
    // What is written on a button is its name. A picture on one can do
    // something else: the bin on the row of a mail.
    let is_shown = |nth: usize| nth > 0 && !is_a_field(&near[nth].1) && role_of(&near[0].1) != "text";
    let on_it = &near[..taker.unwrap_or(near.len())];
    let told = |src: &mut dyn Source, nth: usize| {
        let area = window.place_of(&chain[nth].1).filter(|area| is_in(place, *area));
        let Some(area) = area else { return Ok(None) };
        let node = tell(src, probe, &chain[nth..], window.owner, Some(area), picture);
        node.map(Some).ok_or(NoAnswer)
    };
    // First what the control says itself: a slow app may say no more in time.
    let control = match taker {
        Some(nth) => match told(src, nth)? {
            None => return nothing,
            control => control,
        },
        None => None,
    };
    if let Some(control) = control.as_ref().filter(|control| !is_new && is_known(control)) {
        first(control);
    }
    let named = taker
        .is_none_or(is_shown)
        .then(|| boxed::name_of(src, on_it, window, picture))
        .flatten();
    let node = match (control, named) {
        (control, None) => control,
        (Some(control), Some(named)) => Some(with_what_is_on_it(control, named)),
        (None, Some(named)) => told(src, named.nth)?.map(|of| goes_by(named, of)),
    };
    node.filter(|node| !is_new && is_known(node))
        .map_or(nothing, |node| Ok(Some(node)))
}

/// A page of Chrome, which is asked from its window inwards.
struct Asked<'a> {
    src: &'a mut dyn Source,
    from: ObjRef,
    window: &'a Shown,
    top: &'a NodeInfo,
}

impl Page for Asked<'_> {
    type Part = ObjRef;

    fn at(&mut self, place: [i32; 2]) -> Option<ObjRef> {
        let said = self.window.said(place, self.top);
        Some(innermost(self.src, self.from.clone(), &said))
    }

    fn area(&mut self, part: &ObjRef) -> Option<[i32; 4]> {
        let info = self.src.info(part).ok()?;
        self.window.place_of(&info)
    }

    fn is_same(&mut self, one: &ObjRef, other: &ObjRef) -> bool {
        one == other
    }

    fn is_pressed(&mut self, part: &ObjRef) -> bool {
        let chain = outwards(self.src, part).ok().flatten().unwrap_or_default();
        chain.iter().take(TAKES).any(|(_, info)| takes_a_click(info))
    }

    fn has_looked(&mut self, now: bool) -> bool {
        self.src.has_looked(&self.from, now)
    }
}

/// Where the page is that this is in, when Chrome shows it, or an app that is one inside.
fn page_of_chrome(
    src: &mut dyn Source,
    apps: &[ObjRef],
    window: &Shown,
    chain: &[(ObjRef, NodeInfo)],
) -> Option<[i32; 4]> {
    let (_, page) = chain.iter().find(|(_, info)| is_document(info.role))?;
    let app = apps.iter().find(|app| app.bus == chain[0].0.bus)?;
    let page = window.place_of(page).filter(|_| src.toolkit(app) == "Chromium")?;
    Some(shared(page, window.inside))
}

/// What lies in both.
fn shared([x, y, w, h]: [i32; 4], [left, top, wide, high]: [i32; 4]) -> [i32; 4] {
    let right = x.saturating_add(w).min(left.saturating_add(wide));
    let bottom = y.saturating_add(h).min(top.saturating_add(high));
    let (x, y) = (x.max(left), y.max(top));
    [x, y, right.saturating_sub(x), bottom.saturating_sub(y)]
}

/// The browser that shows a page there has not told of it, as in the first moment of each page: a "Pay 40 €" on one was
/// pressed as a place with nothing in it. A Chrome sleeps until somebody asks it as a screen reader does.
pub(super) fn is_before_its_page(
    src: &mut dyn Source,
    apps: &[ObjRef],
    chain: &[(ObjRef, NodeInfo)],
    is_waking: bool,
) -> bool {
    let Some((first, info)) = chain.first() else {
        return false;
    };
    let Some(app) = apps.iter().find(|app| app.bus == first.bus) else {
        return false;
    };
    let toolkit = src.toolkit(app);
    let is_firefox = toolkit == "Gecko";
    if !is_firefox && toolkit != "Chromium" {
        return false;
    }
    // The frame of another site, where a shop has the card paid.
    if info.role == ROLE_INTERNAL_FRAME {
        return src.is_empty(first);
    }
    // Chrome does not say where. Some pages are empty for good: a blank one, a game of boxes without a word.
    if is_document(info.role) {
        return info.extents.is_some_and(|[.., w, h]| w <= 0 || h <= 0);
    }
    // Its window, and nothing in it there.
    if chain.len() == 1 {
        return is_firefox || src.wake(app);
    }
    is_waking && !chain.iter().any(|(_, info)| is_document(info.role))
}

/// Firefox gets ready what it says of its pages once somebody asks it. The first time a "Pay 40 €" had no name yet, or the
/// page had nothing in it there: 27 times of 28, and for 60 ms or so.
pub(super) fn is_getting_ready(src: &mut dyn Source, apps: &[ObjRef], chain: &[(ObjRef, NodeInfo)]) -> bool {
    let is_on_a_page = chain.iter().any(|(_, info)| is_document(info.role));
    let there = &chain[0].0;
    let app = apps.iter().find(|app| app.bus == there.bus);
    is_on_a_page && src.is_new(there) && app.is_some_and(|app| src.toolkit(app) == "Gecko")
}

/// A field takes text, whatever it is called. Of a button without a name
/// nobody knows what it does.
fn is_known(node: &AxNode) -> bool {
    let names = [&node.title, &node.label, &node.placeholder];
    names.into_iter().any(Option::is_some) || matches!(&*node.role, "field" | "terminal")
}

/// The brain hears of a box as a button: it asks before it presses one of this name.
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

/// Of a control it hears both names, its own and the one of the picture.
fn with_what_is_on_it(control: AxNode, Named { does, .. }: Named) -> AxNode {
    let told = [&control.title, &control.label];
    let is_told = told.into_iter().flatten().any(|told| *told == does);
    AxNode {
        placeholder: (!is_told).then_some(does),
        boxed: control.title.is_none(),
        ..control
    }
}

/// What a click on anything else does, only its app knows: on a text, a picture,
/// a row.
fn takes_a_click(info: &NodeInfo) -> bool {
    is_a_control(info) && has_state(&info.states, state::SHOWING)
}

pub fn is_a_control(info: &NodeInfo) -> bool {
    let is_pressed = matches!(
        role_of(info),
        "button" | "checkbox" | "combobox" | "link" | "menuitem" | "radio" | "slider" | "tab"
    );
    is_pressed || is_a_field(info)
}

fn is_a_field(info: &NodeInfo) -> bool {
    matches!(role_of(info), "field" | "terminal")
}

/// The same window in the words of its app.
pub(super) fn window_of(src: &mut dyn Source, apps: &[ObjRef], window: &Shown) -> Option<(ObjRef, NodeInfo)> {
    for app in apps {
        for top in src.children(app).unwrap_or_default() {
            let info = src.info(&top).ok();
            let info = info.filter(|info| has_state(&info.states, state::SHOWING) && window.is_meant(info));
            if let Some(info) = info {
                return Some((top, info));
            }
        }
    }
    None
}

/// A popover of GTK 3 that lies over that place. It belongs to the button that
/// opened it, which does not tell of it: whoever looks for what is there finds
/// what is covered. It has the keys, and they lead to it.
fn on_top(src: &mut dyn Source, apps: &[ObjRef], window: &Shown, place: [i32; 2]) -> Option<ObjRef> {
    let keys = src.last_focused()?;
    if !apps.iter().any(|app| app.bus == keys.bus) {
        return None;
    }
    let chain = outwards(src, &keys).ok()??;
    chain.windows(2).find_map(|pair| {
        let [(panel, info), (around, wider)] = pair else {
            return None;
        };
        let area = window.place_of(info).filter(|_| info.role == ROLE_PANEL)?;
        let is_beyond = window.place_of(wider).is_none_or(|wider| !holds(wider, area));
        let is_told = |src: &mut dyn Source| src.children(around).is_ok_and(|inside| inside.contains(panel));
        (is_in(place, area) && is_beyond && !is_told(src)).then(|| panel.clone())
    })
}

/// Some apps answer with the innermost one at once, others with the next one.
fn innermost(src: &mut dyn Source, from: ObjRef, said: &Said) -> ObjRef {
    let mut here = from;
    for _ in 0..MAX_DEPTH {
        let next = src
            .at(&here, said.place, said.in_window)
            .or_else(|| page_of(src, &here))
            .filter(|next| *next != here)
            .or_else(|| below(src, &here, said));
        match next {
            Some(next) => here = next,
            None => break,
        }
    }
    here
}

/// What is there below an empty panel. An app that is a browser inside has one
/// over its page, as large as its window: a "Pay 40 €" was pressed as a place
/// with nothing in it.
fn below(src: &mut dyn Source, panel: &ObjRef, said: &Said) -> Option<ObjRef> {
    src.info(panel).ok().filter(|info| info.role == ROLE_PANEL)?;
    if src.toolkit(panel) != "Chromium" || !src.is_empty(panel) {
        return None;
    }
    let around = src.parent(panel).ok()??;
    // The last one is on top.
    let beside = src.children(&around).ok()?.into_iter().rev();
    beside.filter(|one| one != panel).find_map(|one| {
        let there = src.at(&one, said.place, said.in_window);
        there.filter(|there| *there != one)
    })
}

/// The page that shows in a notebook of GTK 3, which only tells of its tabs.
fn page_of(src: &mut dyn Source, notebook: &ObjRef) -> Option<ObjRef> {
    src.info(notebook).ok().filter(|info| info.role == ROLE_PAGE_TAB_LIST)?;
    let tabs = src.children(notebook).ok()?;
    let is_open =
        |src: &mut dyn Source, tab: &ObjRef| src.info(tab).is_ok_and(|info| has_state(&info.states, state::SELECTED));
    let open = tabs.into_iter().find(|tab| is_open(src, tab))?;
    src.children(&open).ok()?.into_iter().next()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::time::Duration;

    use super::*;
    use crate::atspi::roles::{ROLE_DIALOG, ROLE_HEADING};
    use crate::atspi::target_apps;
    use crate::atspi::testing::{APP, FakeBus, alive, obj};

    /// The one of the fixture, in its frame.
    const WINDOW: Shown = Shown {
        owner: APP,
        inside: [100, 100, 400, 300],
        whole: [98, 78, 404, 324],
    };
    const BUTTON: u32 = 43;
    const LABEL: u32 = 29;
    const IMAGE: u32 = 27;
    /// `<div>`.
    const SECTION: u32 = 85;

    /// What a click there would press, in a picture of half the size.
    fn click(bus: &mut FakeBus, place: [i32; 2]) -> Option<AxNode> {
        clicks(bus, place).1
    }

    /// And what is known of it before more is asked.
    fn clicks(bus: &mut FakeBus, place: [i32; 2]) -> (Vec<AxNode>, Option<AxNode>) {
        let (first, found) = says(bus, place);
        (first, found.ok().flatten())
    }

    fn says(bus: &mut FakeBus, place: [i32; 2]) -> (Vec<AxNode>, Result<Option<AxNode>, NoAnswer>) {
        let picture = Mapping {
            region: [0.0, 0.0, 800.0, 600.0],
            frame: [400, 300],
        };
        let apps = target_apps(bus, APP, &alive()).unwrap();
        let first = RefCell::new(vec![]);
        let hears = |node: &AxNode| first.borrow_mut().push(node.clone());
        let found = under(bus, &alive(), &apps, &WINDOW, place, &picture, &hears);
        let info = |read: &ObjRef| &bus.nodes[read].0;
        let is_theirs = |read: &ObjRef| is_a_field(info(read)) || has_state(&info(read).states, state::EDITABLE);
        assert!(
            !bus.text_reads.iter().any(is_theirs),
            "what is written there is nobody's business"
        );
        (first.take(), found)
    }

    fn name(found: Option<AxNode>) -> Option<String> {
        found.and_then(|node| node.title.or(node.label))
    }

    fn go() -> AxNode {
        AxNode {
            role: "button".into(),
            title: Some("Go".into()),
            enabled: true,
            owner: Some(APP),
            rect: [55, 85, 40, 15],
            ..AxNode::default()
        }
    }

    #[test]
    fn a_click_on_an_icon_presses_its_button() {
        let mut bus = FakeBus::fixture();
        bus.put("/go/icon", 26, "", [115, 175, 16, 16], &[]);
        let icon = obj(":1.5", "/go/icon");
        bus.nodes.get_mut(&obj(":1.5", "/go")).unwrap().1.push(icon);
        assert_eq!(click(&mut bus, [120, 180]), Some(go()));
        assert_eq!(click(&mut bus, [189, 199]), Some(go()));
        for beside in [[190, 180], [120, 200], [400, 350]] {
            assert_eq!(click(&mut bus, beside), None);
        }
    }

    /// What each says, as measured, of the place of a "Pay 40 €" that is on the screen.
    #[test]
    fn a_browser_that_has_not_told_of_its_page_has_given_no_answer() {
        let all = WINDOW.inside;
        let said = |bus: &mut FakeBus| says(bus, [400, 350]).1;
        let mut bus = FakeBus::fixture();
        // Any other app says so little at any time.
        assert_eq!(said(&mut bus), Ok(None));
        // Firefox tells of its buttons before it does of the page.
        bus.toolkit = "Gecko";
        assert_eq!(said(&mut bus), Err(NoAnswer));
        assert_eq!(says(&mut bus, [120, 180]).1, Ok(Some(go())));
        assert_eq!(
            says(&mut bus, [300, 90]).1,
            Ok(None),
            "the title, which is no part of it"
        );
        // Chrome says that a page is there, and not where. Once it is told it may still hold nothing.
        bus.toolkit = "Chromium";
        for (area, what) in [([0; 4], Err(NoAnswer)), (all, Ok(None))] {
            bus.put("/page", 95, "Tickets", area, &[]);
            bus.show("/page");
            assert_eq!(said(&mut bus), what, "{area:?}");
        }
        // The frame of another site, where the card is paid.
        for (inside, what) in [(&[][..], Err(NoAnswer)), (&["/page"], Ok(None))] {
            bus.put("/frame", ROLE_INTERNAL_FRAME, "Payment", all, inside);
            bus.show("/frame");
            assert_eq!(said(&mut bus), what, "{inside:?}");
        }
    }

    /// A Chrome that nobody has asked as a screen reader does tells of its window alone.
    #[test]
    fn a_chrome_that_sleeps_is_woken() {
        let said = |bus: &mut FakeBus| says(bus, [400, 350]).1;
        let mut bus = FakeBus::fixture();
        bus.toolkit = "Chromium";
        assert_eq!(said(&mut bus), Err(NoAnswer));
        assert_eq!(bus.woken, [obj(":1.5", "/org/a11y/atspi/accessible/root")]);
        // Some never wake, and can be used as before.
        bus.sleeps_on = true;
        assert_eq!(said(&mut bus), Ok(None));
        // It may tell of what is around the page before it does of that.
        bus.put("/view", ROLE_PANEL, "", WINDOW.inside, &[]);
        bus.show("/view");
        for (is_waking, what) in [(true, Err(NoAnswer)), (false, Ok(None))] {
            bus.is_waking = is_waking;
            assert_eq!(said(&mut bus), what, "{is_waking}");
        }
    }

    /// Firefox tells of a page, and gets the names on it ready only once it is asked for them.
    #[test]
    fn what_firefox_says_of_a_page_at_first_does_not_count() {
        for (toolkit, is_new, what) in [
            ("Gecko", true, Err(NoAnswer)),
            ("Gecko", false, Ok(Some("Pay 40 €".into()))),
            ("Chromium", true, Ok(Some("Pay 40 €".into()))),
        ] {
            let mut bus = FakeBus::fixture();
            (bus.toolkit, bus.is_new) = (toolkit, is_new);
            // What is no part of a page is there at once.
            assert_eq!(says(&mut bus, [120, 180]).1, Ok(Some(go())));
            bus.put("/pay", BUTTON, "Pay 40 €", [350, 330, 100, 40], &[]);
            bus.put("/page", 95, "Tickets", WINDOW.inside, &["/pay"]);
            bus.show("/page");
            let (first, said) = says(&mut bus, [400, 350]);
            assert_eq!(said.map(|found| found.and_then(|node| node.title)), what, "{toolkit}");
            assert_eq!(first.is_empty(), is_new && toolkit == "Gecko");
        }
    }

    /// It was there a moment ago: another page is coming.
    #[test]
    fn what_goes_while_it_is_asked_has_given_no_answer() {
        let mut bus = FakeBus::fixture();
        bus.parents.insert(obj(":1.5", "/go"), obj(":1.5", "/gone"));
        assert_eq!(says(&mut bus, [120, 180]).1, Err(NoAnswer));
    }

    #[test]
    fn a_field_is_told_and_a_password_as_one() {
        let mut bus = FakeBus::fixture();
        let field = click(&mut bus, [300, 120]).unwrap();
        assert_eq!((&*field.role, field.title.as_deref()), ("field", Some("Name")));
        assert_eq!((field.value, field.secure), (None, false));
        // Also where something in it is.
        for place in [[115, 145], [300, 150]] {
            let password = click(&mut bus, place).unwrap();
            assert_eq!(
                (&*password.role, password.title.as_deref()),
                ("field", Some("Password"))
            );
            assert_eq!((password.value, password.secure), (None, true));
        }
    }

    #[test]
    fn the_dialog_around_it_says_what_an_ok_is_for() {
        let mut bus = FakeBus::fixture();
        let inside = ["/ask/words", "/ask/why", "/ask/ok"];
        bus.put("/ask", ROLE_DIALOG, "Delete report?", [150, 150, 200, 100], &inside);
        bus.put("/ask/words", LABEL, "This cannot be undone.", [160, 160, 150, 20], &[]);
        bus.put("/ask/why", 79, "Why", [160, 180, 150, 20], &[]);
        bus.change("/ask/why", |info| info.interfaces.push("org.a11y.atspi.Text".into()));
        bus.put("/ask/ok", BUTTON, "OK", [160, 200, 60, 20], &[]);
        bus.show("/ask");
        let ok = click(&mut bus, [170, 210]).unwrap();
        assert_eq!(ok.title.as_deref(), Some("OK"));
        assert_eq!(ok.in_dialog.as_deref(), Some("Delete report? This cannot be undone."));
    }

    /// An app can hang before it has said what is on it.
    #[test]
    fn what_a_link_is_called_is_known_first() {
        for (link, known) in [("Report 12", vec!["Report 12"]), ("", vec![])] {
            let mut bus = FakeBus::fixture();
            bus.put("/mail/bin", IMAGE, "Delete", [160, 200, 20, 20], &[]);
            bus.put("/mail", 88, link, [160, 200, 60, 20], &["/mail/bin"]);
            bus.show("/mail");
            let (first, last) = clicks(&mut bus, [165, 205]);
            let first = Vec::from_iter(first.into_iter().filter_map(|node| node.title));
            assert_eq!(first, known);
            assert_eq!(last.unwrap().placeholder.as_deref(), Some("Delete"));
        }
    }

    /// First it says what it always did, and then what is on it.
    #[test]
    fn an_app_that_says_no_more_in_time_has_said_what_its_dialog_asks() {
        let mut bus = FakeBus::fixture();
        bus.put(
            "/ask",
            ROLE_DIALOG,
            "Delete report?",
            [150, 150, 200, 100],
            &["/ask/ok"],
        );
        bus.put("/ask/ok", BUTTON, "OK", [160, 200, 60, 20], &["/ask/tick"]);
        bus.put("/ask/tick", IMAGE, "", [160, 200, 20, 20], &[]);
        bus.show("/ask");
        bus.tires = true;
        let ok = click(&mut bus, [165, 205]).expect("the button");
        assert_eq!(ok.in_dialog.as_deref(), Some("Delete report?"));
    }

    #[test]
    fn a_slow_app_is_not_asked_for_every_text() {
        let mut bus = FakeBus::fixture();
        let texts: Vec<String> = (0..20).map(|nth| format!("/row/{nth}")).collect();
        for path in &texts {
            bus.put(path, LABEL, "Ana", [280, 240, 100, 20], &[]);
        }
        let inside: Vec<&str> = texts.iter().map(String::as_str).collect();
        bus.put("/row", SECTION, "", [280, 240, 100, 40], &inside);
        bus.show("/row");
        bus.takes = Duration::from_millis(50);
        assert_eq!(click(&mut bus, [290, 270]), None);
        let asked = bus
            .info_reads
            .iter()
            .filter(|one| one.path.starts_with("/row/"))
            .count();
        assert!(asked < 20, "{asked}");
    }

    /// What it costs may stand behind all that was read.
    #[test]
    fn a_dialog_that_was_not_read_to_its_end_says_so() {
        let titled = |title: &str, labels: usize, others: &[&str]| {
            let mut bus = FakeBus::fixture();
            let labels: Vec<String> = (0..labels).map(|n| format!("/ask/{n}")).collect();
            for path in &labels {
                bus.put(path, LABEL, "Save card.", [160, 160, 150, 20], &[]);
            }
            bus.put("/ask/ok", BUTTON, "OK", [160, 200, 60, 20], &[]);
            let inside: Vec<&str> = labels
                .iter()
                .map(String::as_str)
                .chain(others.iter().copied())
                .collect();
            bus.put("/ask", ROLE_DIALOG, title, [150, 150, 200, 100], &inside);
            bus.show("/ask");
            click(&mut bus, [170, 210]).unwrap().in_dialog
        };
        let dialog = |labels: usize, others: &[&str]| titled("Card", labels, others);
        assert_eq!(dialog(79, &["/ask/ok"]).as_deref(), Some("Card Save card."));
        assert_eq!(dialog(80, &["/ask/ok"]).as_deref(), Some("Card Save card.…"));
        assert_eq!(dialog(500, &["/ask/ok"]).as_deref(), Some("Card Save card.…"));
        let with_one_that_is_gone = dialog(1, &["/ask/ok", "/ask/gone"]);
        assert_eq!(with_one_that_is_gone.as_deref(), Some("Card Save card.…"));
        // Nobody knows what that one says, and there is nothing else.
        assert_eq!(titled("", 0, &["/ask/ok", "/ask/gone"]).as_deref(), Some("…"));
        assert_eq!(titled("", 0, &["/ask/ok"]), None);
    }

    #[test]
    fn a_button_without_a_name_goes_by_the_group_it_is_in() {
        for (group, told) in [("Delete the project", Some("Delete the project")), ("", None)] {
            let mut bus = FakeBus::fixture();
            bus.put("/x", BUTTON, "", [120, 255, 20, 20], &[]);
            bus.put("/row", ROLE_PANEL, "", [110, 250, 200, 30], &["/x"]);
            bus.put("/group", ROLE_PANEL, group, [110, 250, 200, 30], &["/row"]);
            bus.show("/group");
            // The title of the window says nothing of it.
            assert_eq!(name(click(&mut bus, [125, 260])).as_deref(), told);
        }
    }

    /// What it is called, what it says that it does if that is not all of it, and whether its app calls it so.
    fn told(found: Option<AxNode>) -> Option<(String, Option<String>, bool)> {
        found.map(|node| (node.title.or(node.label).unwrap(), node.placeholder, node.boxed))
    }

    #[test]
    fn of_most_texts_nobody_knows_what_a_click_on_them_does() {
        let row = 32;
        for (role, name) in [
            (SECTION, "Report 12"),
            (SECTION, "Delete the old files first"),
            (ROLE_HEADING, "Delete"),
            (row, "Delete"),
        ] {
            let mut bus = FakeBus::fixture();
            bus.put("/text", LABEL, name, [300, 250, 100, 20], &[]);
            bus.put("/around", role, "", [300, 250, 100, 20], &["/text"]);
            bus.show("/around");
            assert_eq!(click(&mut bus, [310, 260]), None, "{role} {name}");
        }
    }

    /// `<div onclick>Delete</div>`, a picture with that name, and an app that draws its buttons itself.
    #[test]
    fn what_a_page_made_a_button_is_one() {
        let boxed = |name: &str, does: Option<&str>| Some((name.into(), does.map(String::from), true));
        let (on_it, beside_it) = ([310, 260], [285, 245]);
        let everywhere = &[on_it, beside_it][..];
        for (role, name, does, places) in [
            (LABEL, "Delete", None, everywhere),
            (LABEL, "Pay 40 €", Some("Pay €"), everywhere),
            (IMAGE, "Send", None, &[on_it]),
        ] {
            let mut bus = FakeBus::fixture();
            bus.put("/it", role, name, [300, 250, 40, 20], &[]);
            bus.put("/box", SECTION, "", [280, 240, 100, 40], &["/it"]);
            bus.show("/box");
            for place in places {
                let found = click(&mut bus, *place);
                assert_eq!(
                    found.as_ref().map(|node| &*node.role),
                    Some("button"),
                    "{name} at {place:?}"
                );
                assert_eq!(told(found), boxed(name, does), "{name} at {place:?}");
            }
        }
    }

    /// The picture "Send" in a box "Delete": the brain hears of both.
    #[test]
    fn a_picture_in_a_box_of_another_name_says_both() {
        let mut bus = FakeBus::fixture();
        bus.put("/it", IMAGE, "Send", [300, 250, 40, 20], &[]);
        bus.put("/box", SECTION, "Delete", [280, 240, 100, 40], &["/it"]);
        bus.show("/box");
        let node = click(&mut bus, [310, 260]).unwrap();
        assert_eq!(
            [node.title.as_deref(), node.label.as_deref()],
            [Some("Send"), Some("Delete")]
        );
    }

    /// Firefox lists no text: the box around it says what is written there.
    #[test]
    fn a_box_says_what_is_written_in_it() {
        let written = |text: &str| {
            let mut bus = FakeBus::fixture();
            bus.put("/box", SECTION, "", [280, 240, 100, 40], &[]);
            let (info, _, said) = bus.nodes.get_mut(&obj(":1.5", "/box")).unwrap();
            info.interfaces.push("org.a11y.atspi.Text".into());
            *said = Some(text.into());
            bus.show("/box");
            bus
        };
        let found = |text: &str| click(&mut written(text), [300, 250]);
        assert_eq!(told(found("\u{fffc} Delete")), Some(("Delete".into(), None, true)));
        assert_eq!(told(found("Ada wants to delete it")), None);
        // What somebody writes there is not looked at.
        let mut bus = written("Delete");
        bus.set("/box", state::EDITABLE);
        assert_eq!(told(click(&mut bus, [300, 250])), None);
    }

    /// The bin on the row of a mail, which is a link.
    #[test]
    fn a_picture_on_a_link_can_do_something_else() {
        let link = 88;
        for (name, is_boxed) in [("Report 12", false), ("", true)] {
            let mut bus = FakeBus::fixture();
            bus.put("/bin", IMAGE, "Delete", [300, 250, 20, 20], &[]);
            bus.put("/link", link, name, [280, 240, 100, 40], &["/bin"]);
            bus.show("/link");
            let node = click(&mut bus, [310, 260]).unwrap();
            assert_eq!(
                (&*node.role, node.placeholder.as_deref(), node.boxed),
                ("link", Some("Delete"), is_boxed)
            );
            assert_eq!(click(&mut bus, [285, 245]).and_then(|node| node.placeholder), None);
        }
    }

    /// It tells every place as one in its window.
    #[test]
    fn an_app_of_gtk_4_does_not_know_where_its_window_is() {
        let mut bus = FakeBus::fixture();
        for (path, place) in [("/w", [0, 0, 400, 300]), ("/go", [10, 70, 80, 30])] {
            bus.change(path, |info| {
                info.extents = Some([0, 0, place[2], place[3]]);
                info.in_window = Some(place);
            });
        }
        assert_eq!(click(&mut bus, [120, 180]), Some(go()));
        assert_eq!(click(&mut bus, [20, 80]), None);
    }

    #[test]
    fn an_app_that_means_another_window_is_not_believed() {
        // One that counts in pixels of twice the size, and one that lies elsewhere.
        for place in [[50, 50, 200, 150], [500, 100, 400, 300]] {
            let mut bus = FakeBus::fixture();
            bus.change("/w", |info| info.extents = Some(place));
            assert_eq!(click(&mut bus, [120, 180]), None, "{place:?}");
        }
        let mut bus = FakeBus::fixture();
        bus.change("/w", |info| info.extents = Some(WINDOW.whole));
        assert_eq!(click(&mut bus, [120, 180]), Some(go()), "it counts its frame");
    }

    /// GTK 3 draws it over the window, and no list has it.
    #[test]
    fn a_popover_covers_what_is_below_it() {
        let mut bus = FakeBus::fixture();
        bus.put("/save", BUTTON, "Save", [305, 155, 100, 40], &[]);
        bus.show("/save");
        bus.put("/more/delete", BUTTON, "Delete", [310, 160, 80, 24], &[]);
        bus.put("/more", ROLE_PANEL, "", [300, 150, 150, 100], &["/more/delete"]);
        bus.parents.insert(obj(":1.5", "/more"), obj(":1.5", "/go"));
        assert_eq!(name(click(&mut bus, [320, 170])).as_deref(), Some("Save"));
        bus.keys = Some(obj(":1.5", "/more/delete"));
        assert_eq!(name(click(&mut bus, [320, 170])).as_deref(), Some("Delete"));
        assert_eq!(click(&mut bus, [120, 180]), Some(go()), "beside it");
    }

    /// A dialog comes over the button that was pressed last, and has one at the same place, or a
    /// larger one.
    #[test]
    fn what_has_come_over_the_last_button_is_told() {
        let (button, place) = ([200, 250, 100, 30], [250, 265]);
        for pay in [button, [170, 230, 160, 70]] {
            let mut bus = FakeBus::fixture();
            bus.toolkit = "Chromium";
            bus.put("/next", BUTTON, "Next", button, &[]);
            bus.put("/pay", BUTTON, "Pay 40 €", pay, &[]);
            bus.put("/dialog", ROLE_DIALOG, "", [150, 150, 250, 200], &["/pay"]);
            bus.put("/page", 95, "Tickets", WINDOW.inside, &["/next"]);
            bus.show("/page");
            bus.found_last = Some(obj(":1.5", "/next"));
            assert_eq!(name(click(&mut bus, place)).as_deref(), Some("Next"));
            bus.put("/page", 95, "Tickets", WINDOW.inside, &["/dialog", "/next"]);
            let found = name(click(&mut bus, place));
            assert_eq!(found.as_deref(), Some("Pay 40 €"), "{pay:?}");
        }
    }

    /// Each app that is a browser inside has an empty panel over its page.
    #[test]
    fn a_page_below_an_empty_panel_is_found() {
        let all = WINDOW.inside;
        let mut bus = FakeBus::fixture();
        bus.put("/pay", BUTTON, "Pay 40 €", [300, 250, 100, 30], &[]);
        bus.put("/page", 95, "Tickets", all, &["/pay"]);
        bus.put("/view", ROLE_PANEL, "", all, &["/page"]);
        bus.put("/empty", ROLE_PANEL, "", all, &[]);
        bus.put("/both", ROLE_PANEL, "", all, &["/empty", "/view"]);
        bus.show("/both");
        for (toolkit, what) in [("Chromium", Some("Pay 40 €")), ("GAIL", None)] {
            bus.toolkit = toolkit;
            let found = name(click(&mut bus, [320, 260]));
            assert_eq!(found.as_deref(), what, "{toolkit}");
        }
        bus.toolkit = "Chromium";
        assert_eq!(click(&mut bus, [150, 350]), None, "nothing is there on the page");
    }

    /// GTK 3 only tells of its tabs.
    #[test]
    fn the_page_of_a_notebook_is_found() {
        let mut bus = FakeBus::fixture();
        bus.put("/forget", BUTTON, "Forget", [120, 275, 60, 20], &[]);
        bus.put("/open", ROLE_PANEL, "", [110, 270, 250, 30], &["/forget"]);
        bus.put("/other", ROLE_PANEL, "", [0, 0, 0, 0], &[]);
        bus.put("/first", 37, "General", [110, 250, 60, 20], &["/other"]);
        bus.put("/second", 37, "Network", [170, 250, 60, 20], &["/open"]);
        bus.set("/second", state::SELECTED);
        let tabs = ["/first", "/second"];
        bus.put("/book", ROLE_PAGE_TAB_LIST, "", [110, 250, 250, 50], &tabs);
        bus.show("/book");
        assert_eq!(name(click(&mut bus, [130, 285])).as_deref(), Some("Forget"));
        assert_eq!(name(click(&mut bus, [120, 260])).as_deref(), Some("General"));
        assert_eq!(click(&mut bus, [300, 285]), None);
    }
}

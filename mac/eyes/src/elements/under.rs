//! What a click at a place would press. Nobody lists the elements of a whole
//! screen, and the brain asks the user before it presses "Delete".

use std::time::{Duration, Instant};

use dardo_lines::boxes::{self, App, Kind, Named, Shown};
use dardo_lines::buttons::plain;
use dardo_lines::closed::is_closed_page;
use dardo_protocol::brain::{AxElement, Hidden};
use dardo_system::{Answer, Attribute, Desk, Facts, Handle, Mapping, Point, Unanswered};

use super::context::{NAME, cut, dialog_around, is_panel, name, own_name};
use super::walk::{Around, describe, is_only_named};
use super::{bundle_of, icons, is_ours};
use crate::budget::{Budget, after};
use crate::closed::closed;
use crate::secrets::{Scope, WEB_AREA, as_it_was, is_on_a_closed_page};

/// How far up from the one that takes the click the group that names it is.
const NAMES: usize = 12;
/// How far up from a link its page is looked for.
const PAGE: usize = 60;
/// So many elements on a control are looked at for its words.
const PARTS: usize = 12;

/// How far out from what is at a place the one that takes a click there is: an
/// icon in a button, a text in a link.
const TAKES: usize = 4;

/// So many elements in a box are looked at for its texts.
const IN_A_BOX: usize = 24;

/// So many elements of a page are looked at for the one at a place in it.
const IN_A_PAGE: usize = 200;
/// For all of that, however slow the app is: the line waits for it.
const TIME: Duration = Duration::from_millis(200);

const TEXT: &str = "AXStaticText";
/// What a page is in.
const AREA: &str = "AXScrollArea";

/// Chrome, and whatever is made of it, has one for each thing of a page.
const OF_CHROME: &str = "ChromeAXNodeId";

/// And its preview, and the apps that it makes of a page.
const SAFARI: &str = "com.apple.Safari";

/// All that Mozilla makes of it.
const FIREFOX: &str = "org.mozilla.";

/// An element, and what it says of itself.
type Found = (Handle, Facts);

/// The buttons that every window has.
const FRAME: [&str; 4] = [
    "AXCloseButton",
    "AXMinimizeButton",
    "AXZoomButton",
    "AXFullScreenButton",
];

/// The control or the field that takes the click, and its app, without what is
/// written in it. What only [goes by the name](boxed) of a button is one, too.
/// `None`: there is none, or nothing says what it is. An error: its app has not
/// answered, and it may be anything.
pub fn under(desk: &dyn Desk, scope: Scope, place: Point, picture: Mapping) -> Answer<AxElement> {
    find(desk, scope, place, picture, false)
}

/// The same, and of a link where it leads and which page it is on. Its app is asked
/// more for that, and an address can hold a key: only for whoever wants to know.
pub fn under_with_link(desk: &dyn Desk, scope: Scope, place: Point, picture: Mapping) -> Answer<AxElement> {
    find(desk, scope, place, picture, true)
}

/// For measuring: what is told, and what its app says of that place.
fn find(desk: &dyn Desk, scope: Scope, place: Point, picture: Mapping, leads: bool) -> Answer<AxElement> {
    let start = Instant::now();
    let found = find_it(desk, scope, place, picture, leads);
    let took = start.elapsed().as_millis();
    let app = app_there(desk, scope, place);
    let there = app.and_then(|app| desk.elements(app).ask_under(place).ok()?);
    let chain = there.map_or("nothing".into(), |there| chain(&there));
    let what: String = format!("{found:?}").chars().take(160).collect();
    TOLD.lock()
        .unwrap()
        .push((start, format!("{took} ms: {what} | {chain}")));
    found
}

/// For measuring: what was told of each place that Dardo asked for.
pub static TOLD: std::sync::Mutex<Vec<(std::time::Instant, String)>> = std::sync::Mutex::new(vec![]);

fn chain(there: &Handle) -> String {
    let all = there.clone().outwards().take(6).map(|(element, facts)| {
        let inside = match element.ask(&["AXChildren"]).remove(0) {
            Ok(Some(Attribute::Elements(all))) => all.len().to_string(),
            other => format!("{other:?}"),
        };
        let named: String = format!("{}{}", facts.title, facts.label).chars().take(16).collect();
        let size = facts
            .area
            .map(|area| [area.x as i32, area.y as i32, area.w as i32, area.h as i32]);
        format!("{}({named}) {inside} {size:?}", facts.role.trim_start_matches("AX"))
    });
    all.collect::<Vec<_>>().join(" < ")
}

/// `leads`: whether a link says where it leads.
fn find_it(desk: &dyn Desk, scope: Scope, place: Point, picture: Mapping, leads: bool) -> Answer<AxElement> {
    let Some(app) = app_there(desk, scope, place) else {
        return Ok(None);
    };
    if let Some(closed) = closed(desk, app) {
        return Ok(Some(closed));
    }
    let asked = Instant::now();
    let there = desk.elements(app).ask_under(place)?;
    let tell = |there: Option<Handle>| match takes_it(desk, app, there.clone(), picture, leads)? {
        None if there.is_some_and(|there| is_yet_to_tell(desk, app, &there)) => Err(Unanswered::NoReply),
        found => Ok(found),
    };
    let found = match tell(there.clone())? {
        None => there
            .as_ref()
            .and_then(|there| in_its_page(there, place))
            .map_or(Ok(None), |part| tell(Some(part)))?,
        found => found,
    };
    let is_to_be_named = || {
        !found.as_ref().is_some_and(says_what_it_is) && there.is_some_and(|there| is_getting_ready(desk, app, &there))
    };
    // It left a question without an answer, and half of it is none: an "OK" may
    // be that of "Delete 3 files?".
    let is_half = || asked.elapsed() >= desk.patience() || is_to_be_named();
    match std::env::var_os("PAYS_OLD").is_none() && is_half() {
        true => Err(Unanswered::NoReply),
        false => Ok(found),
    }
}

/// It has a name, or hides what is in it.
fn says_what_it_is(found: &AxElement) -> bool {
    let said = [
        &found.title,
        &found.label,
        &found.placeholder,
        &found.value,
        &found.help,
    ];
    found.hidden.is_some() || said.iter().any(|text| text.is_some())
}

/// Whether this is on a page of Firefox, and nobody asked it about one before. It
/// gets the names ready once it is asked, and until then a "Pay 40 €" is a button
/// without one. So were 2 of 2 behind other windows.
fn is_getting_ready(desk: &dyn Desk, app: i32, there: &Handle) -> bool {
    let is_firefox = bundle_of(desk, app).is_some_and(|bundle| bundle.starts_with(FIREFOX));
    is_firefox && is_in_a_page(there) && desk.is_getting_ready(app)
}

fn is_in_a_page(there: &Handle) -> bool {
    let mut around = there.clone().outwards().take(PAGE);
    around.any(|(_, facts)| facts.role == WEB_AREA)
}

/// What is at that place in a page of Chrome, when Chrome says that it is the page itself. It says so for as long as a
/// page that comes keeps it busy, when it found nothing else there at first.
fn in_its_page(there: &Handle, place: Point) -> Option<Handle> {
    let is_page = there.get(OF_CHROME).is_some() && there.text("AXRole")? == WEB_AREA;
    let mut left = is_page.then(|| there.children())?;
    let is_late = after(TIME);
    let mut budget = Budget::new(IN_A_PAGE, &is_late);
    let mut smallest: Option<(Handle, f64)> = None;
    while budget.take() {
        let Some(part) = left.pop() else { break };
        let area = part.facts().and_then(|facts| facts.area);
        let Some(area) = area.filter(|area| area.contains(place)) else {
            continue;
        };
        left.extend(part.children());
        if smallest.as_ref().is_none_or(|(_, surface)| area.surface() <= *surface) {
            smallest = Some((part, area.surface()));
        }
    }
    smallest.map(|(part, _)| part)
}

/// Whether its app has more to tell of this, where nothing takes a click. A browser shows a page
/// before it tells of it, for two seconds when it has 10,000 rows. Until then there is only what
/// that page is in, with nothing in it that has a size: the area in the window, the frame in
/// another page, or a page that still loads itself. What is gone by now was of the page before.
fn is_yet_to_tell(desk: &dyn Desk, app: i32, there: &Handle) -> bool {
    let told = there.ask(&["AXRole", "AXSubrole", "AXChildren"]);
    let [Ok(Some(Attribute::Text(role))), Ok(subrole), Ok(inside)] = &told[..] else {
        return true;
    };
    let subrole = match subrole {
        Some(Attribute::Text(subrole)) => &**subrole,
        _ => "",
    };
    let inside = match inside {
        Some(Attribute::Elements(inside)) => Some(&inside[..]),
        _ => None,
    };
    let has_no_size = |facts: &Facts| facts.area.is_none_or(|area| area.surface() <= 0.0);
    let is_of_a_page = |facts: &Facts| role == WEB_AREA || facts.role == WEB_AREA;
    let is_to_come = |one: &Handle| {
        one.facts()
            .is_none_or(|facts| is_of_a_page(&facts) && has_no_size(&facts))
    };
    let is_empty = match inside {
        Some([one]) => is_to_come(one),
        Some(inside) => inside.is_empty(),
        None => true,
    };
    if !is_empty {
        return false;
    }
    match &**role {
        // Any other app says of an empty area that nothing is in it. Firefox says so of the one
        // of a page too, and calls it unknown.
        AREA => inside.is_none_or(|inside| !inside.is_empty()) || subrole == "AXUnknown",
        // Of the one where its first page comes Safari does not even say that it is empty.
        "AXGroup" if inside.is_none() => bundle_of(desk, app).is_some_and(|bundle| bundle.starts_with(SAFARI)),
        // Chrome calls the boxes with nothing in them empty, and not its frames nor what can
        // have the keys.
        "AXGroup" => {
            subrole.is_empty() && there.get(OF_CHROME).is_some() && !there.can_set("AXFocused") && is_in_a_page(there)
        }
        WEB_AREA => is_loading(there),
        _ => false,
    }
}

fn is_loading(page: &Handle) -> bool {
    match &page.ask(&["AXLoaded", "AXLoadingProgress"])[..] {
        [Ok(Some(Attribute::Flag(false))), _] => true,
        [_, Ok(Some(Attribute::Number(share)))] => *share < 1.0,
        _ => false,
    }
}

/// What takes a click on this, which is at the top there.
fn takes_it(desk: &dyn Desk, app: i32, there: Option<Handle>, picture: Mapping, leads: bool) -> Answer<AxElement> {
    if there.as_ref().is_some_and(is_on_a_closed_page) {
        return Ok(Some(AxElement {
            app: bundle_of(desk, app),
            hidden: Some(Hidden::Filled),
            ..with_role(WEB_AREA)
        }));
    }
    let (boxes, clicked) = there.clone().map(outwards).unwrap_or_default();
    let clicked = clicked.map(|(element, facts)| {
        let facts = as_it_was(&element, facts);
        (element, facts)
    });
    if let Some((_, facts)) = &clicked
        && facts.role == icons::ROLE
        && !is_ours(app)
    {
        return Ok(icons::describe(facts, || icons::name_of(&desk.apps(), app), picture));
    }
    let tell = |element: &Handle, facts: &Facts, written: Option<String>| {
        let around = Around {
            ancestor: name_around(element),
            dialog: dialog_around(element, is_panel(desk, app)),
            ..Around::default()
        };
        describe(facts, || written, &around, picture)
    };
    let found = match is_ours(app) {
        true => in_ours(there, clicked, tell),
        false => {
            let is_control = clicked.is_some();
            let is_nameless = clicked.as_ref().is_none_or(|(_, facts)| name(facts).is_empty());
            let (element, facts) = match clicked {
                Some((element, facts)) => (element, with_what_is_on_it(&boxes, facts)?),
                None => match boxed(boxes)? {
                    Some(found) => found,
                    None => return Ok(None),
                },
            };
            let written = is_only_named(&facts).then(|| element.value()).flatten();
            // Their app does not say that this is its name.
            let by_its_words = || {
                let label = facts.is_control().then(|| words_for(&element))??;
                let found = tell(&element, &Facts { label, ..facts.clone() }, None)?;
                Some(AxElement {
                    boxed: Some(true),
                    ..found
                })
            };
            // It goes by what is on it, and its app does not say so.
            let is_boxed = is_nameless && !name(&facts).is_empty();
            let around = || Some(name_around(&element)).filter(|name| !name.is_empty());
            let Some(found) = tell(&element, &facts, written).or_else(by_its_words) else {
                return Ok(None);
            };
            let found = AxElement {
                boxed: found.boxed.or(is_boxed.then_some(true)),
                ancestor: found
                    .ancestor
                    .or_else(|| (is_boxed && is_control).then(around).flatten()),
                ..found
            };
            match leads && facts.role == "AXLink" {
                true => with_addresses(found, &element),
                false => found,
            }
        }
    };
    Ok(Some(AxElement {
        app: bundle_of(desk, app),
        ..found
    }))
}

/// With where that link leads and which page it is on: the nearest one around it, which
/// can be a frame. A page for passwords may be there before [`is_on_a_closed_page`]
/// knows of it, and nothing is said of its links either.
fn with_addresses(found: AxElement, link: &Handle) -> AxElement {
    let address = |of: &Handle| of.text("AXURL").filter(|address| !address.is_empty());
    let mut around = link.clone().outwards().skip(1).take(PAGE);
    let page = around.find(|(_, facts)| facts.role == WEB_AREA);
    let page = page.and_then(|(page, _)| address(&page));
    if page.as_deref().is_some_and(is_closed_page) {
        return found;
    }
    // Without its own nobody knows where it leads, and that of the page says nothing.
    let Some(leads) = address(link) else { return found };
    AxElement {
        link: Some(leads),
        page,
        ..found
    }
}

/// The same one by itself, to see later whether it still exists.
pub fn clicked(desk: &dyn Desk, scope: Scope, place: Point) -> Option<Handle> {
    let there = desk.elements(app_there(desk, scope, place)?).under(place)?;
    let takes = |there: Handle| {
        let (boxes, clicked) = outwards(there);
        clicked.or_else(|| boxed(boxes).ok()?).map(|(element, _)| element)
    };
    takes(there.clone()).or_else(|| takes(in_its_page(&there, place)?))
}

/// What a click on this is for, itself or what it is in: the control or the
/// field, and what lies on that, from the inside out. The brain judges this
/// one, and so nothing else may be pressed.
fn outwards(there: Handle) -> (Vec<Found>, Option<Found>) {
    let mut boxes = vec![];
    for (element, facts) in there.outwards().take(TAKES) {
        if facts.is_field() || facts.is_control() {
            return (boxes, Some((element, facts)));
        }
        boxes.push((element, facts));
    }
    (boxes, None)
}

/// What a page made a button and its browser calls a box, a picture or a text:
/// `<div onclick>Delete</div>`. The brain hears of it as a button: it asks
/// before it presses one of this name.
fn boxed(mut boxes: Vec<Found>) -> Answer<Found> {
    let Some(Named { nth, name, does, also }) = name_of(&boxes)? else {
        return Ok(None);
    };
    let (element, facts) = boxes.swap_remove(nth);
    let mut button = Facts {
        role: "AXButton".into(),
        subrole: String::new(),
        title: name,
        ..facts
    };
    // What its app calls it stays.
    let places = [&mut button.label, &mut button.help];
    if let Some(also) = also.filter(|also| places.iter().all(|place| *place != also))
        && let Some(place) = places.into_iter().find(|place| place.is_empty())
    {
        *place = also;
    }
    Ok(Some((element, that_does(button, does))))
}

/// A picture on a link can do something else than the link: the bin on the row
/// of a mail. The brain hears both names.
fn with_what_is_on_it(boxes: &[Found], facts: Facts) -> Result<Facts, Unanswered> {
    // What is written on it is its name.
    let has_a_picture = boxes.first().is_some_and(|(_, facts)| facts.role != TEXT);
    let on_it = match facts.is_control() && has_a_picture {
        true => name_of(boxes)?,
        false => None,
    };
    Ok(match on_it {
        Some(Named { does, .. }) => that_does(facts, does),
        None => facts,
    })
}

/// Goes by this name as well: no button has a placeholder. The brain knows a word
/// by itself in more languages than in a sentence.
fn that_does(facts: Facts, does: String) -> Facts {
    match [&facts.title, &facts.label, &facts.help].contains(&&does) {
        true => facts,
        false => Facts {
            placeholder: does,
            ..facts
        },
    }
}

/// Which of these [goes by the name of a button](boxes::name_of), and what that says.
fn name_of(found: &[Found]) -> Answer<Named> {
    let shown = |(_, facts): &Found| Shown {
        kind: match facts.role.as_str() {
            TEXT => Kind::Text,
            "AXHeading" => Kind::Heading,
            "AXRow" | "AXCell" => Kind::Row,
            _ => Kind::Other,
        },
        size: facts.area.map(|area| [area.w, area.h]),
        names: [&facts.title, &facts.label, &facts.help].map(String::clone).into(),
    };
    let is_late = after(TIME);
    let mut asked = Asked {
        found,
        is_late: &is_late,
    };
    match boxes::name_of(&found.iter().map(shown).collect::<Vec<_>>(), &mut asked) {
        // What it had no time to say may be "Pay 40 €".
        None if is_late() && std::env::var_os("PAYS_OLD").is_none() => Err(Unanswered::NoReply),
        named => Ok(named),
    }
}

/// These elements, and whether it is too late to ask for more.
struct Asked<'a> {
    found: &'a [Found],
    is_late: &'a dyn Fn() -> bool,
}

impl App for Asked<'_> {
    fn text(&mut self, nth: usize) -> Option<String> {
        self.found[nth].0.value()
    }

    fn can_press(&mut self, nth: usize) -> bool {
        !(self.is_late)() && self.found[nth].0.can("AXPress")
    }

    fn goes_by_its_cells(&self) -> bool {
        true
    }

    fn texts(&mut self, nth: usize) -> Vec<String> {
        let mut texts = vec![];
        let mut left = vec![self.found[nth].0.clone()];
        let mut budget = Budget::new(IN_A_BOX, self.is_late);
        while budget.take() {
            let Some(part) = left.pop() else { break };
            let Some((facts, children)) = part.facts_and_children() else {
                continue;
            };
            if facts.role == TEXT {
                texts.extend(part.value());
            } else if !facts.is_control() && !facts.is_field() {
                left.extend(children);
            }
        }
        texts
    }
}

/// Of a window of Dardo there is an answer wherever it is: the brain asks before
/// a line does something there, unless that only shows something. Of a switch
/// it says whether it is on.
fn in_ours(
    there: Option<Handle>,
    clicked: Option<Found>,
    tell: impl Fn(&Handle, &Facts, Option<String>) -> Option<AxElement>,
) -> AxElement {
    let around = || there.clone().into_iter().flat_map(|there| there.outwards());
    let row = || {
        around()
            .take(NAMES)
            .find(|(_, facts)| matches!(facts.role.as_str(), "AXCell" | "AXRow"))
    };
    let Some((element, facts)) = clicked.or_else(row).or_else(|| around().next()) else {
        return with_role("AXUnknown");
    };
    // Nothing gets lost with it.
    if FRAME.contains(&facts.subrole.as_str()) {
        return with_role("AXWindow");
    }
    let written = (facts.role == "AXCheckBox").then(|| element.value()).flatten();
    tell(&element, &facts, written).unwrap_or_else(|| AxElement {
        title: Some(name(&facts).to_string()).filter(|name| !name.is_empty()),
        ..with_role(&facts.role)
    })
}

fn with_role(role: &str) -> AxElement {
    AxElement {
        role: role.into(),
        ..AxElement::default()
    }
}

/// The app that takes a click there. Where no window is, the one in front is
/// asked.
fn app_there(desk: &dyn Desk, scope: Scope, place: Point) -> Option<i32> {
    match scope {
        Scope::App(app) => Some(app),
        Scope::Screen { front } => desk.app_at(place).or(front),
    }
}

/// Of the nearest group with one. The title of a window says nothing of what
/// is in it.
fn name_around(element: &Handle) -> String {
    let groups = element.clone().outwards().skip(1).take(NAMES).map(|(_, facts)| facts);
    let mut inside = groups.take_while(|facts| !matches!(facts.role.as_str(), "AXWindow" | "AXApplication"));
    let named = inside.find(|facts| !own_name(facts).is_empty());
    named
        .map(|facts| cut(own_name(&facts), NAME).to_string())
        .unwrap_or_default()
}

/// The text beside a control that its app says is its name, else what people read on it.
fn words_for(control: &Handle) -> Option<String> {
    let title = control.element("AXTitleUIElement");
    let beside = title.and_then(|title| written_in(vec![title]));
    beside.or_else(|| written_in(control.children()))
}

/// What people read there. `None` also when some of it is not read: that may be what it does. How many are new says nothing
/// of what a control does. Nor does a picture: often its name is how it looks, and a paper airplane sends. So nobody knows
/// what one with other words beside the text is for.
fn written_in(parts: Vec<Handle>) -> Option<String> {
    let in_order = |mut children: Vec<Handle>| {
        children.reverse();
        children
    };
    let mut left = in_order(parts);
    let (mut says, mut shows) = (Vec::<String>::new(), Vec::<String>::new());
    for _ in 0..PARTS {
        let Some(part) = left.pop() else { break };
        let (facts, children) = part.facts_and_children()?;
        if facts.role == "AXStaticText" {
            says.extend(part.value());
        } else if !facts.is_control() && !facts.is_field() {
            // What is on another control in it is about that one.
            left.extend(in_order(children));
        }
        if facts.role == "AXImage" {
            shows.push(plain(own_name(&facts)));
        }
    }
    let says = says.join(" ");
    let is_a_word = says.chars().filter(|letter| letter.is_alphabetic()).count() > 1;
    let words = plain(&says);
    let is_all = left.is_empty() && shows.iter().all(|picture| words.contains(picture));
    (is_all && is_a_word).then(|| says.trim().to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::thread::sleep;

    use dardo_lines::buttons::{Does, does};
    use dardo_lines::itself;
    use dardo_system::testing::{AT_A_PLACE, FakeDesk, FakeElement};
    use dardo_system::{Attribute, Display, Rect, Unanswered};

    use super::*;

    const EDITOR: i32 = 10;
    const CHAT: i32 = 11;

    /// 1440 x 900 points in 720 x 450 pixels.
    const DISPLAY: Display = Display {
        id: 1,
        area: Rect::new(0.0, 0.0, 1440.0, 900.0),
        scale: 1.0,
    };
    const HERE: Point = Point::new(110.0, 110.0);
    const TRAINS: &str = "https://example.org/trains?at=night#seats";
    const START: &str = "https://example.org/";

    /// At the same place all of them.
    fn some(role: &str, size: f64) -> Arc<FakeElement> {
        FakeElement::new(role).placed(Rect::new(100.0, 100.0, size, size))
    }

    /// An app with this in its window.
    fn desk_with(app: i32, inside: Arc<FakeElement>) -> FakeDesk {
        let window = some("AXWindow", 800.0).titled("Delete it").around(&[inside]);
        let desk = FakeDesk::new();
        desk.describe(app, some("AXApplication", 900.0).around(&[window]));
        desk
    }

    /// A click here, in a window with this.
    fn click(inside: Arc<FakeElement>) -> Option<AxElement> {
        click_on(&desk_with(EDITOR, inside), Scope::App(EDITOR))
    }

    fn click_on(desk: &FakeDesk, scope: Scope) -> Option<AxElement> {
        under(desk, scope, HERE, DISPLAY.picture_of(DISPLAY.area, 720)).unwrap()
    }

    /// The same, with why its app has not said it.
    fn told(inside: Arc<FakeElement>) -> Answer<AxElement> {
        let desk = desk_with(EDITOR, inside);
        under(&desk, Scope::App(EDITOR), HERE, DISPLAY.picture_of(DISPLAY.area, 720))
    }

    /// The same, when the brain asks where a link leads.
    fn follow_on(desk: &FakeDesk, scope: Scope) -> Option<AxElement> {
        under_with_link(desk, scope, HERE, DISPLAY.picture_of(DISPLAY.area, 720)).unwrap()
    }

    /// Where what takes a click here leads, and which page it is on.
    fn leads(inside: Arc<FakeElement>) -> (Option<String>, Option<String>) {
        let found = follow_on(&desk_with(EDITOR, inside), Scope::App(EDITOR)).unwrap();
        (found.link, found.page)
    }

    fn at_address(element: Arc<FakeElement>, address: &str) -> Arc<FakeElement> {
        element.with("AXURL", Attribute::Text(address.into()))
    }

    fn link() -> Arc<FakeElement> {
        at_address(some("AXLink", 40.0).titled("Trains"), TRAINS)
    }

    fn page(inside: &[Arc<FakeElement>]) -> Arc<FakeElement> {
        at_address(some(WEB_AREA, 600.0), START).around(inside)
    }

    #[test]
    fn a_click_goes_to_the_app_of_the_window_on_top() {
        const DOCK: i32 = 12;
        let desk = FakeDesk::new();
        let area = |x| Rect::new(x, 0.0, 100.0, 100.0);
        desk.open_window(1, EDITOR, area(0.0));
        desk.open_window(2, CHAT, area(50.0));
        let front = |app| Scope::Screen { front: Some(app) };
        let app_there = |scope, x| app_there(&desk, scope, Point::new(x, 50.0));
        assert_eq!(app_there(front(EDITOR), 75.0), Some(CHAT));
        assert_eq!(app_there(front(EDITOR), 25.0), Some(EDITOR));
        assert_eq!(app_there(front(EDITOR), 500.0), Some(EDITOR), "no window is there");
        assert_eq!(app_there(Scope::Screen { front: None }, 500.0), None);
        desk.float_window(3, DOCK, area(0.0));
        assert_eq!(app_there(front(EDITOR), 75.0), Some(DOCK), "whatever floats there");
        assert_eq!(
            app_there(Scope::App(CHAT), 75.0),
            Some(CHAT),
            "the only app that matters"
        );
        desk.let_through(3);
        assert_eq!(app_there(front(EDITOR), 75.0), Some(CHAT));
        let own = std::process::id() as i32;
        desk.open_window(4, own, area(0.0));
        assert_eq!(app_there(front(own), 25.0), Some(own), "also in one of Dardo");
    }

    /// It may be "Pay 40 €", and the brain presses an empty place without a question.
    #[test]
    fn an_app_that_is_busy_has_not_said_that_nothing_is_there() {
        let picture = DISPLAY.picture_of(DISPLAY.area, 720);
        let desk = desk_with(EDITOR, page(&[]));
        for asks in [under, under_with_link] {
            assert_eq!(asks(&desk, Scope::App(EDITOR), HERE, picture), Ok(None));
        }
        let busy = some("AXApplication", 900.0).silent_on(AT_A_PLACE, Unanswered::NoReply);
        desk.describe(EDITOR, busy);
        for asks in [under, under_with_link] {
            let told = asks(&desk, Scope::App(EDITOR), HERE, picture);
            assert_eq!(told, Err(Unanswered::NoReply));
        }
    }

    fn called(subrole: &str, element: Arc<FakeElement>) -> Arc<FakeElement> {
        element.with("AXSubrole", Attribute::Text(subrole.into()))
    }

    /// Whether the app has not said what is here, with this in its window.
    fn is_silent(inside: Arc<FakeElement>) -> bool {
        let desk = desk_with(EDITOR, some("AXGroup", 700.0).around(&[inside]));
        let found = under(&desk, Scope::App(EDITOR), HERE, DISPLAY.picture_of(DISPLAY.area, 720));
        found.is_err()
    }

    /// The page is there, and nobody knows yet how large it is.
    fn page_to_come() -> Arc<FakeElement> {
        FakeElement::new(WEB_AREA).placed(Rect::at(HERE))
    }

    /// What browsers say of a "Pay 40 €" that is on the screen already, and then what they say
    /// of a page with nothing there.
    #[test]
    fn a_browser_that_has_not_told_of_its_page_has_not_said_that_nothing_is_there() {
        let area = || some(AREA, 600.0);
        assert!(is_silent(area()), "Chrome");
        assert!(is_silent(area().around(&[page_to_come()])), "Chrome and Firefox");
        assert!(is_silent(called("AXUnknown", area().around(&[]))), "Firefox");
        assert!(!is_silent(area().around(&[page(&[])])));
        assert!(!is_silent(area().around(&[])), "an empty list of any app");
    }

    /// Chrome shows the card form of another site before it tells of it.
    #[test]
    fn a_frame_that_nobody_has_told_of_is_no_empty_box() {
        let in_a_page = |inside| some(AREA, 600.0).around(&[page(&[inside])]);
        let of_chrome = || some("AXGroup", 300.0).with(OF_CHROME, Attribute::Text("7".into()));
        let frame = |inside: &[Arc<FakeElement>]| of_chrome().around(inside);
        assert!(is_silent(in_a_page(frame(&[]))));
        assert!(is_silent(in_a_page(frame(&[page_to_come()]))));
        assert!(!is_silent(in_a_page(frame(&[page(&[])]))));
        assert!(!is_silent(in_a_page(called("AXEmptyGroup", frame(&[])))), "a box");
        assert!(
            !is_silent(in_a_page(frame(&[]).taking(&["AXFocused"]))),
            "one that can have the keys"
        );
        assert!(!is_silent(frame(&[])), "no page is around it");
        let of_another = some("AXGroup", 300.0).around(&[]);
        assert!(!is_silent(in_a_page(of_another)), "no frame of Firefox");
    }

    /// It says so of a page that was empty a moment ago, for as long as that page keeps it busy.
    #[test]
    fn chrome_says_that_it_is_the_page_and_something_in_it_is_there() {
        let of_chrome = |element: Arc<FakeElement>| element.with(OF_CHROME, Attribute::Text("7".into()));
        let pay = || some("AXButton", 40.0).titled("Pay 40 €");
        let only_the_page = |inside: &[Arc<FakeElement>]| of_chrome(page(inside)).answering_for_all();
        let title = |inside| click(inside).and_then(|on| on.title);
        let boxed = some("AXGroup", 300.0).around(&[some("AXTable", 700.0), pay()]);
        assert_eq!(title(only_the_page(&[boxed])).as_deref(), Some("Pay 40 €"));
        assert!(
            is_silent(only_the_page(&[of_chrome(some("AXGroup", 300.0)).around(&[])])),
            "a frame"
        );
        let elsewhere = FakeElement::new("AXButton").placed(Rect::new(600.0, 600.0, 40.0, 40.0));
        assert_eq!(click(only_the_page(&[elsewhere])), None);
        assert_eq!(
            click(only_the_page(&[some("AXStaticText", 40.0)])),
            None,
            "it takes no click"
        );
        assert_eq!(
            click(page(&[pay()]).answering_for_all()),
            None,
            "no other browser does that"
        );
    }

    /// Until the process of that page has come. Mail says the same of some places for good.
    #[test]
    fn safari_has_not_said_that_nothing_is_where_its_first_page_comes() {
        for (bundle, is_silent) in [("com.apple.Safari", true), ("com.apple.mail", false)] {
            let desk = desk_with(EDITOR, some("AXGroup", 600.0));
            desk.open_app(EDITOR, "Ada", bundle);
            let found = under(&desk, Scope::App(EDITOR), HERE, DISPLAY.picture_of(DISPLAY.area, 720));
            assert_eq!(found.is_err(), is_silent, "{bundle}");
        }
    }

    /// It gets the names on a page ready once somebody asks for them.
    #[test]
    fn firefox_tells_of_a_button_before_it_has_its_name() {
        let button = |title| page(&[some("AXButton", 40.0).titled(title)]).titled("Ada's order");
        let nothing = || page(&[]);
        for (bundle, is_new, inside, is_silent) in [
            ("org.mozilla.firefox", true, button(""), true),
            ("org.mozilla.firefox", true, nothing(), true),
            ("org.mozilla.firefox", true, button("Pay 40 €"), false),
            ("org.mozilla.firefox", false, button(""), false),
            ("org.mozilla.firefox", false, nothing(), false),
            ("org.mozilla.firefox", true, some("AXGroup", 40.0), false),
            ("com.google.Chrome", true, button(""), false),
        ] {
            let desk = desk_with(EDITOR, inside);
            desk.open_app(EDITOR, "Ada", bundle);
            desk.get_ready(is_new);
            let found = under(&desk, Scope::App(EDITOR), HERE, DISPLAY.picture_of(DISPLAY.area, 720));
            assert_eq!(found.is_err(), is_silent, "{bundle} {is_new}: {found:?}");
        }
    }

    #[test]
    fn a_page_with_nothing_in_it_says_so_when_it_has_loaded() {
        let loaded = |share| page(&[]).with("AXLoadingProgress", Attribute::Number(share));
        assert!(is_silent(loaded(0.5)));
        assert!(!is_silent(loaded(1.0)));
        assert!(is_silent(loaded(1.0).with("AXLoaded", Attribute::Flag(false))));
    }

    #[test]
    fn what_went_with_the_page_before_has_not_said_that_nothing_is_there() {
        let desk = FakeDesk::new();
        let text: Handle = some(TEXT, 40.0);
        assert!(!is_yet_to_tell(&desk, EDITOR, &text));
        let gone: Handle = some(TEXT, 40.0).silent_on("AXRole", Unanswered::Failed);
        assert!(is_yet_to_tell(&desk, EDITOR, &gone));
    }

    #[test]
    fn a_click_in_the_control_center_is_no_answer_to_what_else_it_shows() {
        let song = FakeElement::new("AXStaticText").holding("Delete my number");
        let bluetooth = some("AXCheckBox", 40.0).titled("Bluetooth");
        let panel = some("AXWindow", 300.0).around(&[song, bluetooth]);
        let panel = panel.with("AXSubrole", Attribute::Text("AXSystemDialog".into()));
        let click_in = |bundle: &str| {
            let desk = FakeDesk::new();
            desk.open_window(1, EDITOR, DISPLAY.area);
            desk.open_app(CHAT, "Control Center", bundle);
            desk.float_window(2, CHAT, Rect::new(100.0, 100.0, 300.0, 300.0));
            desk.describe(CHAT, some("AXApplication", 900.0).around(std::slice::from_ref(&panel)));
            click_on(&desk, Scope::Screen { front: Some(EDITOR) }).unwrap()
        };
        let found = click_in("com.apple.controlcenter");
        assert_eq!((found.title.as_deref(), found.dialog), (Some("Bluetooth"), None));
        let found = click_in("org.example.chat");
        assert_eq!(
            found.dialog.as_deref(),
            Some("Delete my number"),
            "it may be a question"
        );
    }

    /// What the brain hears of a click on this in the settings: the role, the
    /// name and the value.
    fn click_in_ours(inside: &[Arc<FakeElement>]) -> (String, Option<String>, Option<String>) {
        let us = std::process::id() as i32;
        let window = some("AXWindow", 800.0).titled("Settings").around(inside);
        let desk = FakeDesk::new();
        desk.describe(us, some("AXApplication", 900.0).around(&[window]));
        let found = click_on(&desk, Scope::Screen { front: Some(us) }).unwrap();
        assert_eq!(found.app.as_deref(), Some(itself::BUNDLE));
        let name = found.title.or(found.label).or(found.placeholder);
        (found.role, name, found.value)
    }

    #[test]
    fn a_click_in_a_window_of_dardo_always_says_what_it_is_on() {
        let labelled = |role: &str, label: &str| some(role, 40.0).with("AXDescription", Attribute::Text(label.into()));
        let told = |role: &str, name: &str, value: &str| {
            let some = |text: &str| Some(text.to_string()).filter(|text| !text.is_empty());
            (role.to_string(), some(name), some(value))
        };
        let switch = labelled("AXCheckBox", "Live").with("AXValue", Attribute::Number(1.0));
        let button = labelled("AXButton", "Delete all");
        let stepper = labelled("AXIncrementor", "Seconds to cancel").with("AXValue", Attribute::Number(3.0));
        let search = labelled("AXTextField", "Search").holding("a secret");
        let entry = some("AXRow", 60.0).around(&[some("AXCell", 50.0).around(&[some("AXStaticText", 20.0)])]);
        let close = some("AXButton", 14.0).with("AXSubrole", Attribute::Text("AXCloseButton".into()));
        for (inside, expected) in [
            (vec![switch], told("AXCheckBox", "Live", "1")),
            (vec![button], told("AXButton", "Delete all", "")),
            (vec![stepper], told("AXIncrementor", "Seconds to cancel", "")),
            (vec![search], told("AXTextField", "Search", "")),
            (vec![entry], told("AXCell", "", "")),
            (vec![close], told("AXWindow", "", "")),
            (vec![some(icons::ROLE, 20.0)], told(icons::ROLE, "", "")),
            (vec![], told("AXWindow", "Settings", "")),
        ] {
            assert_eq!(click_in_ours(&inside), expected);
        }
        let us = std::process::id() as i32;
        let silent = click_on(&FakeDesk::new(), Scope::App(us)).unwrap();
        assert_eq!(
            (&*silent.role, silent.app.as_deref()),
            ("AXUnknown", Some(itself::BUNDLE))
        );
    }

    #[test]
    fn an_icon_in_the_menu_bar_has_the_name_it_was_found_by() {
        let icon = some(icons::ROLE, 30.0).holding("3 unread");
        let bar = FakeElement::new("AXMenuBar")
            .of(CHAT)
            .around(std::slice::from_ref(&icon));
        let app = some("AXApplication", 900.0).of(CHAT).around(&[icon]);
        let desk = FakeDesk::new();
        desk.open_app(CHAT, "Chat", "org.example.chat");
        desk.open_app(EDITOR, "Editor", "org.example.editor");
        desk.show_menu_bar(1, Rect::new(0.0, 100.0, 1440.0, 30.0));
        desk.describe(CHAT, app.with("AXExtrasMenuBar", Attribute::Element(bar)));
        let found = click_on(&desk, Scope::Screen { front: Some(EDITOR) }).unwrap();
        assert_eq!((found.title.as_deref(), found.value), (Some("Chat"), None));
        assert_eq!(found.app, None, "Return does nothing in an icon");
    }

    #[test]
    fn a_click_on_an_icon_presses_its_button() {
        let button = some("AXButton", 40.0).titled("Delete account");
        let found = click(button.around(&[some("AXImage", 20.0)])).unwrap();
        assert_eq!(
            (&*found.role, found.title.as_deref()),
            ("AXButton", Some("Delete account"))
        );
        assert_eq!((found.x, found.y, found.w, found.h), (50, 50, 20, 20), "in the picture");
        assert_eq!((found.ancestor, found.dialog), (None, None));
    }

    /// As high as a button.
    fn low(role: &str) -> Arc<FakeElement> {
        FakeElement::new(role).placed(Rect::new(100.0, 100.0, 200.0, 24.0))
    }

    fn reads(text: &str) -> Arc<FakeElement> {
        low("AXStaticText").holding(text)
    }

    fn helped(role: &str, help: &str) -> Arc<FakeElement> {
        low(role).with("AXHelp", Attribute::Text(help.into()))
    }

    fn cell(inside: &[Arc<FakeElement>]) -> Arc<FakeElement> {
        low("AXCell").around(inside)
    }

    /// `<div onclick>`.
    fn pressable(inside: &[Arc<FakeElement>]) -> Arc<FakeElement> {
        low("AXGroup").around(inside).doing(&["AXPress"])
    }

    /// The button that the brain hears of.
    fn button(inside: Arc<FakeElement>) -> Option<String> {
        let found = click(page(&[inside]))?;
        assert_eq!(found.role, "AXButton");
        let names = [found.placeholder, found.title.clone()].into_iter().flatten();
        let known: Vec<_> = names.filter(|name| does(name) != Does::Nothing).collect();
        assert!(!known.is_empty(), "the brain knows no word of {:?}", found.title);
        found.title
    }

    #[test]
    fn a_box_that_goes_by_the_name_of_a_button_is_told_as_one() {
        for name in [
            "Delete",
            "Send",
            "Pay 40 €",
            "Eliminar",
            "Enviar",
            "Pagar 40 €",
            "Löschen",
            "送信",
        ] {
            let ways = [
                helped("AXGroup", name),
                helped("AXGroup", name).around(&[low("AXImage")]),
                helped("AXImage", name),
                low("AXImage").titled(name),
                reads(name),
                low("AXGroup").around(&[reads(name)]),
                pressable(&[reads(name)]),
                pressable(&[low("AXImage"), reads(name)]),
                pressable(&[reads("\u{e900}"), reads(name), reads("3")]),
                helped("AXImage", name).titled("Trash"),
                low("AXRow").around(&[cell(&[reads("Report 12")]), cell(&[reads(name)])]),
                // One for all of a list listens to each row of it.
                some("AXList", 300.0)
                    .around(&[low("AXGroup").around(&[reads(name)])])
                    .doing(&["AXPress"]),
            ];
            for (nth, inside) in ways.into_iter().enumerate() {
                assert_eq!(button(inside).as_deref(), Some(name), "{nth}");
            }
        }
        // Its app says that this icon can be pressed, and only the help what that does.
        for help in [
            "Delete conversation",
            "Elimina conversazione",
            "Nachricht löschen",
            "Usuń wiadomość",
        ] {
            let icon = |side| some("AXGroup", side).around(&[some("AXImage", side)]);
            let bin = |side| icon(side).with("AXHelp", Attribute::Text(help.into()));
            let told = [bin(20.0), bin(20.0).doing(&["AXPress"]), bin(300.0).doing(&["AXPress"])].map(button);
            assert_eq!(told, [None, Some(help.to_string()), None]);
        }
    }

    /// The picture "Send" in a box "Delete": the brain hears of both.
    #[test]
    fn a_picture_in_a_box_of_another_name_says_both() {
        let around = low("AXGroup").titled("Delete").around(&[helped("AXImage", "Send")]);
        let found = click(page(&[around])).unwrap();
        assert_eq!(
            [found.title.as_deref(), found.label.as_deref()],
            [Some("Send"), Some("Delete")]
        );
    }

    /// Nothing that its app calls it gets lost by that.
    #[test]
    fn a_box_keeps_the_label_that_it_has() {
        let label = Attribute::Text("Report 12".into());
        let around = low("AXGroup").titled("Delete").with("AXDescription", label);
        let found = click(page(&[around.around(&[helped("AXImage", "Send")])])).unwrap();
        let names = [found.title, found.label, found.help].map(Option::unwrap_or_default);
        assert_eq!(names, ["Send", "Report 12", "Delete"]);
    }

    /// Chrome calls the cell of a table what is written in it. It asks, as it always did.
    #[test]
    fn a_cell_with_the_name_of_a_button_asks() {
        let title = low("AXGroup").titled("Delete").around(&[reads("Delete")]);
        let row = pressable(&[reads("Ana"), reads("The plan for the noon"), title]);
        assert_eq!(button(row).as_deref(), Some("Delete"));
    }

    /// The brain asks more about a thing that nobody knows than about a calm name.
    #[test]
    fn a_box_with_any_other_name_stays_a_thing_that_nobody_knows() {
        for name in [
            "OK",
            "Yes",
            "Done",
            "Confirm",
            "Order 1234",
            "Proceed",
            "Go to payment",
            "Ana",
        ] {
            for inside in [
                helped("AXGroup", name).doing(&["AXPress"]),
                some("AXImage", 20.0).titled(name).doing(&["AXPress"]),
                pressable(&[reads(name)]),
                reads(name),
            ] {
                assert_eq!(click(page(&[inside])), None, "{name}");
            }
        }
    }

    #[test]
    fn a_text_that_has_the_word_in_it_is_no_button() {
        let long = "Ana says that you can pay her when you are back from the mountains";
        for nobody in [
            reads("Delete the old files before noon."),
            low("AXGroup").around(&[reads("the old files."), reads("Delete")]),
            reads("Delete me.txt"),
            pressable(&[reads("Delete me.txt")]),
            pressable(&[reads("Pay the rent")]),
            low("AXHeading").titled("Delete").around(&[reads("Delete")]),
            // The row of a mail.
            pressable(&[reads("Ana"), reads("The plan for the noon"), reads("Delete")]),
            low("AXRow").around(&[cell(&[reads("Here is what you asked for"), reads("Send")])]),
            low("AXRow").around(&[cell(&[reads("Delete")])]),
            pressable(&[reads("Ana")]).with("AXHelp", Attribute::Text("Delete the old files".into())),
            helped("AXImage", long).doing(&["AXPress"]),
            helped("AXGroup", "Sent yesterday"),
            // All of a page listens, and nobody knows what for.
            some("AXGroup", 600.0).around(&[low("AXImage")]).doing(&["AXPress"]),
        ] {
            assert_eq!(click(page(&[nobody])), None);
        }
    }

    #[test]
    fn an_app_that_is_slow_to_answer_is_not_asked_for_every_text() {
        let slow = |_| reads("Ana").meanwhile(|| sleep(Duration::from_millis(200)));
        let texts: Vec<_> = (0..20).map(slow).collect();
        let found = told(page(&[pressable(&texts)]));
        assert_eq!(found, Err(Unanswered::NoReply), "the next one may be \"Pay 40 €\"");
        let asked: usize = texts.iter().map(|text| text.reads()).sum();
        assert!(asked < 20, "{asked}");
    }

    #[test]
    fn a_bin_on_a_link_is_told_beside_it() {
        let told = |inside: Arc<FakeElement>, own: &str| {
            let found = click(low("AXLink").titled(own).around(&[inside])).unwrap();
            (found.title.unwrap(), found.placeholder)
        };
        let bin = || helped("AXImage", "Delete");
        assert_eq!(told(bin(), "Report 12"), ("Report 12".into(), Some("Delete".into())));
        assert_eq!(told(bin(), "Delete"), ("Delete".into(), None));
        for nothing in [reads("Report 12"), helped("AXImage", "Paper"), low("AXImage")] {
            assert_eq!(told(nothing, "Report 12").1, None);
        }
    }

    /// Its app does not say that it is a button, or how it is called.
    #[test]
    fn what_goes_by_what_is_on_it_says_so() {
        let told = |inside: Arc<FakeElement>| {
            let found = click(page(&[inside])).unwrap();
            (
                found.boxed,
                found.placeholder.or(found.title).or(found.label),
                found.ancestor,
            )
        };
        let is_boxed = Some(true);
        let bin = || helped("AXImage", "Delete");
        assert_eq!(
            told(pressable(&[reads("Delete")])),
            (is_boxed, Some("Delete".into()), None)
        );
        assert_eq!(told(bin()), (is_boxed, Some("Delete".into()), None));
        let button = |on: Arc<FakeElement>| low("AXButton").around(&[on]);
        for on in [bin(), reads("Delete")] {
            assert_eq!(told(button(on)), (is_boxed, Some("Delete".into()), None));
        }
        let title = Attribute::Element(reads("Delete"));
        let switch = low("AXCheckBox").with("AXTitleUIElement", title);
        assert_eq!(told(switch), (is_boxed, Some("Delete".into()), None));
        // What is around it is a reason to ask as before.
        let orders = low("AXGroup").titled("Order and pay").around(&[button(bin())]);
        let around = Some("Order and pay".into());
        assert_eq!(told(orders), (is_boxed, Some("Delete".into()), around));
        for on in [bin(), reads("Delete")] {
            assert_eq!(told(button(on.clone()).titled("Delete")).0, None);
            assert_eq!(told(low("AXLink").titled("Report 12").around(&[on])).0, None);
        }
    }

    #[test]
    fn a_button_that_is_greyed_out_says_so() {
        let button = || some("AXButton", 20.0).titled("Download");
        let off = button().with("AXEnabled", Attribute::Flag(false));
        let enabled = [button(), off].map(|button| click(button).unwrap().enabled);
        assert_eq!(enabled, [None, Some(false)]);
    }

    #[test]
    fn a_button_without_a_name_goes_by_the_group_it_is_in() {
        let inner = |button| some("AXGroup", 100.0).around(&[button]);
        let named = some("AXGroup", 200.0).titled("Delete the project");
        let found = click(named.around(&[inner(some("AXButton", 20.0))]));
        assert_eq!(found.unwrap().ancestor.as_deref(), Some("Delete the project"));
        assert_eq!(click(inner(some("AXButton", 20.0))), None, "the window says nothing");
    }

    /// What people read on it. What stands beside it can be about something else, and a picture says how it looks: in many
    /// a chat a paper airplane sends, and then nobody would be asked.
    #[test]
    fn a_button_without_a_name_goes_by_what_is_written_on_it() {
        let text = |says: &str| FakeElement::new("AXStaticText").holding(says);
        let image = |shows: &str| {
            let shows = Attribute::Text(shows.into());
            some("AXImage", 20.0).with("AXDescription", shows)
        };
        let button = |on: &[Arc<FakeElement>]| some("AXButton", 40.0).around(on);
        let label = |on: &[Arc<FakeElement>]| click(button(on)).and_then(|found| found.label);
        assert_eq!(label(&[text("Attach a file")]).as_deref(), Some("Attach a file"));
        let row = some("AXGroup", 30.0).around(&[text("Ada"), text("See you at 8")]);
        assert_eq!(label(&[image("Ada"), row]).as_deref(), Some("Ada See you at 8"));
        // How many are new, an arrow, and what another button in it does.
        let other = FakeElement::new("AXButton").around(&[text("Mute")]);
        for on in [text("3"), text("→"), image("Paper airplane"), other] {
            assert_eq!(label(&[on]), None);
        }
        // The picture has a word that the text has not, and that may be what it does.
        for shows in ["Delete", "Paper airplane"] {
            assert_eq!(label(&[image(shows), text("Ada")]), None);
        }
        let beside = some("AXGroup", 100.0).around(&[text("Notes"), button(&[])]);
        assert_eq!(click(beside), None);
        // A name around it is about the button, too, and it goes by that as before.
        let named = some("AXGroup", 100.0).titled("Delete the project");
        let found = click(named.around(&[button(&[text("Go on")])])).unwrap();
        assert_eq!(
            (found.label, found.ancestor.as_deref()),
            (None, Some("Delete the project"))
        );
    }

    /// Else "Delete" passes for a button that only shows a name, and nobody is asked.
    #[test]
    fn a_button_that_is_read_in_part_goes_by_nothing() {
        let text = |says: &str| FakeElement::new("AXStaticText").holding(says);
        let label = |on: &[Arc<FakeElement>]| click(some("AXButton", 40.0).around(on)).and_then(|found| found.label);
        let photos: Vec<_> = (0..=PARTS).map(|nth| text(&format!("Photo {nth}"))).collect();
        assert!(label(&photos[1..]).is_some());
        assert_eq!(label(&photos), None);
        let gone = text("Delete");
        gone.forget();
        assert_eq!(label(&[text("Old drafts"), gone]), None);
        let long = "All that is older than a month ".repeat(5) + "goes: delete";
        assert_eq!(label(&[text(&long)]), Some(long));
    }

    /// System Settings says of many a switch only which text beside it is its name.
    #[test]
    fn a_switch_without_a_name_goes_by_the_text_that_is_its_title() {
        let text = |says: &str| FakeElement::new("AXStaticText").holding(says);
        let switch =
            |title: Arc<FakeElement>| some("AXCheckBox", 40.0).with("AXTitleUIElement", Attribute::Element(title));
        let label = |switch| click(switch).and_then(|found| found.label);
        let says = label(switch(text("Keyboard navigation")));
        assert_eq!(says.as_deref(), Some("Keyboard navigation"));
        let group = FakeElement::new("AXGroup").around(&[text("Night"), text("mode")]);
        assert_eq!(label(switch(group)).as_deref(), Some("Night mode"));
        // It counts for more than what is on it, and a name of its own for more than both.
        let found = switch(text("Night mode")).around(&[text("Off")]);
        assert_eq!(label(found.clone()).as_deref(), Some("Night mode"));
        let found = click(found.titled("Night")).unwrap();
        assert_eq!((found.title.as_deref(), found.label), (Some("Night"), None));
        // Without a word there it goes by its own.
        let found = switch(FakeElement::new("AXImage")).around(&[text("Night mode")]);
        assert_eq!(label(found).as_deref(), Some("Night mode"));
    }

    #[test]
    fn the_dialog_around_it_says_what_an_ok_is_for() {
        let question = FakeElement::new("AXStaticText").with("AXValue", Attribute::Text("Delete it?".into()));
        let ok = some("AXButton", 20.0).titled("OK");
        let found = click(some("AXSheet", 300.0).around(&[question, ok]));
        assert_eq!(found.unwrap().dialog.as_deref(), Some("Delete it?"));
    }

    /// One question without an answer, and that "OK" is only an "OK".
    #[test]
    fn half_of_an_answer_is_none() {
        let sheet = some("AXSheet", 300.0).around(&[some("AXButton", 20.0).titled("OK")]);
        let busy = sheet.silent_on("AXRole", Unanswered::NoReply);
        let desk = desk_with(EDITOR, busy.meanwhile(|| sleep(Duration::from_millis(30))));
        desk.wait_for(Duration::from_millis(30));
        let found = under(&desk, Scope::App(EDITOR), HERE, DISPLAY.picture_of(DISPLAY.area, 720));
        assert_eq!(found, Err(Unanswered::NoReply));
    }

    #[test]
    fn what_is_written_there_is_nobodys_business() {
        let field = |role| {
            some(role, 20.0)
                .titled("Note")
                .with("AXValue", Attribute::Text("Dear Ana".into()))
        };
        for role in ["AXTextArea", "AXSecureTextField"] {
            let found = click(field(role)).unwrap();
            assert_eq!((&*found.role, found.title.as_deref()), (role, Some("Note")));
            assert_eq!(found.value, None);
            let found = click(field(role).titled("")).unwrap();
            assert_eq!((&*found.role, found.title), (role, None), "it takes text all the same");
        }
        assert_eq!(
            click(field("AXStaticText")),
            None,
            "nobody knows what a click on it does"
        );
    }

    #[test]
    fn of_a_field_for_a_card_it_says_whether_something_is_there() {
        let field = |holds: &str| some("AXTextField", 20.0).titled("Card number").holding(holds);
        let told = |holds: &str| {
            let found = click(field(holds)).unwrap();
            assert_eq!((found.title.as_deref(), found.value), (Some("Card number"), None));
            found.hidden
        };
        assert_eq!(told("4242 4242 4242 4242"), Some(Hidden::Filled));
        assert_eq!(told(""), Some(Hidden::Empty));
    }

    #[test]
    fn a_link_says_where_it_leads_and_which_page_it_is_on() {
        let told = |page: Option<&str>| (Some(TRAINS.to_string()), page.map(str::to_string));
        assert_eq!(leads(page(&[link()])), told(Some(START)));
        let picture = some("AXGroup", 30.0).around(&[some("AXImage", 20.0)]);
        let text = some("AXStaticText", 20.0).holding("Trains");
        for inside in [picture, text] {
            let link = link().around(&[inside]);
            assert_eq!(leads(page(&[link])), told(Some(START)), "it presses the link");
        }
        let frame = at_address(some(WEB_AREA, 300.0), "https://example.org/frame").around(&[link()]);
        let around_it = page(&[some("AXGroup", 400.0).around(&[frame])]);
        assert_eq!(leads(around_it), told(Some("https://example.org/frame")));
        // Nobody says which page it is on.
        let nameless = some(WEB_AREA, 300.0).around(&[link()]);
        assert_eq!(leads(page(&[nameless])), told(None), "and not that of another page");
        assert_eq!(leads(link()), told(None), "in a note there is no page");
    }

    #[test]
    fn what_has_no_address_or_is_no_link_leads_nowhere() {
        let button = some("AXButton", 20.0).titled("Save");
        for inside in [
            link().around(&[button]),
            some("AXLink", 40.0).titled("Trains"),
            at_address(some("AXLink", 40.0).titled("Trains"), ""),
        ] {
            assert_eq!(leads(page(&[inside])), (None, None));
        }
    }

    #[test]
    fn a_page_is_looked_for_only_so_far_out() {
        let page_of = |steps: usize| {
            let deep = (1..steps).fold(link(), |inner, _| some("AXGroup", 100.0).around(&[inner]));
            let (link, page) = leads(page(&[deep]));
            assert_eq!(link.as_deref(), Some(TRAINS));
            page
        };
        assert_eq!(page_of(PAGE).as_deref(), Some(START));
        assert_eq!([page_of(PAGE + 1), page_of(70)], [None, None]);
    }

    #[test]
    fn nobody_is_asked_for_an_address_unless_the_brain_wants_to_know() {
        type Asks = fn(&FakeDesk, Scope) -> Option<AxElement>;
        let all: [(&str, Asks); 3] = [("AXLink", click_on), ("AXButton", click_on), ("AXButton", follow_on)];
        for (role, asks) in all {
            let control = at_address(some(role, 40.0).titled("Trains"), TRAINS);
            let page = page(std::slice::from_ref(&control));
            let found = asks(&desk_with(EDITOR, page.clone()), Scope::App(EDITOR)).unwrap();
            assert_eq!((&*found.role, found.link, found.page), (role, None, None));
            assert!(!control.was_asked("AXURL") && !page.was_asked("AXURL"), "{role}");
            // As often as before anybody asked where a link leads.
            assert_eq!([control.reads(), page.reads()], [6, 4], "{role}");
        }
    }

    #[test]
    fn what_is_closed_and_what_is_ours_says_nothing_of_a_link() {
        let us = std::process::id() as i32;
        for (app, bundle) in [(CHAT, "com.bitwarden.desktop"), (us, itself::BUNDLE)] {
            let link = link();
            let desk = desk_with(app, page(std::slice::from_ref(&link)));
            desk.open_app(app, "Chat", bundle);
            let found = follow_on(&desk, Scope::App(app));
            assert!(found.is_some() && found == click_on(&desk, Scope::App(app)), "{bundle}");
            assert!(!link.was_asked("AXURL"), "{bundle}");
        }
        let link = link();
        let passwords = at_address(some(WEB_AREA, 600.0), "chrome://password-manager/passwords");
        assert_eq!(leads(passwords.around(std::slice::from_ref(&link))), (None, None));
        assert!(!link.was_asked("AXURL"));
    }
}

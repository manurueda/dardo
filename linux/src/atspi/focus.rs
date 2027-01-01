//! What has the keys.

use std::slice;

use dardo_console::backend::NoAnswer;
use dardo_console::plan::Mapping;
use dardo_console::privacy::{AxNode, ProcessProbe, TargetBinding};

use super::around::{Said, outwards, tell};
use super::roles::{has_state, is_document, is_list, state};
use super::under::{is_a_control, is_before_its_page, is_getting_ready, window_of};
use super::{ObjRef, Shown, Source, role_of, target_apps};

/// What has the keys with all that it is in, and whose it is.
type Held = (Vec<Said>, TargetBinding);

/// The element that has the keys, without what is written in it, and a password
/// as one. `front`: the window that gets them, where the desktop says it. Else
/// its app has to, and nobody knows where on the screen it is. `looks`: in that
/// window it is also looked for, and a Chrome that sleeps is woken. `None`:
/// nobody can say what has them. An error: its app has not said it yet.
pub fn focus(
    src: &mut dyn Source,
    probe: &dyn ProcessProbe,
    front: Option<&Shown>,
    looks: bool,
    picture: &Mapping,
) -> Result<Option<AxNode>, NoAnswer> {
    let held = match (told(src, probe, front), front) {
        (None, Some(front)) if looks => looked_for(src, probe, front)?,
        (told, _) => told,
    };
    let Some((chain, owner)) = held else {
        return Ok(None);
    };
    let (keys, info) = &chain[0];
    // Of its program any element will do.
    let app = slice::from_ref(keys);
    let is_waking = chain.len() > 1 && src.is_waking(keys);
    let is_early = match chain.len() {
        1 => looks && is_yet_to_say(src, keys),
        _ => !is_a_control(info) && is_before_its_page(src, app, &chain, is_waking),
    };
    if is_early {
        return Err(NoAnswer);
    }
    let area = front.and_then(|front| front.place_of(info));
    let mut node = tell(src, probe, &chain, owner, area, picture).ok_or(NoAnswer)?;
    // All of it is asked, or it is never got ready. A password is covered at once.
    let is_early = match is_a_control(info) {
        true => !node.secure && info.name.is_empty() && is_about_to_get_a_name(src, &chain),
        false => is_getting_ready(src, app, &chain),
    };
    if is_early {
        return Err(NoAnswer);
    }
    node.role = match role_of(info) {
        // Somebody writes in it, and it is no field: a text, a box of a page.
        "group" | "image" | "text" | "window" if has_state(&info.states, state::EDITABLE) => "document",
        // It does not say what in it has them.
        "group" if !is_list(info.role) => "pane",
        role => role,
    }
    .into();
    // Else the brain looks after every text whether it has taken that.
    node.takes_text = (node.role == "document").then_some(true);
    Ok(Some(node))
}

/// The last one that told that it got them, if it has them still and is in front.
fn told(src: &mut dyn Source, probe: &dyn ProcessProbe, front: Option<&Shown>) -> Option<Held> {
    let keys = src.last_focused()?;
    // It can have lost them, and nobody else says that it got them.
    if !has_state(&src.info(&keys).ok()?.states, state::FOCUSED) {
        return None;
    }
    let chain = outwards(src, &keys).ok()??;
    let (window, said) = chain.last()?;
    // In no window: Chrome keeps the page that was there before, and the link on
    // it says that it has them still. A Return went to the "Pay 40 €" of the next.
    if is_document(said.role) {
        return None;
    }
    let pid = src.pid(&window.bus)?;
    let owner = TargetBinding {
        pid,
        start_time: probe.start_time(pid)?,
    };
    let is_in_front = match front {
        Some(front) => front.owner == owner,
        None => has_state(&said.states, state::ACTIVE),
    };
    is_in_front.then_some((chain, owner))
}

/// Nobody hears of what got them before it listened, and a Chrome that sleeps
/// tells of nothing: a "Pay 40 €" that had them was pressed without a question.
fn looked_for(src: &mut dyn Source, probe: &dyn ProcessProbe, front: &Shown) -> Result<Option<Held>, NoAnswer> {
    let apps = target_apps(src, front.owner, probe).unwrap_or_default();
    let Some((window, _)) = window_of(src, &apps, front) else {
        return Ok(None);
    };
    match src.with_the_keys(&window) {
        Some(keys) => Ok(outwards(src, &keys)?.map(|chain| (chain, front.owner))),
        None if is_yet_to_say(src, &window) => Err(NoAnswer),
        None => Ok(None),
    }
}

/// Nothing in this window has the keys, its app says, and may say more soon.
fn is_yet_to_say(src: &mut dyn Source, window: &ObjRef) -> bool {
    match &*src.toolkit(window) {
        "Chromium" if src.is_empty(window) => src.wake(window),
        "Chromium" => src.is_waking(window),
        // Nor does it while it goes from one page to the next.
        "Gecko" => src.lacks_it_since_now(window),
        _ => false,
    }
}

/// On each page that Firefox opens a "Pay 40 €" is a button without a name for a moment.
fn is_about_to_get_a_name(src: &mut dyn Source, chain: &[Said]) -> bool {
    let is_on_a_page = chain.iter().any(|(_, info)| is_document(info.role));
    let keys = &chain[0].0;
    is_on_a_page && src.toolkit(keys) == "Gecko" && src.lacks_it_since_now(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atspi::roles::{ROLE_PANEL, ROLE_PASSWORD_TEXT};
    use crate::atspi::testing::{APP, FakeBus, alive, obj};

    const WINDOW: Shown = Shown {
        owner: APP,
        inside: [100, 100, 400, 300],
        whole: [100, 100, 400, 300],
    };
    const PICTURE: Mapping = Mapping {
        region: [0.0, 0.0, 800.0, 600.0],
        frame: [400, 300],
    };

    /// An app where that one got the keys.
    fn on(path: &str) -> FakeBus {
        let mut bus = FakeBus::fixture();
        bus.set(path, state::FOCUSED);
        bus.keys = Some(obj(":1.5", path));
        bus
    }

    fn keys(bus: &mut FakeBus, front: Option<&Shown>) -> Option<AxNode> {
        let found = focus(bus, &alive(), front, false, &PICTURE).unwrap();
        assert!(bus.text_reads.is_empty(), "what is written there is nobody's business");
        found
    }

    /// The name of it, where it is also looked for.
    fn looks(bus: &mut FakeBus, front: &Shown) -> Result<Option<String>, NoAnswer> {
        let found = focus(bus, &alive(), Some(front), true, &PICTURE)?;
        Ok(found.map(|node| node.title.unwrap_or(node.role)))
    }

    fn field(name: &str, rect: [i64; 4]) -> AxNode {
        AxNode {
            role: "field".into(),
            title: Some(name.into()),
            enabled: true,
            owner: Some(APP),
            rect,
            ..AxNode::default()
        }
    }

    #[test]
    fn the_field_that_has_the_keys_is_told_and_a_password_as_one() {
        let name = field("Name", [55, 55, 100, 12]);
        assert_eq!(keys(&mut on("/name"), Some(&WINDOW)), Some(name));
        let password = AxNode {
            secure: true,
            ..field("Password", [55, 70, 100, 12])
        };
        assert_eq!(keys(&mut on("/pw"), Some(&WINDOW)), Some(password));
    }

    #[test]
    fn nobody_can_say_it_once_the_keys_are_elsewhere() {
        assert_eq!(
            keys(&mut FakeBus::fixture(), Some(&WINDOW)),
            None,
            "nothing got them yet"
        );
        let mut lost = FakeBus::fixture();
        lost.keys = Some(obj(":1.5", "/name"));
        assert_eq!(keys(&mut lost, Some(&WINDOW)), None);
        let other = Shown {
            owner: TargetBinding { pid: 20, start_time: 9 },
            ..WINDOW
        };
        assert_eq!(keys(&mut on("/name"), Some(&other)), None, "another app is in front");
    }

    /// A "Pay 40 €" that had the keys before Dardo began was pressed by a
    /// Return, and nobody was asked.
    #[test]
    fn what_had_the_keys_before_anybody_listened_is_looked_for() {
        let mut bus = FakeBus::fixture();
        bus.set("/go", state::FOCUSED);
        assert_eq!(keys(&mut bus, Some(&WINDOW)), None, "no app is asked for each picture");
        assert_eq!(looks(&mut bus, &WINDOW), Ok(Some("Go".into())));
        // One that told it has lost them since.
        bus.keys = Some(obj(":1.5", "/name"));
        assert_eq!(looks(&mut bus, &WINDOW), Ok(Some("Go".into())));
        let other = Shown {
            inside: [500, 100, 200, 300],
            ..WINDOW
        };
        assert_eq!(looks(&mut bus, &other), Ok(None), "another window is in front");
        assert_eq!(looks(&mut FakeBus::fixture(), &WINDOW), Ok(None), "nothing has them");
    }

    #[test]
    fn a_chrome_that_sleeps_is_woken_for_the_keys() {
        let window = obj(":1.5", "/w");
        let mut bus = FakeBus::fixture();
        bus.toolkit = "Chromium";
        bus.nodes.get_mut(&window).unwrap().1.clear();
        assert_eq!(looks(&mut bus, &WINDOW), Err(NoAnswer));
        assert_eq!(bus.woken, [window]);
        // Some never wake, and can be used as before.
        bus.sleeps_on = true;
        assert_eq!(looks(&mut bus, &WINDOW), Ok(None));
        // It tells of the window around the page first, then of the page and last of where that is.
        bus.put("/view", ROLE_PANEL, "", [100, 100, 400, 300], &[]);
        bus.show("/view");
        for (is_waking, what) in [(true, Err(NoAnswer)), (false, Ok(None))] {
            bus.is_waking = is_waking;
            assert_eq!(looks(&mut bus, &WINDOW), what, "{is_waking}");
        }
        for (area, what) in [
            ([0; 4], Err(NoAnswer)),
            ([100, 100, 400, 300], Ok(Some("Tickets".into()))),
        ] {
            bus.put("/page", 95, "Tickets", area, &[]);
            bus.set("/page", state::FOCUSED);
            bus.show("/page");
            assert_eq!(looks(&mut bus, &WINDOW), what, "{area:?}");
        }
    }

    /// Chrome keeps the page that was there before.
    #[test]
    fn a_page_that_is_in_no_window_has_the_keys_no_more() {
        let mut bus = FakeBus::fixture();
        bus.toolkit = "Chromium";
        bus.put("/link", 88, "Open the shop", [110, 250, 200, 24], &[]);
        bus.put("/before", 95, "Start", [100, 100, 400, 300], &["/link"]);
        bus.set("/link", state::FOCUSED);
        bus.keys = Some(obj(":1.5", "/link"));
        bus.show("/before");
        assert_eq!(looks(&mut bus, &WINDOW), Ok(Some("Open the shop".into())));
        bus.nodes.get_mut(&obj(":1.5", "/w")).unwrap().1.remove(0);
        bus.put("/pay", 43, "Pay 40 €", [110, 250, 200, 24], &[]);
        bus.put("/page", 95, "Tickets", [100, 100, 400, 300], &["/pay"]);
        bus.show("/page");
        assert_eq!(looks(&mut bus, &WINDOW), Ok(None));
        bus.set("/pay", state::FOCUSED);
        assert_eq!(looks(&mut bus, &WINDOW), Ok(Some("Pay 40 €".into())));
    }

    /// Firefox gets the names on a page ready only once it is asked for them.
    #[test]
    fn a_button_that_firefox_has_no_name_for_yet_is_not_told() {
        const BUTTON: u32 = 43;
        const FIELD: u32 = 79;
        for (role, name, is_early, what) in [
            (BUTTON, "", true, Err(NoAnswer)),
            (BUTTON, "Pay 40 €", true, Ok(Some("Pay 40 €".into()))),
            // Some have none for good.
            (BUTTON, "", false, Ok(Some("button".into()))),
            (FIELD, "", true, Err(NoAnswer)),
            (ROLE_PASSWORD_TEXT, "", true, Ok(Some("field".into()))),
            // It says so of the page until it has told what is on it.
            (95, "Tickets", true, Err(NoAnswer)),
            (95, "Tickets", false, Ok(Some("Tickets".into()))),
        ] {
            let mut bus = FakeBus::fixture();
            (bus.toolkit, bus.is_new, bus.lacks_it_since_now) = ("Gecko", is_early, is_early);
            bus.put("/it", role, name, [110, 250, 200, 24], &[]);
            bus.set("/it", state::FOCUSED);
            bus.put("/around", 95, "", [100, 100, 400, 300], &["/it"]);
            bus.show("/around");
            assert_eq!(looks(&mut bus, &WINDOW), what, "{name:?}, {is_early}");
        }
        for (is_early, what) in [(true, Err(NoAnswer)), (false, Ok(None))] {
            let mut bus = FakeBus::fixture();
            (bus.toolkit, bus.lacks_it_since_now) = ("Gecko", is_early);
            assert_eq!(looks(&mut bus, &WINDOW), what, "{is_early}");
        }
    }

    #[test]
    fn on_wayland_the_app_itself_says_that_it_is_in_front() {
        assert_eq!(keys(&mut on("/name"), None), None);
        let mut bus = on("/name");
        bus.set("/w", state::ACTIVE);
        assert_eq!(keys(&mut bus, None), Some(field("Name", [0; 4])), "nobody knows where");
    }

    /// The brain asks what Return and Delete do there by what it is.
    #[test]
    fn what_has_the_keys_and_is_no_control_says_what_it_takes() {
        const LIST: u32 = 31;
        const SECTION: u32 = 85;
        for (role, is_editable, told) in [
            (SECTION, true, "document"),
            (SECTION, false, "pane"),
            (ROLE_PANEL, false, "pane"),
            (LIST, false, "group"),
        ] {
            let mut bus = FakeBus::fixture();
            bus.put("/it", role, "Message", [110, 250, 200, 24], &[]);
            bus.show("/it");
            bus.set("/it", state::FOCUSED);
            if is_editable {
                bus.set("/it", state::EDITABLE);
            }
            bus.keys = Some(obj(":1.5", "/it"));
            let it = keys(&mut bus, Some(&WINDOW)).unwrap();
            let takes_text = is_editable.then_some(true);
            assert_eq!((&*it.role, it.takes_text), (told, takes_text), "{role}");
        }
    }
}

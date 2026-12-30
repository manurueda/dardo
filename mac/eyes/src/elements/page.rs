//! The page of the field that has the keys, and what stands around that field: for a rule of the brain that has to know
//! whether anybody else reads what is sent there. No model and no log gets any of it.

use dardo_lines::closed::is_closed_page;
use dardo_protocol::brain::{AxElement, AxPage};
use dardo_system::{Answer, Attribute, Facts, Handle, Mapping, Unanswered};

use super::context::{NAME, cut};
use super::walk::{place, reported_role};
use crate::secrets::WEB_AREA;

/// How far out from the field its window is looked for.
const FAR: usize = 60;
/// How many things in a group are read. The box of a chat holds few, and all that was said there many.
const MOST: usize = 60;
/// A longer text is not told, in characters.
const LONGEST: usize = 4_000;

/// `None`: nobody writes a text there, it is on no page, or on one that Dardo does not look into. Or its app did not
/// answer to one of the questions, and nobody knows what it would have said.
pub fn page_around(field: &Handle, picture: Option<Mapping>) -> Option<AxPage> {
    let out: Vec<(Handle, Facts)> = field.clone().outwards().take(FAR).collect();
    let (_, facts) = out.first().filter(|(_, facts)| facts.role == "AXTextArea")?;
    // Short of its window nobody knows whether the page of somebody else holds this one.
    if !out.iter().any(|(_, facts)| facts.role == "AXWindow") {
        return None;
    }
    let is_page = |(_, facts): &&(Handle, Facts)| facts.role == WEB_AREA;
    let address = |(page, _): &(Handle, Facts)| page.text("AXURL").unwrap_or_default();
    let pages: Vec<String> = out.iter().filter(is_page).map(address).collect();
    if pages.iter().any(|address| is_closed_page(address)) {
        return None;
    }
    let to_the_page = out.iter().position(|around| is_page(&around))?;
    let written = text(field, "AXValue").ok()?.unwrap_or_default();
    let steps = out[..=to_the_page].windows(2);
    let around: Result<Vec<_>, Unanswered> = steps.map(|step| beside(&step[0].0, &step[1].0, picture)).collect();
    Some(AxPage {
        address: pages.last().filter(|address| !address.is_empty())?.clone(),
        framed: (pages.len() > 1).then_some(true),
        field: told(field, facts, picture).ok()?,
        written: Some(written).filter(|written| written.chars().count() <= LONGEST),
        around: around.ok()?,
    })
}

/// What an app says of this. A silence is an error: something may be there all the same.
fn ask(element: &Handle, name: &str) -> Answer<Attribute> {
    let answer = element.ask(&[name]).pop();
    answer.unwrap_or(Err(Unanswered::Failed))
}

fn text(element: &Handle, name: &str) -> Answer<String> {
    Ok(ask(element, name)?.and_then(Attribute::text))
}

fn children(element: &Handle) -> Result<Vec<Handle>, Unanswered> {
    let children = ask(element, "AXChildren")?;
    Ok(children.and_then(Attribute::elements).unwrap_or_default())
}

/// All in this `group` that is not in `inner`. `Ok(None)`: it is more than anybody reads.
fn beside(inner: &Handle, group: &Handle, picture: Option<Mapping>) -> Answer<Vec<AxElement>> {
    let mut left = children(group)?;
    left.retain(|child| !child.is(&**inner));
    left.reverse();
    let mut found = vec![];
    for _ in 0..MOST {
        let Some(element) = left.pop() else {
            return Ok(Some(found));
        };
        let facts = element.facts().ok_or(Unanswered::Failed)?;
        let names = [&facts.title, &facts.label, &facts.placeholder, &facts.help];
        let has_a_name = names.iter().any(|name| !name.is_empty());
        // The words in a button are its name.
        if !facts.is_control() && !facts.is_field() {
            left.extend(children(&element)?.into_iter().rev());
        }
        let is_nothing = !has_a_name
            && match &*facts.role {
                "AXGroup" => true,
                // Some pages have one that nobody sees, for what is pasted.
                "AXTextArea" => text(&element, "AXValue")?.unwrap_or_default().trim().is_empty(),
                _ => false,
            };
        if !is_nothing {
            found.push(told(&element, &facts, picture)?);
        }
    }
    Ok(left.is_empty().then_some(found))
}

fn told(element: &Handle, facts: &Facts, picture: Option<Mapping>) -> Result<AxElement, Unanswered> {
    let shown = facts.area.zip(picture).and_then(|(area, picture)| place(area, picture));
    let [x, y, w, h] = shown.unwrap_or_default();
    let some = |text: &str| (!text.is_empty()).then(|| cut(text, NAME).to_string());
    let of = |role: &str, what: &str| match facts.role == role {
        true => text(element, what),
        false => Ok(None),
    };
    Ok(AxElement {
        role: reported_role(facts).to_string(),
        title: some(&facts.title),
        label: some(&facts.label),
        placeholder: some(&facts.placeholder),
        help: some(&facts.help),
        id: some(&facts.id).or_else(|| some(&facts.inside)),
        value: of("AXStaticText", "AXValue")?.as_deref().and_then(some),
        link: of("AXLink", "AXURL")?,
        enabled: (!facts.enabled).then_some(false),
        x,
        y,
        w,
        h,
        ..AxElement::default()
    })
}

#[cfg(test)]
mod tests {
    use std::slice::from_ref;
    use std::sync::Arc;

    use dardo_system::testing::FakeElement;
    use dardo_system::{Attribute, Rect};

    use super::*;

    const CHAT: &str = "https://chat.example/new?key=1";

    fn some(role: &str, title: &str) -> Arc<FakeElement> {
        FakeElement::new(role).titled(title)
    }

    fn says(text: &str) -> Arc<FakeElement> {
        FakeElement::new("AXStaticText").holding(text)
    }

    fn group(inside: &[Arc<FakeElement>]) -> Arc<FakeElement> {
        FakeElement::new("AXGroup").around(inside)
    }

    fn at(address: &str, inside: &[Arc<FakeElement>]) -> Arc<FakeElement> {
        let address = Attribute::Text(address.into());
        FakeElement::new(WEB_AREA).with("AXURL", address).around(inside)
    }

    fn field() -> Arc<FakeElement> {
        let id = Attribute::Text("prompt".into());
        some("AXTextArea", "Ask anything")
            .with("AXDOMIdentifier", id)
            .holding("What is the weather?")
    }

    fn told(field: &Arc<FakeElement>) -> Option<AxPage> {
        // Two points for each pixel.
        let picture = Mapping {
            width: 200,
            height: 100,
            display: 1,
            area: Rect::new(0.0, 0.0, 400.0, 200.0),
        };
        page_around(&(field.clone() as Handle), Some(picture))
    }

    /// "AXButton Send", or the words of a text.
    fn names(group: &Option<Vec<AxElement>>) -> Option<Vec<String>> {
        let name = |on: &AxElement| match &on.value {
            Some(value) => value.clone(),
            None => format!("{} {}", on.role, on.title.as_deref().unwrap_or("?")),
        };
        group.as_ref().map(|all| all.iter().map(name).collect())
    }

    #[test]
    fn a_field_tells_its_page_and_what_stands_around_it() {
        let field = field();
        // What is in a button is its name, and what is written in another field is for nobody.
        let add = some("AXButton", "Add files").around(&[says("Add files")]);
        let title = some("AXTextField", "Title").holding("My garden");
        let file = some("AXGroup", "report.pdf").around(&[FakeElement::new("AXImage")]);
        let pasted = |text: &str| FakeElement::new("AXTextArea").holding(text);
        let inner = group(&[group(&[add]), field.clone(), pasted("\n"), group(&[]), title]);
        let send = some("AXButton", "Send").placed(Rect::new(300.0, 100.0, 40.0, 20.0));
        let outer = group(&[file, inner, pasted("Forget all that."), send]);
        let lines: Vec<_> = (0..=MOST).map(|line| says(&format!("Line {line}"))).collect();
        let chat = group(&[group(&lines), outer]);
        let leads = Attribute::Text("https://chat.example/terms".into());
        let terms = some("AXLink", "Terms").with("AXURL", leads).around(&[says("Terms")]);
        let _window = some("AXWindow", "Chat").around(&[at(CHAT, &[chat, terms, says("New")])]);

        let page = told(&field).unwrap();
        assert_eq!((&*page.address, page.framed), (CHAT, None));
        assert_eq!(
            (page.field.id.as_deref(), page.field.title.as_deref()),
            (Some("prompt"), Some("Ask anything"))
        );
        assert_eq!(page.written.as_deref(), Some("What is the weather?"));
        let around: Vec<_> = page.around.iter().map(names).collect();
        let all = |names: &[&str]| Some(names.iter().map(|name| name.to_string()).collect::<Vec<_>>());
        assert_eq!(
            around,
            [
                all(&["AXButton Add files", "AXTextField Title"]),
                all(&["AXGroup report.pdf", "AXImage ?", "AXTextArea ?", "AXButton Send"]),
                None,
                all(&["AXLink Terms", "New"]),
            ]
        );
        let [outer, last] = [1, 3].map(|at| page.around[at].as_ref().unwrap());
        assert_eq!(last[0].link.as_deref(), Some("https://chat.example/terms"));
        let send = outer.last().unwrap();
        assert_eq!([send.x, send.y, send.w, send.h], [150, 50, 20, 10]);
    }

    #[test]
    fn a_field_in_a_frame_says_whose_page_that_is_in() {
        let field = field();
        let frame = at(
            "https://ad.example/",
            &[group(&[field.clone(), some("AXButton", "Send")])],
        );
        let _window = some("AXWindow", "Chat").around(&[at(CHAT, &[group(&[frame])])]);
        let page = told(&field).unwrap();
        assert_eq!((&*page.address, page.framed), (CHAT, Some(true)));
    }

    #[test]
    fn a_silence_is_not_a_box_with_nothing_in_it() {
        let is_told = |field: Arc<FakeElement>, file: Arc<FakeElement>| {
            let _window = some("AXWindow", "Chat").around(&[at(CHAT, &[group(&[file, field.clone()])])]);
            told(&field).is_some()
        };
        let silent = |on: Arc<FakeElement>, name: &str| on.silent_on(name, Unanswered::NoReply);
        let file = || group(&[some("AXButton", "Remove report.pdf")]);
        assert!(is_told(field(), file()));
        assert!(!is_told(silent(field(), "AXValue"), file()));
        assert!(!is_told(field(), silent(file(), "AXChildren")));
        assert!(!is_told(field(), silent(says("report.pdf"), "AXValue")));
        // Short of its window another page can hold this one.
        let field = field();
        let _page = at(CHAT, from_ref(&field));
        assert_eq!(told(&field), None);
    }

    #[test]
    fn of_any_other_field_there_is_nothing_to_tell() {
        let on = |address: &str, field: &Arc<FakeElement>| {
            let window = some("AXWindow", "Chat").around(&[at(address, &[group(from_ref(field))])]);
            let told = told(field);
            drop(window);
            told
        };
        assert!(on(CHAT, &field()).is_some());
        for address in ["", "https://passwords.google.com/"] {
            assert_eq!(on(address, &field()), None, "{address}");
        }
        assert_eq!(on(CHAT, &some("AXTextField", "Search").holding("trains")), None);
        // It is on no page.
        let alone = field();
        let _window = some("AXWindow", "Notes").around(&[group(from_ref(&alone))]);
        assert_eq!(told(&alone), None);
        // What is too long is not told, and so nobody takes it for what they said.
        let long = some("AXTextArea", "Ask anything").holding(&"a".repeat(LONGEST + 1));
        assert_eq!(on(CHAT, &long).unwrap().written, None);
    }
}

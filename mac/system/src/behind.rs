//! What has the keys in an app that is made with Electron. The app says so only while it is in front. Behind the windows
//! its page still does.

use std::collections::VecDeque;

use crate::element::{Attribute, Element, Handle};

/// What the page of a window can be in.
pub const AROUND_A_PAGE: [&str; 4] = ["AXGroup", "AXSplitGroup", "AXTabGroup", "AXScrollArea"];

/// Only those apps have it, on or off.
const SWITCH: &str = "AXManualAccessibility";
/// The most elements to look at around the pages, and the most fields in one of them.
const MOST: usize = 150;
const FIELDS: usize = 60;

pub(crate) fn is_electron(app: &dyn Element) -> bool {
    app.get(SWITCH).is_some()
}

/// A page itself, as long as nothing in it has them. `None`: it is no field, or nobody can tell.
pub(crate) fn has_the_keys(app: &dyn Element) -> Option<Handle> {
    if !is_electron(app) {
        return None;
    }
    let window = app.element("AXFocusedWindow").or_else(|| app.element("AXMainWindow"))?;
    let pages = pages_in(window);
    // Each page of a window knows only its own.
    let mut others = pages.iter().filter(|page| !says_so(page));
    match (others.next(), others.next()) {
        (None, _) => pages.first().cloned(),
        (Some(page), None) => in_page(page),
        _ => None,
    }
}

/// Its field, or what it marks in the list of one.
fn in_page(page: &Handle) -> Option<Handle> {
    let fields = page.text_fields(FIELDS).ok()??;
    if let Some(field) = fields.iter().find(|field| says_so(field)) {
        return Some(field.clone());
    }
    let mut lists = fields.iter().flat_map(|field| field.elements("AXOwns"));
    lists.find_map(|list| list.children().into_iter().find(says_so))
}

fn says_so(element: &Handle) -> bool {
    element.get("AXFocused").and_then(Attribute::flag) == Some(true)
}

/// None of them is walked: it can have thousands of elements.
fn pages_in(window: Handle) -> Vec<Handle> {
    let (mut around, mut pages, mut looked) = (VecDeque::from([window]), vec![], 0);
    while let Some(holder) = around.pop_front() {
        for element in holder.children() {
            looked += 1;
            if looked > MOST {
                return pages;
            }
            match element.text("AXRole").as_deref() {
                Some("AXWebArea") => pages.push(element),
                Some(role) if AROUND_A_PAGE.contains(&role) => around.push_back(element),
                _ => {}
            }
        }
    }
    pages
}

#[cfg(test)]
mod tests {
    use std::slice::from_ref;
    use std::sync::Arc;

    use super::*;
    use crate::testing::FakeElement;

    fn says(element: Arc<FakeElement>, is_so: bool) -> Arc<FakeElement> {
        element.with("AXFocused", Attribute::Flag(is_so))
    }

    /// A page with these fields. Of each, whether it says that it has the keys.
    fn page(fields: &[(&str, bool)]) -> (Arc<FakeElement>, Vec<Handle>) {
        let field = |&(title, is_so): &(&str, bool)| says(FakeElement::new("AXTextField").titled(title), is_so);
        let fields: Vec<_> = fields.iter().map(field).collect();
        let page = FakeElement::new("AXWebArea").around(&fields);
        let fields: Vec<Handle> = fields.into_iter().map(|field| field as Handle).collect();
        let found = Attribute::Elements(fields.clone());
        (page.with("AXUIElementsForSearchPredicate", found), fields)
    }

    fn app(pages: &[Arc<FakeElement>]) -> Arc<FakeElement> {
        let holders: Vec<_> = pages
            .iter()
            .map(|page| FakeElement::new("AXGroup").around(from_ref(page)))
            .collect();
        let window = FakeElement::new("AXWindow").around(&[FakeElement::new("AXGroup").around(&holders)]);
        FakeElement::new("AXApplication")
            .with(SWITCH, Attribute::Flag(false))
            .with("AXFocusedWindow", Attribute::Element(window))
    }

    fn title(app: Arc<FakeElement>) -> Option<String> {
        let app: Handle = app;
        let has_them = app.focused()?;
        has_them.text("AXTitle").or_else(|| has_them.text("AXRole"))
    }

    #[test]
    fn behind_the_windows_the_page_of_an_electron_app_says_which_field_has_the_keys() {
        let (chat, fields) = page(&[("Search", false), ("Message", true)]);
        let slack = app(&[says(chat.clone(), false)]);
        assert_eq!(title(slack.clone()).as_deref(), Some("Message"));
        let in_front = slack.with("AXFocusedUIElement", Attribute::Element(fields[0].clone()));
        assert_eq!(title(in_front).as_deref(), Some("Search"), "the app knows it best");

        let chat = says(chat, false);
        let window = FakeElement::new("AXWindow").around(&[chat]);
        let other = FakeElement::new("AXApplication").with("AXFocusedWindow", Attribute::Element(window));
        assert_eq!(title(other), None, "no other app is walked for it");
    }

    /// With the keys in none of its windows an app can still say which is the main one.
    #[test]
    fn the_main_window_counts_when_none_has_the_keys() {
        let page = || says(page(&[("Message", true)]).0, false);
        let window = |parts: &[Arc<FakeElement>]| Attribute::Element(FakeElement::new("AXWindow").around(parts));
        let app = |window| {
            let app = FakeElement::new("AXApplication").with(SWITCH, Attribute::Flag(false));
            title(app.with("AXMainWindow", window))
        };
        assert_eq!(app(window(&[page()])).as_deref(), Some("Message"));
        // Nobody walks through all of it.
        let mut parts = vec![FakeElement::new("AXStaticText"); MOST];
        parts.push(page());
        assert_eq!(app(window(&parts)), None);
    }

    #[test]
    fn a_page_in_which_nothing_has_the_keys_has_them_itself() {
        let (chat, _) = page(&[("Message", false)]);
        assert_eq!(title(app(&[says(chat.clone(), true)])).as_deref(), Some("AXWebArea"));
        // A button, or a link: what Return would press nobody can tell here.
        assert_eq!(title(app(&[says(chat, false)])), None);
        assert_eq!(title(app(&[])), None);
    }

    #[test]
    fn of_two_pages_in_one_window_nobody_can_tell_unless_one_has_nothing() {
        let tabs = |is_so| says(page(&[]).0, is_so);
        let plan = || says(page(&[("Plan", true)]).0, false);
        for turned in [false, true] {
            let title_of = |tabs, plan| title(app(&if turned { [plan, tabs] } else { [tabs, plan] }));
            assert_eq!(title_of(tabs(true), plan()).as_deref(), Some("Plan"));
            assert_eq!(title_of(tabs(false), plan()), None);
        }
    }

    #[test]
    fn a_suggestion_that_the_page_marks_has_the_keys_as_chrome_says_it() {
        let marked = says(FakeElement::new("AXStaticText").titled("Grace"), true);
        let others = FakeElement::new("AXStaticText").titled("Ada");
        let list = FakeElement::new("AXList").around(&[others, marked]);
        let field = says(FakeElement::new("AXTextArea").titled("Message"), false)
            .with("AXOwns", Attribute::Elements(vec![list.clone()]));
        let page = FakeElement::new("AXWebArea").around(&[field.clone(), list]);
        let page = page.with("AXUIElementsForSearchPredicate", Attribute::Elements(vec![field]));
        assert_eq!(title(app(&[says(page, false)])).as_deref(), Some("Grace"));
    }
}

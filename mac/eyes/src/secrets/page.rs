//! Where the password fields of a web page are, for a page that does not say
//! where in it the keys go: that can be any of them.

use dardo_system::{Handle, Rect, Unanswered};

use super::ask::{area, ask, elements, kind};
use crate::budget::Budget;

/// A browser that finds this many text fields may have more.
const FIELDS: usize = 1000;
/// Elements read one by one, when the browser cannot search.
pub(crate) const ELEMENTS: usize = 3000;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Page {
    /// Where each of its password fields is. Most pages have none.
    Known(Vec<Rect>),
    /// There is more of it than was looked through.
    TooLarge,
    /// Its app did not answer.
    Unknown,
}

/// `passwords`: those that it finds, for whoever has to know at another moment where they are.
pub(crate) fn check(page: &Handle, budget: Budget, passwords: &mut Vec<Handle>) -> Page {
    let found = match page.text_fields(FIELDS) {
        Ok(Some(fields)) if fields.len() >= FIELDS => Ok(Page::TooLarge),
        Ok(Some(fields)) => check_fields(&fields, passwords),
        Ok(None) => walk(page, budget, passwords),
        Err(why) => Err(why),
    };
    match found {
        Ok(known @ Page::Known(_)) => known,
        // Then all of it is hidden, and not the whole screen: the way out of the page can still be seen.
        other => match whole(page) {
            Ok(Some(all)) => Page::Known(vec![all]),
            Ok(None) | Err(_) => other.unwrap_or(Page::Unknown),
        },
    }
}

/// Where the page itself is.
fn whole(page: &Handle) -> Result<Option<Rect>, Unanswered> {
    let [position, size] = ask(page, ["AXPosition", "AXSize"]);
    area(position, size)
}

fn check_fields(fields: &[Handle], passwords: &mut Vec<Handle>) -> Result<Page, Unanswered> {
    let mut found = vec![];
    for field in fields {
        let [role, subrole, position, size] = ask(field, ["AXRole", "AXSubrole", "AXPosition", "AXSize"]);
        if kind(role, subrole)?.is_secret() {
            // One that is nowhere or of no size, as in a form that a page keeps for later, is in no picture.
            found.extend(area(position, size)?);
            passwords.push(field.clone());
        }
    }
    Ok(Page::Known(found))
}

fn walk(page: &Handle, mut budget: Budget, passwords: &mut Vec<Handle>) -> Result<Page, Unanswered> {
    let (mut found, mut left) = (vec![], vec![page.clone()]);
    while let Some(element) = left.pop() {
        if !budget.take() {
            return Ok(Page::TooLarge);
        }
        let all = ["AXRole", "AXSubrole", "AXPosition", "AXSize", "AXChildren"];
        let [role, subrole, position, size, children] = ask(&element, all);
        match kind(role, subrole)?.is_secret() {
            // Nothing in it is read.
            true => {
                found.extend(area(position, size)?);
                passwords.push(element);
            }
            false => left.extend(elements(children)?.into_iter().flatten()),
        }
    }
    Ok(Page::Known(found))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::slice;
    use std::sync::Arc;

    use dardo_system::Attribute;
    use dardo_system::testing::FakeElement;

    use super::super::ask::WEB_AREA;
    use super::*;
    use crate::budget::testing::never;

    const PLACE: Rect = Rect::new(10.0, 20.0, 100.0, 22.0);

    fn field() -> Arc<FakeElement> {
        FakeElement::new("AXTextField")
    }

    fn password() -> Arc<FakeElement> {
        password_at(PLACE)
    }

    fn password_at(place: Rect) -> Arc<FakeElement> {
        let subrole = Attribute::Text("AXSecureTextField".into());
        field().with("AXSubrole", subrole).placed(place)
    }

    fn clean() -> Page {
        Page::Known(vec![])
    }

    fn searched(fields: &[Arc<FakeElement>]) -> Arc<FakeElement> {
        let found = fields.iter().map(|field| field.clone() as Handle).collect();
        FakeElement::new(WEB_AREA).with("AXUIElementsForSearchPredicate", Attribute::Elements(found))
    }

    fn check_all(page: &Arc<FakeElement>) -> Page {
        let page: Handle = page.clone();
        check(&page, Budget::new(ELEMENTS, &never), &mut vec![])
    }

    #[test]
    fn a_browser_that_can_search_is_asked_only_that() {
        assert_eq!(check_all(&searched(&[field(), password()])), Page::Known(vec![PLACE]));
        assert_eq!(check_all(&searched(&[field()])), clean());
        let none = searched(&[]).around(&[password()]);
        assert_eq!(check_all(&none), clean());
        assert_eq!(none.reads(), 1, "its elements are not walked");
    }

    /// Whoever cannot see it can still see the rest: its tab, and how to close it.
    #[test]
    fn a_page_that_cannot_be_looked_through_is_hidden_as_a_whole() {
        let all = Rect::new(0.0, 80.0, 1200.0, 700.0);
        let many: Vec<_> = (0..FIELDS).map(|_| field()).collect();
        assert_eq!(check_all(&searched(&many)), Page::TooLarge);
        assert_eq!(check_all(&searched(&many).placed(all)), Page::Known(vec![all]));
        let silent = field().silent_on("AXRole", Unanswered::NoReply);
        assert_eq!(check_all(&searched(slice::from_ref(&silent))), Page::Unknown);
        assert_eq!(check_all(&searched(&[silent]).placed(all)), Page::Known(vec![all]));
    }

    /// To choose a new password there are three. A form that is not open has them, too, of no size.
    #[test]
    fn every_password_field_that_can_be_seen_is_told() {
        let again = Rect::new(10.0, 60.0, 100.0, 22.0);
        let fields = [
            password(),
            field(),
            password_at(Rect::new(0.0, 0.0, 0.0, 0.0)),
            password_at(again),
        ];
        assert_eq!(check_all(&searched(&fields)), Page::Known(vec![PLACE, again]));
        let page = FakeElement::new(WEB_AREA).around(&fields);
        assert_eq!(check_all(&page), Page::Known(vec![again, PLACE]), "the last one first");
        for silence in [Unanswered::NoReply, Unanswered::Failed] {
            let nowhere = password().silent_on("AXPosition", silence);
            assert_eq!(check_all(&searched(&[password(), nowhere])), Page::Unknown);
        }
    }

    #[test]
    fn a_search_that_fails_or_never_ends_clears_nothing() {
        let hangs = searched(&[]).silent_on("AXUIElementsForSearchPredicate", Unanswered::NoReply);
        assert_eq!(check_all(&hangs), Page::Unknown);
        let unsure = field().silent_on("AXSubrole", Unanswered::NoReply);
        assert_eq!(check_all(&searched(&[field(), unsure])), Page::Unknown);
        let many: Vec<_> = (0..FIELDS + 5).map(|_| field()).collect();
        assert_eq!(check_all(&searched(&many)), Page::TooLarge);
        assert_eq!(check_all(&searched(&many[..FIELDS - 1])), clean());
    }

    #[test]
    fn without_a_search_the_page_is_walked() {
        let group = |children: &[Arc<FakeElement>]| FakeElement::new("AXGroup").around(children);
        let page = |children: &[Arc<FakeElement>]| FakeElement::new(WEB_AREA).around(children);
        assert_eq!(check_all(&page(&[group(&[field()]), group(&[])])), clean());
        assert_eq!(
            check_all(&page(&[group(&[field()]), group(&[password()])])),
            Page::Known(vec![PLACE])
        );
        let hangs = group(&[]).silent_on("AXChildren", Unanswered::NoReply);
        assert_eq!(check_all(&page(&[group(&[field()]), hangs])), Page::Unknown);
        let unsure = field().silent_on("AXRole", Unanswered::Failed);
        assert_eq!(check_all(&page(&[unsure])), Page::Unknown);
    }

    #[test]
    fn nothing_in_a_password_field_is_read() {
        let letters = FakeElement::new("AXStaticText");
        let page = FakeElement::new(WEB_AREA).around(&[password().around(slice::from_ref(&letters))]);
        assert_eq!(check_all(&page), Page::Known(vec![PLACE]));
        assert_eq!(letters.reads(), 0);
    }

    #[test]
    fn a_page_that_is_too_large_is_not_clean() {
        let groups: Vec<_> = (0..47).map(|_| FakeElement::new("AXGroup")).collect();
        let page: Handle = FakeElement::new(WEB_AREA).around(&groups);
        assert_eq!(check(&page, Budget::new(48, &never), &mut vec![]), clean());
        assert_eq!(check(&page, Budget::new(47, &never), &mut vec![]), Page::TooLarge);
        let looks = Cell::new(0);
        let late = || {
            looks.set(looks.get() + 1);
            looks.get() > 3
        };
        assert_eq!(check(&page, Budget::new(48, &late), &mut vec![]), Page::TooLarge);
    }
}

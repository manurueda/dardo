//! What is at a place of a page of Chrome, or of an app that is made of it. Chrome
//! says at once what its page found there the last time, and asks the page only then.
//! Of a dialog that came over a "Next", with a "Pay 40 €" at the same place, it said
//! "Next", 10 times of 10.
//!
//! So it is asked about a place beside that one, too. Once the page has looked there,
//! Chrome says of the first place what lies around both, and what it says after that
//! is new. On a PC it is the same, in `anew.rs` of the console.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use dardo_system::{Answer, Desk, Handle, Point, Rect, Unanswered};

use super::under::OF_CHROME;
use crate::secrets::WEB_AREA;

/// So often it is asked whether the page has looked.
const ASKS_EVERY: Duration = Duration::from_millis(20);

/// A page that has not looked by then is at work.
const LOOKS_WITHIN: Duration = Duration::from_millis(400);

/// So long it is given at least once it is seen to look, and where nothing shows
/// whether it does.
const LOOKS: Duration = Duration::from_millis(60);

/// So far from a button begins what is beside it.
const BESIDE: f64 = 3.0;

/// How far out its page is looked for.
const PAGE: usize = 60;

/// What is there now. An error: the page does not look, and there may be something
/// else than Chrome says.
pub(super) fn newest(desk: &dyn Desk, app: i32, place: Point) -> Answer<Handle> {
    let root = desk.elements(app);
    let said = ask(&root, place)?;
    let shown = said.as_ref().and_then(page_of_chrome);
    let now = match (said, shown) {
        (Some(said), Some(shown)) => anew(app, &root, shown, place, &said)?,
        (said, _) => said,
    };
    Ok(root.on_top(now, place))
}

/// An error only when it does not answer.
fn ask(app: &Handle, place: Point) -> Answer<Handle> {
    match app.ask_at(place) {
        Err(Unanswered::NoReply) => Err(Unanswered::NoReply),
        told => Ok(told.ok().flatten()),
    }
}

/// Where the page is that this is on, when Chrome shows it.
fn page_of_chrome(there: &Handle) -> Option<Rect> {
    there.get(OF_CHROME)?;
    let mut around = there.clone().outwards().take(PAGE);
    around.find(|(_, facts)| facts.role == WEB_AREA)?.1.area
}

/// `said`: what it has just said of that place. `shown`: where the page is.
fn anew(app: i32, root: &Handle, shown: Rect, place: Point, said: &Handle) -> Answer<Handle> {
    let sides = beside(root, shown, place, said)?;
    if sides.is_empty() {
        sleep(LOOKS);
        return ask(root, place);
    }
    let begun = Instant::now();
    let mut end = begun + LOOKS_WITHIN;
    let mut turns = sides.iter().cycle();
    let mut around = None;
    loop {
        sleep(ASKS_EVERY);
        let now = ask(root, place)?;
        let area = now.as_ref().and_then(area_of);
        let is_around = area.is_some_and(|area| sides.iter().any(|side| area.contains(*side)));
        if is_around && around.is_none() {
            has_looked(app, true);
            // A page that works in tasks looks at this place only in its next pause, and a
            // card that can be pressed may have a button in it.
            end = Instant::now() + LOOKS.max(begun.elapsed() * 2);
        }
        match (is_around, around.is_some()) {
            (true, _) => around = now,
            (false, true) => return Ok(now),
            (false, false) => {}
        }
        if Instant::now() >= end {
            return match around {
                // Only what lies around both: a page that works in short tasks may not
                // have looked at this place yet.
                Some(around) if around.clone().clicked().is_none() => Err(Unanswered::NoReply),
                Some(around) => Ok(Some(around)),
                None if has_looked(app, false) => Err(Unanswered::NoReply),
                // It never showed that it does.
                None => ask(root, place),
            };
        }
        if around.is_none()
            && let Some(side) = turns.next()
        {
            ask(root, *side)?;
        }
    }
}

/// The places beside it where the page has something that is around both.
fn beside(root: &Handle, shown: Rect, place: Point, said: &Handle) -> Result<Vec<Point>, Unanswered> {
    let Some(area) = area_of(said) else { return Ok(vec![]) };
    let sides = [
        Point::new(place.x, area.y - BESIDE),
        Point::new(place.x, area.bottom() + BESIDE),
        Point::new(area.x - BESIDE, place.y),
        Point::new(area.right() + BESIDE, place.y),
    ];
    let mut found = vec![];
    for side in sides.into_iter().filter(|side| shown.contains(*side)) {
        let around = ask(root, side)?.filter(|around| !around.is(&**said));
        let area = around.as_ref().and_then(area_of);
        if area.is_some_and(|area| area.contains(side) && area.contains(place)) {
            found.push(side);
        }
    }
    Ok(found)
}

fn area_of(element: &Handle) -> Option<Rect> {
    element.facts()?.area
}

/// Whether a page of that app was seen to look anew, `now` or before. Of one that never
/// was nobody knows that it says what is old.
fn has_looked(app: i32, now: bool) -> bool {
    static LOOKED: Mutex<BTreeSet<i32>> = Mutex::new(BTreeSet::new());
    let mut looked = LOOKED.lock().unwrap_or_else(PoisonError::into_inner);
    if now {
        looked.insert(app);
    }
    looked.contains(&app)
}

#[cfg(test)]
mod tests {
    use std::slice;
    use std::sync::Arc;

    use dardo_system::Attribute;
    use dardo_system::testing::{FakeDesk, FakeElement};

    use super::*;

    const HERE: Point = Point::new(130.0, 130.0);

    fn of_chrome(role: &str, area: Rect) -> Arc<FakeElement> {
        FakeElement::new(role)
            .placed(area)
            .with(OF_CHROME, Attribute::Text("7".into()))
    }

    fn button(title: &str) -> Arc<FakeElement> {
        of_chrome("AXButton", Rect::new(110.0, 110.0, 40.0, 40.0)).titled(title)
    }

    /// Chrome, its page with this in it, and what it says of a place. Each test has an
    /// app of its own: what was seen of one counts for as long as it runs.
    struct Chrome {
        desk: FakeDesk,
        app: Arc<FakeElement>,
        page: Arc<FakeElement>,
        pid: i32,
    }

    impl Chrome {
        fn new(pid: i32, inside: &[Arc<FakeElement>]) -> Chrome {
            let page = of_chrome(WEB_AREA, Rect::new(100.0, 100.0, 600.0, 600.0)).around(inside);
            let app = FakeElement::new("AXApplication")
                .placed(Rect::new(0.0, 0.0, 900.0, 900.0))
                .around(slice::from_ref(&page))
                .asking_its_page();
            let desk = FakeDesk::new();
            desk.describe(pid, app.clone());
            Chrome { desk, app, page, pid }
        }

        fn says(&self) -> Result<Option<String>, Unanswered> {
            let there = newest(&self.desk, self.pid, HERE)?;
            Ok(there.and_then(|there| there.text("AXTitle")))
        }

        fn is_at_work(&self, is_at_work: bool) {
            self.app.clone().at_work(is_at_work);
        }
    }

    fn named(title: &str) -> Result<Option<String>, Unanswered> {
        Ok(Some(title.into()))
    }

    #[test]
    fn a_dialog_over_what_was_pressed_last_is_told() {
        let next = button("Next");
        let chrome = Chrome::new(501, slice::from_ref(&next));
        assert_eq!(chrome.says(), named("Next"));
        chrome.page.clone().around(&[next, button("Pay 40 €")]);
        assert_eq!(chrome.says(), named("Pay 40 €"));
    }

    /// It has not told Chrome of the dialog either.
    #[test]
    fn a_page_at_work_gives_no_answer() {
        let next = button("Next");
        let chrome = Chrome::new(502, slice::from_ref(&next));
        assert_eq!(chrome.says(), named("Next"));
        chrome.is_at_work(true);
        assert_eq!(chrome.says(), Err(Unanswered::NoReply));
        chrome.page.clone().around(&[next, button("Pay 40 €")]);
        assert_eq!(chrome.says(), Err(Unanswered::NoReply));
        chrome.is_at_work(false);
        assert_eq!(chrome.says(), named("Pay 40 €"));
    }

    /// It looked beside the button in one pause, and looks at the button in the next.
    #[test]
    fn a_button_in_a_card_is_told_by_a_page_that_works_in_tasks() {
        let next = button("Next");
        let chrome = Chrome::new(506, slice::from_ref(&next));
        assert_eq!(chrome.says(), named("Next"));
        let card = of_chrome("AXButton", Rect::new(102.0, 102.0, 300.0, 200.0)).titled("Rome");
        let card = card.around(&[button("Pay 40 €")]);
        chrome.page.clone().around(&[next, card]);
        chrome.app.clone().in_tasks_of(Duration::from_millis(100));
        assert_eq!(chrome.says(), named("Pay 40 €"));
    }

    /// Nobody would be asked about a button for that.
    #[test]
    fn one_that_was_never_seen_to_look_is_believed() {
        let chrome = Chrome::new(503, &[button("Next")]);
        chrome.is_at_work(true);
        assert_eq!(chrome.says(), named("Next"));
    }

    /// A bar that stays there, and the page goes by under it. And one button beside
    /// the other, so that nothing lies around both.
    #[test]
    fn at_rest_the_same_is_told_each_time() {
        let next = button("Next");
        let chrome = Chrome::new(504, &[next.clone(), button("Delete")]);
        chrome.app.clone().with_on_top(next);
        let full = of_chrome("AXButton", Rect::new(100.0, 100.0, 600.0, 600.0)).titled("Map");
        let map = Chrome::new(505, &[full]);
        for _ in 0..3 {
            assert_eq!(chrome.says(), named("Next"));
            assert_eq!(map.says(), named("Map"));
        }
    }
}

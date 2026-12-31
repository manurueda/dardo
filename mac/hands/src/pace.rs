//! A drag that its app can follow.

use std::iter;
use std::time::{Duration, Instant};

use dardo_system::{Desk, Handle, Unanswered};

use crate::brake::Ticket;
use crate::plan::To;

/// The longest that a drag waits, in all, for an app that never says anything.
const PATIENCE: Duration = Duration::from_secs(2);

const LOOK: Duration = Duration::from_millis(10);
/// Whoever takes longer to answer was busy until then, and only now comes to what waited meanwhile.
const LATE: Duration = Duration::from_millis(30);

/// An app that is busy finds all of a drag at once when it has time again, and sees only its end. A tab does not move
/// then, or not as far as it was dragged. A terminal is busy just when one of its tabs is pressed: it draws what is in
/// there. So the next step waits until the app has time, which it shows by answering at all.
pub struct Pace {
    /// `None`: nobody to wait for.
    app: Option<i32>,
    /// The app, and what has the keys in it: a page is a program of its own, and each can be busy alone.
    parts: Vec<Handle>,
    patience: Duration,
}

impl Pace {
    /// `to`: for whom the button went down, as the event said.
    pub fn of(app: To, clicked: impl FnOnce() -> Option<i32>) -> Pace {
        let app = match app {
            To::System => clicked(),
            To::Process(app) => Some(app),
            To::Nowhere => None,
        };
        Pace {
            app,
            parts: vec![],
            patience: PATIENCE,
        }
    }

    /// Until the app has taken what came so far. Whether the drag goes on.
    pub fn wait(&mut self, desk: &dyn Desk, ticket: &Ticket) -> bool {
        let since = Instant::now();
        let mut was_late = false;
        while let Some(app) = self.app {
            let asked = Instant::now();
            let has_time = self.has_time(desk, app);
            if has_time && (was_late || asked.elapsed() < LATE) {
                break;
            }
            was_late = has_time;
            if since.elapsed() >= self.patience {
                self.app = None;
            } else if !ticket.rest(LOOK) {
                return false;
            }
        }
        self.patience = self.patience.saturating_sub(since.elapsed());
        ticket.holds()
    }

    fn has_time(&mut self, desk: &dyn Desk, app: i32) -> bool {
        if self.parts.is_empty() {
            let root = desk.glance(app);
            if root.text("AXRole").is_none() {
                return false;
            }
            let page = root.element("AXFocusedUIElement");
            self.parts = iter::once(root).chain(page).collect();
        }
        // One that is gone never says anything.
        let is_busy = |part: &Handle| matches!(part.ask(&["AXRole"]).pop(), Some(Err(Unanswered::NoReply)));
        !self.parts.iter().any(is_busy)
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use dardo_system::Attribute;
    use dardo_system::testing::{FakeDesk, FakeElement};

    use super::*;
    use crate::brake::Brake;

    const APP: i32 = 500;

    fn deaf() -> FakeDesk {
        let desk = FakeDesk::new();
        let app = FakeElement::new("AXApplication").of(APP);
        desk.describe(APP, app.silent_on("AXRole", Unanswered::NoReply));
        desk
    }

    #[test]
    fn waits_for_whoever_the_button_went_down_in() {
        let app = |to| Pace::of(to, || Some(APP)).app;
        assert_eq!(app(To::System), Some(APP));
        assert_eq!(app(To::Process(7)), Some(7));
        assert_eq!(app(To::Nowhere), None);
    }

    #[test]
    fn an_app_that_never_answers_is_waited_for_once() {
        let (desk, ticket) = (deaf(), Brake::default().ticket());
        let mut pace = Pace::of(To::Process(APP), || None);
        pace.patience = 3 * LOOK;
        let start = Instant::now();
        assert!(pace.wait(&desk, &ticket));
        assert!(start.elapsed() >= 3 * LOOK && pace.app.is_none());
        assert!(pace.wait(&desk, &ticket), "and the drag goes on without it");
    }

    #[test]
    fn a_page_and_its_browser_can_each_be_busy_alone() {
        let page = FakeElement::new("AXWebArea").of(APP);
        let app = FakeElement::new("AXApplication").of(APP);
        let app = app.with("AXFocusedUIElement", Attribute::Element(page.clone()));
        let desk = FakeDesk::new();
        desk.describe(APP, app.clone());
        let ticket = Brake::default().ticket();
        let (busy, gone) = (Unanswered::NoReply, Unanswered::Failed);
        for (part, silence, goes_on_without) in [(&page, busy, true), (&app, busy, true), (&page, gone, false)] {
            let mut pace = Pace::of(To::Process(APP), || None);
            pace.patience = 3 * LOOK;
            assert!(pace.wait(&desk, &ticket) && pace.app.is_some());
            part.clone().silent_on("AXRole", silence);
            assert!(pace.wait(&desk, &ticket));
            assert_eq!(pace.app.is_none(), goes_on_without, "{silence:?}");
            part.clone().answering();
        }
    }

    /// The pen went up while it was busy, and it has not come to that yet.
    #[test]
    fn whoever_answers_late_is_asked_once_more() {
        for (takes, asked) in [(Duration::ZERO, 1), (2 * LATE, 2)] {
            let app = FakeElement::new("AXApplication").of(APP);
            let app = app.meanwhile(move || thread::sleep(takes));
            let desk = FakeDesk::new();
            desk.describe(APP, app.clone());
            let mut pace = Pace::of(To::Process(APP), || None);
            pace.parts = vec![app.clone()];
            assert!(pace.wait(&desk, &Brake::default().ticket()));
            assert_eq!((app.reads(), pace.app), (asked, Some(APP)));
        }
    }

    #[test]
    fn a_stop_ends_the_wait() {
        let (desk, brake) = (deaf(), Brake::default());
        let ticket = brake.ticket();
        brake.pull();
        let mut pace = Pace::of(To::Process(APP), || None);
        assert!(!pace.wait(&desk, &ticket));
        assert_eq!(pace.app, Some(APP));
    }
}

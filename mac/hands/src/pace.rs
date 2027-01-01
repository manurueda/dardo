//! A drag that its app can follow.

use std::iter;
use std::time::{Duration, Instant};

use dardo_system::{Desk, Handle, Unanswered};

use crate::brake::Ticket;
use crate::plan::To;

/// The longest that a drag waits for an app that never says anything.
const PATIENCE: Duration = Duration::from_secs(2);

/// So much of it comes back with each step that the app has taken. On a Mac without a graphics chip a paint page needs
/// some 43 ms more for a step than the hand does, and a long stroke used up the patience: then the pen ran ahead of the
/// page, and what lay between was lost. An app that needs more than this for every step still uses it up.
const BACK: Duration = Duration::from_millis(100);

const LOOK: Duration = Duration::from_millis(10);
/// Whoever takes longer to answer was busy until then, and only now comes to what waited meanwhile.
const LATE: Duration = Duration::from_millis(30);

/// The app that was waited for last in this order, and whether it has ever answered. One that never does, as a game
/// may, is waited for in one stroke. In each later one it is asked once: it may only have been waking up.
#[derive(Debug, Clone, Copy, Default)]
pub struct Heard(Option<(i32, bool)>);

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
    pub fn of(app: To, clicked: impl FnOnce() -> Option<i32>, Heard(heard): Heard) -> Pace {
        let app = match app {
            To::System => clicked(),
            To::Process(app) => Some(app),
            To::Nowhere => None,
        };
        let is_silent = app.is_some_and(|app| heard == Some((app, false)));
        Pace {
            app,
            parts: vec![],
            patience: if is_silent { Duration::ZERO } else { PATIENCE },
        }
    }

    /// Until the app has taken what came so far. Whether the drag goes on.
    pub fn wait(&mut self, desk: &dyn Desk, ticket: &Ticket, Heard(heard): &mut Heard) -> bool {
        let since = Instant::now();
        let mut was_late = false;
        while let Some(app) = self.app {
            let asked = Instant::now();
            let has_time = self.has_time(desk, app);
            if has_time && heard.replace((app, true)) == Some((app, false)) {
                self.patience = PATIENCE;
            }
            if has_time && (was_late || asked.elapsed() < LATE) {
                break;
            }
            was_late = has_time;
            if since.elapsed() >= self.patience {
                self.app = None;
                // Who has answered before will do it again.
                *heard = heard.filter(|it| *it == (app, true)).or(Some((app, false)));
            } else if !ticket.rest(LOOK) {
                return false;
            }
        }
        let left = self.patience.saturating_sub(since.elapsed());
        self.patience = PATIENCE.min(left + BACK);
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
    use std::sync::Arc;
    use std::thread;

    use dardo_system::testing::{FakeDesk, FakeElement};
    use dardo_system::{Attribute, Point};

    use super::*;
    use crate::brake::Brake;
    use crate::order::Action;
    use crate::plan::{Held, Input, plan};

    const APP: i32 = 500;

    fn deaf() -> FakeDesk {
        let desk = FakeDesk::new();
        let app = FakeElement::new("AXApplication").of(APP);
        desk.describe(APP, app.silent_on("AXRole", Unanswered::NoReply));
        desk
    }

    fn pace(patience: Duration) -> Pace {
        let pace = Pace::of(To::Process(APP), || None, Heard::default());
        Pace { patience, ..pace }
    }

    fn goes_on(pace: &mut Pace, desk: &FakeDesk) -> bool {
        pace.wait(desk, &Brake::default().ticket(), &mut Heard::default())
    }

    /// An app that needs so long for every answer.
    fn slow(takes: Duration, patience: Duration) -> (FakeDesk, Arc<FakeElement>, Pace) {
        let app = FakeElement::new("AXApplication").of(APP);
        let app = app.meanwhile(move || thread::sleep(takes));
        let desk = FakeDesk::new();
        desk.describe(APP, app.clone());
        let mut pace = pace(patience);
        pace.parts = vec![app.clone()];
        (desk, app, pace)
    }

    #[test]
    fn waits_for_whoever_the_button_went_down_in() {
        let app = |to| Pace::of(to, || Some(APP), Heard::default()).app;
        assert_eq!(app(To::System), Some(APP));
        assert_eq!(app(To::Process(7)), Some(7));
        assert_eq!(app(To::Nowhere), None);
    }

    #[test]
    fn an_app_that_never_answers_is_waited_for_once() {
        let (desk, mut pace) = (deaf(), pace(3 * LOOK));
        let start = Instant::now();
        assert!(goes_on(&mut pace, &desk));
        assert!(start.elapsed() >= 3 * LOOK && pace.app.is_none());
        assert!(goes_on(&mut pace, &desk), "without it");
    }

    #[test]
    fn a_page_and_its_browser_can_each_be_busy_alone() {
        let page = FakeElement::new("AXWebArea").of(APP);
        let app = FakeElement::new("AXApplication").of(APP);
        let app = app.with("AXFocusedUIElement", Attribute::Element(page.clone()));
        let desk = FakeDesk::new();
        desk.describe(APP, app.clone());
        let (busy, gone) = (Unanswered::NoReply, Unanswered::Failed);
        for (part, silence, goes_on_without) in [(&page, busy, true), (&app, busy, true), (&page, gone, false)] {
            let mut pace = pace(3 * LOOK);
            assert!(goes_on(&mut pace, &desk) && pace.app.is_some());
            part.clone().silent_on("AXRole", silence);
            assert!(goes_on(&mut pace, &desk));
            assert_eq!(pace.app.is_none(), goes_on_without, "{silence:?}");
            part.clone().answering();
        }
    }

    #[test]
    fn who_is_late_at_every_step_is_waited_for_at_every_step() {
        let (desk, _app, mut pace) = slow(LATE + Duration::from_millis(5), PATIENCE);
        for step in 0..12 {
            let (had, start) = (pace.patience, Instant::now());
            assert!(goes_on(&mut pace, &desk) && pace.app.is_some(), "{step}");
            // By the time that it took: a busy computer sleeps for longer than it was told.
            let left = had.saturating_sub(start.elapsed());
            assert!(pace.patience >= PATIENCE.min(left + BACK), "{step}");
        }
    }

    #[test]
    fn who_needs_too_long_for_every_step_is_left_at_last() {
        let (desk, _app, mut pace) = slow(2 * BACK, 5 * BACK);
        let steps = (0..12).take_while(|_| goes_on(&mut pace, &desk) && pace.app.is_some());
        assert!(steps.count() < 4);
    }

    /// Of a window, a file or a slider: they would wonder why it stays in the hand.
    #[test]
    fn whatever_is_dragged_is_let_go_after_some_seconds_in_any_app() {
        let (from, to) = (Point::new(100.0, 100.0), Point::new(900.0, 500.0));
        let events = plan(&Action::Drag { from, to }, &Held::default(), from);
        let steps = events.iter().filter(|event| event.input == Input::Taken).count() as u32;
        assert!(PATIENCE + steps * BACK < Duration::from_millis(3_500));
    }

    #[test]
    fn who_said_nothing_in_a_whole_stroke_is_waited_for_again_if_it_ever_answered() {
        for has_answered in [false, true] {
            let (desk, mut pace) = (deaf(), pace(3 * LOOK));
            let mut heard = Heard(has_answered.then_some((APP, true)));
            assert!(pace.wait(&desk, &Brake::default().ticket(), &mut heard));
            let next = |app| Pace::of(To::Process(app), || None, heard).patience;
            let again = if has_answered { PATIENCE } else { Duration::ZERO };
            assert_eq!((next(APP), next(7)), (again, PATIENCE));
        }
    }

    /// A Finder that is just waking up, and slow to answer even then.
    #[test]
    fn who_was_silent_is_asked_once_in_the_next_stroke_and_waited_for_when_it_answers() {
        let (desk, app, mut first) = slow(2 * LATE, 3 * LOOK);
        let (ticket, mut heard) = (Brake::default().ticket(), Heard::default());
        let _ = app.clone().silent_on("AXRole", Unanswered::NoReply);
        assert!(first.wait(&desk, &ticket, &mut heard) && first.app.is_none());

        let asked = app.reads();
        let mut second = Pace::of(To::Process(APP), || None, heard);
        for _ in 0..3 {
            assert!(second.wait(&desk, &ticket, &mut heard) && second.app.is_none());
        }
        assert_eq!(app.reads() - asked, 1);

        let _ = app.answering();
        let mut third = Pace::of(To::Process(APP), || None, heard);
        for step in 0..3 {
            assert!(third.wait(&desk, &ticket, &mut heard) && third.app.is_some(), "{step}");
        }
    }

    /// The pen went up while it was busy, and it has not come to that yet.
    #[test]
    fn whoever_answers_late_is_asked_once_more() {
        for (takes, asked) in [(Duration::ZERO, 1), (2 * LATE, 2)] {
            let (desk, app, mut pace) = slow(takes, PATIENCE);
            assert!(goes_on(&mut pace, &desk));
            assert_eq!((app.reads(), pace.app), (asked, Some(APP)));
        }
    }

    #[test]
    fn a_stop_ends_the_wait() {
        let (desk, brake) = (deaf(), Brake::default());
        let ticket = brake.ticket();
        brake.pull();
        let mut pace = pace(PATIENCE);
        assert!(!pace.wait(&desk, &ticket, &mut Heard::default()));
        assert_eq!(pace.app, Some(APP));
    }
}

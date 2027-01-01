//! For tests of the whole program: every app answers at once, and from the desk of the test.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dardo_system::{Answer, Desk, Facts, Handle, Window};

use super::focus::{self, Keys, Scope};
use super::shown::{SHOWN, as_it_was};
use super::{Errand, Found, Look, Looker, behind, busy, check, page, scan};
use crate::budget::Budget;

/// What came of the errands, and the watcher has not heard of yet.
pub(crate) type Finds = Rc<RefCell<Vec<Found>>>;

pub(crate) struct Played {
    pub desk: Arc<dyn Desk>,
    pub finds: Finds,
    /// The time in the test.
    pub now: Rc<Cell<Instant>>,
}

impl Looker for Played {
    fn look(&mut self, scope: Scope, _: Instant) -> Look {
        let keys = PlayedKeys(self.desk.clone(), |_, _| true);
        let (focus, open) = busy::with_open(focus::find(scope, &keys), scope, &keys, &SHOWN);
        Look {
            focus,
            open,
            took: Duration::ZERO,
        }
    }

    fn send(&mut self, errand: Errand) {
        let found = run(errand, &*self.desk, self.now.get());
        self.finds.borrow_mut().extend(found);
    }
}

fn run(errand: Errand, desk: &dyn Desk, now: Instant) -> Vec<Found> {
    let budget = |elements| Budget::new(elements, &|| false);
    match errand {
        Errand::Scan { front, behind } => {
            let look = |app: &Handle| scan::scan(app, budget(scan::ELEMENTS), &SHOWN);
            let front = front.map(|app| {
                let (with_dots, is_new) = look(&desk.elements(app));
                Found::Fields { app, with_dots, is_new }
            });
            let behind = behind
                .into_iter()
                .map(|app| behind::look(&desk.elements(app), desk, &SHOWN, |app| look(app).0));
            front.into_iter().chain(behind).collect()
        }
        Errand::Check(page, tells) => {
            let (checked, news) = check(&page, budget(page::ELEMENTS));
            let _ = tells.send((checked, now));
            news.into_iter().collect()
        }
    }
}

/// Where there is no Mac to ask. No window of that desk is one of the system.
#[cfg(not(target_os = "macos"))]
pub fn typing(desk: &Arc<dyn Desk>, scope: Scope) -> Option<i32> {
    let are_with = |front, windows: &[Window]| super::front::has_the_keys(front, windows, |_| None);
    focus::typing(scope, &PlayedKeys(desk.clone(), are_with))
}

/// Who has them by the desk of a test. The second one says whether nothing over the
/// app in front has taken them from it.
struct PlayedKeys(Arc<dyn Desk>, fn(i32, &[Window]) -> bool);

impl Keys for PlayedKeys {
    fn app(&self) -> Answer<Handle> {
        Ok(self.0.typing()?.map(|app| self.0.elements(app)))
    }

    fn app_of(&self, pid: i32) -> Handle {
        self.0.elements(pid)
    }

    fn are_with(&self, front: i32) -> bool {
        self.1(front, &self.0.windows())
    }

    fn are_secret(&self) -> bool {
        self.0.types_in_secret()
    }

    fn as_it_was(&self, element: &Handle, facts: Facts) -> Facts {
        as_it_was(element, facts)
    }
}

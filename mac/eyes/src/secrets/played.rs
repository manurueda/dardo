//! For tests of the whole program: every app answers at once, and from the desk of the test.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use dardo_system::{Answer, Desk, Facts, Handle, Window};

use super::focus::{self, Keys, Scope};
use super::shown::{SHOWN, as_it_was};
use super::{Errand, Found, Look, Looker, behind, busy, page, scan};
use crate::budget::Budget;

/// What somebody is to look for, and nobody has yet.
pub(crate) type Errands = Rc<RefCell<Vec<Errand>>>;

pub(crate) struct Played {
    pub desk: Arc<dyn Desk>,
    pub errands: Errands,
}

impl Looker for Played {
    fn look(&mut self, scope: Scope) -> Look {
        let keys = PlayedKeys(self.desk.clone(), |_, _| true);
        let (focus, open) = busy::with_open(focus::find(scope, &keys), scope, &keys, &SHOWN);
        Look {
            focus,
            open,
            took: Duration::ZERO,
        }
    }

    fn send(&mut self, errand: Errand) {
        self.errands.borrow_mut().push(errand);
    }
}

pub(crate) fn run(errand: Errand, desk: &dyn Desk) -> Vec<Found> {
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
        Errand::Check(page) => {
            let mut passwords = vec![];
            let found = page::check(&page, budget(page::ELEMENTS), &mut passwords);
            SHOWN.has_dots(&page, passwords);
            vec![Found::InPage(page, found)]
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

//! A letterbox that keeps what it gets, for tests in which nobody waits for a server.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use futures_util::FutureExt;
use futures_util::future::{LocalBoxFuture, ready};
use serde_json::Value;

use crate::letter::{Letter, Letterbox};

/// Clones are the same one.
#[derive(Debug, Clone, Default)]
pub struct Kept {
    posts: Rc<RefCell<Vec<Vec<Value>>>>,
    is_out: Rc<Cell<bool>>,
}

impl Kept {
    /// What came, and in how many goes.
    pub fn posts(&self) -> Vec<Vec<Value>> {
        self.posts.borrow().clone()
    }

    /// What each of them is about, one after another.
    pub fn kinds(&self) -> Vec<String> {
        let posts = self.posts.borrow();
        let kinds = posts.iter().flatten().map(|letter| letter["event"].as_str());
        kinds.map(|kind| kind.unwrap_or_default().to_owned()).collect()
    }

    /// Whether anything gets through from now on.
    pub fn online(&self, is_there: bool) {
        self.is_out.set(!is_there);
    }
}

impl Letterbox for Kept {
    fn post(&self, letters: Vec<Letter>) -> LocalBoxFuture<'static, Result<(), String>> {
        if self.is_out.get() {
            return ready(Err("there is no internet".to_owned())).boxed_local();
        }
        let letters = letters.iter().map(|letter| letter.as_json().clone()).collect();
        self.posts.borrow_mut().push(letters);
        ready(Ok(())).boxed_local()
    }
}

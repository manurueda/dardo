//! The hand of the conversation. It does what stands in the list of what the user wants, one thing after another, with
//! the same model and the same tools as ever. What they say meanwhile changes the list and stops nothing here.

use std::cell::Cell;
use std::convert::Infallible;
use std::future::pending;
use std::rc::Rc;

use dardo_list::{Given, Hand, Work};
use dardo_undo::TakesBack;
use tokio::sync::SetOnce;

use crate::desk::{Desk, News, Order};
use crate::mind::Mind;
use crate::user::Request;

/// Works from the list for as long as somebody waits for it. It never breaks off by itself.
pub struct Operator {
    hand: Hand,
    work: Rc<dyn Work>,
    back: Rc<dyn TakesBack>,
    desk: Rc<dyn Desk>,
}

/// What became of all their words as one question.
pub enum Whole {
    /// It is done. The answer is for the user, as that of [`Mind::carry_out`].
    Ended(Option<News>),
    /// Something of the list could begin before they had finished. The question is dropped, and [`Operator::works`] goes
    /// on with that.
    Overtaken,
}

impl Operator {
    pub fn new(hand: Hand, work: Rc<dyn Work>, back: Rc<dyn TakesBack>, desk: Rc<dyn Desk>) -> Operator {
        Operator { hand, work, back, desk }
    }

    /// Dropping it stops the line under way. If it had anything in hand, one of the next two has to follow. With nothing in
    /// hand they do nothing.
    pub async fn works(&mut self, _mind: &mut Mind) -> Infallible {
        pending().await
    }

    /// All their words are one question, which goes out before anybody knows whether they have finished. Nothing of it runs
    /// or shows before it is `given`: then they have, and it stands in the list as that. Until then dropping it is as if
    /// the model had not been asked, after [`Mind::take_back`].
    pub async fn whole(
        &mut self,
        _mind: &mut Mind,
        _order: Option<Order>,
        _request: Option<&Request>,
        _look: bool,
        _given: &SetOnce<Given>,
    ) -> Whole {
        pending().await
    }

    /// Everything was stopped, for this reason. The reply is closed, and what it still had goes back to the list.
    pub fn breaks_off(&mut self, _mind: &mut Mind, _why: &str) {}

    /// They said something that is for the model, which had asked them something, given them time or left them what only
    /// they can do. The reply is closed. What it was at ends as asked about, and what was behind that goes back to the
    /// list. `asked`: a line waited for their yes or no at that moment. The answer is what the model has to hear with
    /// their words: see [`Request::interrupted`].
    pub fn listens(&mut self, _mind: &mut Mind, _asked: bool) -> Option<&'static str> {
        None
    }

    /// [`Operator::whole`] was dropped after `given` was set, nothing had come of it, and they only go on: it is as if the
    /// model had not been asked. The list hears nothing of that.
    pub fn takes_back(&mut self, _mind: &mut Mind) {}

    /// Whether anything came of the question under way: a line that began, or a word that they saw. It can be read while
    /// the model is at work.
    pub fn has_begun(&self) -> Rc<Cell<bool>> {
        Rc::default()
    }

    /// The user has taken the mouse while they talk. What was under way goes back to the list, and nothing begins in front
    /// of them until they have finished.
    pub fn their_hands(&mut self, _mind: &mut Mind) {}

    /// The model has heard so much of what they said in this order already.
    pub fn has_told(&mut self, _said: &str) {}
}

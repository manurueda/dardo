//! What was pressed to pay and may be paid already, from one request of a session to the next, whoever carries them out.
//! A job and the conversation can be at work side by side, and "what time is it?" said to the one takes nothing away from
//! the other. So each has a copy, and the copies are brought together by the number of each payment: no two have the same,
//! because only whoever has the floor presses anything.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::mem::swap;
use std::rc::Rc;
use std::time::Duration;

use dardo_data::LastPayment;
use dardo_gate::{
    Came, Earlier, Effects, Wanted, is_another_try, is_for_the_rest, is_said_again, is_the_same_order, is_yes_or_no,
    refers_back,
};

use super::{Asked, Pressed};

/// The same order after that is for something else.
const LATE: Duration = Duration::from_secs(60 * 60);

/// As whoever carries out a request knows it.
#[derive(Clone, Default)]
pub struct Open {
    /// What was pressed to pay for what they want now, and is not paid as far as anybody knows.
    pub(super) pressed: Vec<Pressed>,
    /// The same, for what they wanted before that.
    pub(super) before: Vec<Pressed>,
    /// What is in neither of them: it is paid, or they have wanted more than one thing since.
    pub(super) late: Vec<Pressed>,
    /// How many were pressed, with all that is over.
    pub(super) count: usize,
    /// The numbers of those that are over: paid, or not pressed after all. Another copy can still have one.
    pub(super) over: BTreeSet<usize>,
    /// How many requests there were in the session.
    requests: usize,
    /// Which of them this copy is for. One that has none yet goes on with that of the first copy that it takes up.
    pub(super) request: usize,
    /// That one in their words, and what these say of the one before it.
    pub(super) words: String,
    pub(super) refers: Option<Wanted>,
    /// They pressed a button to have it once more. What has a lower number was pressed before that.
    once_more: usize,
    /// How many there were when something was done in an app, the last time.
    acted: usize,
    /// What was done for each that nobody can take back, by the number that
    /// [`AskedFor::of_request`](dardo_gate::AskedFor::of_request) has.
    pub(super) done: BTreeMap<Option<u64>, Effects>,
}

impl Open {
    /// They ask for something, with these words. An answer asks for nothing. `began_early`: it has begun already, and that
    /// was the answer.
    pub(super) fn hears(&mut self, words: &str, began_early: Option<bool>) {
        if is_yes_or_no(words) {
            return;
        }
        let has_acted = began_early.unwrap_or_else(|| self.begins());
        self.words = words.into();
        // "Paga las que faltan" is for the others, and "reinténtalo" for the same.
        let goes_on = refers_back(words) || is_for_the_rest(words);
        self.refers = goes_on.then(|| match is_another_try(words) {
            true => Wanted::Again,
            false => Wanted::More,
        });
        if !goes_on {
            if has_acted {
                self.late.append(&mut self.before);
            }
            self.before.append(&mut self.pressed);
        } else if !has_acted {
            // All that they wanted since was to know what the page says.
            self.goes_back();
        }
    }

    /// Another program asks for something. What they want themselves stays as it is, and so does whether that was done.
    pub(super) fn is_for_another(&mut self) {
        if self.begins() {
            self.acts();
        }
    }

    /// A request of its own. The answer is whether something was done since the one before.
    pub(super) fn begins(&mut self) -> bool {
        let has_acted = self.acted == self.requests;
        self.requests += 1;
        self.request = self.requests;
        self.words.clear();
        self.refers = None;
        has_acted
    }

    /// What they wanted before is what this is about, too.
    pub(super) fn goes_back(&mut self) {
        self.before.append(&mut self.pressed);
        swap(&mut self.before, &mut self.pressed);
    }

    /// They want this very request once more: "Repeat", under what did not work.
    pub(super) fn is_pressed(&mut self) {
        self.once_more = self.count;
    }

    /// Something is done in an app for what they want now.
    pub(super) fn acts(&mut self) {
        self.acted = self.requests;
    }

    /// What was pressed of late, but for what is still open of this request. See [`AskedFor::with_earlier`].
    ///
    /// [`AskedFor::with_earlier`]: dardo_gate::AskedFor::with_earlier
    pub(super) fn earlier(&self) -> Vec<Earlier> {
        let wanted = |it: &Pressed| match self.refers {
            _ if it.request == self.request && it.nth < self.once_more => Wanted::Again,
            _ if it.request == self.request => Wanted::More,
            Some(wanted) => wanted,
            None if is_said_again(&it.words, &self.words) => Wanted::Same,
            None if is_the_same_order(&it.words, &self.words) => Wanted::Alike,
            None => Wanted::Else,
        };
        let of_late = self.before.iter().chain(&self.late).filter(|it| it.at.elapsed() < LATE);
        let mut of_late: Vec<&Pressed> = of_late.collect();
        of_late.sort_by_key(|it| it.nth);
        let earlier = of_late.into_iter().map(|it| Earlier {
            button: it.button.clone().filter(|_| !it.is_a_text),
            payment: it.payment.clone(),
            came: it.came(),
            wanted: wanted(it),
        });
        earlier.collect()
    }

    /// What is known there is known here, too. Of a payment that both have, that copy is the newer one. But what the page
    /// said of it stays said, and the model here has heard what it has heard: the one there is another.
    pub(super) fn takes_up(&mut self, open: &Open) {
        if self.request == 0 {
            self.request = open.request;
            self.words.clone_from(&open.words);
            self.refers = open.refers;
            self.once_more = open.once_more;
        }
        self.over.extend(&open.over);
        for (request, done) in &open.done {
            self.done.entry(*request).or_default().extend(done);
        }
        for (own, others) in [(&mut self.pressed, &open.pressed), (&mut self.before, &open.before)] {
            for newer in others {
                let known = own.iter().position(|it| it.nth == newer.nth);
                let known = known.map(|at| own.remove(at));
                own.push(Pressed {
                    is_told: known.as_ref().is_some_and(|it| it.is_told),
                    refused: newer.refused.or(known.and_then(|it| it.refused)),
                    ..newer.clone()
                });
            }
            own.retain(|it| !self.over.contains(&it.nth));
            own.sort_by_key(|it| it.nth);
        }
        // What was tried again is known by the one that tries it.
        let tries = self.pressed.iter().chain(&self.before);
        let again: BTreeSet<usize> = tries
            .flat_map(|it| &it.tries_again)
            .flat_map(Pressed::numbers)
            .collect();
        self.pressed.retain(|it| !again.contains(&it.nth));
        let now = &self.pressed;
        self.before
            .retain(|it| !again.contains(&it.nth) && now.iter().all(|own| own.nth != it.nth));
        for newer in &open.late {
            match self.late.iter_mut().find(|it| it.nth == newer.nth) {
                Some(known) => known.is_paid |= newer.is_paid,
                None => self.late.push(newer.clone()),
            }
        }
        // Of the others it is known by now that they were not pressed.
        self.late.retain(|it| it.is_paid || !self.over.contains(&it.nth));
        self.count = self.count.max(open.count);
        self.requests = self.requests.max(open.requests);
        self.acted = self.acted.max(open.acted);
    }
}

/// The newest of a session. Whoever begins has it from here.
#[derive(Default)]
pub struct Payments {
    open: RefCell<Open>,
    /// For the session after this one.
    last: Option<Rc<LastPayment>>,
}

impl Payments {
    /// Of a new session. People start Dardo anew, or choose another AI, when nobody knows what came of a payment. The next
    /// one can be the same, and what the last one was is not kept.
    pub fn after(last: Rc<LastPayment>) -> Payments {
        let before = last.age().filter(|age| *age < LATE).map(Pressed::so_long_ago);
        let open = Open {
            count: before.iter().count(),
            late: Vec::from_iter(before),
            ..Open::default()
        };
        Payments {
            open: open.into(),
            last: Some(last),
        }
    }

    /// Something begins for what they `asked`, and `hears` what they said with it. Whatever begins next knows that, too.
    pub fn begin(&self, asked: &Asked, hears: impl FnOnce()) {
        self.known_to(asked);
        hears();
        self.open.replace(asked.leaves_open());
    }

    /// Whoever carries this out knows them now, whoever pressed them.
    pub fn known_to(&self, asked: &Asked) {
        asked.takes_up(&self.open.borrow());
    }

    /// Whoever carries this out knows more of them, and from now on so does whatever begins next.
    pub fn left_by(&self, asked: &Asked) {
        let mut open = self.open.borrow_mut();
        let known = open.count;
        open.takes_up(&asked.leaves_open());
        let mut all = open.pressed.iter().chain(&open.before).chain(&open.late);
        let may_have_paid = all.any(|it| it.nth >= known && it.came() != Came::Nothing);
        if let Some(last) = self.last.as_ref().filter(|_| may_have_paid) {
            last.is_now();
        }
    }
}

/// Lines run for what they `asked` until this is dropped, also when they break off in the middle. Then whatever begins next
/// knows what they have pressed.
pub struct Pressing {
    payments: Rc<Payments>,
    asked: Rc<Asked>,
}

impl Pressing {
    /// Whoever wrote the lines knows first what was pressed before them.
    pub fn begin(payments: &Rc<Payments>, asked: &Rc<Asked>) -> Pressing {
        payments.known_to(asked);
        Pressing {
            payments: payments.clone(),
            asked: asked.clone(),
        }
    }
}

impl Drop for Pressing {
    fn drop(&mut self) {
        self.payments.left_by(&self.asked);
    }
}

#[cfg(test)]
mod tests;

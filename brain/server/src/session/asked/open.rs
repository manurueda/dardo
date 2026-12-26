//! What was pressed to pay and may be paid already, from one request of a session to the next, whoever carries them out.
//! A job and the conversation can be at work side by side, and "what time is it?" said to the one takes nothing away from
//! the other. So each has a copy, and the copies are brought together by the number of each payment: no two have the same,
//! because only whoever has the floor presses anything.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::mem::swap;
use std::rc::Rc;

use dardo_gate::{is_for_the_rest, is_yes_or_no, refers_back};

use super::{Asked, Pressed};

/// As whoever carries out a request knows it.
#[derive(Clone, Default)]
pub struct Open {
    /// What was pressed to pay for what they want now, and is not paid as far as anybody knows.
    pub(super) pressed: Vec<Pressed>,
    /// The same, for what they wanted before that.
    pub(super) before: Vec<Pressed>,
    /// How many were pressed, with all that is over.
    pub(super) count: usize,
    /// The numbers of those that are over: paid, or not pressed after all. Another copy can still have one.
    pub(super) over: BTreeSet<usize>,
    /// How many times they have asked for something.
    requests: usize,
    /// How many that were when something was done in an app, the last time.
    acted: usize,
}

impl Open {
    /// They ask for something, with these words. An answer asks for nothing.
    pub(super) fn hears(&mut self, words: &str) {
        if is_yes_or_no(words) {
            return;
        }
        let has_acted = self.acted == self.requests;
        self.requests += 1;
        if !refers_back(words) && !is_for_the_rest(words) {
            if has_acted {
                self.before.clear();
            }
            self.before.append(&mut self.pressed);
        } else if !has_acted {
            // All that they wanted since was to know what the page says.
            self.goes_back();
        }
    }

    /// What they wanted before is what this is about, too.
    pub(super) fn goes_back(&mut self) {
        self.before.append(&mut self.pressed);
        swap(&mut self.before, &mut self.pressed);
    }

    /// Something is done in an app for what they want now.
    pub(super) fn acts(&mut self) {
        self.acted = self.requests;
    }

    /// What is known there is known here, too. Of a payment that both have, that copy is the newer one. But what the page
    /// said of it stays said, and the model here has heard what it has heard: the one there is another.
    pub(super) fn takes_up(&mut self, open: &Open) {
        self.over.extend(&open.over);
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
        self.count = self.count.max(open.count);
        self.requests = self.requests.max(open.requests);
        self.acted = self.acted.max(open.acted);
    }
}

/// The newest of a session. Whoever begins has it from here.
#[derive(Default)]
pub struct Payments(RefCell<Open>);

impl Payments {
    /// Something begins for what they `asked`, and `hears` what they said with it. Whatever begins next knows that, too.
    pub fn begin(&self, asked: &Asked, hears: impl FnOnce()) {
        self.known_to(asked);
        hears();
        self.0.replace(asked.leaves_open());
    }

    /// Whoever carries this out knows them now, whoever pressed them.
    pub fn known_to(&self, asked: &Asked) {
        asked.takes_up(&self.0.borrow());
    }

    /// Whoever carries this out knows more of them, and from now on so does whatever begins next.
    pub fn left_by(&self, asked: &Asked) {
        self.0.borrow_mut().takes_up(&asked.leaves_open());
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
mod tests {
    use dardo_lines::testing::element;

    use super::*;

    /// These are pressed to pay for it, one after the other.
    fn presses(asked: &Asked, names: &[&str]) {
        for name in names {
            asked.acts();
            asked.presses_to_pay(Some(&element("AXButton", name)));
        }
    }

    /// The names of all that may be paid for what they want now, or was refused.
    fn known(asked: &Asked) -> Vec<String> {
        let open = asked.leaves_open();
        let name = |it: &Pressed| it.button.as_ref().unwrap().name().to_owned();
        open.pressed.iter().map(name).collect()
    }

    /// Two copies side by side, after one payment that both know.
    fn side_by_side() -> [Asked; 2] {
        let first = Asked::default();
        presses(&first, &["Pay water"]);
        let second = Asked::default();
        second.takes_up(&first.leaves_open());
        [first, second]
    }

    #[test]
    fn what_the_one_pressed_is_known_to_the_other() {
        let [first, second] = side_by_side();
        presses(&second, &["Pay gas"]);
        first.takes_up(&second.leaves_open());
        assert_eq!(known(&first), ["Pay water", "Pay gas"]);
        // It has the next number, though it is for another request.
        presses(&first, &["Pay rent"]);
        second.takes_up(&first.leaves_open());
        assert_eq!(known(&second), ["Pay water", "Pay gas", "Pay rent"]);
    }

    /// "What time is it?" is said to the conversation while a job pays.
    #[test]
    fn what_they_say_to_the_one_takes_nothing_from_the_other() {
        let [job, conversation] = side_by_side();
        conversation.hear("what time is it?", true, false);
        assert_eq!(
            (known(&conversation).len(), conversation.can_be_tried_again()),
            (0, true)
        );
        job.takes_up(&conversation.leaves_open());
        assert_eq!(known(&job), ["Pay water"]);
        conversation.takes_up(&job.leaves_open());
        assert_eq!(known(&conversation), ["Pay water"], "once, and for what they want now");
    }

    /// Whichever copy is brought to the other, and also when they have asked for something else since.
    #[test]
    fn what_the_page_said_stays_said() {
        for is_paid in [true, false] {
            for is_newer in [true, false] {
                let [first, second] = side_by_side();
                first.is_answered(is_paid);
                let (from, to) = if is_newer { (&first, &second) } else { (&second, &first) };
                to.takes_up(&from.leaves_open());
                assert_eq!(
                    (known(to).is_empty(), to.was_refused(), to.may_be_paid()),
                    (is_paid, !is_paid, None),
                    "{is_paid}, {is_newer}"
                );
            }
            let [first, second] = side_by_side();
            second.hear("what time is it?", true, false);
            first.is_answered(is_paid);
            second.takes_up(&first.leaves_open());
            assert_eq!(second.can_be_tried_again(), !is_paid);
        }
        // The app says that it did not press that one.
        let [first, second] = side_by_side();
        presses(&first, &["Pay gas"]);
        second.takes_up(&first.leaves_open());
        first.was_not_pressed();
        second.takes_up(&first.leaves_open());
        assert_eq!(known(&second), ["Pay water"]);
    }

    /// The card was declined, and then it was tried again.
    #[test]
    fn what_was_tried_again_is_over_with_that_try() {
        let [first, second] = side_by_side();
        first.is_answered(false);
        presses(&first, &["Try again"]);
        second.takes_up(&first.leaves_open());
        assert_eq!(
            (known(&second), second.was_refused()),
            (vec!["Try again".into()], false)
        );
        first.is_answered(true);
        second.takes_up(&first.leaves_open());
        assert!(known(&second).is_empty());
    }

    /// The model that goes on with it is another one than the one that has heard it.
    #[test]
    fn each_model_hears_once_that_it_may_be_paid() {
        let button = element("AXButton", "Pay water");
        let [first, second] = side_by_side();
        let third = Asked::default();
        for asked in [&first, &second, &third] {
            asked.takes_up(&first.leaves_open());
            assert!(asked.may_be_paid_by(&button));
        }
        for asked in [&first, &second, &third] {
            asked.takes_up(&first.leaves_open());
            assert!(!asked.may_be_paid_by(&button), "it has heard that");
        }
    }

    /// "Pay the bill", and nobody knows what came of it.
    #[test]
    fn whatever_begins_next_knows_what_may_be_paid() {
        // `acts`: something is done for it. `is_known`: that one is still what they want.
        for (requests, is_known, is_open) in [
            (&[("yes", true)][..], true, true),
            (&[("try it", true)], true, true),
            (&[("open the calendar", true)], false, true),
            (&[("open the calendar", true), ("try it", false)], false, true),
            (&[("open the calendar", true), ("read my mail", false)], false, false),
            // That was read to them, and nothing was done.
            (&[("what does it say?", false), ("read it to me", false)], false, true),
            (&[("what does it say?", false), ("then try it", false)], true, true),
            (
                &[
                    ("open the calendar", true),
                    ("what time is it?", false),
                    ("try it", false),
                ],
                false,
                false,
            ),
        ] {
            let payments = Rc::new(Payments::default());
            let request = |words: &str, acts: bool, pays: &[&str]| {
                let asked = Rc::new(Asked::default());
                payments.begin(&asked, || asked.asks_anew(words));
                let _pressing = Pressing::begin(&payments, &asked);
                if acts {
                    asked.acts();
                }
                presses(&asked, pays);
                asked
            };
            let mut last = request("pay the bill", true, &["Pay"]);
            for &(words, acts) in requests {
                last = request(words, acts, &[]);
            }
            assert_eq!(
                (last.was_pressed(), last.can_be_tried_again()),
                (is_known, is_open),
                "{requests:?}"
            );
        }
    }

    /// The conversation did something long ago, and what they typed since was only a question.
    #[test]
    fn only_what_was_done_since_they_asked_last_ends_it() {
        let payments = Payments::default();
        let hears = |asked: &Asked, words: &str| payments.begin(asked, || asked.asks_anew(words));
        let conversation = Asked::default();
        hears(&conversation, "open the calendar");
        conversation.acts();
        payments.left_by(&conversation);
        let typed = Asked::default();
        hears(&typed, "pay the bill");
        presses(&typed, &["Pay"]);
        payments.left_by(&typed);
        hears(&Asked::default(), "what does it say?");
        hears(&conversation, "and further down?");
        assert!(conversation.can_be_tried_again());
    }

    /// "Try again" says itself what it is about, whatever they have asked for since.
    #[test]
    fn a_button_that_tries_again_is_about_the_payment_before() {
        let asked = Asked::default();
        presses(&asked, &["Pay"]);
        asked.hear("press the blue one", true, false);
        asked.comes_back_to(&element("AXButton", "Pay"));
        assert_eq!(asked.may_be_paid(), None, "that can be another bill");
        asked.comes_back_to(&element("AXButton", "Try again"));
        assert_eq!(asked.may_be_paid().as_deref(), Some("Pay"));
    }
}

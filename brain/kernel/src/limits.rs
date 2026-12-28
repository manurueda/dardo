//! How much is used of the plan that the model runs on. Whoever hears it says it
//! here, and a session tells it to an app whose user wants to see it. Of the others
//! it is only known when they have no more.

use std::future::pending;
use std::sync::Arc;

use dardo_protocol::brain::Limits;
use dardo_providers::{Provider, Trouble, all};
use tokio::sync::watch::{Receiver, Sender};

use crate::model::ModelError;

/// One for all who think in a brain, on whatever thread they are. It keeps nothing
/// that nobody follows.
#[derive(Debug, Clone)]
pub struct LimitsNow {
    known: Arc<Sender<Option<Limits>>>,
    last: Arc<Sender<LastQuestion>>,
    /// It changes when the plan is another one.
    plan: Arc<Sender<()>>,
}

/// What came of the last question to a model. Its number makes it another one, whatever came of that.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LastQuestion {
    number: u64,
    /// It had no answer, since this is.
    pub used_up: Option<UsedUp>,
}

/// What is used up for the day has more on the next, and nobody says at what hour. So it is asked again after so many
/// seconds.
const AN_HOUR: u64 = 3600;

/// What there is no more of for now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsedUp {
    /// Their plan of Claude, whose limits are said here.
    ThePlan,
    /// What somebody else gives them. `wait`: the seconds until it is worth asking again, if anybody knows. No time to
    /// tell the user.
    Other { of: &'static str, wait: Option<u64> },
}

impl UsedUp {
    /// Whose it is, for a sentence about it.
    pub fn of(self) -> &'static str {
        match self {
            UsedUp::ThePlan => "Claude",
            UsedUp::Other { of, .. } => of,
        }
    }

    /// They pay for it by the month. A key has limits of its own, and is none.
    pub fn is_a_plan(self) -> bool {
        let is_one = |provider: &Provider| provider.name == self.of() && provider.is_a_plan();
        self == UsedUp::ThePlan || all().any(is_one)
    }
}

/// The plan that somebody began with. Another account may sign in while they go on.
#[derive(Debug, Clone)]
pub struct ThisPlan(Receiver<()>);

impl LimitsNow {
    /// What is known now, and then each time that somebody says it. `None`: nobody has
    /// said anything.
    pub fn follow(&self) -> Receiver<Option<Limits>> {
        self.known.subscribe()
    }

    /// Whether anybody wants to know it.
    pub fn is_followed(&self) -> bool {
        self.known.receiver_count() > 0
    }

    pub fn say(&self, limits: Limits) {
        // It fails, and forgets it, when nobody follows.
        let _ = self.known.send(Some(limits));
    }

    /// A model of the plan has answered. `false`: it did not, since the plan has no more. How much is used does not say
    /// that: 99.1 percent are 100 for people, and whoever pays for more than the plan goes on after it.
    pub fn answers(&self, yes: bool) {
        self.ends((!yes).then_some(UsedUp::ThePlan));
    }

    /// What came from a model of somebody else. What else went wrong there says nothing of this.
    pub fn another<T>(&self, came: &Result<T, ModelError>) {
        match came {
            Ok(_) => self.ends(None),
            Err(e) => {
                if let Some(&Trouble::NoMore { of, wait }) = e.trouble() {
                    let wait = wait.or_else(|| e.is_for_the_day().then_some(AN_HOUR));
                    self.ends(Some(UsedUp::Other { of, wait }));
                }
            }
        }
    }

    fn ends(&self, used_up: Option<UsedUp>) {
        self.last.send_modify(|last| {
            last.number += 1;
            last.used_up = used_up;
        });
    }

    pub fn last_question(&self) -> LastQuestion {
        *self.last.borrow()
    }

    pub fn this_plan(&self) -> ThisPlan {
        ThisPlan(self.plan.subscribe())
    }

    /// They have signed in, maybe with another account: nothing is known of its plan until somebody says it.
    pub fn forget(&self) {
        self.clear();
        self.plan.send_replace(());
    }

    /// Whoever followed them does so no more. Others may.
    pub fn let_go(&self) {
        if !self.is_followed() {
            self.clear();
        }
    }

    fn clear(&self) {
        self.known.send_replace(None);
        self.answers(true);
    }
}

impl ThisPlan {
    /// They have signed in since. A program that began before goes on with the account of then for a while.
    pub fn is_over(&self) -> bool {
        self.0.has_changed().unwrap_or(false)
    }

    /// Waits for that, and is the next plan from then on.
    pub async fn ends(&mut self) {
        if self.0.changed().await.is_err() {
            pending().await
        }
    }
}

impl Default for LimitsNow {
    fn default() -> LimitsNow {
        LimitsNow {
            known: Arc::new(Sender::new(None)),
            last: Arc::new(Sender::new(LastQuestion::default())),
            plan: Arc::new(Sender::new(())),
        }
    }
}

#[cfg(test)]
mod tests {
    use dardo_protocol::brain::Limit;
    use futures_util::FutureExt;

    use super::*;

    #[test]
    fn it_keeps_only_what_somebody_follows() {
        let week = |percent| Limits {
            at: 1_790_000_000.0,
            all: vec![Limit {
                hours: 168,
                percent,
                until: 1_790_300_000.0,
            }],
        };
        let limits = LimitsNow::default();
        limits.say(week(5));
        assert_eq!(*limits.follow().borrow(), None, "nobody wanted to know it");
        let mut heard = limits.follow();
        limits.clone().say(week(94));
        assert!(heard.has_changed().unwrap());
        assert_eq!(*heard.borrow_and_update(), Some(week(94)));
        assert_eq!(
            *limits.follow().borrow(),
            Some(week(94)),
            "whoever comes later has it too"
        );
        limits.let_go();
        assert_eq!(*heard.borrow(), Some(week(94)), "somebody else follows it");
        limits.forget();
        assert_eq!(*heard.borrow_and_update(), None);
        limits.say(week(95));
        drop(heard);
        limits.let_go();
        assert_eq!(*limits.follow().borrow(), None);
    }

    #[test]
    fn a_plan_is_over_once_they_have_signed_in() {
        let limits = LimitsNow::default();
        let mut before = limits.this_plan();
        limits.answers(false);
        limits.let_go();
        assert!(!before.is_over(), "nobody has signed in");
        limits.clone().forget();
        assert!(before.is_over() && !limits.this_plan().is_over());
        assert!(before.ends().now_or_never().is_some());
        assert!(
            !before.is_over() && before.ends().now_or_never().is_none(),
            "it is the next one now"
        );
    }

    #[test]
    fn everybody_knows_that_the_plan_has_no_more_until_a_model_answers() {
        let limits = LimitsNow::default();
        let other = limits.clone();
        let asked = |yes| {
            let before = other.last_question();
            limits.answers(yes);
            let last = other.last_question();
            assert!(last != before, "it is another question");
            last.used_up.is_some()
        };
        assert_eq!(other.last_question().used_up, None);
        assert_eq!(
            [false, false, true, true, false].map(asked),
            [true, true, false, false, true]
        );
        // They have signed in with another account.
        limits.forget();
        assert_eq!(other.last_question().used_up, None);
    }

    #[test]
    fn whoever_has_no_more_is_named_with_when_there_is() {
        let limits = LimitsNow::default();
        let no_more = |wait| ModelError::other("HTTP 429").means(Trouble::NoMore { of: "Groq", wait });
        let asked = |came: Result<&str, ModelError>| {
            let before = limits.last_question();
            limits.another(&came);
            let last = limits.last_question();
            (last != before).then_some(last.used_up)
        };
        for wait in [Some(7200), None] {
            let groq = UsedUp::Other { of: "Groq", wait };
            assert_eq!(asked(Err(no_more(wait))), Some(Some(groq)));
            assert_eq!(groq.of(), "Groq");
            assert_eq!(asked(Err(ModelError::network("nobody is there"))), None);
        }
        let today = ModelError::status(429, Some(f64::INFINITY), "a day");
        let today = today.means(Trouble::NoMore { of: "Groq", wait: None });
        let wait = Some(AN_HOUR);
        assert_eq!(asked(Err(today)), Some(Some(UsedUp::Other { of: "Groq", wait })));
        assert_eq!(asked(Ok("press tab\n")), Some(None));
    }
}

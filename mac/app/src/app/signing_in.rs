//! Nobody is signed in to whoever thinks, and their request ended with that. The card that says so has a button, which
//! opens their browser: no page of ours comes over what they are doing.

use dardo_providers::Provider;
use dardo_stage::{Icon, Touch, Way};
use futures_util::stream::once;

use super::{App, Errand, then};
use crate::ports::Why;

/// As they were told of it.
pub(super) struct SignedOut {
    /// Whose plan it is.
    plan: &'static Provider,
    /// What asks them for it, and all that the card says.
    asks: String,
    says: String,
}

impl App {
    pub(super) fn tell_to_sign_in(&mut self, plan: &'static Provider, asks: String, tried: Vec<String>) {
        let says = asks.clone();
        self.shows_to_sign_in(SignedOut { plan, asks, says }, tried);
    }

    fn shows_to_sign_in(&mut self, card: SignedOut, tried: Vec<String>) {
        self.evidence().fails(&card.says, &tried, false);
        self.reads(&card.says);
        let signs_in = Way {
            says: self.shown().first_steps.sign_in.into(),
            icon: Icon::Person,
            press: Touch::SignIn,
        };
        self.show.failed(card.says.clone(), vec![signs_in]);
        self.signed_out = Some(card);
    }

    /// They pressed the button, or said what is on it.
    pub(super) fn sign_in_from_the_card(&mut self) {
        let (Some(SignedOut { plan, .. }), Some(thinker)) = (&self.signed_out, &self.thinker) else {
            return;
        };
        let plan = *plan;
        let step = self.ports.brains.sign_in(plan, thinker.config.clone());
        let news = async move {
            let done = step.await;
            then(move |app| app.has_signed_in(plan, done))
        };
        // Whoever asks once more has lost the page of before, also the one that the key of this plan has opened.
        self.errands.cancel(&Errand::Brings(plan.id));
        self.errands.start(Errand::Browser(plan.id), once(news));
        // The card has said what is on that page.
        self.show.stage.user_begins();
    }

    fn has_signed_in(&mut self, plan: &'static Provider, done: Result<(), Why>) {
        match done {
            Ok(()) => {
                self.needs_no_card_for(plan);
                // They may be somebody else now.
                self.forget_limits();
                self.look_at_models();
            }
            Err(why) => {
                if let Some(card) = self.takes_its_card(plan) {
                    let texts = self.tongue.texts();
                    // Only why it did not work now, however often they try.
                    let says = texts.writing.sentences(&why(texts), &card.asks);
                    self.shows_to_sign_in(SignedOut { says, ..card }, vec![]);
                }
            }
        }
    }

    /// They have signed in to this plan, on whichever page.
    pub(super) fn needs_no_card_for(&mut self, plan: &Provider) {
        if let Some(card) = self.takes_its_card(plan) {
            // They have asked for something meanwhile, and it has come back.
            self.show.stage.works_after_all(&card.says);
        }
    }

    /// The card that asks them to sign in to this one. The app forgets it.
    fn takes_its_card(&mut self, plan: &Provider) -> Option<SignedOut> {
        self.signed_out.take_if(|card| card.plan.id == plan.id)
    }
}

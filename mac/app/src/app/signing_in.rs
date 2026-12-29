//! Nobody is signed in to whoever thinks, and their request ended with that. The card that says so has a button, which
//! opens their browser: no page of ours comes over what they are doing.

use dardo_providers::Provider;
use futures_util::stream::once;

use super::{App, Errand, then};
use crate::ports::Why;

/// As they were told of it.
pub(super) struct SignedOut {
    /// Whose plan it is.
    plan: &'static Provider,
    says: String,
}

impl App {
    pub(super) fn tell_to_sign_in(&mut self, plan: &'static Provider, says: String, tried: Vec<String>) {
        self.evidence().fails(&says, &tried);
        self.reads(&says);
        self.show.signed_out(says.clone(), tried);
        self.signed_out = Some(SignedOut { plan, says });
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
                if let Some(says) = self.takes_its_card(plan) {
                    let texts = self.tongue.texts();
                    let says = texts.writing.sentences(&why(texts), &says);
                    self.tell_to_sign_in(plan, says, vec![]);
                }
            }
        }
    }

    /// They have signed in to this plan, on whichever page.
    pub(super) fn needs_no_card_for(&mut self, plan: &Provider) {
        if let Some(says) = self.takes_its_card(plan) {
            // They have asked for something meanwhile, and it has come back.
            self.show.stage.works_after_all(&says);
        }
    }

    /// What the card says that asks them to sign in to this one. The app forgets it.
    fn takes_its_card(&mut self, plan: &Provider) -> Option<String> {
        let card = self.signed_out.take_if(|card| card.plan.id == plan.id)?;
        Some(card.says)
    }
}

//! Who pays for the model. People sign in with another account in a terminal, and nobody tells the app.

use dardo_kernel::Account;
use dardo_kernel::config::split_spec;
use futures_util::stream::once;

use super::{App, Errand, then};
use crate::ports::Provider;

impl App {
    /// They are about to read who it is. What is known is there at once, and what it is now a moment later.
    pub(super) fn look_at_account(&mut self) {
        // A look at all of them says it, too.
        if !self.asks_claude_code() || self.errands.is_under_way(&Errand::Providers) {
            return;
        }
        let Some(thinker) = &self.thinker else { return };
        let providers = self.ports.brains.providers(thinker.config.clone());
        let news = async move {
            let providers = providers.await;
            then(move |app| match app.open.is_some() {
                // Nobody is signed in between two accounts, and a "no" can be wrong, as from a keychain that is
                // locked. What works is not ended for it: the next answer that fails asks again.
                true => app.knows_accounts(&providers),
                false => app.knows_models(providers),
            })
        };
        self.errands.start(Errand::Providers, once(news));
    }

    /// `providers`: as they are now.
    pub(super) fn knows_models(&mut self, providers: Vec<Provider>) {
        self.view.providers = providers;
        self.follow_account();
    }

    /// Who is signed in, and nothing of what stops them.
    fn knows_accounts(&mut self, providers: &[Provider]) {
        for one in &mut self.view.providers {
            let now = providers.iter().find(|now| now.vendor == one.vendor);
            one.account = now.and_then(|now| now.account.clone());
        }
        self.follow_account();
    }

    /// Claude Code goes on with the account that it began with, and what it said of the plan is about that one.
    fn follow_account(&mut self) {
        let Some(account) = self.account_of("claude-code").cloned() else {
            return;
        };
        let before = self.payer.replace(account);
        if before.is_some() && before != self.payer {
            self.forget_limits();
        }
    }

    /// Of those who think now. `None`: nobody is signed in, or it is not known who.
    pub(super) fn account(&self) -> Option<&Account> {
        let mut models = self.models().into_iter().flatten();
        models.find_map(|model| self.account_of(&split_spec(model).0))
    }

    fn account_of(&self, vendor: &str) -> Option<&Account> {
        let mut providers = self.view.providers.iter();
        providers.find(|one| one.vendor == vendor)?.account.as_ref()
    }
}

//! Whoever is to think may lack something first: a program, which comes when they want it, and that they sign in there.
//! Both are between them and whoever makes that one.

use dardo_language::Texts;
use dardo_providers::{Pick, Provider, all, find};
use futures_util::future::{LocalBoxFuture, ready};
use futures_util::stream::once;

use super::{App, Errand, then};
use crate::claude::{Brings, Missing};
use crate::notice::Notice;
use crate::ports::Why;
use crate::view::{Fix, Problem, Thinks};

/// What did not come, for whom, and why.
pub(super) struct NotHere {
    of: &'static str,
    missing: Missing,
    why: Why,
}

impl App {
    /// This one is to think. What it lacks comes first, as they want it now.
    pub(super) fn bring(&mut self, provider: &'static Provider) {
        if self.thinker.is_none() {
            return self.takes_nobody(provider);
        }
        self.wanted = Some(provider);
        match self.missing_of(provider) {
            Some(Missing::Program) if !self.comes(provider) => {
                let install = self.ports.brains.install_claude();
                self.lets_come(Some(Missing::Program), provider, install);
            }
            // Their browser opens once more: nobody knows whether they still have that page.
            Some(Missing::SignIn) => self.sign_in(provider),
            Some(Missing::Program) => {}
            // They have seen that something is, and the app may have looked before that.
            None => self.lets_come(None, provider, Box::pin(ready(Ok(())))),
        }
    }

    fn sign_in(&mut self, provider: &'static Provider) {
        let Some(thinker) = &self.thinker else { return };
        let sign_in = self.ports.brains.sign_in(provider, thinker.config.clone());
        // One page at a time: a card may have opened the one of before.
        self.errands.cancel(&Errand::Browser(provider.id));
        self.lets_come(Some(Missing::SignIn), provider, sign_in);
    }

    /// `what`: `None`, nothing does, and it only looks what is missing now.
    fn lets_come(
        &mut self,
        what: Option<Missing>,
        provider: &'static Provider,
        step: LocalBoxFuture<'static, Result<(), Why>>,
    ) {
        let Some(thinker) = &self.thinker else { return };
        let (brains, config) = (self.ports.brains.clone(), thinker.config.clone());
        self.not_here = None;
        let news = async move {
            let done = step.await;
            let providers = brains.providers(config).await;
            then(move |app| {
                app.knows_models(providers);
                app.errands.cancel(&Errand::Brings(provider.id));
                match done {
                    Ok(()) => {
                        // They may be somebody else now.
                        if what.is_some() {
                            app.forget_limits();
                        }
                        if what == Some(Missing::SignIn) {
                            app.needs_no_card_for(provider);
                        }
                        app.has_come(what, provider);
                    }
                    Err(why) => app.did_not_come(provider, why),
                }
            })
        };
        self.errands.start(Errand::Brings(provider.id), once(news));
    }

    fn has_come(&mut self, what: Option<Missing>, provider: &'static Provider) {
        let is_wanted = self.wanted.is_some_and(|wanted| wanted.id == provider.id);
        match self.missing_of(provider) {
            // They have pressed another key since, and nothing opens for this one.
            _ if !is_wanted => {}
            // Whoever had the program before may still be signed in to it.
            Some(Missing::SignIn) if what != Some(Missing::SignIn) => self.sign_in(provider),
            Some(Missing::Program) if what.is_none() => self.bring(provider),
            Some(_) => {}
            None => self.takes_if_wanted(provider),
        }
        // What stands under the keys of the others goes by this.
        if !self.view.offers.is_empty() {
            self.look_at_offers();
        }
    }

    /// Unless they have pressed another key since, or this one thinks anyway.
    fn takes_if_wanted(&mut self, provider: &'static Provider) {
        let is_wanted = self.wanted.take_if(|wanted| wanted.id == provider.id).is_some();
        let thinks = |now: Thinks| now.provider.id == provider.id;
        if is_wanted && !self.who_thinks().is_some_and(thinks) {
            self.take(Pick::of(provider));
        }
    }

    /// The page with the keys says why.
    fn did_not_come(&mut self, provider: &'static Provider, why: Why) {
        let Some(missing) = self.missing_of(provider) else {
            return;
        };
        // That nobody signed in is no failure of anything.
        if missing == Missing::Program {
            let shown = self.shown();
            let what = shown.claude.did_not_come(&why(shown));
            self.evidence().fails_in_passing(&what);
        }
        self.not_here = Some(NotHere {
            of: provider.id,
            missing,
            why,
        });
    }

    /// What is on its way, and what did not come.
    pub(super) fn brings(&self) -> Vec<Brings> {
        let one = |provider: &'static Provider| {
            let missing = self.missing_of(provider)?;
            let trouble = self.why_not_here(provider.id, missing);
            (trouble.is_some() || self.comes(provider)).then_some(Brings {
                provider,
                missing,
                trouble,
            })
        };
        plans().filter_map(one).collect()
    }

    /// They may have brought it by themselves since: the next step did not fail.
    fn why_not_here(&self, of: &str, missing: Missing) -> Option<String> {
        let not_here = self.not_here.as_ref()?;
        (not_here.of == of && not_here.missing == missing).then(|| (not_here.why)(self.shown()))
    }

    /// Whoever has to think, or to answer in Live, lacks something that can be brought.
    pub(super) fn lacks_something(&self, texts: &Texts) -> Option<Problem> {
        let who = self.not_ready()?;
        let (missing, provider) = (who.missing?, find(&who.vendor)?);
        let notice = if provider.id == "claude-code" {
            let why = self.why_not_here(provider.id, missing);
            let short = match missing {
                Missing::Program => texts.claude.is_missing,
                Missing::SignIn => texts.claude.is_signed_out,
            };
            let full = missing.of_claude(self.comes(provider), why.as_deref(), &texts.claude);
            Notice::new(short, full)
        } else {
            let short = texts.notices.not_ready(&who.name);
            Notice::new(&short, who.problem.as_ref()?.told(texts))
        };
        Some(Problem {
            notice,
            fix: Fix::Bring(missing),
        })
    }

    /// Of those who have to think now, or to answer in Live.
    pub(super) fn is_missing(&self) -> Option<Missing> {
        self.not_ready()?.missing
    }

    pub(super) fn missing_of(&self, provider: &Provider) -> Option<Missing> {
        let mut known = self.view.providers.iter();
        known.find(|one| one.vendor == provider.id)?.missing
    }

    /// Nobody would want an update now.
    pub(super) fn brings_something(&self) -> bool {
        let signs_in = |provider: &Provider| self.errands.is_under_way(&Errand::Browser(provider.id));
        plans().any(|provider| self.comes(provider) || signs_in(provider))
    }

    fn comes(&self, provider: &Provider) -> bool {
        self.errands.is_under_way(&Errand::Brings(provider.id))
    }
}

fn plans() -> impl Iterator<Item = &'static Provider> {
    all().filter(|provider| provider.is_a_plan())
}

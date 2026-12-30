//! Who thinks for the user: they look at everybody who could, and take one. The one
//! before goes on until somebody else has said a word.

use dardo_kernel::config::{is_loopback_url, split_spec};
use dardo_kernel::egress::is_off;
use dardo_kernel::recipient::recipients;
use dardo_providers::{NotOpen, Pick, Provider, Trouble, find};
use futures_util::stream::once;

use super::session::Broken;
use super::{App, Errand, then};
use crate::notice::Notice;
use crate::view::{Taken, Thinks};

impl App {
    pub(super) fn who_thinks(&self) -> Option<Thinks> {
        let thinker = self.thinker.as_ref()?;
        let (vendor, model) = split_spec(&thinker.config.provider);
        let provider = find(&vendor)?;
        let address = thinker.config.address_of(provider).unwrap_or_default();
        let is_here = is_loopback_url(&address);
        // Nobody knows it before they have been asked what they lack.
        let is_known = !self.view.providers.is_empty();
        is_known.then(|| Thinks {
            provider,
            model: model.into(),
            address: if provider.address() == Some(&address) {
                String::new()
            } else {
                address
            },
            is_here,
            can: thinker.brain.is_ok() && self.is_not_ready(&thinker.config.provider).is_none(),
            missing: self.missing_of(provider),
        })
    }

    /// How each of them stands with the user now.
    pub(super) fn look_at_offers(&mut self) {
        let Some(thinker) = &self.thinker else { return };
        let offers = self.ports.brains.offers(thinker.config.clone());
        let news = async move {
            let offers = offers.await;
            then(move |app| app.view.offers = offers)
        };
        self.errands.start(Errand::Offers, once(news));
    }

    /// The models of one, with what they typed of it so far.
    pub(super) fn look_at_models_of(&mut self, pick: Pick) {
        let Some(thinker) = &self.thinker else { return };
        self.view.models = None;
        let models = self.ports.brains.models(pick, thinker.config.clone());
        let news = async move {
            let models = models.await;
            then(move |app| app.view.models = Some(models))
        };
        self.errands.start(Errand::ModelsOfOne, once(news));
    }

    pub(super) fn take(&mut self, pick: Pick) {
        let is_the_same = self.thinks_already(&pick);
        let Some(thinker) = &self.thinker else {
            return self.takes_nobody(pick.provider);
        };
        self.wanted = None;
        self.takes += 1;
        self.view.taken = Some(Taken {
            nth: self.takes,
            provider: pick.provider,
            end: None,
        });
        let take = self.ports.brains.take(pick, thinker.config.clone());
        let news = async move {
            let end = take.await;
            then(move |app| app.is_taken(end, is_the_same))
        };
        self.errands.start(Errand::Take, once(news));
    }

    /// They have pressed a key, and whom they want goes into their settings file. If that had a mistake, they may have
    /// mended it since.
    pub(super) async fn reads_their_file(&mut self) {
        if self.thinker.is_none() {
            self.mind.again();
            let news = self.mind.next().await;
            self.thinks(news).await;
        }
    }

    /// Nobody can be written into a settings file with a mistake.
    pub(super) fn takes_nobody(&mut self, provider: &'static Provider) {
        let Some(Broken::SettingsFile(why)) = &self.broken else {
            return;
        };
        let trouble = Trouble::NotKept {
            of: provider.name,
            why: NotOpen::Says(why.clone()),
        };
        self.wanted = None;
        self.takes += 1;
        self.view.taken = Some(Taken {
            nth: self.takes,
            provider,
            end: Some(Err(trouble)),
        });
    }

    /// They have pressed the key of whoever thinks, to see whether that one still can. Where nobody talks with them yet,
    /// that one does from then on, and has to begin again for it.
    fn thinks_already(&self, pick: &Pick) -> bool {
        let is_it = |now: &Thinks| {
            now.can && now.provider.id == pick.provider.id && now.model == pick.model && now.address == pick.address
        };
        let talks = self
            .thinker
            .as_ref()
            .is_some_and(|thinker| !is_off(&thinker.config.live_provider));
        let is_as_before = pick.key.is_empty() && self.view.problem.is_none() && talks;
        is_as_before && self.who_thinks().as_ref().is_some_and(is_it)
    }

    /// Whoever is still asked for a word need not say it.
    pub(super) fn stay(&mut self) {
        self.errands.cancel(&Errand::Take);
        self.wanted = None;
        self.view.taken.take_if(|taken| taken.end.is_none());
    }

    /// `is_the_same`: that one thought before, and nothing that goes on ends for a word.
    fn is_taken(&mut self, end: Result<(), Trouble>, is_the_same: bool) {
        if end.is_ok() && !is_the_same {
            // Their settings file says from now on who it is, and what an older version
            // of the app wrote down would count before that.
            self.change(|settings| settings.model = None);
            self.took = self.view.taken.as_ref().map(|taken| taken.provider);
            self.knows_that_they_can();
            self.mind.again();
        }
        if let Some(taken) = &mut self.view.taken {
            taken.end = Some(end);
        }
    }

    /// They have said a word: whatever they lacked when the app looked last is here.
    fn knows_that_they_can(&mut self) {
        let Some(took) = self.took else { return };
        let mut known = self.view.providers.iter_mut();
        if let Some(one) = known.find(|one| one.vendor == took.id) {
            (one.problem, one.missing) = (None, None);
        }
    }

    /// They have just pressed the key of this one: whoever had agreed to somebody before agrees to them, too. Somebody new
    /// reads first what is sent.
    pub(super) fn agree_to_whom_they_took(&mut self) {
        let Some(thinker) = &self.thinker else { return };
        let (model, config) = (&*thinker.config.provider, &thinker.config);
        let thinks = find(&split_spec(model).0);
        if self
            .took
            .take_if(|took| thinks.is_some_and(|now| now.id == took.id))
            .is_none()
        {
            return;
        }
        let to = recipients([model], config);
        self.change(|settings| {
            if let Some(agreed) = &mut settings.agreed {
                agreed.extend(to);
            }
        });
    }

    pub(super) fn forget_key(&mut self, provider: &'static Provider) {
        let forgotten = self.ports.brains.forget_key(provider);
        let news = async move {
            let forgotten = forgotten.await;
            then(move |app| match forgotten {
                Ok(()) => app.mind.again(),
                Err(why) => app.notify(&Notice::line(&why)),
            })
        };
        self.errands.start(Errand::ForgetKey, once(news));
    }
}

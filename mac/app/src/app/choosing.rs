//! Who thinks for the user: they look at everybody who could, and take one. The one
//! before goes on until somebody else has said a word.

use std::rc::Rc;

use dardo_kernel::Config;
use dardo_kernel::config::{Refused, is_loopback_url, split_spec};
use dardo_kernel::egress::is_off;
use dardo_kernel::recipient::recipients;
use dardo_providers::{Kept, NotOpen, Pick, Provider, Trouble, Wanted, find};
use futures_util::stream::{once, unfold};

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
            effort: thinker.config.effort_of(provider).map(String::from),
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

    /// What there is to choose of whoever thinks.
    pub(super) fn look_at_choices(&mut self) {
        let Some(thinker) = &self.thinker else { return };
        let choices = self.ports.brains.choices(thinker.config.clone());
        let news = async move {
            let choices = choices.await;
            then(move |app| app.view.choices = Some(choices))
        };
        self.errands.start(Errand::Choices, once(news));
    }

    /// Once somebody else thinks. The same one has the same ones, and nothing moves on the page.
    pub(super) fn forget_choices(&mut self) {
        let before = self.view.thinker.as_ref().map(|now| now.provider.id);
        let now = self.who_thinks().map(|now| now.provider.id);
        if before != now {
            self.errands.cancel(&Errand::Choices);
            self.view.choices = None;
        }
    }

    /// Another model of whoever thinks, or another effort. It holds from the next order on, and what is under way
    /// ends with the one that it began with.
    pub(super) fn choose(&mut self, wanted: &Wanted) {
        let Some(thinker) = &self.thinker else { return };
        let kept = wanted.kept(self.view.choices.as_deref().unwrap_or_default());
        let mut config = Config::clone(&thinker.config);
        config.choose(wanted.provider, &kept);
        if let Err(why) = self.keeps(wanted.provider, &kept, &config) {
            return self.notify(&Notice::failed(self.shown().notices.settings_not_saved, &why));
        }
        config.tell();
        self.thinks_with(config);
        if kept.model.is_some() {
            // Whoever hands on what they get hands it to another company with another model.
            self.took = Some(wanted.provider);
            self.agree_to_whom_they_took();
        }
    }

    /// Into their settings file. An older version of the app wrote down whom they chose, and that would count
    /// before a model there.
    fn keeps(&mut self, provider: &Provider, kept: &Kept, config: &Config) -> Result<(), String> {
        self.ports.brains.keep(provider, kept, config)?;
        if kept.model.is_some() {
            self.mind.leaves_model();
            self.change(|settings| settings.model = None);
        }
        Ok(())
    }

    /// The same brain, with these settings from now on.
    fn thinks_with(&mut self, config: Config) {
        if let Some(thinker) = &mut self.thinker {
            thinker.config = Rc::new(config);
        }
    }

    /// The model that they chose may not be theirs, or be gone. Whoever thinks finds that out, and says who goes on.
    pub(super) fn follow_refused(&mut self) {
        // It is one for every brain that begins, and its last news may still have to be told.
        if self.errands.is_under_way(&Errand::Refused) {
            return;
        }
        let Some(thinker) = &self.thinker else { return };
        let told: Vec<Refused> = vec![];
        let news = unfold((thinker.config.chosen.follow(), told), async |(mut news, told)| {
            news.changed().await.ok()?;
            let refused = news.borrow_and_update().refused.clone();
            // They stay there while the user chooses something else.
            let last = refused.last().filter(|last| !told.contains(last)).cloned();
            Some((then(move |app| app.gives_way(last)), (news, refused)))
        });
        self.errands.start(Errand::Refused, news);
    }

    /// `None`: they have chosen another one, and nobody has refused it.
    fn gives_way(&mut self, last: Option<Refused>) {
        let Some((refused, thinker)) = last.zip(self.thinker.as_ref()) else {
            return;
        };
        let called = refused.name();
        let Refused {
            of,
            model,
            instead,
            is_gone,
        } = refused;
        let named = self.view.choices.iter().flatten().find(|choice| choice.id == model);
        let name = named.map_or(called, |choice| choice.name.clone());
        let told = self.shown().who_thinks.goes_on_with(&name, &instead.name);
        let mut config = Config::clone(&thinker.config);
        // Otherwise it would be tried and refused at each start. One that they lack, or only for now, stays in their
        // settings as they wrote it.
        let was_chosen = is_gone && config.models.get(&of).is_some_and(|chosen| *chosen == model);
        if let Some(provider) = find(&of).filter(|_| was_chosen) {
            let effort = config.efforts.get(&of).cloned().unwrap_or_default();
            let kept = Kept {
                model: Some(String::new()),
                effort,
            };
            config.choose(provider, &kept);
            // Whoever reads that sentence can do nothing about their file.
            let _ = self.keeps(provider, &kept, &config);
        }
        // Who goes on is who thinks, on the page as well.
        self.thinks_with(config.now());
        self.mention(&Notice::line(&told));
        self.look_at_choices();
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
        } else if end.is_ok() && self.view.choices.is_some() {
            // It may have been closed until now, and then it said nothing of its models.
            self.look_at_offers();
            self.look_at_choices();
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

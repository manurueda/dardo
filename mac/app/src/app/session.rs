//! Which session there is now, or why there can be none.

use std::mem::replace;

use dardo_data::Lack;
use dardo_kernel::Config;
use dardo_kernel::config::split_spec;
use dardo_kernel::job::Job;
use dardo_language::{Texts, notices};
use dardo_protocol::brain::PlanUpdated;
use dardo_protocol::{Label, Mode};
use dardo_text::tongue::Tongue;

use super::live::Live;
use super::{App, missing, some_apps_only};
use crate::mind::Thinker;
use crate::notice::Notice;
use crate::open::Open;
use crate::ports::Provider;
use crate::session::Plan;
use crate::sharing::Sharing;
use crate::show::now;
use crate::view::{Fix, Problem, Rehearsal};
use crate::words;

/// It says it in the language that the windows have by then.
pub(super) enum Broken {
    /// Nobody could stop it for them.
    CannotBeStopped,
    SettingsFile(String),
    /// The brain ended, and may have said why.
    Stopped(Option<String>),
}

impl Broken {
    pub fn notice(&self, texts: &notices::Texts) -> Notice {
        match self {
            Broken::CannotBeStopped => Notice::new(texts.cannot_be_stopped, texts.input_monitoring),
            Broken::SettingsFile(why) => Notice::new(texts.settings_file, why),
            Broken::Stopped(why) => Notice::new(texts.stopped, texts.stopped_because(why.as_deref())),
        }
    }
}

impl App {
    /// The session there should be. `None`: there can be none now.
    pub(super) fn plan(&self) -> Option<Plan> {
        let can = self.thinker.is_some() && !self.is_blocked() && self.agreed(false);
        let plan = Plan::of(&self.view.settings, self.ports.letterbox.is_some());
        can.then(|| if self.rehearses() { plan.rehearsed() } else { plan })
    }

    pub(super) fn rehearses(&self) -> bool {
        self.view.rehearsal == Some(Rehearsal::Runs)
    }

    pub(super) fn enter(&mut self, plan: Plan) {
        let Some(Ok(brain)) = self.thinker.as_ref().map(|thinker| &thinker.brain) else {
            return;
        };
        self.mind.apps.set(self.ports.mac.apps());
        match Open::new(plan, &**brain, self.ports.mac.clone(), &self.view.settings) {
            Some(open) => {
                let was_guarded = replace(&mut self.is_guarded, open.is_guarded());
                self.open = Some(open);
                if was_guarded && !self.is_guarded {
                    self.notify(&Broken::CannotBeStopped.notice(&self.shown().notices));
                }
                self.await_a_picture();
                self.view.doing = Some(Label::Listening);
                self.tell_memory();
                self.tell_record();
            }
            None => {
                self.is_guarded = false;
                self.broken = Some(Broken::CannotBeStopped);
                self.brain_failed();
            }
        }
    }

    /// They want something, and mean the display they are at. What works goes on
    /// where it is.
    pub(super) fn looks(&mut self) {
        self.look_in_their_file();
        self.ask_what_is_open();
        if !self.tasks.go_on()
            && let Some(open) = &mut self.open
        {
            open.look();
        }
    }

    /// They may call something that is open by its name. Nobody waits for the names: until they come, those of before are
    /// there. And no event tells of them: a request that waits looks after each event, and would ask without end.
    fn ask_what_is_open(&mut self) {
        let is_asked = (self.asks_what_is_open.as_ref()).is_some_and(|asks| !asks.is_finished());
        if is_asked || self.view.settings.only_app.is_some() {
            return;
        }
        let (names, open) = (self.ports.mac.open_now(), self.mind.open.clone());
        self.asks_what_is_open = Some(Job::spawn(async move { open.set(names.await) }));
    }

    /// With one app shared, what the others have open is nobody's business. Neither are the names that are on their way.
    pub(super) fn forget_what_is_open(&mut self) {
        self.asks_what_is_open = None;
        self.mind.open.set(vec![]);
    }

    /// Nothing of the session goes on, and nothing that it brought. Why, if it
    /// was the brain that ended it.
    pub(super) async fn leave(&mut self) -> Option<String> {
        let open = self.open.take()?;
        self.awaited = None;
        self.hush();
        self.forget_keys();
        self.microphone = None;
        self.pictured = open.session.last_picture().or(self.pictured);
        self.live = Live::Off;
        (self.is_unheard, self.begun) = (false, None);
        self.knows_repeats = false;
        (self.view.doing, self.model_thinks) = (None, false);
        self.tasks.end();
        self.orders.end();
        // Whoever could tell what comes of a payment is about to go.
        if self.show.stage.is_paying() {
            self.is_not_paid(self.payment_tongue.texts().payment.paid_or_not);
        }
        self.offer = None;
        let stage = &mut self.show.stage;
        stage.leave_offer();
        stage.answered(false, now());
        stage.cancel_preview(now());
        stage.label(Label::Listening, now());
        stage.thinks(false, now());
        // Nobody else can go on with the list.
        stage.plan(&PlanUpdated::default(), now());
        open.close().await
    }

    /// Somebody else thinks from now on, and nobody goes on with what they had asked for. They read what that was.
    pub(super) async fn break_off(&mut self) {
        let asks = |order| words::asks(order, self.view.shown_in);
        let asked: Vec<String> = self.orders.under_way().iter().map(asks).collect();
        // Then it says what became of their money, and nothing else.
        let is_paying = self.show.stage.is_paying();
        self.leave().await;
        if !asked.is_empty() && !is_paying {
            let stopped = self.tongue.texts().repeats.stopped(&asked.join(", "));
            self.show.stage.say(&stopped, now());
        }
    }

    pub(super) async fn thinks(&mut self, news: Result<Thinker, String>) {
        self.break_off().await;
        self.broken = None;
        self.forget_limits();
        match news {
            Ok(thinker) => {
                self.tongue = self.knows_tongue(&thinker.config).then(self.tongue);
                self.thinker = Some(thinker);
                self.agree_to_whom_they_took();
                self.let_programs_ask();
                self.look_at_models();
                self.follow_refused();
                self.forget_choices();
                // They have them in front of them, and one has another address or key.
                if !self.view.offers.is_empty() {
                    self.look_at_offers();
                    self.look_at_choices();
                }
                self.look_at_what_it_knows();
                self.read_orders();
            }
            Err(why) => {
                self.thinker = None;
                self.broken = Some(Broken::SettingsFile(why));
            }
        }
    }

    /// Before they say anything. Whoever chose the language that they speak is answered
    /// in it, too, and who chose one for the windows in that one.
    pub(super) fn knows_tongue(&self, config: &Config) -> Tongue {
        let languages = self.ports.mac.languages();
        let tongue = match &*config.stt_language {
            "" => Tongue::reading(self.view.settings.shown_in.as_deref(), &languages),
            spoken => Tongue::chosen(spoken, &languages),
        };
        let is_deaf_to = |theirs| self.named(config).any(|model| !model.hears.contains(&theirs));
        match tongue.other().is_some_and(is_deaf_to) {
            // They would be told to say what nobody can write down.
            true => tongue.unheard(),
            false => tongue,
        }
    }

    pub(super) fn is_blocked(&self) -> bool {
        self.blocked(self.shown()).is_some()
    }

    /// Why nothing can be done, however long the user waits.
    pub(super) fn blocked(&self, texts: &Texts) -> Option<Problem> {
        self.fails(texts).or_else(|| self.needs_them(texts))
    }

    /// What they have to bring or to allow first.
    pub(super) fn needs_them(&self, texts: &Texts) -> Option<Problem> {
        self.lacks_something(texts)
            .or_else(|| self.forbidden().map(|lack| missing(lack, texts)))
    }

    /// What does not work though they have done that.
    pub(super) fn fails(&self, texts: &Texts) -> Option<Problem> {
        let broken = self.broken.as_ref().map(|broken| Problem {
            notice: broken.notice(&texts.notices),
            fix: Fix::Again,
        });
        let brain = self.thinker.as_ref().and_then(|thinker| thinker.brain.as_ref().err());
        let brain = brain.map(|why| Problem {
            notice: Notice::new(texts.notices.model, why),
            fix: Fix::Models,
        });
        broken.or(brain)
    }

    /// What the user has to put right.
    pub(super) fn problem(&self, texts: &Texts) -> Option<Problem> {
        let provider = self.not_ready().and_then(|provider| {
            let short = texts.notices.not_ready(&provider.name);
            Some(Problem {
                notice: Notice::new(&short, provider.problem.as_ref()?.told(texts)),
                fix: Fix::Models,
            })
        });
        // Who has muted it does without for now.
        let is_deaf = self.deaf || !self.view.settings.is_muted() && self.view.lacks.contains(&Lack::Microphone);
        let deaf = is_deaf.then(|| missing(Lack::Microphone, texts));
        self.blocked(texts).or(provider).or(deaf).or(self.falls_short(texts))
    }

    /// What it types and clicks may not arrive. In Background it sends that to
    /// one app alone, and they may have chosen that one.
    pub(super) fn falls_short(&self, texts: &Texts) -> Option<Problem> {
        let is_behind = self.view.settings.mode == Mode::Background;
        (self.some_apps_only && !is_behind).then(|| some_apps_only(texts))
    }

    /// Whoever has to think now, or to answer in Live, and cannot.
    pub(super) fn not_ready(&self) -> Option<&Provider> {
        let mut models = self.models().into_iter().flatten();
        models.find_map(|model| self.is_not_ready(model))
    }

    /// Who thinks, and who answers in Live while that is on.
    pub(super) fn models(&self) -> [Option<&str>; 2] {
        let config = self.thinker.as_ref().map(|thinker| &thinker.config);
        let live = config.filter(|_| self.view.settings.live);
        [
            config.map(|config| &*config.provider),
            live.map(|config| &*config.live_provider),
        ]
    }

    /// Whose model this is, when they cannot be used now.
    pub(super) fn is_not_ready(&self, model: &str) -> Option<&Provider> {
        let (vendor, _) = split_spec(model);
        let mut idle = self.view.providers.iter().filter(|one| one.problem.is_some());
        idle.find(|one| one.vendor == vendor)
    }

    /// With everybody that Live needs, or without.
    pub(super) fn sharing(&self, live: bool) -> Option<Sharing> {
        let thinker = self.thinker.as_ref()?;
        Some(Sharing::of(&thinker.config, live))
    }

    pub(super) fn agreed(&self, live: bool) -> bool {
        let agreed = self.view.settings.agreed.as_ref();
        self.sharing(live).is_some_and(|sharing| sharing.is_agreed(agreed))
    }

    /// They have to agree to what is sent before that can happen.
    pub(super) fn asks(&self, live: bool) -> bool {
        self.thinker.is_some() && !self.agreed(live)
    }
}

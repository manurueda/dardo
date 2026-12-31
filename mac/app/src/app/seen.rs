//! What the user sees of it all.

use dardo_data::AppCheck;
use dardo_language::{ENGLISH, Texts, shown_in, texts};

use super::App;
use super::live::Live;
use super::yielding::called;
use crate::notice::Notice;
use crate::view::{Problem, Talk};

impl App {
    /// The words for all that comes by itself. What answers them is in their
    /// `tongue`.
    pub(super) fn shown(&self) -> &'static Texts {
        texts(self.view.shown_in)
    }

    /// From the next word on.
    pub(super) fn follow_language(&mut self) {
        let chosen = self.view.settings.shown_in.as_deref();
        self.view.shown_in = Some(shown_in(chosen, &self.ports.mac.languages()));
    }

    /// Fills in what follows from the rest, and shows it if it is new.
    pub(super) fn publish(&mut self) {
        let shown = self.shown();
        let there = self.their_server();
        let read = |notice: &Notice| notice.by_host(&there);
        let problem = self.problem(shown).map(|problem| Problem {
            notice: read(&problem.notice),
            ..problem
        });
        let is_live = self.view.settings.live;
        let (sharing, asks) = (self.sharing(is_live), self.asks(is_live));
        let (talk, live_waits, brings) = (
            self.talks(),
            self.live_waits(shown).map(|notice| read(&notice)),
            self.brings(),
        );
        let (account, is_shut, thinker) = (self.account().cloned(), self.is_shut(), self.who_thinks());
        let view = &mut self.view;
        (view.problem, view.sharing, view.asks) = (problem, sharing, asks);
        (view.talk, view.live_waits, view.brings) = (talk, live_waits, brings);
        (view.orders, view.goes_on) = (self.orders.all(), self.orders.goes_on());
        (view.tongue, view.account, view.is_shut) = (self.tongue, account, is_shut);
        view.thinker = thinker;
        self.seen.send_if_modified(|seen| {
            let is_new = *seen != self.view;
            if is_new {
                seen.clone_from(&self.view);
            }
            is_new
        });
        self.write_check();
    }

    pub(super) fn talks(&self) -> Talk {
        let hears = self.microphone.as_ref().filter(|microphone| microphone.is_open());
        let notices = &self.shown().notices;
        match (hears, self.yields(), &self.live) {
            (Some(microphone), ..) if !microphone.is_live() || !self.view.settings.live => Talk::Held,
            (_, Some(who), _) => Talk::Waits(notices.on_a_call(called(who, notices))),
            _ if !self.view.settings.live => Talk::Off,
            (_, _, Live::On { with, fps, .. }) => Talk::Live {
                with: with.clone(),
                fps: *fps,
            },
            _ => Talk::LiveStarts,
        }
    }

    fn why_no_talk_keys(&self) -> Option<String> {
        match &self.talk_keys {
            Ok(keys) if keys.need_the_guard() && !self.is_guarded => Some(ENGLISH.notices.input_monitoring.into()),
            Ok(_) => None,
            Err(why) => Some(why.clone()),
        }
    }

    /// For `dardo doctor`, which macOS tells nothing about the app.
    fn write_check(&mut self) {
        let Some(thinker) = &self.thinker else { return };
        let config = &thinker.config;
        let check = AppCheck {
            app: self.ports.places.app.clone(),
            asks: self.view.asks,
            lacks: self.view.lacks.clone(),
            some_apps_only: self.some_apps_only,
            no_picture: self.unseen.is_some() && !self.is_blocked(),
            problem: self.why_not(),
            shortcut_problem: self.why_no_talk_keys(),
            model: config.provider.clone(),
            missing_key: config
                .missing_key(&config.provider)
                .filter(|key| key.is_known)
                .map(|key| key.variable.unwrap_or(key.name)),
        };
        if self.check.as_ref() != Some(&check) {
            // It is only for when something else does not work.
            let _ = check.save(&self.ports.env.home());
            self.check = Some(check);
        }
    }

    /// Why it does not work or does not hear them, beyond what macOS does not allow.
    /// The doctor speaks English. It sees by itself that a speech model is on its way.
    fn why_not(&self) -> Option<String> {
        if let Some(problem) = self.fails(ENGLISH) {
            return Some(problem.notice.whole(&ENGLISH.notices));
        }
        match self.view.download {
            Some(_) => self.why_it_did_not_come().and(self.not_fetched.clone()),
            None => self.live_fails(ENGLISH).map(|notice| notice.full),
        }
    }
}

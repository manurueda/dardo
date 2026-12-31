//! What writes down on this Mac what they say: a speech model, which comes by
//! itself.

use std::time::Duration;

use dardo_kernel::egress::gets_words;
use dardo_kernel::{Config, Job};
use dardo_language::{ENGLISH, Texts};
use futures_util::StreamExt;
use futures_util::stream::{once, poll_fn};
use tokio::sync::mpsc::unbounded_channel;
use tokio::time::Instant;

use super::{App, Errand, then};
use crate::notice::Notice;
use crate::ports::{NotFetched, SpeechModel};
use crate::view::Download;

/// Before one that did not come is fetched again, at least and at most. It
/// goes on where it was.
const PAUSE: Duration = Duration::from_secs(10);
const LONGEST: Duration = Duration::from_secs(60);

impl App {
    /// Once they have agreed, whatever else is missing: nothing takes so long.
    pub(super) fn fetch_speech_model(&mut self) {
        let is_missing = self.missing_speech_model().is_some() && !self.errands.is_under_way(&Errand::Download);
        let failed = self.failed_download().map(|download| download.is_over);
        if is_missing && failed.is_none() {
            self.fetch();
        }
        let goes_on = is_missing && failed == Some(false);
        self.look_while(goes_on, Errand::SpeechModel, self.fetches_after, App::fetch);
    }

    /// They want it now, also if it was fetched for nothing too often.
    pub(super) fn fetch_again(&mut self) {
        if self.why_it_did_not_come().is_some() && !self.errands.is_under_way(&Errand::Download) {
            self.view.download = None;
        }
    }

    /// The internet is back, and it may have waited for that.
    pub(super) fn fetch_at_once(&mut self) {
        if self.errands.is_under_way(&Errand::SpeechModel) {
            self.fetch();
        }
    }

    /// The one that the settings name, for the talk keys or for Live. If they
    /// name none, Live takes any, and the first is the best.
    fn missing_speech_model(&self) -> Option<&SpeechModel> {
        let thinker = self.thinker.as_ref().filter(|_| self.agreed(false))?;
        let config = &thinker.config;
        let named = self.named(config).find(|model| !model.is_here);
        let goes_live = self.view.settings.live;
        let any = self.view.speech.first();
        named.or_else(|| any.filter(|_| goes_live && self.is_deaf_in_live(config)))
    }

    /// Those that the settings name.
    pub(super) fn named(&self, config: &Config) -> impl Iterator<Item = &SpeechModel> {
        let is_named = move |model: &&SpeechModel| [&config.stt, &config.local_stt].contains(&&model.spec);
        self.view.speech.iter().filter(is_named)
    }

    /// Live has nothing that writes down their words, and needs it.
    pub(super) fn is_deaf_in_live(&self, config: &Config) -> bool {
        gets_words(&config.live_provider) && !self.view.speech.iter().any(|model| model.is_here)
    }

    /// The one that is missing now, if it did not come the last time.
    fn failed_download(&self) -> Option<&Download> {
        let missing = self.missing_speech_model()?;
        let failed = |download: &&Download| download.share.is_err() && download.spec == missing.spec;
        self.view.download.as_ref().filter(failed)
    }

    pub(super) fn why_it_did_not_come(&self) -> Option<&String> {
        self.view.download.as_ref()?.share.as_ref().err()
    }

    fn fetch(&mut self) {
        let Some(model) = self.missing_speech_model() else {
            return;
        };
        let spec = model.spec.clone();
        let (told, mut shares) = unbounded_channel();
        let tell = move |share| {
            let _ = told.send(share);
        };
        // What it told is heard before its end, which closes the channel.
        let download = Job::spawn(self.ports.brains.download(&spec, Box::new(tell)));
        let at = |spec: String, share| {
            let share = Ok(share);
            then(move |app| {
                app.view.download = Some(Download {
                    spec,
                    share,
                    is_over: false,
                })
            })
        };
        // Why it did not come stays until something comes.
        if self.failed_download().is_none() {
            at(spec.clone(), 0.0)(self);
        }
        let shares = poll_fn(move |cx| shares.poll_recv(cx));
        let shares = shares.map({
            let spec = spec.clone();
            move |share| at(spec.clone(), share)
        });
        let end = async move {
            let done = download.await;
            then(move |app| app.downloaded(spec, done))
        };
        self.errands.start(Errand::Download, shares.chain(once(end)));
    }

    /// The brain looks for it each time that it needs one.
    fn downloaded(&mut self, spec: String, done: Result<(), NotFetched>) {
        self.errands.cancel(&Errand::Download);
        self.view.speech = self.ports.brains.speech_models();
        let Err(NotFetched { why, is_over }) = done else {
            (self.not_fetched, self.view.download) = (None, None);
            return;
        };
        self.fetches_after = PAUSE.max(self.fetch_patience.failed(Instant::now(), LONGEST));
        let says = |texts: &Texts| match is_over {
            true => texts.notices.speech_model_stopped.full(&why(texts)),
            false => texts.notices.speech_model_failed(&why(texts)),
        };
        self.not_fetched = Some(says(ENGLISH));
        let shown = self.shown();
        let why = match is_over || self.mind.online.is() {
            true => says(shown),
            false => self.offline().into(),
        };
        if is_over {
            // Another one may hear them all the same.
            let is_deaf = !self.view.speech.iter().any(|model| model.is_here);
            let short = if is_deaf {
                shown.notices.speech_model_stopped.short
            } else {
                &why
            };
            self.notify(&Notice::new(short, &*why));
        } else if self.why_it_did_not_come() != Some(&why) {
            // It is tried again and again, and the same reason is no news.
            self.evidence().fails_in_passing(&why);
        }
        let share = Err(why);
        self.view.download = Some(Download { spec, share, is_over });
    }
}

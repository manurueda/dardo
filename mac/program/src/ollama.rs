//! Ollama on this Mac when nobody answers for it: its app may only be closed. Whoever presses its key then, or asks for
//! something that it is to think about, has nothing more to do: Dardo opens the app behind what they look at, and waits
//! for it.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use dardo::Outside;
use dardo_http::Http;
use dardo_kernel::config::{ConfigError, Env, is_loopback_url};
use dardo_kernel::model::System;
use dardo_kernel::{Config, Conversation, Model, Recognizer, split_spec};
use dardo_models::offers::{has_ollama, look, look_at_ollama, opens_at};
use dardo_models::take::with_typed;
use dardo_providers::{Found, NoList, Pick, Trouble, Where, find};
use dardo_system::{has_app, open_out_of_sight};
use futures_util::future::LocalBoxFuture;
use tokio::time::{Instant, sleep};

/// How macOS knows the app.
const APP: &str = "com.electron.ollama";
/// Where it goes, by hand or by Homebrew.
const PLACE: &str = "/Applications/Ollama.app";
/// What Ollama's own command opens it with: it answers sooner.
const QUICKLY: [&str; 1] = ["--fast-startup"];

/// After that something is the matter with it.
const PATIENCE: Duration = Duration::from_secs(60);
/// So long it may take to start, or to start anew by itself.
const STARTS: Duration = Duration::from_secs(10);
const BETWEEN: Duration = Duration::from_millis(500);

/// The app of Ollama.
pub trait App {
    fn is_here(&self) -> bool;

    /// It answers a while after this.
    fn open(&self);
}

pub struct OnThisMac;

impl App for OnThisMac {
    fn is_here(&self) -> bool {
        has_app(APP, PLACE)
    }

    fn open(&self) {
        open_out_of_sight(APP, PLACE, &QUICKLY);
    }
}

/// Ollama on this Mac.
pub struct Ollama {
    app: Rc<dyn App>,
    /// The last time.
    opened: Cell<Option<Instant>>,
    /// It was opened, and has not answered since.
    is_silent: Cell<bool>,
}

impl Ollama {
    pub fn new(app: Rc<dyn App>) -> Ollama {
        Ollama {
            app,
            opened: Cell::default(),
            is_silent: Cell::new(false),
        }
    }

    /// `found` of Ollama, and when nobody answers there, whether it is only closed.
    pub fn seen(&self, found: Found, env: &Env) -> Found {
        if found.models != Err(NoList::Nobody) || !is_loopback_url(&found.address) {
            self.is_silent.set(false);
            return found;
        }
        let is_app = opens_at(&found.address, env) && self.app.is_here();
        match is_app || has_ollama(env) {
            true => Found {
                models: Err(NoList::Closed { is_app }),
                ..found
            },
            false => found,
        }
    }

    /// `found`: it is closed, and whatever they ask opens it. So they need not hear of it.
    pub fn is_opened_for_them(&self, found: &Found) -> bool {
        found.models == Err(NoList::Closed { is_app: true }) && !self.is_silent.get()
    }

    /// They were told that it does not answer, and it says nothing since: whoever wants something does not wait for it again.
    async fn stays_silent(&self, config: &Config, http: &Http) -> bool {
        if self.is_silent.get() {
            self.seen(look_at_ollama(config, http).await, &config.env);
        }
        self.is_silent.get()
    }

    /// Before whom they took is asked for a word, or for what they want done: a closed Ollama is
    /// opened. An error: it is open, and does not answer.
    /// Otherwise whether it was closed until then.
    pub async fn opens(&self, pick: &Pick, config: &Config, http: &Http) -> Result<bool, Trouble> {
        let provider = pick.provider;
        if provider.id != "ollama" {
            return Ok(false);
        }
        let settings = with_typed(pick, config)?;
        let closed = async || {
            let found = self.seen(look(provider, &settings, http).await, &settings.env);
            let is_app = found.models == Err(NoList::Closed { is_app: true });
            is_app.then(|| found.trouble(provider, Where::Here)).flatten()
        };
        if closed().await.is_none() {
            return Ok(false);
        }
        // Two may want it at the same moment, and macOS starts it a second time at its first start ever.
        // Opened once more just then it comes to the front.
        let is_new = self.opened.get().is_some_and(|at| at.elapsed() < PATIENCE);
        let now = Instant::now();
        let mut opens = Some(if is_new { now + STARTS } else { now });
        let until = now + PATIENCE;
        loop {
            if opens.take_if(|at| *at <= Instant::now()).is_some() {
                self.opened.set(Some(Instant::now()));
                self.app.open();
            }
            sleep(BETWEEN).await;
            match closed().await {
                Some(trouble) if Instant::now() >= until => {
                    self.is_silent.set(true);
                    return Err(trouble);
                }
                Some(_) => {}
                None => return Ok(true),
            }
        }
    }
}

/// What the brain of this app has outside of it: the same as in a terminal, and a closed Ollama is
/// opened for what they ask.
pub struct Opening {
    pub as_ever: Rc<dyn Outside>,
    pub ollama: Rc<Ollama>,
}

impl Outside for Opening {
    fn model(&self, spec: &str, config: &Config, http: &Http) -> Result<Rc<dyn Model>, ConfigError> {
        self.as_ever.model(spec, config, http)
    }

    fn conversation(&self, spec: &str, config: &Config, http: &Http, system: System) -> Option<Box<dyn Conversation>> {
        self.as_ever.conversation(spec, config, http, system)
    }

    fn opens<'a>(&'a self, spec: &'a str, config: &'a Config, http: &'a Http) -> LocalBoxFuture<'a, ()> {
        Box::pin(async move {
            if let Some(provider) = find(&split_spec(spec).0)
                && !self.ollama.stays_silent(config, http).await
            {
                // Whoever asks it gets the problem.
                let _ = self.ollama.opens(&Pick::of(provider), config, http).await;
            }
        })
    }

    fn ask_limits<'a>(&self, config: &'a Config) -> LocalBoxFuture<'a, ()> {
        self.as_ever.ask_limits(config)
    }

    fn push_to_talk(&self, config: &Config, http: &Http) -> Rc<dyn Recognizer> {
        self.as_ever.push_to_talk(config, http)
    }

    fn ear(&self, config: &Config) -> Result<Rc<dyn Recognizer>, String> {
        self.as_ever.ear(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Here;

    impl App for Here {
        fn is_here(&self) -> bool {
            true
        }

        fn open(&self) {}
    }

    #[test]
    fn only_who_says_nothing_on_this_mac_is_closed() {
        let (here, there) = ("http://localhost:11434/v1", "https://ada.example/v1");
        let closed = Err(NoList::Closed { is_app: true });
        for (address, models, expected) in [
            (here, Err(NoList::Nobody), closed),
            (there, Err(NoList::Nobody), Err(NoList::Nobody)),
            (here, Err(NoList::Status(503)), Err(NoList::Status(503))),
            (here, Ok(vec![]), Ok(vec![])),
        ] {
            let found = Found {
                address: address.into(),
                models,
            };
            let ollama = Ollama::new(Rc::new(Here));
            assert_eq!(ollama.seen(found, &Env::default()).models, expected, "{address}");
        }
    }
}

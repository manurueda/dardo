//! Ollama on this Mac when nobody answers for it: its app may only be closed. Whoever presses its key then has nothing more
//! to do: Dardo opens the app behind what they look at, and waits for it.

use std::time::Duration;

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::{Env, is_loopback_url};
use dardo_models::offers::{has_ollama, look};
use dardo_models::take::with_typed;
use dardo_providers::{Found, NoList, Pick, Trouble, Where};
use dardo_system::{has_app, open_out_of_sight};
use tokio::time::{Instant, sleep};

/// How macOS knows the app.
const APP: &str = "com.electron.ollama";
/// What Ollama's own command opens it with: it answers sooner.
const QUICKLY: [&str; 1] = ["--fast-startup"];

/// After that something is the matter with it.
const PATIENCE: Duration = Duration::from_secs(60);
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
        has_app(APP)
    }

    fn open(&self) {
        open_out_of_sight(APP, &QUICKLY);
    }
}

/// `found` of Ollama, and when nobody answers there, whether it is only closed.
pub fn seen(found: Found, app: &dyn App, env: &Env) -> Found {
    if found.models != Err(NoList::Nobody) || !is_loopback_url(&found.address) {
        return found;
    }
    let is_app = app.is_here();
    match is_app || has_ollama(env) {
        true => Found {
            models: Err(NoList::Closed { is_app }),
            ..found
        },
        false => found,
    }
}

/// Before whom they took is asked for a word: a closed Ollama is opened. An error: it is open, and does not answer.
pub async fn opens(pick: &Pick, config: &Config, http: &Http, app: &dyn App) -> Result<(), Trouble> {
    let provider = pick.provider;
    if provider.id != "ollama" {
        return Ok(());
    }
    let settings = with_typed(pick, config)?;
    let closed = async || {
        let found = seen(look(provider, &settings, http).await, app, &settings.env);
        let is_app = found.models == Err(NoList::Closed { is_app: true });
        is_app.then(|| found.trouble(provider, Where::Here)).flatten()
    };
    if closed().await.is_none() {
        return Ok(());
    }
    app.open();
    let until = Instant::now() + PATIENCE;
    loop {
        sleep(BETWEEN).await;
        match closed().await {
            Some(trouble) if Instant::now() >= until => return Err(trouble),
            Some(_) => {}
            None => return Ok(()),
        }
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
            assert_eq!(seen(found, &Here, &Env::default()).models, expected, "{address}");
        }
    }
}

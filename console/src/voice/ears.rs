//! What this computer hears with: a microphone, and a speech model that writes
//! down what it hears. Tests bring their own, so none of them opens a microphone.

use std::any::Any;
use std::thread;
use std::time::Duration;

use dardo_http::Http;
use dardo_kernel::egress::gets_words;
use dardo_kernel::job::unless;
use dardo_kernel::{Config, Recognizer};
use dardo_speech::{MODELS, OnDevice, SpeechModel, Store, can_run, find};
use dardo_voice::{Heard, Microphone, Others, Whom};
use tokio::runtime::Builder;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::time::sleep;

use super::telling::is_not_there;
use crate::link::{Outsiders, installed};

/// Before a model that did not come is fetched again. It goes on where it was.
const PAUSE: Duration = Duration::from_secs(10);

/// How far the speech model is.
#[derive(Debug, Clone, PartialEq)]
pub enum Model {
    /// So much of it is here, from 0 to 1.
    Comes(f64),
    /// It did not come, and why, for the end of a sentence. It is fetched again.
    Failed(String),
    /// It can write down what they say.
    Ready,
    /// It never will with what is here. Why is a sentence for the user.
    Useless(String),
}

/// What tells of something, for as long as the first of the two lives.
pub type Told<T> = (Box<dyn Any + Send>, UnboundedReceiver<T>);

pub trait Ears: Send {
    /// Why they cannot be heard this time, as a sentence for the user. It is asked before
    /// anything is fetched, and before they are.
    fn trouble(&self, config: &Config) -> Option<String>;

    /// So many bytes of a speech model have to come before anybody can be heard.
    fn missing(&self, config: &Config) -> Option<u64>;

    /// Brings the model here, and gets it ready.
    fn prepare(&mut self, config: &Config) -> UnboundedReceiver<Model>;

    /// Opens the microphone.
    fn listen(&mut self) -> Told<Heard>;

    /// The other programs that use one: at once, and each time that they are others.
    fn others(&mut self) -> Told<Vec<Whom>>;

    /// Who writes it down for the brain, and runs its models.
    fn outsiders(&self) -> Outsiders {
        installed()
    }
}

/// Those of this computer. `None`: this Dardo was built without a way to write down
/// what it hears.
pub fn here() -> Option<Box<dyn Ears>> {
    (!MODELS.is_empty()).then(|| Box::new(Here) as Box<dyn Ears>)
}

struct Here;

impl Ears for Here {
    fn trouble(&self, config: &Config) -> Option<String> {
        if let Err(why) = needs_one(config).then(can_run)? {
            return Some(why.to_string());
        }
        // Else a large model would come for nobody.
        self.missing(config)?;
        let why = Microphone::is_there().err()?;
        Some(is_not_there(&why, &config.tongue.lock().texts().notices))
    }

    fn missing(&self, config: &Config) -> Option<u64> {
        missing(config, &Store::new(&config.env)).map(SpeechModel::bytes)
    }

    fn prepare(&mut self, config: &Config) -> UnboundedReceiver<Model> {
        let (news, told) = unbounded_channel();
        let config = config.clone();
        let failed = news.clone();
        let work = move || {
            let runtime = Builder::new_current_thread().enable_all().build();
            match runtime {
                // Another program could not fetch it as long as this one does.
                Ok(runtime) => drop(runtime.block_on(unless(news.closed(), prepare(&config, &news)))),
                Err(why) => tell(&news, Model::Useless(why.to_string())),
            }
        };
        if let Err(why) = thread::Builder::new().name("speech model".into()).spawn(work) {
            tell(&failed, Model::Useless(why.to_string()));
        }
        told
    }

    fn listen(&mut self) -> Told<Heard> {
        let (microphone, heard) = Microphone::open(None);
        (Box::new(microphone), heard)
    }

    fn others(&mut self) -> Told<Vec<Whom>> {
        let (others, them) = Others::watch();
        (Box::new(others), them)
    }
}

async fn prepare(config: &Config, news: &UnboundedSender<Model>) {
    let store = Store::new(&config.env);
    if let Some(model) = missing(config, &store) {
        tell(news, Model::Comes(0.0));
        let http = Http::new();
        while let Err(why) = store
            .install(model, &http, |share| tell(news, Model::Comes(share)))
            .await
        {
            tell(news, Model::Failed(why.told(config.tongue.lock().texts())));
            sleep(PAUSE).await;
        }
    }
    // The first words do not wait for it then. And whoever cannot run it reads why
    // before the microphone opens.
    let model = store
        .ready(&[&config.local_stt, &config.stt], "")
        .filter(|_| needs_one(config));
    let ready = match model {
        Some(model) => OnDevice::new(model, config).warm().await,
        None => Ok(()),
    };
    tell(
        news,
        ready.map_or_else(|why| Model::Useless(why.to_string()), |()| Model::Ready),
    );
}

fn tell(news: &UnboundedSender<Model>, model: Model) {
    // Nobody waits for it any more.
    let _ = news.send(model);
}

/// Those that the settings name, to write down what is said to the keys or in Live.
fn named(config: &Config) -> impl Iterator<Item = &'static SpeechModel> {
    [&config.stt, &config.local_stt]
        .into_iter()
        .filter_map(|spec| find(spec).ok())
}

/// What they say is written down on this computer.
fn needs_one(config: &Config) -> bool {
    gets_words(&config.live_provider) || named(config).next().is_some()
}

/// The first that is named and not here. If they name none, Live takes any, and the
/// first is the best.
fn missing(config: &Config, store: &Store) -> Option<&'static SpeechModel> {
    let is_deaf = gets_words(&config.live_provider) && !MODELS.iter().any(|model| store.has(model));
    let is_named = named(config).find(|model| !store.has(model));
    is_named.or_else(|| MODELS.first().filter(|_| is_deaf))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing is fetched, and nobody writes anything down here.
    #[test]
    fn whoever_has_named_a_service_waits_for_no_model() {
        let config = Config {
            stt: "groq:whisper-large-v3".into(),
            live_provider: "off".into(),
            ..Config::default()
        };
        assert_eq!(Here.missing(&config), None);
        assert_eq!(Here.prepare(&config).blocking_recv(), Some(Model::Ready));
    }
}

//! What this computer hears with: a microphone, and a speech model that writes
//! down what it hears. Tests bring their own, so none of them opens a microphone.

use std::any::Any;
use std::fs::{File, TryLockError};
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use dardo_http::Http;
use dardo_kernel::egress::gets_words;
use dardo_kernel::job::unless;
use dardo_kernel::{Config, Recognizer, private};
use dardo_speech::{MODELS, OnDevice, SpeechModel, Store, StoreError, Tries, can_run, find};
use dardo_voice::{Heard, Microphone, Others, Whom};
use tokio::runtime::Builder;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::time::{Instant, timeout};

use super::patience::Patience;
use super::telling::is_not_there;
use crate::link::{Outsiders, installed};

/// Before a model that did not come is fetched again, at least and at most. It
/// goes on where it was.
const PAUSE: Duration = Duration::from_secs(10);
const LONGEST: Duration = Duration::from_secs(60);

/// How far the speech model is.
#[derive(Debug, Clone, PartialEq)]
pub enum Model {
    /// So much of it is here, from 0 to 1.
    Comes(f64),
    /// It did not come, and why, for the end of a sentence. It is fetched again.
    Failed(String),
    /// The same, and that has cost them enough: it is fetched again only when
    /// they want it ([`Ears::fetch_again`]).
    Stopped(String),
    /// It can write down what they say.
    Ready,
    /// It never will with what is here. Why is a sentence for the user.
    Useless(String),
}

/// What tells of something, for as long as the first of the two lives.
pub type Told<T> = (Box<dyn Any + Send>, UnboundedReceiver<T>);

pub trait Ears: Send {
    /// Why they cannot be heard this time, as a sentence for the user. It is asked before
    /// anything is fetched, and before they are. If there is nothing, no other Dardo hears
    /// them as long as this lives.
    fn trouble(&mut self, config: &Config) -> Option<String>;

    /// So many bytes of a speech model have to come before anybody can be heard.
    fn missing(&self, config: &Config) -> Option<u64>;

    /// Brings the model here, and gets it ready.
    fn prepare(&mut self, config: &Config) -> UnboundedReceiver<Model>;

    /// They want the model now, and it did not come.
    fn fetch_again(&mut self);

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
    (!MODELS.is_empty()).then(|| Box::new(Here::default()) as Box<dyn Ears>)
}

#[derive(Default)]
struct Here {
    turn: Option<Turn>,
    /// Whoever fetches the model hears here that they want it.
    wanted: Option<UnboundedSender<()>>,
}

/// One Dardo hears the user at a time, as one acts. Two would do the same words, a shortcut of
/// the desktop that mutes one would unmute the other, and each would wait for the other as for
/// a call.
struct Turn(File);

/// Closing the file is not enough: a program that is just being started still has it open
/// for a moment.
impl Drop for Turn {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

impl Here {
    /// Whether another one has it. Where nobody can tell, they are heard.
    fn is_too_late(&mut self, home: &Path) -> bool {
        let Ok(file) = private::open(&home.join(".dardo").join("hearing.lock")) else {
            return false;
        };
        if let Err(TryLockError::WouldBlock) = file.try_lock() {
            return true;
        }
        self.turn = Some(Turn(file));
        false
    }
}

impl Ears for Here {
    fn trouble(&mut self, config: &Config) -> Option<String> {
        if let Some(Err(why)) = needs_one(config).then(can_run) {
            return Some(why.to_string());
        }
        if self.is_too_late(&config.env.home()) {
            let another =
                "Another Dardo hears you already. To talk to this one, close that one and start this one again.";
            return Some(another.into());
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
        let (want, mut wanted) = unbounded_channel();
        self.wanted = Some(want);
        let config = config.clone();
        let failed = news.clone();
        let work = move || {
            let runtime = Builder::new_current_thread().enable_all().build();
            match runtime {
                // Another program could not fetch it as long as this one does.
                Ok(runtime) => {
                    let work = prepare(&config, &news, &mut wanted);
                    let _ = runtime.block_on(unless(news.closed(), work));
                }
                Err(why) => tell(&news, Model::Useless(why.to_string())),
            }
        };
        if let Err(why) = thread::Builder::new().name("speech model".into()).spawn(work) {
            tell(&failed, Model::Useless(why.to_string()));
        }
        told
    }

    fn fetch_again(&mut self) {
        if let Some(wanted) = &self.wanted {
            // It has come by now.
            let _ = wanted.send(());
        }
    }

    fn listen(&mut self) -> Told<Heard> {
        // What Dardo has to say is written here, so there is a mouth that says nothing.
        let (microphone, heard) = Microphone::open(None, Arc::default());
        (Box::new(microphone), heard)
    }

    fn others(&mut self) -> Told<Vec<Whom>> {
        let (others, them) = Others::watch();
        (Box::new(others), them)
    }
}

async fn prepare(config: &Config, news: &UnboundedSender<Model>, wanted: &mut UnboundedReceiver<()>) {
    let store = Store::new(&config.env);
    if let Some(model) = missing(config, &store) {
        tell(news, Model::Comes(0.0));
        let http = Http::new();
        let comes = |share| tell(news, Model::Comes(share));
        fetch(async || store.install(model, &http, comes).await, config, news, wanted).await;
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

/// Until it is here. `once`: one try, which goes on where the last one was.
async fn fetch(
    once: impl AsyncFn() -> Result<(), StoreError>,
    config: &Config,
    news: &UnboundedSender<Model>,
    wanted: &mut UnboundedReceiver<()>,
) {
    let (mut tries, mut patience) = (Tries::default(), Patience::default());
    while let Err(why) = once().await {
        // What they asked for until now was this one.
        while wanted.try_recv().is_ok() {}
        let goes_on = tries.goes_on(&why);
        let why = why.told(config.tongue.lock().texts());
        let now = Instant::now().into_std();
        let pause = PAUSE.max(patience.failed(now, LONGEST) - now);
        match goes_on {
            true => {
                tell(news, Model::Failed(why));
                // Whoever asks for it does not wait.
                let _ = timeout(pause, wanted.recv()).await;
            }
            false => {
                tell(news, Model::Stopped(why));
                wanted.recv().await;
            }
        }
    }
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
    use std::cell::RefCell;
    use std::iter;

    use dardo_kernel::SpeechError;
    use dardo_language::ENGLISH;
    use tempfile::TempDir;
    use tokio::time::{sleep, sleep_until};

    use super::*;
    use crate::testing::env;

    type Done = Result<(), StoreError>;

    fn wrong() -> Done {
        Err(StoreError::Lost(Box::new(StoreError::Unexpected("a.onnx"))))
    }

    fn cut_off() -> Done {
        Err(StoreError::Download(SpeechError::Network))
    }

    /// When each try begins, in seconds, and what is told of them. After these it
    /// comes. `lasts`: each of them. `asks`: when they want it.
    fn fetched(tries: Vec<Done>, lasts: u64, asks: &[u64]) -> (Vec<u64>, Vec<Model>) {
        let runtime = Builder::new_current_thread().enable_time().start_paused(true).build();
        runtime.unwrap().block_on(async {
            let (news, mut told) = unbounded_channel();
            let (want, mut wanted) = unbounded_channel();
            let (start, config) = (Instant::now(), Config::default());
            let (began, tries) = (RefCell::new(vec![]), RefCell::new(tries.into_iter()));
            let once = async || {
                began.borrow_mut().push(start.elapsed().as_secs());
                sleep(Duration::from_secs(lasts)).await;
                tries.borrow_mut().next().unwrap_or(Ok(()))
            };
            let a_day = async {
                for at in asks {
                    sleep_until(start + Duration::from_secs(*at)).await;
                    want.send(()).unwrap();
                }
                sleep(Duration::from_secs(86_400)).await;
            };
            let _ = unless(a_day, fetch(once, &config, &news, &mut wanted)).await;
            let told = iter::from_fn(|| told.try_recv().ok()).collect();
            (began.take(), told)
        })
    }

    /// Each time all of it comes, and some pay their line for that.
    #[test]
    fn what_is_wrong_each_time_is_fetched_no_more_until_they_want_it() {
        let all = || iter::repeat_with(wrong).take(9).collect();
        let why = ENGLISH.notices.speech_model_was_another.to_owned();
        let (failed, stopped) = (Model::Failed(why.clone()), Model::Stopped(why));
        let mut told = vec![failed.clone(), failed, stopped.clone()];
        assert_eq!(fetched(all(), 0, &[]), (vec![0, 10, 20], told.clone()));
        // Once for each time that they do.
        told.extend([stopped.clone(), stopped]);
        let began = vec![0, 10, 20, 500, 900];
        assert_eq!(fetched(all(), 0, &[500, 900]), (began, told));
    }

    #[test]
    fn what_waiting_cures_is_tried_again_and_less_and_less_often() {
        let all = |count| iter::repeat_with(cut_off).take(count).collect();
        let (began, told) = fetched(all(9), 0, &[]);
        assert_eq!(began, [0, 10, 20, 30, 40, 56, 88, 148, 208, 268]);
        let why = Model::Failed(ENGLISH.notices.speech_model_was_cut_off.into());
        assert_eq!(told, vec![why; 9]);
        // They have plugged it in, and do not wait.
        assert_eq!(fetched(all(1), 0, &[3]).0, [0, 3]);
        assert_eq!(fetched(all(1), 5, &[3]).0, [0, 15], "that was the first try");
    }

    /// Nothing is fetched, and nobody writes anything down here.
    #[test]
    fn whoever_has_named_a_service_waits_for_no_model() {
        let config = Config {
            stt: "groq:whisper-large-v3".into(),
            live_provider: "off".into(),
            ..Config::default()
        };
        assert_eq!(Here::default().missing(&config), None);
        assert_eq!(Here::default().prepare(&config).blocking_recv(), Some(Model::Ready));
    }

    /// Each in its own terminal, and somebody presses the keys once for both.
    #[test]
    fn of_two_dardos_only_the_first_one_hears_them() {
        let home = TempDir::new().unwrap();
        let config = Config {
            stt: "groq:whisper-large-v3".into(),
            live_provider: "off".into(),
            env: env(home.path(), &[]),
            ..Config::default()
        };
        let [mut first, mut second] = [Here::default(), Here::default()];
        assert_eq!(first.trouble(&config), None);
        let why = second.trouble(&config).expect("a reason");
        assert!(why.starts_with("Another Dardo hears you already. "), "{why}");
        drop(first);
        assert_eq!(second.trouble(&config), None);
    }
}

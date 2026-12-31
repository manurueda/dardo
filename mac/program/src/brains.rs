//! Brains inside this program, and what they can think with.

use std::cell::RefCell;
use std::collections::HashMap;
use std::env::current_exe;
use std::rc::Rc;

use dardo::Outside;
use dardo_app::{NotFetched, Provider, SpeechModel, Why};
use dardo_http::Http;
use dardo_kernel::config::{Env, user_file};
use dardo_kernel::connection::Connection;
use dardo_kernel::job::off_thread;
use dardo_kernel::{Config, Job};
use dardo_language::Texts;
use dardo_models::accounts;
use dardo_models::choices::choices;
use dardo_models::choose::keep;
use dardo_models::claude_process::{ClaudeCode, SetupError};
use dardo_models::offers::look_at_ollama;
use dardo_models::survey::survey;
use dardo_models::take::{forget_key, take};
use dardo_providers::{Choice, Is, Kept, Offer, Pick, Trouble};
use dardo_speech::{MODELS, Store, StoreError, Tries, find};
use futures_util::FutureExt;
use futures_util::future::{LocalBoxFuture, join};

use crate::ollama::{Ollama, OnThisMac, Opening};
use crate::providers::{self, Facts};

/// The brain of the app listens on no port. The user's other programs find it
/// by this one.
pub const NO_PORT: u16 = 0;

pub struct Brains {
    env: Env,
    outside: Rc<dyn Outside>,
    http: Http,
    tried: Tried,
    ollama: Rc<Ollama>,
}

impl Brains {
    pub fn new(env: Env, outside: Rc<dyn Outside>) -> Brains {
        let (http, tried) = (Http::new(), Tried::default());
        Brains {
            env,
            outside,
            http,
            tried,
            ollama: Rc::new(Ollama::new(Rc::new(OnThisMac))),
        }
    }

    /// What a brain has outside of it.
    fn outside(&self) -> Rc<dyn Outside> {
        Rc::new(Opening {
            as_ever: self.outside.clone(),
            ollama: self.ollama.clone(),
        })
    }
}

impl dardo_app::Brains for Brains {
    fn start(&self, config: Rc<Config>) -> Result<Rc<dyn dardo_app::Brain>, String> {
        let brain = dardo::start(config, self.outside()).map_err(|why| why.to_string())?;
        let brain = Rc::new(brain);
        let _others = Job::spawn(let_others_in(brain.clone()));
        Ok(Rc::new(Brain { brain, _others }))
    }

    fn providers(&self, config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Provider>> {
        let (http, ollama) = (self.http.clone(), self.ollama.clone());
        let look = async move {
            let (accounts, found) = join(accounts::check(&config), look_at_ollama(&config, &http)).await;
            let found = ollama.seen(found, &config.env);
            providers::all(&Facts {
                config: &config,
                accounts: &accounts,
                ollama: &found,
                is_opened_for_them: ollama.is_opened_for_them(&found),
            })
        };
        look.boxed_local()
    }

    fn offers(&self, config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Offer>> {
        let (http, ollama) = (self.http.clone(), self.ollama.clone());
        let look = async move {
            let mut offers = survey(&config.with_keys_of_now(), &http).await.offers;
            for offer in offers.iter_mut().filter(|offer| offer.provider.id == "ollama") {
                if let Is::Server(found) = &mut offer.is {
                    *found = ollama.seen(found.clone(), &config.env);
                }
            }
            offers
        };
        look.boxed_local()
    }

    fn choices(&self, config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Choice>> {
        let http = self.http.clone();
        async move { choices(&config, &http).await }.boxed_local()
    }

    fn keep(&self, provider: &dardo_providers::Provider, kept: &Kept, config: &Config) -> Result<(), String> {
        let file = user_file(&config.env);
        // Where that is says nothing to whoever pressed a menu.
        let place = format!("{}: ", file.display());
        let reason = |said: String| said.split_once(&place).map_or(said.clone(), |(_, why)| why.to_owned());
        keep(kept, provider, config, &file).map_err(|why| reason(why.to_string()))
    }

    fn take(&self, pick: Pick, config: Rc<Config>) -> LocalBoxFuture<'static, Result<(), Trouble>> {
        let (http, ollama) = (self.http.clone(), self.ollama.clone());
        let take = async move {
            let was_closed = ollama.opens(&pick, &config, &http).await?;
            let end = take(&pick, &config, &http).await;
            // At its first start ever macOS starts it a second time, and that one stops the first with its question.
            let is_cut = matches!(
                end,
                Err(Trouble::Odd { .. } | Trouble::Away { .. } | Trouble::BrokeOff { .. })
            );
            if !(was_closed && is_cut) {
                return end;
            }
            ollama.opens(&pick, &config, &http).await?;
            take(&pick, &config, &http).await
        };
        take.boxed_local()
    }

    fn forget_key(&self, provider: &'static dardo_providers::Provider) -> LocalBoxFuture<'static, Result<(), String>> {
        let env = self.env.clone();
        off_thread(move || forget_key(provider, &env)).boxed_local()
    }

    fn speech_models(&self) -> Vec<SpeechModel> {
        let store = Store::new(&self.env);
        let describe = |model: &dardo_speech::SpeechModel| SpeechModel {
            spec: model.spec.into(),
            is_here: store.has(model),
            hears: model.hears().collect(),
        };
        MODELS.iter().map(describe).collect()
    }

    fn download(&self, spec: &str, told: Box<dyn Fn(f64)>) -> LocalBoxFuture<'static, Result<(), NotFetched>> {
        let (http, store, model) = (self.http.clone(), Store::new(&self.env), find(spec));
        let tried = self.tried.clone();
        let fetch = async move {
            let model = model.map_err(|why| NotFetched {
                why: in_english(why.to_string()),
                is_over: false,
            })?;
            tried.ends(model.spec, store.install(model, &http, told).await)
        };
        fetch.boxed_local()
    }

    fn install_claude(&self) -> LocalBoxFuture<'static, Result<(), Why>> {
        let claude = ClaudeCode::new(&self.env);
        async move { claude.install().await.map_err(of_claude) }.boxed_local()
    }

    fn sign_in(
        &self,
        provider: &'static dardo_providers::Provider,
        config: Rc<Config>,
    ) -> LocalBoxFuture<'static, Result<(), Why>> {
        async move { accounts::sign_in(provider, &config).await.map_err(of_claude) }.boxed_local()
    }

    fn add_to_claude(&self) -> LocalBoxFuture<'static, Result<(), Why>> {
        let claude = ClaudeCode::new(&self.env);
        let add = async move {
            let program = current_exe().map_err(|why| in_english(why.to_string()))?;
            claude.add(&program).await.map_err(of_claude)
        };
        add.boxed_local()
    }
}

fn of_claude(why: SetupError) -> Why {
    Box::new(move |texts: &Texts| why.told(&texts.claude))
}

/// Of the system, or of what cannot be.
fn in_english(why: String) -> Why {
    Box::new(move |_: &Texts| why.clone())
}

/// The speech models that did not come, since the program began.
#[derive(Clone, Default)]
struct Tried(Rc<RefCell<HashMap<&'static str, Tries>>>);

impl Tried {
    fn ends(&self, spec: &'static str, how: Result<(), StoreError>) -> Result<(), NotFetched> {
        let mut tried = self.0.borrow_mut();
        let Err(why) = how else {
            tried.remove(spec);
            return Ok(());
        };
        Err(NotFetched {
            is_over: !tried.entry(spec).or_default().goes_on(&why),
            why: Box::new(move |texts: &Texts| why.told(texts)),
        })
    }
}

struct Brain {
    brain: Rc<dardo_server::Brain>,
    _others: Job<()>,
}

impl dardo_app::Brain for Brain {
    fn attend(&self, app: Connection) -> LocalBoxFuture<'static, Result<(), String>> {
        let brain = self.brain.clone();
        let attend = async move { brain.attend(app).await.map_err(str::to_owned) };
        attend.boxed_local()
    }

    fn let_programs_ask(&self, on: bool) {
        self.brain.let_programs_ask(on);
    }
}

/// `dardo mcp` asks the session of the app. Without it the app does all the
/// rest.
async fn let_others_in(brain: Rc<dardo_server::Brain>) {
    match brain.open_control(NO_PORT).await {
        Ok(serve) => match serve.await {},
        Err(why) => eprintln!("other programs cannot use this app: {why}"),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;
    use std::os::unix::fs::MetadataExt;
    use std::time::Duration;

    use dardo::Installed;
    use dardo_app::testing::home;
    use dardo_app::{Brains as _, Missing};
    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::config::Sources;
    use dardo_providers::{Found, Start};
    use dardo_server::{answering, ask};
    use serde_json::json;
    use tempfile::TempDir;
    use tokio::task::yield_now;
    use tokio::time::{Instant, sleep, timeout};

    use super::*;
    use crate::ollama::App;

    /// The user, with these variables and nothing on their computer.
    fn brains(vars: &[(&str, &str)]) -> (TempDir, Brains) {
        let (home, env) = home(vars);
        (home, Brains::new(env, Rc::new(Installed)))
    }

    fn no_model(brains: &Brains) -> Rc<Config> {
        Rc::new(Config {
            provider: "fake:demo".into(),
            env: brains.env.clone(),
            ..Config::default()
        })
    }

    /// What their file says now.
    fn settings(brains: &Brains) -> Config {
        let env = brains.env.clone();
        Config::load(Sources {
            env,
            ..Sources::default()
        })
        .unwrap()
    }

    /// However long that takes on a busy Mac. Cargo names a test that waits for
    /// what never comes.
    async fn until(mut is_so: impl AsyncFnMut() -> bool) {
        while !is_so().await {
            sleep(Duration::from_millis(5)).await;
        }
    }

    #[tokio::test(flavor = "local")]
    async fn other_programs_find_the_one_that_thinks_now() {
        let (home, brains) = brains(&[]);
        let config = no_model(&brains);
        let first = brains.start(config.clone()).unwrap();
        until(async || answering(home.path()).await == [NO_PORT]).await;
        let door = || fs::metadata(home.path().join(".dardo/control-0.sock")).map(|it| it.ino());
        let of_the_first = door().unwrap();
        let second = brains.start(config).unwrap();
        until(async || door().is_ok_and(|door| door != of_the_first)).await;
        drop(first);
        // All it did on this thread has ended by the next turn of the others.
        yield_now().await;
        assert_eq!(answering(home.path()).await, [NO_PORT]);
        drop(second);
        until(async || answering(home.path()).await.is_empty()).await;
    }

    #[tokio::test(flavor = "local")]
    async fn other_programs_may_ask_the_app_once_the_user_lets_them() {
        let (home, brains) = brains(&[]);
        let brain = brains.start(no_model(&brains)).unwrap();
        until(async || answering(home.path()).await == [NO_PORT]).await;
        let looks = async || ask(home.path(), NO_PORT, json!({"op": "see"}), &|_| {}).await;
        let refusal = looks().await.unwrap_err();
        assert!(refusal.contains("turn that on in its Settings"), "{refusal}");
        brain.let_programs_ask(true);
        assert_eq!(looks().await, Ok(None), "no app is connected");
    }

    #[tokio::test]
    async fn whom_they_take_is_in_their_settings_from_then_on() {
        let word = r#"data: {"choices": [{"delta": {"content": "yellow"}}]}"#;
        let server = StubServer::start([Answer::ok(format!("{word}\n\ndata: [DONE]\n\n"))]);
        let (_home, brains) = brains(&[]);
        let pick = Pick {
            model: "mine".into(),
            address: server.url("/v1"),
            ..Pick::of(dardo_providers::find("vllm").unwrap())
        };
        assert_eq!(brains.take(pick, Rc::new(settings(&brains))).await, Ok(()));
        let now = settings(&brains);
        assert_eq!([now.provider, now.live_provider], ["vllm:mine"; 2]);
    }

    #[test]
    fn speech_models_say_what_they_are_and_whether_they_are_here() {
        let (_home, brains) = brains(&[]);
        let models = brains.speech_models();
        assert_eq!(models.len(), MODELS.len());
        assert_eq!(models[0].spec, "cohere:transcribe-2-nano");
        assert!(models.iter().all(|model| !model.is_here));
    }

    /// Each time all that had come is gone.
    #[test]
    fn a_model_that_comes_wrong_each_time_is_over_after_a_few() {
        let tried = Tried::default();
        let wrong = || Err(StoreError::Lost(Box::new(StoreError::Unexpected("a.onnx"))));
        let is_over = |spec| tried.ends(spec, wrong()).is_err_and(|failed| failed.is_over);
        let [first, second] = [MODELS[0].spec, MODELS[1].spec];
        assert_eq!([first; 4].map(is_over), [false, false, true, true]);
        assert!(!is_over(second), "that is another one");
        assert!(tried.ends(first, Ok(())).is_ok());
        assert!(!is_over(first), "it had come since");
    }

    #[tokio::test]
    async fn who_has_nothing_yet_hears_what_each_needs() {
        let nobody = StubServer::start([]).url("/v1");
        let (_home, brains) = brains(&[("DARDO_OLLAMA_BASE_URL", &nobody)]);
        let config = Config::load(Sources {
            env: brains.env.clone(),
            ..Sources::default()
        });
        let config = Rc::new(config.unwrap());
        let providers = brains.providers(config.clone()).await;
        assert!(providers.iter().all(|one| one.problem.is_some()), "{providers:?}");
        assert_eq!(providers[0].missing, Some(Missing::Program));
        for id in ["claude-code", "chatgpt"] {
            let plan = dardo_providers::find(id).unwrap();
            assert!(brains.sign_in(plan, config.clone()).await.is_err(), "{id}");
        }
        assert!(brains.add_to_claude().await.is_err());
    }

    /// The app of Ollama, or none, and how often it was opened.
    struct FakeApp {
        is_here: bool,
        /// Since when macOS lists it among those that run.
        runs: Cell<Option<Instant>>,
        opened: Cell<u32>,
    }

    impl App for FakeApp {
        fn is_here(&self) -> bool {
            self.is_here
        }

        /// One that runs is left alone. After its opening that takes a moment.
        fn open(&self) {
            let now = Instant::now();
            if self.runs.get().is_none_or(|at| at > now) {
                self.runs.set(Some(now + Duration::from_secs(1)));
                self.opened.set(self.opened.get() + 1);
            }
        }
    }

    /// What is answered where Ollama listens. Without answers nobody is there.
    struct Theirs {
        brains: Brains,
        app: Rc<FakeApp>,
        config: Rc<Config>,
        _home: TempDir,
        _server: StubServer,
    }

    fn theirs(is_here: bool, answers: impl IntoIterator<Item = Answer>) -> Theirs {
        let server = StubServer::start(answers);
        let there = server.url("/v1");
        let (home, mut brains) = brains(&[("DARDO_OLLAMA_BASE_URL", &there), ("OLLAMA_HOST", &there)]);
        let app = Rc::new(FakeApp {
            is_here,
            runs: Cell::default(),
            opened: Cell::new(0),
        });
        brains.ollama = Rc::new(Ollama::new(app.clone()));
        Theirs {
            config: Rc::new(settings(&brains)),
            brains,
            app,
            _home: home,
            _server: server,
        }
    }

    impl Theirs {
        /// What came of a press on the key, and how often the app was opened for it.
        async fn press(&self) -> (Result<(), Trouble>, u32) {
            let pick = Pick::of(dardo_providers::find("ollama").unwrap());
            let end = self.brains.take(pick, self.config.clone()).await;
            (end, self.app.opened.get())
        }

        /// How often the app was opened by now, after this model was wanted for a task.
        async fn wants(&self, model: &str) -> u32 {
            let http = Http::new();
            self.brains.outside().opens(model, &self.config, &http).await;
            self.app.opened.get()
        }

        /// What they hear of Ollama where it says who can think, if it is to do that with this model.
        async fn hears(&self, model: &str) -> Option<String> {
            let config = Config {
                provider: model.into(),
                ..(*self.config).clone()
            };
            let mut all = self.brains.providers(Rc::new(config)).await.into_iter();
            let ollama = all.find(|one| one.vendor == "ollama").unwrap();
            ollama.problem.map(|problem| problem.to_string())
        }
    }

    #[tokio::test]
    async fn a_closed_ollama_is_opened_and_then_taken() {
        // To a Mac that is nobody, too: its own AirPlay says so.
        let nobody = || Answer::status(403, "");
        let model = json!({"name": "qwen3-vl:4b", "model": "qwen3-vl:4b", "capabilities": ["completion", "vision"]});
        let list = || Answer::ok(json!({"models": [model]}).to_string());
        let word = json!({"message": {"content": "yellow"}, "done": true, "done_reason": "stop"});
        let word = Answer::ok(format!("{word}\n")).header("content-type", "application/x-ndjson");
        let theirs = theirs(true, [nobody(), nobody(), list(), list(), word]);
        assert_eq!(theirs.press().await, (Ok(()), 1));
        assert_eq!(settings(&theirs.brains).provider, "ollama:qwen3-vl:4b");
    }

    /// It answered which models it has, went away once more, and came back.
    #[tokio::test]
    async fn an_ollama_that_cuts_them_off_is_asked_again() {
        let nobody = || Answer::status(403, "");
        let model = json!({"name": "qwen3-vl:4b", "model": "qwen3-vl:4b", "capabilities": ["completion", "vision"]});
        let list = || Answer::ok(json!({"models": [model]}).to_string());
        let word = json!({"message": {"content": "yellow"}, "done": true, "done_reason": "stop"});
        let word = Answer::ok(format!("{word}\n")).header("content-type", "application/x-ndjson");
        let cut = word.clone().hangs_up();
        let answers = [nobody(), list(), list(), cut, nobody(), list(), list(), word];
        let theirs = theirs(true, answers);
        assert_eq!(theirs.press().await, (Ok(()), 1));
        assert_eq!(settings(&theirs.brains).provider, "ollama:qwen3-vl:4b");
    }

    #[tokio::test(start_paused = true)]
    async fn an_ollama_that_says_nothing_is_told_after_a_minute() {
        let (theirs, start) = (theirs(true, []), Instant::now());
        let (end, opened) = theirs.press().await;
        let is_app = matches!(
            &end,
            Err(Trouble::Away {
                start: Start::Unknown,
                ..
            })
        );
        assert!(is_app && opened == 1, "{end:?} {opened}");
        assert!((60..70).contains(&start.elapsed().as_secs()), "{:?}", start.elapsed());
    }

    /// Theirs is in a container that is off. The app listens somewhere else.
    #[tokio::test(start_paused = true)]
    async fn the_app_is_not_opened_for_an_ollama_at_another_port() {
        let (mut theirs, start) = (theirs(true, []), Instant::now());
        let container = ("DARDO_OLLAMA_BASE_URL".to_owned(), "http://localhost:9/v1".to_owned());
        theirs.config = Rc::new(Config {
            env: [container].into_iter().collect(),
            ..(*theirs.config).clone()
        });
        let (end, opened) = theirs.press().await;
        assert_eq!((end.is_err(), opened, start.elapsed().as_secs()), (true, 0, 0));
    }

    #[tokio::test]
    async fn an_ollama_that_is_not_there_is_not_waited_for() {
        let (end, opened) = theirs(false, []).press().await;
        let is_none = matches!(
            &end,
            Err(Trouble::Away {
                start: Start::Command(_),
                ..
            })
        );
        assert!(is_none && opened == 0, "{end:?} {opened}");
    }

    #[tokio::test]
    async fn what_they_ask_opens_a_closed_ollama_once() {
        let nobody = || Answer::status(403, "");
        let list = || Answer::ok(r#"{"models": []}"#);
        let theirs = theirs(true, [nobody(), nobody(), list(), list()]);
        assert_eq!(theirs.wants("vllm:mine").await, 0, "that is another one");
        assert_eq!(theirs.wants("ollama:qwen3-vl:4b").await, 1);
        assert_eq!(theirs.wants("ollama:qwen3-vl:4b").await, 1, "it is there");
    }

    /// Nobody has to hear of it before that did not help.
    #[tokio::test(start_paused = true)]
    async fn who_thinks_and_is_closed_is_a_problem_once_it_does_not_come() {
        let theirs = theirs(true, []);
        let (theirs_now, another) = ("ollama:qwen3-vl:4b", "vllm:mine");
        assert_eq!(theirs.hears(theirs_now).await, None);
        assert!(theirs.hears(another).await.is_some(), "they would have to press it");
        assert_eq!(theirs.wants(theirs_now).await, 1);
        let told = theirs.hears(theirs_now).await.unwrap();
        assert!(told.ends_with("Is it running?"), "{told}");
    }

    /// They wait a whole minute for it once, and again when they press its key.
    #[tokio::test(start_paused = true)]
    async fn an_ollama_that_stays_silent_holds_up_one_order() {
        let theirs = theirs(true, []);
        let mut waited = vec![];
        for _ in 0..3 {
            let start = Instant::now();
            theirs.wants("ollama:qwen3-vl:4b").await;
            waited.push(start.elapsed().as_secs() / 60);
        }
        assert_eq!((waited, theirs.app.opened.get()), (vec![1, 0, 0], 1));
        theirs.app.runs.take();
        assert_eq!(theirs.press().await.1, 2);
    }

    /// It has answered since: whatever they close after that is opened again.
    #[tokio::test(start_paused = true)]
    async fn an_ollama_that_came_after_all_is_opened_again() {
        let theirs = theirs(true, []);
        theirs.wants("ollama:qwen3-vl:4b").await;
        let is_here = Found {
            address: "http://localhost:11434/v1".into(),
            models: Ok(vec![]),
        };
        theirs.brains.ollama.seen(is_here, &theirs.config.env);
        theirs.app.runs.take();
        assert_eq!(theirs.wants("ollama:qwen3-vl:4b").await, 2);
    }

    /// It may be starting anew by itself, and otherwise nobody waits a minute for what is gone.
    #[tokio::test(start_paused = true)]
    async fn an_ollama_that_went_away_soon_is_opened_again_after_a_while() {
        let theirs = theirs(true, []);
        let wants = |seconds| timeout(Duration::from_secs(seconds), theirs.wants("ollama:qwen3-vl:4b"));
        assert!(wants(15).await.is_err());
        theirs.app.runs.take();
        assert!(wants(5).await.is_err());
        assert_eq!(theirs.app.opened.get(), 1);
        assert_eq!(wants(70).await, Ok(2));
    }

    /// Such as Live, and something that repeats, when Dardo starts.
    #[tokio::test(start_paused = true)]
    async fn two_that_want_it_at_once_open_it_once() {
        let theirs = theirs(true, []);
        let wants = || theirs.wants("ollama:qwen3-vl:4b");
        assert_eq!(tokio::join!(wants(), wants()), (1, 1));
    }

    /// On the page of who thinks, and where the app says why nothing goes on.
    #[tokio::test]
    async fn a_closed_ollama_is_known_before_they_press() {
        let theirs = theirs(true, []);
        let offers = theirs.brains.offers(theirs.config.clone()).await;
        let closed = offers.iter().filter(|offer| offer.closed() == Some(true));
        let closed: Vec<_> = closed.map(|offer| offer.provider.id).collect();
        assert_eq!((closed, theirs.app.opened.get()), (vec!["ollama"], 0));
        let providers = theirs.brains.providers(theirs.config.clone()).await;
        let ollama = providers.into_iter().find(|one| one.vendor == "ollama").unwrap();
        let told = ollama.problem.unwrap().to_string();
        assert!(told.ends_with("Is it running?"), "{told}");
    }
}

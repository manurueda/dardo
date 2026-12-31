//! Dardo from what they say or type to the hands, and back. Of the way in between only the ear and the model are
//! played. The clock stands still while there is anything to do.

use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::rc::Rc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dardo::{Installed, Outside};
use dardo_app::testing::{FakeSound, home};
use dardo_app::{Brain, Mac as _, Missing, NotFetched, Provider, Settings, SpeechModel, Talk, View, Why, Wish};
use dardo_hands::{Hands, Input, Scope, Takeover, Twice};
use dardo_http::Http;
use dardo_kernel::config::ConfigError;
use dardo_kernel::connection::Connection;
use dardo_kernel::job::unless;
use dardo_kernel::model::{Space, System};
use dardo_kernel::testing::{Reply, ScriptedModel};
use dardo_kernel::{Config, Conversation, Frame, Job, Limit, Limits, Model, ModelError, Recognizer, StreamTiming};
use dardo_models::followed;
use dardo_protocol::Mode;
use dardo_protocol::brain::End;
use dardo_providers::{At, Choice, Is, Kept as Keeps, Offer, Pick, SignIn, Trouble, find as find_provider, split_spec};
use dardo_speech::find;
use dardo_stage::testing::Read;
use dardo_usage::testing::Kept;
use dardo_voice::{Access, Permission};
use futures_util::future::{LocalBoxFuture, ready};
use futures_util::stream::LocalBoxStream;
use tokio::sync::{Notify, oneshot};
use tokio::task::spawn_blocking;
use tokio::time::{advance, sleep, timeout};

use super::voice::{MOMENT, Voice};
use super::{App, NOTES, Theirs, now};
use crate::brains::Brains;

/// Something that takes a model.
pub(super) const NOTE: &str = "Quiero escribir una nota nueva.";

/// In percent, of what they may ask Claude for in this week.
pub(super) const USED: u32 = 17;
/// What somebody new has to allow.
const PERMISSIONS: [Permission; 3] = [Permission::Microphone, Permission::Accessibility, Permission::Screen];
/// Longer than anything takes here, on a clock that no busy Mac slows down.
const MINUTE: Duration = Duration::from_secs(60);

pub(super) struct World {
    app: App,
    pub voice: Rc<Voice>,
    pub model: Rc<ScriptedModel>,
    /// Told, the connection between the app and its brain ends.
    pub breaks: Rc<Notify>,
    /// What stops Claude, until somebody brings it.
    pub lacks: Rc<Cell<Option<Missing>>>,
    /// Who was asked last, and how much it was to think.
    pub thinks: Rc<RefCell<(String, Option<String>)>>,
    _microphone: Job<()>,
    clock: RefCell<Option<Job<()>>>,
}

impl Deref for World {
    type Target = App;

    fn deref(&self) -> &App {
        &self.app
    }
}

impl World {
    /// An editor with this button is in front, and Live hears them if it is on. The model answers with `replies`.
    pub async fn new(settings: Settings, button: &str, replies: impl IntoIterator<Item = Reply>) -> World {
        // One on their computer, for those who chose it. Nobody is there: the model is played.
        let theirs = home(&[("DARDO_VLLM_BASE_URL", "http://127.0.0.1:1/v1")]);
        let app = async |brains, theirs| App::start(settings, button, brains, theirs).await;
        World::begin(replies, theirs.into(), None, app).await
    }

    /// Somebody has installed it a moment ago: they have agreed to nothing, and
    /// macOS has allowed nothing. `lacks`: what stops Claude there.
    pub async fn new_here(lacks: Option<Missing>) -> World {
        let app = async |brains, theirs| {
            let app = App::begin(Some(Settings::default()), "New note", brains, theirs);
            app.mac
                .access
                .borrow_mut()
                .extend(PERMISSIONS.map(|one| (one, Access::NotAsked)));
            app.until(|view| view.asks).await;
            app
        };
        World::begin([], home(&[]).into(), lacks, app).await
    }

    /// The same where those who make it can be told how it is used.
    pub async fn with_letters(settings: Settings, replies: impl IntoIterator<Item = Reply>) -> World {
        let (home, env) = home(&[]);
        let letters = Some(Kept::default());
        let app = async |brains, theirs| App::start(settings, "New note", brains, theirs).await;
        World::begin(replies, Theirs { home, env, letters }, None, app).await
    }

    /// They quit it, and the next one begins with all that this one has kept.
    pub async fn again(self, button: &str, replies: impl IntoIterator<Item = Reply>) -> World {
        let lacks = self.lacks.get();
        let theirs = self.app.quits().await;
        let app = async |brains, theirs| App::again(button, brains, theirs).await;
        World::begin(replies, theirs, lacks, app).await
    }

    async fn begin(
        replies: impl IntoIterator<Item = Reply>,
        theirs: Theirs,
        lacks: Option<Missing>,
        app: impl AsyncFnOnce(Rc<dyn dardo_app::Brains>, Theirs) -> App,
    ) -> World {
        // The hands have a clock of their own, and nobody can stop that. All that they do is before the session begins,
        // so nothing here depends on how long it took them.
        advance(MINUTE * 60).await;
        let (voice, model) = (Rc::<Voice>::default(), ScriptedModel::new(replies));
        let (breaks, lacks) = (Rc::<Notify>::default(), Rc::new(Cell::new(lacks)));
        let thinks = Rc::<RefCell<_>>::default();
        // Each reply is for their words. A model that is shown the screen while they still talk would spend one on that,
        // and whether it is shown hangs on which of its two pictures the film has just then.
        model.is_paid.set(true);
        let brains = Equipped {
            brains: Brains::new(
                theirs.env.clone(),
                Rc::new(Played(voice.clone(), model.clone(), thinks.clone())),
            ),
            breaks: breaks.clone(),
            lacks: lacks.clone(),
        };
        let app = app(Rc::new(brains), theirs).await;
        let hears_them = {
            let view = app.view.borrow();
            view.settings.live && !view.asks && lacks.get().is_none()
        };
        let world = World {
            _microphone: Job::spawn(microphone(app.sound.clone(), voice.clone())),
            clock: Some(Job::spawn(waits_for(app.mac.hands()))).into(),
            app,
            voice,
            model,
            breaks,
            lacks,
            thinks,
        };
        match hears_them {
            true => world.hears_them().await,
            // Nobody types so soon that the brain has not seen the screen.
            false => world.pass(1.0).await,
        }
        world
    }

    pub async fn hears_them(&self) {
        self.comes(|| matches!(self.view.borrow().talk, Talk::Live { .. }))
            .await;
    }

    /// This is on the screen from now on.
    pub fn films(&self, film: Job<()>) {
        // The one before ends with it.
        drop(self.app.film.replace(film));
    }

    /// They say it, and have said it when this is over.
    pub async fn says(&self, words: &str) {
        self.voice.says(words);
        self.comes(|| self.voice.is_silent()).await;
    }

    /// The same with the keys held, which they let go with the last word: nobody has written any of it down by then.
    pub async fn holds_and_says(&self, words: &str) {
        self.mac.touch(Takeover::Held(Twice::Down));
        self.says(words).await;
        self.mac.touch(Takeover::Held(Twice::Up));
    }

    pub fn types(&self, words: &str) {
        self.wishes.send(Wish::Ask(words.into())).unwrap();
    }

    /// An app comes to the front that has something to read, and the brain hears of it.
    pub async fn reads_notes(&self) {
        self.brings(NOTES, "Notes", "com.apple.Notes", "AXTextArea");
        self.pass(1.0).await;
    }

    /// The keys that mute and unmute.
    pub fn control_twice(&self) {
        self.mac.touch(Takeover::Control(Twice::Down));
        self.mac.touch(Takeover::Control(Twice::Up));
    }

    pub async fn pass(&self, seconds: f64) {
        sleep(Duration::from_secs_f64(seconds)).await;
    }

    /// It comes to that.
    pub async fn comes(&self, mut is_so: impl FnMut() -> bool) {
        in_time(async {
            while !is_so() {
                sleep(MOMENT).await;
            }
        })
        .await;
    }

    pub async fn until(&self, is_so: impl FnMut(&View) -> bool) -> View {
        in_time(self.app.until(is_so)).await
    }

    pub async fn sees(&self, that: fn(&Read) -> bool) {
        in_time(self.app.sees(that)).await;
    }

    pub async fn is_asked(&self) {
        in_time(self.app.is_asked()).await;
    }

    pub async fn is_told(&self) {
        in_time(self.app.is_told()).await;
    }

    /// What it did to the screen since the last look: "click", the keys, the text.
    pub fn did(&self) -> Vec<String> {
        let sent = self.mac.sent.sent().into_iter();
        let did = sent.filter_map(|(input, _)| match input {
            Input::Down { .. } => Some("click".into()),
            Input::KeyDown(key) => Some(key.into()),
            Input::Text(text) => Some(text),
            Input::Scroll { .. } => Some("scroll".into()),
            _ => None,
        });
        in_one_turn(did.collect())
    }

    /// What it does next. The hands press one key after the other, on a thread of their own, and may be in the middle
    /// of that.
    pub async fn does(&self) -> Vec<String> {
        let mut did = vec![];
        self.comes(|| {
            did = self.did();
            !did.is_empty()
        })
        .await;
        self.hands_are_through().await;
        did.extend(self.did());
        in_one_turn(did)
    }

    /// So many of the things they asked for are over, whatever came of them.
    pub async fn ends(&self, orders: usize) -> View {
        self.until(|view| view.orders.len() == orders).await
    }

    /// What came of each, the last one first.
    pub fn orders(&self) -> Vec<(String, End)> {
        let orders = &self.view.borrow().orders;
        orders.iter().map(|order| (order.said.clone(), order.ended)).collect()
    }

    pub fn says_to_them(&self, words: &str) -> bool {
        self.scene.borrow().read(now()).bubble.as_deref() == Some(words)
    }

    /// All that the hands were told until now is over.
    pub async fn hands_are_through(&self) {
        have_done_it(&self.mac.hands()).await;
    }

    /// They say this, and the hands stand still in the middle of the drag that comes of it until what this gives is
    /// dropped. The clock goes on all the same.
    pub async fn stands_still_in_a_drag(&self, words: &str) -> Sender<()> {
        let (told, are_there) = oneshot::channel();
        let (go_on, wait) = channel();
        let mut told = Some(told);
        self.mac.sent.after(3, move || {
            let _ = told.take().map(|told| told.send(()));
            let _ = wait.recv();
        });
        self.says(words).await;
        in_time(are_there).await.unwrap();
        self.clock.take();
        go_on
    }
}

/// A wheel turns in many small steps.
fn in_one_turn(mut did: Vec<String>) -> Vec<String> {
    did.dedup_by(|a, b| a == b && a == "scroll");
    did
}

/// What never comes fails the test that waits for it. Without this it would wait for ever, and say nothing.
async fn in_time<T>(what: impl Future<Output = T>) -> T {
    timeout(MINUTE, what).await.expect("it comes to that")
}

/// Claude writes one line after another: the first one so many seconds after it was asked.
pub fn lines<const N: usize>(first: f64, between: f64, lines: [&str; N]) -> Reply {
    Reply {
        deltas: lines.iter().map(|line| format!("{line}\n")).collect(),
        before_first: Duration::from_secs_f64(first),
        between: Duration::from_secs_f64(between),
        ..Reply::default()
    }
}

/// Tells who was asked, and how much it was to think.
struct Asked {
    model: Rc<ScriptedModel>,
    is: (String, Option<String>),
    thinks: Rc<RefCell<(String, Option<String>)>>,
}

impl Conversation for Asked {
    fn name(&self) -> &str {
        Conversation::name(&self.model)
    }

    fn space(&self) -> Space {
        Conversation::space(&self.model)
    }

    fn reads_ahead(&self) -> bool {
        self.model.reads_ahead()
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        self.model.ready()
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        self.thinks.replace(self.is.clone());
        self.model.ask(text, images, timing)
    }
}

/// The ear and the model of the user, whichever they chose.
struct Played(Rc<Voice>, Rc<ScriptedModel>, Rc<RefCell<(String, Option<String>)>>);

impl Outside for Played {
    fn model(&self, spec: &str, config: &Config, http: &Http) -> Result<Rc<dyn Model>, ConfigError> {
        match spec.starts_with("fake:") {
            // The demo is a part of the program.
            true => Installed.model(spec, config, http),
            false => Ok(self.1.clone()),
        }
    }

    /// The planner asks the others here, as it does with those that can hold none.
    fn conversation(&self, spec: &str, config: &Config, _: &Http, _: System) -> Option<Box<dyn Conversation>> {
        if !spec.starts_with("claude-code:") {
            return None;
        }
        let (model, thinks) = (self.1.clone(), self.2.clone());
        followed::conversation(spec, config, move |spec, config| {
            let provider = find_provider(&split_spec(spec).0).expect("it is in the table");
            let effort = config.effort_of(provider).map(String::from);
            // One that begins has heard nothing yet.
            model.forgot.set(true);
            Some(Box::new(Asked {
                model: model.clone(),
                is: (spec.into(), effort),
                thinks: thinks.clone(),
            }))
        })
    }

    /// So much of their week is used, for whoever wants to know.
    fn ask_limits<'a>(&self, config: &'a Config) -> LocalBoxFuture<'a, ()> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
        let week = Limit {
            hours: 168,
            percent: USED,
            until: now + 200_000.0,
        };
        config.limits.say(Limits {
            at: now,
            all: vec![week],
        });
        Box::pin(ready(()))
    }

    fn push_to_talk(&self, _: &Config, _: &Http) -> Rc<dyn Recognizer> {
        self.0.clone()
    }

    fn ear(&self, _: &Config) -> Result<Rc<dyn Recognizer>, String> {
        Ok(self.0.clone())
    }
}

/// The brains of the program, on a Mac where both are there as far as the app can tell.
struct Equipped {
    brains: Brains,
    breaks: Rc<Notify>,
    lacks: Rc<Cell<Option<Missing>>>,
}

/// Whoever thinks in these tests.
const CLAUDE: &str = "claude-code";

impl Equipped {
    fn stops_claude(&self) -> Option<Trouble> {
        let At::Program(program) = &find_provider(CLAUDE).expect("it is in the table").at else {
            unreachable!("it is a program");
        };
        self.lacks.get().map(|missing| match missing {
            Missing::Program => Trouble::NoProgram(*program),
            Missing::SignIn => Trouble::NoSignIn(*program),
        })
    }
}

impl dardo_app::Brains for Equipped {
    fn start(&self, config: Rc<Config>) -> Result<Rc<dyn Brain>, String> {
        let brain = self.brains.start(config)?;
        Ok(Rc::new(Connected(brain, self.breaks.clone())))
    }

    fn providers(&self, config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Provider>> {
        let claude = Provider {
            vendor: CLAUDE.into(),
            name: "Claude".into(),
            problem: self.stops_claude(),
            missing: self.lacks.get(),
            account: None,
        };
        let without_a_key = config.missing_key(&config.provider).map(|missing| Provider {
            vendor: split_spec(&config.provider).0,
            name: config.provider.clone(),
            problem: Some(missing.trouble(config.choose_in)),
            missing: None,
            account: None,
        });
        Box::pin(ready([claude].into_iter().chain(without_a_key).collect()))
    }

    fn offers(&self, config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Offer>> {
        let offers = self.brains.offers(config);
        let claude = Is::Plan(match self.lacks.get() {
            None => SignIn::Yes,
            Some(Missing::Program) => SignIn::NotInstalled,
            Some(Missing::SignIn) => SignIn::No,
        });
        Box::pin(async move {
            let mut offers = offers.await;
            let known = offers.iter_mut().find(|offer| offer.provider.id == CLAUDE);
            known.expect("it is in the table").is = claude;
            offers
        })
    }

    fn choices(&self, config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Choice>> {
        self.brains.choices(config)
    }

    fn keep(&self, provider: &dardo_providers::Provider, kept: &Keeps, config: &Config) -> Result<(), String> {
        self.brains.keep(provider, kept, config)
    }

    fn take(&self, pick: Pick, config: Rc<Config>) -> LocalBoxFuture<'static, Result<(), Trouble>> {
        if pick.provider.id != CLAUDE {
            return self.brains.take(pick, config);
        }
        Box::pin(ready(self.stops_claude().map_or(Ok(()), Err)))
    }

    fn forget_key(&self, provider: &'static dardo_providers::Provider) -> LocalBoxFuture<'static, Result<(), String>> {
        self.brains.forget_key(provider)
    }

    fn speech_models(&self) -> Vec<SpeechModel> {
        let ear = find("cohere:transcribe-2-nano").unwrap();
        vec![SpeechModel {
            spec: ear.spec.into(),
            is_here: true,
            hears: ear.hears().collect(),
        }]
    }

    fn download(&self, _: &str, _: Box<dyn Fn(f64)>) -> LocalBoxFuture<'static, Result<(), NotFetched>> {
        unreachable!("it is there")
    }

    /// It comes without anybody in it.
    fn install_claude(&self) -> LocalBoxFuture<'static, Result<(), Why>> {
        self.lacks.set(Some(Missing::SignIn));
        Box::pin(ready(Ok(())))
    }

    fn sign_in(
        &self,
        _: &'static dardo_providers::Provider,
        _: Rc<Config>,
    ) -> LocalBoxFuture<'static, Result<(), Why>> {
        self.lacks.set(None);
        Box::pin(ready(Ok(())))
    }

    fn add_to_claude(&self) -> LocalBoxFuture<'static, Result<(), Why>> {
        Box::pin(ready(Ok(())))
    }
}

struct Connected(Rc<dyn Brain>, Rc<Notify>);

impl Brain for Connected {
    fn attend(&self, app: Connection) -> LocalBoxFuture<'static, Result<(), String>> {
        let (attends, breaks) = (self.0.attend(app), self.1.clone());
        Box::pin(async move { unless(breaks.notified(), attends).await.unwrap_or(Ok(())) })
    }

    fn let_programs_ask(&self, on: bool) {
        self.0.let_programs_ask(on);
    }
}

/// It hears the room, too, for as long as the app has it open.
async fn microphone(sound: Rc<FakeSound>, voice: Rc<Voice>) {
    loop {
        sleep(MOMENT).await;
        let heard = voice.next();
        if sound.is_open() && !voice.is_lost.get() {
            sound.speak(&heard);
        }
    }
}

/// The clock goes on when nobody has anything to do, and knows nothing of the thread of the hands. It waits for them
/// here, a moment later at most.
async fn waits_for(hands: Rc<Hands>) {
    loop {
        sleep(MOMENT).await;
        let (told, are_through) = channel::<()>();
        let clock = spawn_blocking(move || are_through.recv());
        have_done_it(&hands).await;
        drop(told);
        let _ = clock.await;
    }
}

/// All that they were told until now.
async fn have_done_it(hands: &Hands) {
    let anywhere = Scope {
        mode: Mode::Drive,
        app: None,
        own: false,
    };
    hands.finds(String::new(), anywhere).await;
}

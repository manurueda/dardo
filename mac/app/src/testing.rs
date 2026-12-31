//! A Mac and brains that a test plays.

use std::cell::{Cell, RefCell, RefMut};
use std::collections::HashMap;
use std::io;
use std::pin::pin;
use std::rc::{Rc, Weak};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use dardo_eyes::{Seen, Sight};
use dardo_hands::testing::{FakePoster, FakeWorkspace};
use dardo_hands::{Hands, Runner, Scope, Stops, Stroke, Takeover, Tolerance, names_open_now};
use dardo_kernel::Config;
use dardo_kernel::config::{Env, Refused};
use dardo_kernel::connection::{Connection, Message};
use dardo_kernel::job::{Job, unless};
use dardo_language::Texts;
use dardo_protocol::Mode;
use dardo_protocol::brain::{ClientEvent, Incoming, encode_brain};
use dardo_protocol::ends::{Sign, Works};
use dardo_protocol::media::{self, MediaKind};
use dardo_providers::{Choice, Kept, Offer, Pick, Trouble};
use dardo_system::testing::FakeDesk;
use dardo_system::{Desk, Display, OwnWindows, Rect};
use dardo_voice::{Access, Heard, Permission, Reading, Whom};
use futures_util::future::{LocalBoxFuture, ready};
use serde_json::Value;
use tempfile::TempDir;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;
use tokio::task::{spawn_blocking, yield_now};
use tokio::time::{sleep, timeout};

use crate::claude::Missing;
use crate::ports::{
    Brain, Brains, Diary, Guard, Mac, NotFetched, Provider, Running, Sound, SpeechModel, TellSign, Why,
};

/// The display where the pointer is, and the one next to it.
pub const LEFT: u32 = 1;
pub const RIGHT: u32 = 2;

pub async fn soon<T>(what: impl Future<Output = T>) -> T {
    timeout(Duration::from_secs(8), what).await.expect("in time")
}

thread_local! {
    /// The hands of the Mac of this test. Each test has a thread of its own.
    static HANDS: RefCell<Weak<Hands>> = const { RefCell::new(Weak::new()) };
}

/// Everything that can go on now does, also what waits for the thread of the hands.
pub async fn settle() {
    // What comes of it can have to wait for them again.
    for _ in 0..2 {
        take_turns().await;
        hands_come_through().await;
    }
    take_turns().await;
}

async fn take_turns() {
    for _ in 0..100 {
        yield_now().await;
    }
}

/// They do one thing after another, so all before this is done when they answer.
async fn hands_come_through() {
    let Some(hands) = HANDS.with_borrow(Weak::upgrade) else {
        return;
    };
    // As long as another thread is at work, the clock of a test stands still.
    let (goes_on, stands) = mpsc::channel::<()>();
    let clock = spawn_blocking(move || stands.recv());
    let nowhere = Scope {
        mode: Mode::Drive,
        app: None,
        own: false,
    };
    hands.finds(String::new(), nowhere).await;
    drop(goes_on);
    let _ = clock.await;
}

/// It comes to its end, and soon. The thread of its hands may be the last to let go, and the clock of a test, which runs
/// ahead when nobody else has anything to do, knows nothing of that one.
pub async fn ends(app: Job<()>) {
    let (goes_on, stands) = mpsc::channel::<()>();
    let clock = spawn_blocking(move || stands.recv_timeout(Duration::from_secs(8)));
    soon(app).await;
    drop(goes_on);
    let _ = clock.await;
}

/// Whatever goes on meanwhile, nothing comes of it.
pub async fn is_waiting<T>(what: impl Future<Output = T>) -> bool {
    unless(settle(), pin!(what)).await.is_err()
}

/// A user who has nothing yet but these variables.
pub fn home(vars: &[(&str, &str)]) -> (TempDir, Env) {
    let home = tempfile::tempdir().unwrap();
    let place = ("HOME", home.path().to_str().unwrap());
    // They are looked for outside of it, too, and whoever runs the test may have them there.
    let nowhere = [("DARDO_CLAUDE_BIN", "/nowhere"), ("DARDO_CODEX_BIN", "/nowhere")];
    let vars = [place].into_iter().chain(nowhere).chain(vars.iter().copied());
    let env = vars.map(|(name, value)| (name.into(), value.into())).collect();
    (home, env)
}

struct Watch {
    sight: Sight,
    /// `None`: it is lost.
    seen: Option<UnboundedSender<Seen>>,
    running: Weak<()>,
}

pub struct FakeMac {
    pub desk: Arc<FakeDesk>,
    pub sent: FakePoster,
    pub workspace: FakeWorkspace,
    hands: Rc<Hands>,
    watches: RefCell<Vec<Watch>>,
    /// It does not hear the user's mouse and keyboard.
    pub deaf: Cell<bool>,
    guard: Rc<FakeGuard>,
    takeovers: RefCell<Option<UnboundedSender<Takeover>>>,
    /// What macOS says of what was not simply allowed.
    pub access: RefCell<HashMap<Permission, Access>>,
    pub allowed: RefCell<Vec<Permission>>,
    /// The next time it says what is open only after this.
    pub open_later: RefCell<Option<oneshot::Receiver<()>>>,
    /// Whose settings were opened.
    pub opened: RefCell<Vec<Permission>>,
    /// The names of the apps on it.
    pub installed: RefCell<Vec<String>>,
    pub clicks: Cell<u32>,
    pub locked: Cell<bool>,
    pub voice_over: Cell<bool>,
    /// As long as it asks, nobody misses the pictures that most tests do not show.
    pub asks: Cell<bool>,
    pub languages: RefCell<Vec<String>>,
    is_online: Cell<bool>,
    /// Who wants to know that, and whether they still do.
    internet: RefCell<Option<(UnboundedSender<bool>, Weak<()>)>>,
    pub copied: RefCell<String>,
    /// The pages that were opened.
    pub pages: RefCell<Vec<String>>,
    pub at_work: RefCell<Works>,
    /// What the user calls it, each time that somebody asked for that.
    pub called: RefCell<Vec<String>>,
    follows: RefCell<Vec<Follow>>,
    pub is_plugged_in: Cell<bool>,
    awake: RefCell<Weak<()>>,
}

/// Whoever follows a thing, for as long as `running` is there.
struct Follow {
    thing: String,
    tell: TellSign,
    running: Weak<()>,
}

#[derive(Default)]
pub struct FakeGuard {
    pub stops: Cell<Stops>,
    pub tolerance: Cell<Tolerance>,
    pub talks_with: Cell<Option<u64>>,
    pub leaves: RefCell<Vec<Stroke>>,
}

impl Guard for FakeGuard {
    fn heed(&self, stops: Stops) {
        self.stops.set(stops);
    }

    fn tolerate(&self, tolerance: Tolerance) {
        self.tolerance.set(tolerance);
    }

    fn talk_with(&self, modifiers: Option<u64>) {
        self.talks_with.set(modifiers);
    }

    fn leave(&self, ours: Vec<Stroke>) {
        self.leaves.replace(ours);
    }
}

impl FakeMac {
    pub fn with_two_displays() -> FakeMac {
        let desk = Arc::new(FakeDesk::new());
        let display = |id, x| Display {
            id,
            area: Rect::new(x, 0.0, 400.0, 200.0),
            scale: 2.0,
        };
        desk.have_displays(&[display(LEFT, 0.0), display(RIGHT, 400.0)]);
        let (sent, workspace) = (FakePoster::default(), FakeWorkspace::default());
        let hands = {
            let (desk, sent, workspace) = (desk.clone(), Box::new(sent.clone()), Box::new(workspace.clone()));
            Rc::new(Hands::start(move || Runner::new(desk, OwnWindows::default(), sent, workspace)).unwrap())
        };
        HANDS.replace(Rc::downgrade(&hands));
        FakeMac {
            desk,
            sent,
            workspace,
            hands,
            watches: RefCell::default(),
            deaf: Cell::default(),
            guard: Rc::default(),
            takeovers: RefCell::default(),
            access: RefCell::default(),
            allowed: RefCell::default(),
            open_later: RefCell::default(),
            opened: RefCell::default(),
            installed: RefCell::new(vec!["Chat".into(), "Editor".into()]),
            clicks: Cell::default(),
            locked: Cell::default(),
            voice_over: Cell::default(),
            asks: Cell::new(true),
            languages: RefCell::default(),
            is_online: Cell::new(true),
            internet: RefCell::default(),
            copied: RefCell::default(),
            pages: RefCell::default(),
            at_work: RefCell::default(),
            called: RefCell::default(),
            follows: RefCell::default(),
            is_plugged_in: Cell::new(true),
            awake: RefCell::default(),
        }
    }

    pub fn guard(&self) -> &FakeGuard {
        &self.guard
    }

    pub fn touch(&self, takeover: Takeover) {
        self.takeovers.borrow().as_ref().unwrap().send(takeover).unwrap();
    }

    /// They move the pointer, and that stops it whenever it counts.
    pub fn moves_the_pointer(&self) {
        if self.guard.stops.get() == Stops::All {
            self.touch(Takeover::Moves);
        }
    }

    /// Whether there is internet from now on.
    pub fn online(&self, is_there: bool) {
        self.is_online.set(is_there);
        if let Some((told, _)) = &*self.internet.borrow() {
            let _ = told.send(is_there);
        }
    }

    /// Somebody still wants to know that.
    pub fn is_watched(&self) -> bool {
        let internet = self.internet.borrow();
        internet.as_ref().is_some_and(|(_, running)| running.strong_count() > 0)
    }

    /// What is followed now.
    pub fn follows(&self) -> Vec<String> {
        let follows = self.follows.borrow();
        let goes_on = follows.iter().filter(|one| one.running.strong_count() > 0);
        goes_on.map(|one| one.thing.clone()).collect()
    }

    /// How many times somebody began to follow something.
    pub fn followed(&self) -> usize {
        self.follows.borrow().len()
    }

    /// Something happens with that thing. Whoever let go of it can hear the last of it.
    pub fn signs(&self, thing: &str, sign: Sign, is_behind: bool, name: Option<&str>) {
        let follows = self.follows.borrow();
        let one = follows.iter().rfind(|one| one.thing == thing);
        (one.expect("somebody followed it").tell)(sign, is_behind, name.map(str::to_owned));
    }

    pub fn is_kept_awake(&self) -> bool {
        self.awake.borrow().strong_count() > 0
    }

    /// What it looks at now.
    pub fn looks_at(&self) -> Option<Sight> {
        let watches = self.watches.borrow();
        let last = watches.last().filter(|watch| watch.seen.is_some())?;
        last.running.upgrade().map(|_| last.sight.clone())
    }

    /// How many times it was asked to look.
    pub fn looked(&self) -> usize {
        self.watches.borrow().len()
    }

    pub fn see(&self, news: Seen) {
        let mut watches = self.watches.borrow_mut();
        let seen = &mut watches.last_mut().unwrap().seen;
        let is_lost = matches!(news, Seen::Lost { .. });
        assert!(seen.as_ref().unwrap().send(news).is_ok());
        if is_lost {
            *seen = None;
        }
    }
}

impl Mac for FakeMac {
    fn desk(&self) -> Arc<dyn Desk> {
        self.desk.clone()
    }

    fn hands(&self) -> Rc<Hands> {
        self.hands.clone()
    }

    fn watch(&self, sight: Sight) -> (Running, UnboundedReceiver<Seen>) {
        let (seen, sees) = unbounded_channel();
        let running = Rc::new(());
        self.watches.borrow_mut().push(Watch {
            sight,
            seen: Some(seen),
            running: Rc::downgrade(&running),
        });
        (Box::new(running), sees)
    }

    fn guard(&self) -> Option<(Rc<dyn Guard>, UnboundedReceiver<Takeover>)> {
        if self.deaf.get() {
            return None;
        }
        let (told, takeovers) = unbounded_channel();
        self.takeovers.replace(Some(told));
        Some((self.guard.clone(), takeovers))
    }

    fn access(&self, permission: Permission) -> Access {
        self.access
            .borrow()
            .get(&permission)
            .copied()
            .unwrap_or(Access::Allowed)
    }

    fn allow(&self, permission: Permission) {
        self.allowed.borrow_mut().push(permission);
    }

    fn open_settings(&self, permission: Permission) {
        self.opened.borrow_mut().push(permission);
    }

    fn apps(&self) -> Vec<String> {
        self.installed.borrow().clone()
    }

    fn open_now(&self) -> LocalBoxFuture<'static, Vec<String>> {
        let (names, late) = (names_open_now(&*self.desk, None), self.open_later.take());
        Box::pin(async move {
            if let Some(late) = late {
                let _ = late.await;
            }
            names
        })
    }

    fn at_work(&self, of: String) -> LocalBoxFuture<'static, Works> {
        self.called.borrow_mut().push(of);
        Box::pin(ready(self.at_work.borrow().clone()))
    }

    fn follow(&self, thing: &str, tell: TellSign) -> Running {
        let running = Rc::new(());
        self.follows.borrow_mut().push(Follow {
            thing: thing.into(),
            tell,
            running: Rc::downgrade(&running),
        });
        Box::new(running)
    }

    fn stay_awake(&self) -> Option<Running> {
        let running = Rc::new(());
        self.is_plugged_in.get().then(|| {
            self.awake.replace(Rc::downgrade(&running));
            Box::new(running) as Running
        })
    }

    fn clicks(&self) -> u32 {
        self.clicks.get()
    }

    fn is_locked(&self) -> bool {
        self.locked.get()
    }

    fn has_voice_over(&self) -> bool {
        self.voice_over.get()
    }

    fn asks(&self) -> bool {
        self.asks.get()
    }

    fn internet(&self) -> (Running, UnboundedReceiver<bool>) {
        let (told, news) = unbounded_channel();
        let running = Rc::new(());
        self.internet.replace(Some((told, Rc::downgrade(&running))));
        self.online(self.is_online.get());
        (Box::new(running), news)
    }

    fn copy(&self, text: &str) {
        self.copied.replace(text.into());
    }

    fn browse(&self, page: &str) {
        self.pages.borrow_mut().push(page.into());
    }

    fn macos(&self) -> String {
        "27.0".into()
    }

    fn languages(&self) -> Vec<String> {
        self.languages.borrow().clone()
    }
}

/// It says only what the test has it say.
#[derive(Default)]
pub struct FakeBrain {
    /// Other programs may ask it.
    pub lets_programs_ask: Cell<bool>,
    sessions: Cell<usize>,
    now: RefCell<Option<Attended>>,
}

struct Attended {
    app: Connection,
    refuse: oneshot::Sender<String>,
    /// Every word that came.
    texts: Vec<String>,
    events: Vec<ClientEvent>,
    voice: Vec<i16>,
}

impl Brain for FakeBrain {
    fn attend(&self, app: Connection) -> LocalBoxFuture<'static, Result<(), String>> {
        let (refuse, refused) = oneshot::channel();
        self.sessions.set(self.sessions() + 1);
        self.now.replace(Some(Attended {
            app,
            refuse,
            texts: vec![],
            events: vec![],
            voice: vec![],
        }));
        Box::pin(async move { refused.await.map_or(Ok(()), Err) })
    }

    fn let_programs_ask(&self, on: bool) {
        self.lets_programs_ask.set(on);
    }
}

impl FakeBrain {
    /// How many it had until now.
    pub fn sessions(&self) -> usize {
        self.sessions.get()
    }

    /// What the app told it since the last time, but for its reports, which
    /// come all the time.
    pub fn heard(&self) -> Vec<ClientEvent> {
        std::mem::take(&mut self.listen().events)
    }

    /// All that the app wrote to it, its reports too.
    pub fn texts(&self) -> Vec<String> {
        self.listen().texts.clone()
    }

    /// What the microphone heard since the last time.
    pub fn voice(&self) -> Vec<i16> {
        std::mem::take(&mut self.listen().voice)
    }

    fn listen(&self) -> RefMut<'_, Attended> {
        let mut now = RefMut::map(self.now.borrow_mut(), |now| now.as_mut().expect("a session"));
        while let Ok(message) = now.app.heard.try_recv() {
            match message {
                Message::Text(text) => {
                    match Incoming::parse(&text).unwrap().event {
                        ClientEvent::ClientState(_) => {}
                        event => now.events.push(event),
                    }
                    now.texts.push(text);
                }
                Message::Media(sound) => {
                    let (.., sound) = media::decode(&sound).unwrap();
                    let samples = sound.as_chunks::<2>().0.iter();
                    now.voice.extend(samples.map(|sample| i16::from_le_bytes(*sample)));
                }
            }
        }
        now
    }

    pub fn say(&self, kind: &str, data: Value) {
        let text = encode_brain(kind, "evt_1", "s_1", 0.0, &data).unwrap();
        self.listen().app.told.send(Message::Text(text)).unwrap();
    }

    /// The model says this with its voice.
    pub fn speak(&self, samples: &[i16]) {
        let sound: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
        let sound = media::encode(MediaKind::VoiceOut, 0.0, 1, &sound);
        self.listen().app.told.send(Message::Media(sound)).unwrap();
    }

    /// It ends the session.
    pub fn refuse(&self, why: &str) {
        let now = self.now.take().unwrap();
        now.refuse.send(why.into()).unwrap();
    }
}

/// One brain for every choice, which the test plays.
#[derive(Default)]
pub struct FakeBrains {
    pub brain: Rc<FakeBrain>,
    started: RefCell<Vec<Rc<Config>>>,
    broken: RefCell<Option<String>>,
    pub providers: RefCell<Vec<Provider>>,
    pub offers: RefCell<Vec<Offer>>,
    /// What there is to choose of anybody.
    pub choices: RefCell<Vec<Choice>>,
    /// What was written into their settings: of whom, which model and which effort.
    pub kept: RefCell<Vec<(&'static str, Kept)>>,
    /// Why nothing can be written there.
    pub is_shut: RefCell<Option<String>>,
    pub takes: FakeTakes,
    /// Whose keys were forgotten.
    pub forgotten: RefCell<Vec<&'static str>>,
    /// How many times somebody wanted to know those.
    pub looks: Cell<usize>,
    /// The next time it says them only after this.
    pub looks_late: RefCell<Option<oneshot::Receiver<()>>>,
    pub speech_models: RefCell<Vec<SpeechModel>>,
    pub download: RefCell<Option<FakeDownload>>,
    /// To whom they were to sign in, each time.
    pub sign_ins: RefCell<Vec<&'static str>>,
    pub claude: FakeClaude,
}

/// Whom the user took, and what they say when the test has them say it.
#[derive(Default)]
pub struct FakeTakes {
    pub wanted: RefCell<Vec<Pick>>,
    /// The model that they had of that one, and who goes on in its place.
    pub refused: RefCell<Option<Refused>>,
    end: RefCell<Option<oneshot::Sender<Result<(), Trouble>>>>,
}

impl FakeTakes {
    /// The last one that they took.
    pub fn end(&self, how: Result<(), Trouble>) {
        let end = self.end.take().expect("they took somebody");
        end.send(how).unwrap();
    }
}

/// Claude Code comes, they sign in to it, and it takes the app among its tools,
/// when the test says so.
#[derive(Default)]
pub struct FakeClaude {
    pub wanted: RefCell<Vec<Missing>>,
    /// How many times it was to take the app.
    pub added: Cell<usize>,
    end: RefCell<Option<oneshot::Sender<Result<(), Why>>>>,
}

impl FakeClaude {
    fn want(&self, missing: Missing) -> LocalBoxFuture<'static, Result<(), Why>> {
        self.wanted.borrow_mut().push(missing);
        self.work()
    }

    fn work(&self) -> LocalBoxFuture<'static, Result<(), Why>> {
        let (end, ended) = oneshot::channel();
        self.end.replace(Some(end));
        Box::pin(async move { ended.await.unwrap() })
    }

    /// The last of what was wanted.
    pub fn end(&self, how: Result<(), &str>) {
        let end = self.end.take().expect("somebody wants it");
        assert!(end.send(how.map_err(why)).is_ok(), "nobody waits for it");
    }
}

/// The same in every language.
fn why(says: &str) -> Why {
    let says = says.to_owned();
    Box::new(move |_: &Texts| says.clone())
}

pub struct FakeDownload {
    tell: Box<dyn Fn(f64)>,
    end: oneshot::Sender<Result<(), NotFetched>>,
}

impl FakeDownload {
    pub fn tell(&self, share: f64) {
        (self.tell)(share);
    }

    pub fn end(self, how: Result<(), &str>) {
        self.ends(how, false);
    }

    /// It came for nothing too often, and says why.
    pub fn gives_up(self, says: &str) {
        self.ends(Err(says), true);
    }

    fn ends(self, how: Result<(), &str>, is_over: bool) {
        let how = how.map_err(|says| NotFetched {
            why: why(says),
            is_over,
        });
        assert!(self.end.send(how).is_ok(), "nobody waits for it");
    }

    pub fn is_given_up(&self) -> bool {
        self.end.is_closed()
    }
}

impl FakeBrains {
    pub fn break_with(&self, why: Option<&str>) {
        self.broken.replace(why.map(String::from));
    }

    /// The settings of each brain it started.
    pub fn started(&self) -> Vec<Rc<Config>> {
        self.started.borrow().clone()
    }
}

impl Brains for FakeBrains {
    fn start(&self, config: Rc<Config>) -> Result<Rc<dyn Brain>, String> {
        self.started.borrow_mut().push(config);
        self.brain.lets_programs_ask.set(false);
        match &*self.broken.borrow() {
            Some(why) => Err(why.clone()),
            None => Ok(self.brain.clone()),
        }
    }

    fn providers(&self, _config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Provider>> {
        self.looks.update(|looks| looks + 1);
        let (providers, late) = (self.providers.borrow().clone(), self.looks_late.take());
        Box::pin(async move {
            if let Some(late) = late {
                let _ = late.await;
            }
            providers
        })
    }

    fn offers(&self, _config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Offer>> {
        Box::pin(ready(self.offers.borrow().clone()))
    }

    fn choices(&self, _config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Choice>> {
        Box::pin(ready(self.choices.borrow().clone()))
    }

    fn keep(&self, provider: &dardo_providers::Provider, kept: &Kept, _config: &Config) -> Result<(), String> {
        if let Some(why) = self.is_shut.borrow().clone() {
            return Err(why);
        }
        self.kept.borrow_mut().push((provider.id, kept.clone()));
        Ok(())
    }

    fn take(&self, pick: Pick, config: Rc<Config>) -> LocalBoxFuture<'static, Result<(), Trouble>> {
        let (end, ended) = oneshot::channel();
        self.takes.wanted.borrow_mut().push(pick);
        self.takes.end.replace(Some(end));
        let refused = self.takes.refused.take();
        Box::pin(async move {
            let end = ended.await.unwrap();
            refused.into_iter().for_each(|refused| config.chosen.gives_way(refused));
            end
        })
    }

    fn forget_key(&self, provider: &'static dardo_providers::Provider) -> LocalBoxFuture<'static, Result<(), String>> {
        self.forgotten.borrow_mut().push(provider.id);
        Box::pin(ready(Ok(())))
    }

    fn speech_models(&self) -> Vec<SpeechModel> {
        self.speech_models.borrow().clone()
    }

    fn download(&self, _spec: &str, tell: Box<dyn Fn(f64)>) -> LocalBoxFuture<'static, Result<(), NotFetched>> {
        let (end, ended) = oneshot::channel();
        self.download.replace(Some(FakeDownload { tell, end }));
        Box::pin(async move { ended.await.unwrap() })
    }

    fn install_claude(&self) -> LocalBoxFuture<'static, Result<(), Why>> {
        self.claude.want(Missing::Program)
    }

    fn sign_in(
        &self,
        provider: &'static dardo_providers::Provider,
        _config: Rc<Config>,
    ) -> LocalBoxFuture<'static, Result<(), Why>> {
        self.sign_ins.borrow_mut().push(provider.id);
        self.claude.want(Missing::SignIn)
    }

    fn add_to_claude(&self) -> LocalBoxFuture<'static, Result<(), Why>> {
        self.claude.added.update(|added| added + 1);
        self.claude.work()
    }
}

/// A microphone that a test speaks into, and ears for what is said.
#[derive(Default)]
pub struct FakeSound {
    microphone: Rc<RefCell<Option<UnboundedSender<Heard>>>>,
    /// Which microphones were opened.
    pub opened: RefCell<Vec<Option<String>>>,
    others: RefCell<Vec<Whom>>,
    asks: RefCell<Option<Asks>>,
    pub played: RefCell<Vec<i16>>,
    /// The texts that it has read, and how it was told to read the last one.
    pub read: RefCell<Vec<String>>,
    pub reading: RefCell<Reading>,
    pub speaks: Cell<bool>,
    pub is_paused: Cell<bool>,
    pub hushed: Cell<usize>,
    /// What this Mac understands by itself.
    pub words: RefCell<Option<String>>,
    /// It takes a moment for that.
    pub is_slow: Cell<bool>,
}

/// Who wants to know the others, and whether they still do.
struct Asks {
    told: UnboundedSender<Vec<Whom>>,
    running: Weak<()>,
}

/// Its last sound has come when it closes.
struct FakeMicrophone(Rc<RefCell<Option<UnboundedSender<Heard>>>>);

impl Drop for FakeMicrophone {
    fn drop(&mut self) {
        self.0.take();
    }
}

impl FakeSound {
    pub fn is_open(&self) -> bool {
        self.microphone.borrow().is_some()
    }

    pub fn speak(&self, samples: &[i16]) {
        let samples = samples.into();
        self.tell(Heard::Sound { samples, level: 0.5 });
    }

    pub fn tell(&self, news: Heard) {
        let microphone = self.microphone.borrow();
        microphone.as_ref().expect("it is open").send(news).unwrap();
    }

    /// These apps use a microphone from now on, and no other.
    pub fn others_are(&self, names: &[&str]) {
        let them = names.iter().map(|name| Whom::App(name.to_string())).collect();
        self.others.replace(them);
        if let Some(asks) = &*self.asks.borrow() {
            let _ = asks.told.send(self.others.borrow().clone());
        }
    }

    /// Nobody tells of them any more.
    pub fn others_are_unknown(&self) {
        self.asks.take();
    }

    /// Somebody still wants to know them.
    pub fn is_asked(&self) -> bool {
        let asks = self.asks.borrow();
        asks.as_ref().is_some_and(|asks| asks.running.strong_count() > 0)
    }
}

impl Sound for FakeSound {
    /// One with a wire, which hears as soon as it is open.
    fn listen(&self, input: Option<&str>) -> (Running, UnboundedReceiver<Heard>) {
        let (told, heard) = unbounded_channel();
        told.send(Heard::Hears).unwrap();
        self.opened.borrow_mut().push(input.map(String::from));
        // One at a time has its own place.
        let place = &self.microphone;
        place.replace(Some(told));
        (Box::new(FakeMicrophone(place.clone())), heard)
    }

    fn others(&self) -> (Running, UnboundedReceiver<Vec<Whom>>) {
        let (told, others) = unbounded_channel();
        told.send(self.others.borrow().clone()).unwrap();
        let running = Rc::new(());
        let asks = Asks {
            told,
            running: Rc::downgrade(&running),
        };
        self.asks.replace(Some(asks));
        (Box::new(running), others)
    }

    fn play(&self, samples: &[i16]) {
        self.played.borrow_mut().extend(samples);
    }

    fn read(&self, reading: Reading) {
        if !reading.text.is_empty() {
            self.read.borrow_mut().push(reading.text.clone());
            self.speaks.set(true);
        }
        self.reading.replace(reading);
    }

    fn speaks(&self) -> bool {
        self.speaks.get()
    }

    fn pause(&self, is_paused: bool) {
        self.is_paused.set(is_paused);
    }

    fn hush(&self) {
        self.hushed.set(self.hushed.get() + 1);
        self.speaks.set(false);
    }

    fn transcribe(&self, _samples: Vec<i16>, _language: &str) -> LocalBoxFuture<'static, Result<String, String>> {
        let words = self.words.borrow().clone();
        let is_slow = self.is_slow.get();
        Box::pin(async move {
            if is_slow {
                sleep(Duration::from_millis(10)).await;
            }
            words.ok_or_else(|| "no words".into())
        })
    }
}

#[derive(Default)]
pub struct FakeDiary {
    /// What stands in it, without the times.
    lines: RefCell<Vec<String>>,
    /// macOS does not let it go.
    pub is_stuck: Cell<bool>,
}

impl FakeDiary {
    /// Since the last time.
    pub fn read(&self) -> Vec<String> {
        self.lines.take()
    }
}

impl Diary for FakeDiary {
    fn write(&self, line: &str) {
        self.lines.borrow_mut().push(line.into());
    }

    fn delete(&self) -> io::Result<()> {
        if self.is_stuck.get() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.lines.take();
        Ok(())
    }
}

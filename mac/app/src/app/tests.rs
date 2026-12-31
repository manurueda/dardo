//! The whole app, with a Mac, a brain and a user that the tests play.

mod account;
mod aloud;
mod behind;
mod bringing;
mod by_hand;
mod choosing;
mod diary;
mod hearing;
mod holding;
mod internet;
mod kept;
mod language;
mod left;
mod letters;
mod lights;
mod limits;
mod looking;
mod messages;
mod muting;
mod offering;
mod older;
mod orders;
mod programs;
mod record;
mod recording;
mod repeats;
mod reporting;
mod signing_in;
mod stuck;
mod to_do;
mod unseen;
mod updating;
mod usage;
mod waits;
mod ways;
mod welcome;
mod whats_new;
mod yielding;

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dardo_data::{Moment, Notes, SOME_APPS_ONLY, today};
use dardo_eyes::{Hold, Seen, Shot, Sight};
use dardo_hands::{Takeover, Tolerance, Twice};
use dardo_kernel::config::{Card, Env, Sources, SpokenShortcut};
use dardo_kernel::{Config, Job};
use dardo_language::{ENGLISH, Written, texts};
use dardo_protocol::Mode;
use dardo_protocol::brain::{ClientEvent, DrawKind};
use dardo_providers::{Program, Trouble};
use dardo_stage::keys::{Cap, Keys};
use dardo_stage::testing::Read;
use dardo_stage::{Scene, Speed, TextSize};
use dardo_system::testing::FakeElement;
use dardo_system::{Attribute, Mapping, Point, Rect};
use dardo_text::Language;
use dardo_update::testing::FakeUpdates;
use dardo_usage::Letterbox;
use dardo_voice::{Access, Heard, Lost, Permission};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;
use tokio::time::{pause, sleep, timeout};

use super::letters::sent_file;
use super::*;
use crate::ports::{Provider, SpeechModel};
use crate::shortcut::Shortcut;
use crate::testing::{FakeBrain, FakeBrains, FakeDiary, FakeMac, FakeSound, LEFT, RIGHT, ends, home, settle};
use crate::view::{Status, Talk, Way};

const CLAUDE: &str = "claude-code:claude-opus-5-6";
const GEMINI: &str = "gemini:gemini-3.1-flash-lite";
/// It hears them on this Mac.
const EAR: &str = "cohere:transcribe-2-nano";
const EDITOR: i32 = 10;
const SYSTEM_SETTINGS: i32 = 30;

struct World {
    mac: Rc<FakeMac>,
    brains: Rc<FakeBrains>,
    sound: Rc<FakeSound>,
    updates: Rc<FakeUpdates>,
    diary: Rc<FakeDiary>,
    /// Before the app starts. `None`: nobody named an address.
    letterbox: Option<Rc<dyn Letterbox>>,
    /// Before the app starts: what the user chose the last time.
    settings: Settings,
    env: Env,
    home: TempDir,
    running: Option<Running>,
}

struct Running {
    wishes: UnboundedSender<Wish>,
    touches: UnboundedSender<Touch>,
    view: watch::Receiver<View>,
    scene: watch::Receiver<Scene>,
    app: Job<()>,
}

impl World {
    /// Everything is there and allowed, and the user agreed to everybody.
    /// Live is off.
    fn new() -> World {
        let (home, env) = home(&[]);
        let agreed = ["Anthropic", "Google", "LLM Gateway", "OpenAI"];
        let brains = FakeBrains::default();
        brains.providers.replace(vec![provider("claude-code", None)]);
        brains.speech_models.replace(vec![speech_model(EAR, true)]);
        World {
            mac: Rc::new(FakeMac::with_two_displays()),
            brains: Rc::new(brains),
            sound: Rc::default(),
            updates: Rc::default(),
            diary: Rc::default(),
            letterbox: None,
            settings: Settings {
                welcomed: true,
                known_lights: [Light::Hears, Light::Thinks, Light::Muted, Light::Offline].into(),
                model: Some(CLAUDE.into()),
                speech: Some(EAR.into()),
                agreed: Some(agreed.map(String::from).into()),
                live: false,
                ..Settings::default()
            },
            env,
            home,
            running: None,
        }
    }

    /// The same, with Live as they find it.
    fn live() -> World {
        let mut world = World::new();
        world.settings.live = Settings::default().live;
        world
    }

    /// The same, and a session is open.
    async fn ready() -> World {
        let mut world = World::new();
        world.start();
        world.until(|view| view.doing.is_some()).await;
        world.brain().heard();
        world
    }

    /// The same, and they want to hear what it answers. They hold the keys to
    /// talk.
    async fn aloud() -> World {
        let mut world = World::new();
        (world.settings.speaks, world.settings.holds_to_talk) = (true, true);
        world.start();
        world.until(|view| view.doing.is_some()).await;
        world.brain().heard();
        world
    }

    /// The same, and Live hears them.
    async fn hearing() -> World {
        World::live().hears().await
    }

    async fn hears(mut self) -> World {
        self.start();
        self.until(|view| view.doing.is_some()).await;
        settle().await;
        self.speak(&[1]).await;
        lives(&self).await;
        self.brain().heard();
        self.brain().voice();
        self
    }

    /// What the user wrote in the settings file of the brain.
    fn set(&self, text: &str) -> PathBuf {
        let folder = self.home.path().join(".config/dardo");
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("config.toml");
        fs::write(&file, text).unwrap();
        file
    }

    /// A key that the program finds all the same: the file can name a variable
    /// that holds one.
    fn give_key(&mut self, name: &str) {
        let own = self.env.iter().chain([(name, "k")]);
        self.env = own.map(|(name, value)| (name.into(), value.into())).collect();
    }

    fn start(&mut self) {
        let places = self.places();
        self.settings.save(&settings_file(&places)).unwrap();
        let ports = Ports {
            brains: self.brains.clone(),
            mac: self.mac.clone(),
            sound: self.sound.clone(),
            updates: self.updates.clone(),
            diary: self.diary.clone(),
            letterbox: self.letterbox.clone(),
            places,
            env: self.env.clone(),
        };
        let (wishes, wished) = unbounded_channel();
        let (touches, touched) = unbounded_channel();
        let (seen, view) = watch::channel(first_view("1.2.3", &ports.places));
        let (stage, scene) = Stage::new(Choices::default(), now());
        self.running = Some(Running {
            wishes,
            touches,
            view,
            scene,
            app: Job::spawn(run(ports, wished, seen, stage, touched)),
        });
    }

    /// What macOS says of this from now on.
    fn lack(&self, permission: Permission, access: Access) {
        self.mac.access.borrow_mut().insert(permission, access);
    }

    /// Where the brain has what it keeps.
    fn data(&self) -> PathBuf {
        let sources = Sources {
            env: self.env.clone(),
            ..Sources::default()
        };
        Config::load(sources).unwrap().data_dir
    }

    fn places(&self) -> Places {
        let folder = self.home.path().join("Library/Application Support/Dardo");
        fs::create_dir_all(&folder).unwrap();
        Places {
            app: "/Applications/Dardo.app".into(),
            folder,
        }
    }

    fn running(&self) -> &Running {
        self.running.as_ref().expect("it started")
    }

    fn brain(&self) -> &FakeBrain {
        &self.brains.brain
    }

    /// The user wants this, and the app has done what it could.
    async fn wish(&self, wish: Wish) {
        self.running().wishes.send(wish).unwrap();
        settle().await;
    }

    async fn change(&self, change: impl FnOnce(&mut Settings) + Send + 'static) {
        self.wish(Wish::Change(Box::new(change))).await;
    }

    /// The talk keys go up, after they were down for long enough to speak.
    async fn let_go(&self) {
        sleep(Duration::from_millis(300)).await;
        self.wish(Wish::Talk(false)).await;
    }

    /// The talk keys go down and up again at once.
    async fn tap(&self) {
        self.wish(Wish::Talk(true)).await;
        self.wish(Wish::Talk(false)).await;
    }

    /// Esc, once more, and what it means: see [`dardo_hands::Takeover`].
    async fn escape(&self, means: Option<Takeover>) {
        self.mac.touch(Takeover::Escape);
        if let Some(means) = means {
            self.mac.touch(means);
        }
        settle().await;
    }

    async fn touch(&self, touch: Touch) {
        self.running().touches.send(touch).unwrap();
        settle().await;
    }

    /// The brain says this.
    async fn say(&self, kind: &str, data: Value) {
        self.brain().say(kind, data);
        settle().await;
    }

    /// They say something, and the brain hears of Live with it.
    async fn speak(&self, samples: &[i16]) {
        self.sound.speak(samples);
        settle().await;
    }

    async fn internet(&self, is_there: bool) {
        self.mac.online(is_there);
        settle().await;
    }

    async fn label(&self, label: &str) {
        self.say("computer.label.updated", json!({"label": label})).await;
    }

    /// Whether the model thinks about what they said, while nothing acts.
    async fn thinks(&self, thinks: bool) {
        let label = json!({"label": "Listening", "thinks": thinks});
        self.say("computer.label.updated", label).await;
    }

    async fn task(&self, id: u64, state: &str, title: &str) {
        let task = json!({"task_id": id, "state": state, "title": title, "origin": "user"});
        self.say("task.updated", task).await;
    }

    /// The brain sees the display on the left, with an app on it.
    async fn see(&self) {
        let desk = &self.mac.desk;
        let area = Rect::new(0.0, 0.0, 400.0, 200.0);
        desk.open_app(EDITOR, "Editor", "org.example.editor");
        desk.open_window(1, EDITOR, area);
        let mapping = Mapping {
            width: 200,
            height: 100,
            display: LEFT,
            area,
        };
        let shot = Shot {
            jpeg: b"a picture".into(),
            mapping,
            windows: None,
            changed: None,
            captured: now(),
        };
        self.mac.see(Seen::Shot(shot));
        settle().await;
    }

    /// The brain wants this done. It hears whether it was.
    async fn line(&self, line: &str) -> bool {
        self.does(json!({"cmd_id": "c1", "line": line, "frame_seq": 1})).await
    }

    /// The same, with all that the brain can say of a line.
    async fn does(&self, line: Value) -> bool {
        self.say("computer.commands", json!({"cmds": [line]})).await;
        let result = async {
            loop {
                let mut results = self.brain().heard().into_iter().filter_map(|event| match event {
                    ClientEvent::CommandResults(mut results) => results.results.pop(),
                    _ => None,
                });
                if let Some(result) = results.next() {
                    return result.ok;
                }
                sleep(Duration::from_millis(1)).await;
            }
        };
        let is_done = timeout(Duration::from_secs(8), result).await.expect("a result");
        settle().await;
        is_done
    }

    fn view(&self) -> View {
        self.running().view.borrow().clone()
    }

    fn scene(&self) -> Read {
        self.running().scene.borrow().read(now())
    }

    /// The card of what did not work, once it is there.
    async fn failure(&self) -> String {
        let mut scene = self.running().scene.clone();
        let is_there = scene.wait_for(|scene| scene.read(now()).failed.is_some());
        let scene = timeout(Duration::from_secs(8), is_there)
            .await
            .expect("a card")
            .unwrap();
        scene.read(now()).failed.unwrap()
    }

    /// They press "Report this" on it.
    async fn reports_it(&self) {
        let says = self.failure().await;
        self.touch(Touch::Report(says)).await;
    }

    /// What the user sees when it is so.
    async fn until(&self, is_so: impl FnMut(&View) -> bool) -> View {
        let mut view = self.running().view.clone();
        match timeout(Duration::from_secs(8), view.wait_for(is_so)).await {
            Ok(view) => view.expect("the app runs").clone(),
            Err(_) => panic!("{:#?}", self.view()),
        }
    }

    /// They change what a session cannot go on with.
    async fn another_session(&self) {
        let before = self.brain().sessions();
        self.change(|settings| settings.drawings_seen ^= true).await;
        self.after_sessions(before).await;
    }

    /// Another session than the ones before, which are so many.
    async fn after_sessions(&self, before: usize) {
        while self.brain().sessions() == before {
            sleep(Duration::from_millis(1)).await;
        }
        settle().await;
    }
}

fn asked(text: &str) -> impl Fn(&ClientEvent) -> bool {
    move |event| matches!(event, ClientEvent::InputTextAppend(said) if said.text == text)
}

fn provider(vendor: &str, problem: Option<Trouble>) -> Provider {
    Provider {
        vendor: vendor.into(),
        name: vendor.to_uppercase(),
        problem,
        missing: None,
        account: None,
    }
}

/// Nobody is signed in to this one.
fn signed_out(name: &'static str) -> Trouble {
    Trouble::NoSignIn(Program {
        name,
        page: "https://example.org",
        sign_in: Some("claude auth login"),
    })
}

fn speech_model(spec: &str, is_here: bool) -> SpeechModel {
    SpeechModel {
        spec: spec.into(),
        is_here,
        hears: Language::ALL.into(),
    }
}

// ---------------------------------------------------------------- it starts

#[tokio::test(flavor = "local")]
async fn it_opens_a_session_as_the_user_chose() {
    let mut world = World::new();
    world.settings.tolerance = Tolerance::Assistive;
    world.settings.companion = false;
    world.brains.speech_models.replace(vec![speech_model("cohere:x", true)]);
    world.start();
    assert_eq!(world.view().status(), Status::Starting);
    let view = world.until(|view| view.doing.is_some()).await;
    assert_eq!((view.status(), view.problem, view.asks), (Status::Ready, None, false));
    assert_eq!(world.brains.started()[0].provider, CLAUDE);
    assert_eq!(view.speech, [speech_model("cohere:x", true)]);
    assert_eq!(
        (view.talk, world.sound.is_open()),
        (Talk::Off, false),
        "they turned Live off"
    );
    let sharing = view.sharing.unwrap();
    assert_eq!(sharing.to(), ["Anthropic"]);
    let heard = world.brain().heard();
    let ClientEvent::SessionCreate(greeting) = &heard[0] else {
        panic!("{heard:?}")
    };
    assert_eq!((greeting.mode, greeting.drive_consent), (Mode::Drive, Some(true)));
    assert_eq!(world.mac.guard().tolerance.get(), Tolerance::Assistive);
    assert!(world.mac.looks_at().is_some());
}

/// What is under way goes on, and so does the answer to who asked for that.
#[tokio::test(flavor = "local")]
async fn it_works_behind_their_windows_once_they_say_so_and_in_the_same_session() {
    let world = World::ready().await;
    world.brain().heard();
    let modes = [Mode::Background, Mode::Drive, Mode::Background];
    for mode in modes {
        world.change(move |settings| settings.mode = mode).await;
    }
    let changes = world.brain().heard().into_iter().filter_map(|event| match event {
        ClientEvent::SessionUpdate(changed) => changed.mode,
        _ => None,
    });
    assert_eq!(
        (changes.collect::<Vec<_>>(), world.brain().sessions()),
        (modes.into(), 1)
    );
}

#[tokio::test(flavor = "local")]
async fn who_chose_nobody_to_listen_is_heard_in_live() {
    let mut world = World::new();
    world.settings.speech = None;
    world.set("local_stt = 'parakeet:ultra'");
    world.start();
    world.until(|view| view.doing.is_some()).await;
    assert_eq!(world.brains.started()[0].local_stt, "parakeet:ultra");
}

#[tokio::test(flavor = "local")]
async fn the_doctor_knows_what_the_app_lacks() {
    // For the second one there is no variable, only the name of its key.
    for (model, key) in [(GEMINI, "GEMINI_API_KEY"), ("llmgateway:m", "llmgateway")] {
        let mut world = World::new();
        world.settings.model = Some(model.into());
        world.mac.access.borrow_mut().insert(Permission::Screen, Access::Denied);
        world.start();
        world.until(|view| view.sharing.is_some()).await;
        world.wish(Wish::TalkKeys(Err("another app has them".into()))).await;
        let (check, _) = AppCheck::load(&world.env.home()).unwrap();
        let knows = AppCheck {
            app: "/Applications/Dardo.app".into(),
            asks: false,
            lacks: [Lack::Screen].into(),
            some_apps_only: false,
            no_picture: false,
            problem: None,
            shortcut_problem: Some("another app has them".into()),
            model: model.into(),
            missing_key: Some(key.into()),
        };
        assert_eq!(check, knows);
    }
}

/// An agent that installs it asks right after it has opened the app.
#[tokio::test(flavor = "local")]
async fn the_doctor_knows_that_the_app_waits_for_their_yes() {
    let mut world = World::new();
    world.settings.agreed = None;
    world.start();
    world.until(|view| view.asks).await;
    settle().await;
    let asks = || AppCheck::load(&world.env.home()).unwrap().0.asks;
    assert!(asks());
    world.wish(Wish::Agree(true)).await;
    assert!(!asks());
}

/// It speaks English, whatever the windows speak.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_doctor_knows_why_the_app_does_not_work() {
    let told = |world: &World| AppCheck::load(&world.env.home()).unwrap().0.problem;
    let spanish = |mut world: World| {
        world.mac.languages.replace(vec!["es-ES".into()]);
        world.start();
        world
    };

    let world = World::new();
    world.mac.deaf.set(true);
    let world = spanish(world);
    world.until(|view| view.problem.is_some()).await;
    let why = format!("Dardo could not stop for you: {}", ENGLISH.notices.input_monitoring);
    assert_eq!(told(&world), Some(why));
    world.mac.deaf.set(false);
    world.wish(Wish::Again).await;
    assert_eq!(told(&world), None);

    let world = World::new();
    world.brains.break_with(Some("Its folder is locked."));
    let world = spanish(world);
    world.until(|view| view.problem.is_some()).await;
    settle().await;
    let why = "The model does not start: Its folder is locked.";
    assert_eq!(told(&world).as_deref(), Some(why));

    let world = World::live();
    world.brains.speech_models.replace(vec![speech_model(EAR, false)]);
    let world = spanish(world);
    world.until(|view| view.download.is_some()).await;
    settle().await;
    assert_eq!(told(&world), None, "it is on its way");
    world.brains.download.take().unwrap().end(Err("HTTP 503"));
    settle().await;
    let why = "The speech model did not come: HTTP 503. I try again by myself.";
    assert_eq!(told(&world).as_deref(), Some(why));
}

/// "All good. Say “open Notes”", it told whoever had nothing to say it with.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_doctor_knows_why_nobody_hears_them_unless_they_want_it_so() {
    let told = |world: &World| AppCheck::load(&world.env.home()).unwrap().0.problem;
    let world = World::hearing().await;
    assert_eq!(told(&world), None);
    world.sound.tell(Heard::Lost(Lost::NoMicrophone));
    settle().await;
    let why = "This Mac has no microphone. Connect one, or a headset that has one.";
    assert_eq!(told(&world).as_deref(), Some(why));

    let mut world = World::live();
    world.settings.model = None;
    world.set("provider = 'ollama:qwen3-vl:4b'");
    world.start();
    let view = world.until(|view| view.live_waits.is_some()).await;
    assert_eq!(view.live_waits.unwrap().short, "No model runs Live");
    settle().await;
    assert_eq!(told(&world), None);
}

#[tokio::test(flavor = "local")]
async fn it_ends_when_the_user_quits() {
    let mut world = World::ready().await;
    let Running { wishes, app, .. } = world.running.take().unwrap();
    drop(wishes);
    ends(app).await;
    assert!(world.mac.looks_at().is_none());
}

// ----------------------------------------------------- what has to be right

#[tokio::test(flavor = "local")]
async fn nothing_is_sent_before_the_user_agrees() {
    let mut world = World::new();
    world.settings.agreed = None;
    world.start();
    let view = world.until(|view| view.asks).await;
    assert_eq!((view.status(), view.doing), (Status::NeedsYou, None));
    world.wish(Wish::Ask("open Notes".into())).await;
    world.wish(Wish::Talk(true)).await;
    assert_eq!(world.scene().pill, "First see what is sent");
    assert_eq!((world.brain().sessions(), world.sound.is_open()), (0, false));

    world.wish(Wish::Agree(true)).await;
    let view = world.until(|view| view.doing.is_some()).await;
    let named = ["Anthropic".to_owned()].into();
    assert_eq!((view.asks, &view.settings.agreed), (false, &Some(named)));
    let heard = world.brain().heard();
    assert!(heard.iter().any(asked("open Notes")), "{heard:?}");

    world
        .wish(Wish::Change(Box::new(|settings| settings.model = Some(GEMINI.into()))))
        .await;
    let view = world.until(|view| view.asks).await;
    assert_eq!(view.doing, None, "somebody else gets it now");
    world.wish(Wish::Ask("open Mail".into())).await;
    world.wish(Wish::Agree(false)).await;
    assert!(world.view().asks);
    world.change(|settings| settings.model = Some(CLAUDE.into())).await;
    world.until(|view| view.doing.is_some()).await;
    let heard = world.brain().heard();
    assert!(!heard.iter().any(asked("open Mail")), "{heard:?}");
}

#[tokio::test(flavor = "local")]
async fn it_says_what_macos_does_not_allow() {
    let mut world = World::new();
    let access = |permission, access| world.mac.access.borrow_mut().insert(permission, access);
    access(Permission::Screen, Access::Denied);
    access(Permission::Accessibility, Access::Denied);
    access(Permission::Microphone, Access::NotAsked);
    world.brains.providers.replace(vec![provider("gemini", None)]);
    world.start();
    let view = world.until(|view| !view.providers.is_empty()).await;
    assert_eq!(view.problem.unwrap().fix, Fix::Allow(Lack::Screen));
    assert_eq!(view.lacks, Lack::ALL.into());
    world.wish(Wish::Ask("open Notes".into())).await;
    let view = world.view();
    assert_eq!((view.status(), world.brain().sessions()), (Status::NeedsYou, 0));
    assert!(world.scene().pill.starts_with("Turn on Screen"), "{:?}", world.scene());

    world.mac.access.borrow_mut().remove(&Permission::Screen);
    world.wish(Wish::SeePermissions).await;
    assert_eq!(world.view().problem.unwrap().fix, Fix::Allow(Lack::Accessibility));
    world.mac.access.borrow_mut().remove(&Permission::Accessibility);
    world.wish(Wish::SeePermissions).await;
    let view = world.until(|view| view.doing.is_some()).await;
    assert_eq!((view.problem, view.lacks), (None, [Lack::Microphone].into()));
    let heard = world.brain().heard();
    assert!(!heard.iter().any(asked("open Notes")), "that was long ago: {heard:?}");
}

#[tokio::test(flavor = "local")]
async fn it_says_when_macos_allows_only_some_apps_and_goes_on() {
    let world = World::ready().await;
    world.lack(Permission::Accessibility, Access::SomeApps);
    world.wish(Wish::SeePermissions).await;
    let view = world.view();
    let problem = view.problem.unwrap();
    assert_eq!(
        (&*problem.notice.full, problem.fix),
        (SOME_APPS_ONLY, Fix::OpenSettings)
    );
    assert_eq!(world.scene().bubble.as_deref(), Some(SOME_APPS_ONLY));
    assert!(
        view.lacks.is_empty() && view.doing.is_some(),
        "it can still work in those"
    );
    let (check, _) = AppCheck::load(&world.env.home()).unwrap();
    assert!(check.some_apps_only, "the doctor knows it too");

    world.change(|settings| settings.mode = Mode::Background).await;
    assert_eq!(world.view().problem, None, "one of the two ways out");
    world.change(|settings| settings.mode = Mode::Drive).await;
    assert!(world.view().problem.is_some());
    world.lack(Permission::Accessibility, Access::Allowed);
    world.wish(Wish::Again).await;
    assert_eq!(world.view().problem, None, "the other one");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn its_button_leads_to_the_apps_they_chose_and_it_sees_when_they_choose_all() {
    let world = World::ready().await;
    world.wish(Wish::OpenSystemSettings).await;
    assert!(world.mac.opened.borrow().is_empty(), "nothing is to change there");
    world.lack(Permission::Accessibility, Access::SomeApps);
    world.wish(Wish::SeePermissions).await;
    world.wish(Wish::OpenSystemSettings).await;
    assert_eq!(*world.mac.opened.borrow(), [Permission::Accessibility]);
    sleep(Duration::from_secs(60)).await;
    assert!(world.view().problem.is_some());
    world.lack(Permission::Accessibility, Access::Allowed);
    sleep(Duration::from_secs(2)).await;
    assert_eq!(world.view().problem, None);
}

/// An update starts it again, several times a week.
#[tokio::test(flavor = "local")]
async fn that_some_apps_are_not_all_is_said_once_and_not_at_each_start() {
    let mut world = World::new();
    let told = AppCheck {
        app: "/Applications/Dardo.app".into(),
        asks: false,
        lacks: [].into(),
        some_apps_only: true,
        no_picture: false,
        problem: None,
        shortcut_problem: None,
        model: GEMINI.into(),
        missing_key: None,
    };
    told.save(&world.env.home()).unwrap();
    world.lack(Permission::Accessibility, Access::SomeApps);
    world.start();
    world.until(|view| view.doing.is_some()).await;
    assert_eq!(
        world.view().problem.unwrap().notice.full,
        SOME_APPS_ONLY,
        "the menu says it"
    );
    assert_ne!(world.scene().bubble.as_deref(), Some(SOME_APPS_ONLY));
}

#[tokio::test(flavor = "local")]
async fn it_says_why_it_cannot_read_an_app_they_did_not_choose() {
    let mut world = World::new();
    world.settings.mode = Mode::Background;
    world.lack(Permission::Accessibility, Access::SomeApps);
    world.start();
    world.until(|view| view.doing.is_some()).await;
    assert_ne!(world.scene().bubble.as_deref(), Some(SOME_APPS_ONLY));
    world.mac.see(Seen::Held(Hold::NoAccess));
    settle().await;
    assert_eq!(world.scene().bubble.as_deref(), Some(SOME_APPS_ONLY));
}

#[tokio::test(flavor = "local")]
async fn what_waited_is_not_done_after_a_stop() {
    let mut world = World::new();
    world.settings.agreed = None;
    world.start();
    world.until(|view| view.asks).await;
    world.wish(Wish::Ask("open Notes".into())).await;
    world.wish(Wish::Stop).await;
    world.wish(Wish::Agree(true)).await;
    world.until(|view| view.doing.is_some()).await;
    let heard = world.brain().heard();
    assert!(!heard.iter().any(asked("open Notes")), "{heard:?}");
}

#[tokio::test(flavor = "local")]
async fn what_they_allowed_long_after_it_was_said_counts() {
    let mut world = World::new();
    world.mac.access.borrow_mut().insert(Permission::Screen, Access::Denied);
    world.start();
    world.until(|view| view.problem.is_some()).await;
    world.mac.access.borrow_mut().clear();
    world.wish(Wish::Ask("open Notes".into())).await;
    let view = world.until(|view| view.doing.is_some()).await;
    assert_eq!(view.problem, None);
    assert!(world.brain().heard().iter().any(asked("open Notes")));
}

/// The user, and not the app.
fn open_the_settings_of_macos(world: &World) {
    let desk = &world.mac.desk;
    desk.open_app(SYSTEM_SETTINGS, "System Settings", "com.apple.systempreferences");
}

/// Nothing is allowed yet, and they clicked on "Allow".
async fn macos_asks() -> World {
    let mut world = World::new();
    world.mac.access.replace(HashMap::from([
        (Permission::Microphone, Access::NotAsked),
        (Permission::Accessibility, Access::Denied),
        (Permission::Screen, Access::Denied),
    ]));
    world.start();
    world.until(|view| view.problem.is_some()).await;
    assert_eq!((world.view().asked, world.mac.allowed.borrow().len()), (None, 0));
    world.wish(Wish::Allow).await;
    world
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn macos_asks_for_one_after_another() {
    let world = macos_asks().await;
    let mut asked = vec![];
    for (lack, permission) in [
        (Lack::Microphone, Permission::Microphone),
        (Lack::Accessibility, Permission::Accessibility),
        (Lack::Screen, Permission::Screen),
    ] {
        asked.push(permission);
        sleep(Duration::from_secs(3)).await;
        assert_eq!(world.view().asked, Some((lack, Way::Asks)));
        assert_eq!(*world.mac.allowed.borrow(), asked, "never two at once");
        world.mac.access.borrow_mut().remove(&permission);
        sleep(Duration::from_millis(1100)).await;
    }
    let view = world.view();
    assert_eq!((view.asked, view.problem, world.brain().sessions()), (None, None, 1));
    assert_eq!(
        (world.mac.allowed.borrow().len(), world.mac.opened.borrow().len()),
        (3, 0)
    );
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_settings_of_macos_are_left_when_its_question_brought_nothing() {
    let world = macos_asks().await;
    world.mac.access.borrow_mut().remove(&Permission::Microphone);
    sleep(Duration::from_secs(5)).await;
    let now = |way| Some((Lack::Accessibility, way));
    assert_eq!(world.view().asked, now(Way::Asks), "its question is new");
    sleep(Duration::from_secs(2)).await;
    assert_eq!(world.view().asked, now(Way::Settings));
    world.wish(Wish::OpenSystemSettings).await;
    assert_eq!(world.view().asked, now(Way::Asks));
    assert_eq!(*world.mac.opened.borrow(), [Permission::Accessibility]);

    open_the_settings_of_macos(&world);
    sleep(Duration::from_secs(60)).await;
    assert_eq!(world.view().asked, now(Way::Asks), "they look for it there");
    world.mac.desk.quit(SYSTEM_SETTINGS);
    sleep(Duration::from_secs(4)).await;
    assert_eq!(world.view().asked, now(Way::Asks));
    sleep(Duration::from_secs(3)).await;
    assert_eq!(world.view().asked, now(Way::Settings));

    world.mac.access.borrow_mut().remove(&Permission::Accessibility);
    sleep(Duration::from_secs(2)).await;
    assert_eq!(
        world.view().asked,
        Some((Lack::Screen, Way::Asks)),
        "it goes on by itself"
    );
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn an_app_that_runs_does_not_see_that_it_may_look_at_the_screen() {
    let world = macos_asks().await;
    world.mac.access.borrow_mut().remove(&Permission::Microphone);
    world.mac.access.borrow_mut().remove(&Permission::Accessibility);
    sleep(Duration::from_secs(10)).await;
    let now = |way| Some((Lack::Screen, way));
    assert_eq!(world.view().asked, now(Way::Settings), "they were not there");
    open_the_settings_of_macos(&world);
    sleep(Duration::from_secs(20)).await;
    assert_eq!(world.view().asked, now(Way::Asks));
    world.mac.desk.quit(SYSTEM_SETTINGS);
    sleep(Duration::from_secs(7)).await;
    assert_eq!(world.view().asked, now(Way::Restart));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn at_the_switch_it_says_what_to_do_until_they_click_there() {
    let world = macos_asks().await;
    let click = || world.mac.clicks.set(world.mac.clicks.get() + 1);
    let hint = async || {
        sleep(Duration::from_millis(1100)).await;
        world.scene().hint
    };
    let turn_on = Some("Turn on Dardo".to_owned());
    world.mac.access.borrow_mut().remove(&Permission::Microphone);
    assert_eq!(hint().await, None, "macOS asks for the next");
    click();
    open_the_settings_of_macos(&world);
    assert_eq!(hint().await, turn_on, "its question led them there");
    click();
    assert_eq!(hint().await, None);

    // It asks for the last one over its settings.
    world.mac.access.borrow_mut().remove(&Permission::Accessibility);
    assert_eq!([hint().await, hint().await], [None, turn_on.clone()]);
    click();
    assert_eq!(hint().await, turn_on);
    world.mac.desk.quit(SYSTEM_SETTINGS);
    assert_eq!(hint().await, None, "they are elsewhere");
    sleep(Duration::from_secs(5)).await;
    world.wish(Wish::OpenSystemSettings).await;
    open_the_settings_of_macos(&world);
    assert_eq!(hint().await, turn_on);
    click();
    assert_eq!(hint().await, None, "our button led them there");
}

/// They may have turned it on long ago.
#[tokio::test(flavor = "local", start_paused = true)]
async fn it_does_not_say_what_to_do_at_the_switch_once_nobody_looks() {
    let world = macos_asks().await;
    let hint = async |seconds: u64| {
        sleep(Duration::from_secs(seconds)).await;
        world.scene().hint.is_some()
    };
    open_the_settings_of_macos(&world);
    assert_eq!([hint(100).await, hint(25).await], [true, false], "they took too long");
    world.mac.desk.quit(SYSTEM_SETTINGS);
    assert!(!hint(5).await);

    // Live looks for as long as it lacks something.
    world.change(|settings| settings.live = true).await;
    world.wish(Wish::Allow).await;
    open_the_settings_of_macos(&world);
    assert_eq!([hint(100).await, hint(100).await], [true, true]);
    world.wish(Wish::Live(false)).await;
    assert!(!hint(0).await, "it hears nobody any more");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn nothing_more_is_asked_after_a_no() {
    let world = macos_asks().await;
    world.lack(Permission::Microphone, Access::Denied);
    sleep(Duration::from_millis(1100)).await;
    assert_eq!(world.view().asked, Some((Lack::Microphone, Way::Settings)), "at once");
    open_the_settings_of_macos(&world);
    sleep(Duration::from_secs(60)).await;
    assert_eq!(
        world.view().asked,
        Some((Lack::Microphone, Way::Asks)),
        "they may change it"
    );
    assert_eq!(*world.mac.allowed.borrow(), [Permission::Microphone]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_brain_that_cannot_start_needs_another_model() {
    let mut world = World::new();
    world.brains.break_with(Some("Claude Code is not installed."));
    world.start();
    let view = world.until(|view| view.problem.is_some()).await;
    let problem = view.problem.unwrap();
    assert_eq!(
        (problem.fix, &*problem.notice.full),
        (Fix::Models, "Claude Code is not installed.")
    );
    world.wish(Wish::Ask("open Notes".into())).await;
    assert_eq!(world.scene().bubble.as_deref(), Some("Claude Code is not installed."));

    world.brains.break_with(None);
    world.wish(Wish::Ask("open Notes".into())).await;
    world.until(|view| view.doing.is_some()).await;
    let heard = world.brain().heard();
    assert!(
        heard.iter().any(asked("open Notes")),
        "it was worth another try: {heard:?}"
    );
}

#[tokio::test(flavor = "local")]
async fn a_provider_that_is_not_ready_is_said_and_does_not_stop_anybody() {
    let mut world = World::new();
    let claude = provider("claude-code", Some(signed_out("Claude Code")));
    world.brains.providers.replace(vec![claude, provider("ollama", None)]);
    world.start();
    let view = world.until(|view| view.problem.is_some()).await;
    let problem = view.problem.unwrap();
    assert_eq!(
        (problem.fix, &*problem.notice.short),
        (Fix::Models, "CLAUDE-CODE is not ready")
    );
    assert!(view.doing.is_some());
    world.brains.providers.replace(vec![provider("claude-code", None)]);
    world.wish(Wish::Ask("open Notes".into())).await;
    let view = world.view();
    assert_eq!(view.problem, None, "they signed in meanwhile");
    assert!(world.brain().heard().iter().any(asked("open Notes")));
}

#[tokio::test(flavor = "local")]
async fn a_mistake_in_the_settings_file_is_said() {
    let mut world = World::new();
    let file = world.set("provider = 3");
    world.start();
    let view = world.until(|view| view.problem.is_some()).await;
    let problem = view.problem.unwrap();
    assert_eq!((problem.fix, view.doing), (Fix::Again, None));
    assert_eq!(problem.notice.short, "Your settings file has a mistake");
    world.wish(Wish::Again).await;
    assert!(world.view().problem.is_some());
    fs::remove_file(&file).unwrap();
    world.wish(Wish::Again).await;
    let view = world.until(|view| view.doing.is_some()).await;
    assert_eq!(view.problem, None);
}

#[tokio::test(flavor = "local")]
async fn it_does_not_use_the_mouse_when_nobody_could_stop_it() {
    let mut world = World::new();
    world.mac.deaf.set(true);
    world.start();
    let view = world.until(|view| view.problem.is_some()).await;
    assert_eq!(view.problem.unwrap().fix, Fix::Again);
    world.wish(Wish::Ask("open Notes".into())).await;
    assert_eq!(world.brain().sessions(), 0);
    let why = ENGLISH.notices.input_monitoring;
    assert_eq!(world.scene().bubble.as_deref(), Some(why));
    let (check, _) = AppCheck::load(&world.env.home()).unwrap();
    assert_eq!(check.shortcut_problem.as_deref(), Some(why), "the doctor knows it too");
    world.mac.deaf.set(false);
    world.wish(Wish::Ask("open Mail".into())).await;
    let heard = world.brain().heard();
    assert!(heard.iter().any(asked("open Mail")) && !heard.iter().any(asked("open Notes")));
}

#[tokio::test(flavor = "local")]
async fn who_keeps_the_mouse_hears_why_the_keys_do_nothing() {
    let mut world = World::new();
    world.mac.languages.replace(vec!["es-ES".into()]);
    world.settings.mode = Mode::Background;
    world.mac.deaf.set(true);
    world.start();
    let view = world.until(|view| view.doing.is_some()).await;
    assert_eq!(view.problem, None, "it can still work");
    let why = texts(Written::of("es")).notices.input_monitoring;
    assert_eq!(world.scene().bubble.as_deref(), Some(why));
    let problem = || AppCheck::load(&world.env.home()).unwrap().0.shortcut_problem;
    let why = ENGLISH.notices.input_monitoring;
    assert_eq!(problem().as_deref(), Some(why), "the doctor knows it too");

    let keys = |text: &str| Ok(TalkKey::Keys(text.parse().unwrap()));
    world.wish(Wish::TalkKeys(keys("option+space"))).await;
    assert_eq!(problem(), None, "macOS tells the app of these");
    world.wish(Wish::TalkKeys(keys("option+cmd"))).await;
    assert!(problem().is_some());
}

/// An app that they share, and one more, are a session each.
#[tokio::test(flavor = "local", start_paused = true)]
async fn that_nobody_could_stop_it_is_not_said_with_every_session() {
    let mut world = World::new();
    world.settings.mode = Mode::Background;
    world.mac.deaf.set(true);
    world.start();
    world.until(|view| view.doing.is_some()).await;
    assert!(world.scene().bubble.is_some());
    sleep(Duration::from_secs(60)).await;
    world.another_session().await;
    assert_eq!(world.scene().bubble, None);
    world.mac.deaf.set(false);
    world.another_session().await;
    assert_eq!(world.scene().bubble, None);
    world.mac.deaf.set(true);
    world.another_session().await;
    assert!(world.scene().bubble.is_some(), "it was right in between");
}

#[tokio::test(flavor = "local")]
async fn a_brain_that_ended_comes_back_with_the_next_thing_the_user_wants() {
    let world = World::ready().await;
    world.brain().refuse("It ran out of memory.");
    let view = world.until(|view| view.problem.is_some()).await;
    assert_eq!((view.problem.unwrap().fix, view.doing), (Fix::Again, None));
    let said = world.scene().bubble.unwrap();
    assert!(said.contains("It ran out of memory."), "{said}");
    world.wish(Wish::Ask("open Notes".into())).await;
    let view = world.until(|view| view.doing.is_some()).await;
    assert_eq!((view.problem, world.brain().sessions()), (None, 2));
    assert!(world.brain().heard().iter().any(asked("open Notes")));
    assert_eq!(world.brains.started().len(), 1, "it knows its models already");
}

// ------------------------------------------------- what the user asks for

#[tokio::test(flavor = "local")]
async fn what_they_ask_for_goes_on_and_is_remembered() {
    let mut world = World::ready().await;
    world.wish(Wish::Ask("  open Notes ".into())).await;
    let heard = world.brain().heard();
    assert!(heard.iter().any(asked("open Notes")), "{heard:?}");
    world.label("Working").await;
    world.task(1, "active", "open Notes").await;
    let view = world.view();
    assert_eq!((view.status(), &*world.scene().pill), (Status::Working, "Working"));
    assert!(view.knows_them);
    let heard = world.brain().heard();
    let remembers =
        |event: &ClientEvent| matches!(event, ClientEvent::MemorySet(memory) if memory.text.contains("open Notes"));
    assert!(heard.iter().any(remembers), "{heard:?}");
    world.task(1, "done", "open Notes").await;
    world.label("Listening").await;
    assert_eq!((world.view().status(), &*world.scene().pill), (Status::Ready, "Done"));

    world.start();
    let view = world.until(|view| view.knows_them).await;
    assert!(view.keeps_anything());
    world.wish(Wish::Forget).await;
    assert!(!world.view().keeps_anything());
}

/// It is theirs, and nobody asked them yet.
#[tokio::test(flavor = "local")]
async fn the_tasks_that_an_older_app_kept_are_there_until_they_delete_all() {
    let mut world = World::new();
    let file = tasks_file(&world.places());
    fs::write(&file, "[]").unwrap();
    world.start();
    let view = world.until(|view| view.doing.is_some()).await;
    assert!(view.keeps_anything() && file.exists());
    world.wish(Wish::Forget).await;
    assert!(!world.view().keeps_anything() && !file.exists());
}

#[tokio::test(flavor = "local")]
async fn nothing_is_remembered_when_they_do_not_want_it() {
    let world = World::ready().await;
    let own = world.brains.started()[0].remembered.clone();
    own.change(|all| all.push("I take the train".into())).unwrap();
    world.say("say", json!({"text": "Noted."})).await;
    assert!(world.view().knows_them);
    world.change(|settings| settings.memory = false).await;
    assert_eq!(own.list(), None, "nobody reads it, and nobody adds to it");
    world.task(1, "active", "open Notes").await;
    world.change(|settings| settings.memory = true).await;
    assert_eq!(own.list().unwrap(), ["I take the train"], "they did not delete it");
    let file = fs::read_to_string(memory_file(&world.places())).unwrap();
    assert!(!file.contains("open Notes"), "{file}");
}

/// Why nothing comes of what they asked is over with the first line that runs.
#[tokio::test(flavor = "local", start_paused = true)]
async fn that_a_model_is_slow_is_not_said_while_it_works() {
    let world = World::ready().await;
    world.see().await;
    for (waits, line, stays) in [
        (false, "click 10 10", true),
        (true, "click 10 10", false),
        (true, "press cmd+n", false),
    ] {
        let said = json!({"text": "I heard you.", "until_it_acts": waits});
        world.say("say", said).await;
        assert_eq!(world.scene().bubble.as_deref(), Some("I heard you."));
        assert!(world.line(line).await, "{line}");
        assert_eq!(world.scene().bubble.is_some(), stays, "{line}");
    }
}

/// Whoever goes by "to send the invoice to Ana" would send it.
#[tokio::test(flavor = "local")]
async fn what_an_older_app_noted_is_no_order_and_goes_with_the_rest() {
    let mut world = World::new();
    let older = r#"{"tasks": [], "preferences": [{"text": "to send the invoice to Ana"}]}"#;
    fs::write(memory_file(&world.places()), older).unwrap();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    let own = world.brains.started()[0].remembered.clone();
    assert_eq!(own.list(), Some(vec![]));
    let is_told = |heard: &[ClientEvent], text: &str| {
        let is_it = |event: &ClientEvent| matches!(event, ClientEvent::MemorySet(memory) if memory.text == text);
        heard.iter().any(is_it)
    };
    let heard = world.brain().heard();
    let notes = "Stated preferences: to send the invoice to Ana";
    assert!(is_told(&heard, notes), "{heard:?}");
    assert!(world.view().knows_them);
    // They have all of it forgotten.
    own.change(|all| all.push("I walk".into()));
    world.say("say", json!({"text": "Noted."})).await;
    own.clear();
    world.say("say", json!({"text": "It is gone."})).await;
    let heard = world.brain().heard();
    assert!(is_told(&heard, ""), "{heard:?}");
    assert!(!world.view().knows_them);
}

#[tokio::test(flavor = "local")]
async fn what_they_told_the_agent_to_remember_is_there_after_a_new_start() {
    let mut world = World::ready().await;
    let own = world.brains.started()[0].remembered.clone();
    assert_eq!(own.list(), Some(vec![]));
    let brains = world.brains.started().len();
    own.change(|all| all.extend(["I take the train", "My station is Riverside"].map(String::from)));
    world.say("say", json!({"text": "Noted."})).await;
    assert!(world.view().keeps_anything());
    assert_eq!(world.brains.started().len(), brains, "the same one goes on");
    world.start();
    world.until(|view| view.knows_them).await;
    let started = world.brains.started();
    let own = &started.last().unwrap().remembered;
    assert_eq!(own.list().unwrap(), ["I take the train", "My station is Riverside"]);
    // They have one forgotten, and then all of it.
    own.change(|all| all.remove(0));
    world.say("say", json!({"text": "It is gone."})).await;
    assert_eq!(
        world.known(),
        "# What Dardo knows of you\n\n- My station is Riverside\n"
    );
    own.change(|all| all.push("I walk".into()));
    world.wish(Wish::Forget).await;
    assert_eq!((world.known().as_str(), own.list()), ("", Some(vec![])));
    assert!(!world.view().keeps_anything());
}

impl World {
    /// Their file, as it stands there.
    fn known(&self) -> String {
        fs::read_to_string(knows_file(&self.places())).unwrap_or_default()
    }

    /// What the newest brain knows, a line for each.
    fn knows(&self) -> Vec<String> {
        let book = self.brains.started().last().unwrap().remembered.book().unwrap();
        book.sentences
            .into_iter()
            .chain(book.cards.iter().map(Card::told))
            .collect()
    }
}

const TWO_SENTENCES: &str =
    r#"{"tasks": [{"text": "open Notes"}], "remembered": [{"text": "I use Zed"}, {"text": "I walk"}]}"#;

#[tokio::test(flavor = "local")]
async fn what_they_told_it_before_moves_into_a_file_that_they_can_read() {
    let mut world = World::new();
    fs::write(memory_file(&world.places()), TWO_SENTENCES).unwrap();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    assert_eq!(world.known(), "# What Dardo knows of you\n\n- I walk\n- I use Zed\n");
    assert_eq!(world.knows(), ["I walk", "I use Zed"]);
}

#[tokio::test(flavor = "local")]
async fn what_they_change_by_hand_holds_for_the_next_request() {
    let mut world = World::new();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    assert_eq!(world.knows(), [""; 0]);
    fs::write(knows_file(&world.places()), "- I walk\n## Marta\nMy partner").unwrap();
    world.wish(Wish::Ask("write to Marta".into())).await;
    assert_eq!(world.knows(), ["I walk", "Marta: My partner"]);
    // They tell it something, and write there in the same minute.
    let own = world.brains.started().last().unwrap().remembered.clone();
    own.change_book(|book| book.cards[0].opens = Some("Slack".into()));
    fs::write(knows_file(&world.places()), "- I run\n## Marta\nMy partner, on leave").unwrap();
    world.say("say", json!({"text": "Noted."})).await;
    let both = "# What Dardo knows of you\n\n- I run\n\n## Marta\nopens: Slack\nMy partner, on leave\n";
    assert_eq!(world.known(), both);
    assert_eq!(world.knows(), ["I run", "Marta (opens: Slack): My partner, on leave"]);
}

/// It is still in their file, and stays there when Dardo writes something else into it.
#[tokio::test(flavor = "local")]
async fn what_has_ended_is_no_longer_told() {
    let mut world = World::new();
    let day = |days: i64| {
        let then = UNIX_EPOCH + Duration::from_secs(((today().days() + days) * 24 * 3600 + 12 * 3600) as u64);
        Moment::from(then).day().to_owned()
    };
    let theirs = format!("## Lisbon\nuntil: {}\n\n## Madrid\nuntil: {}\n", day(-3), day(3));
    fs::create_dir_all(world.places().folder).unwrap();
    fs::write(knows_file(&world.places()), &theirs).unwrap();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    assert_eq!(world.knows(), [format!("Madrid (until {})", day(3))]);
    let own = world.brains.started().last().unwrap().remembered.clone();
    own.change(|all| all.push("I walk".into()));
    world.say("say", json!({"text": "Noted."})).await;
    assert_eq!(
        world.known(),
        format!("# What Dardo knows of you\n\n- I walk\n\n{theirs}")
    );
}

/// What it is for is in no file but theirs: beside it there are only the times of each name.
#[tokio::test(flavor = "local")]
async fn a_card_that_nobody_needed_for_long_is_told_once_they_name_it() {
    let mut world = World::new();
    let file = knows_file(&world.places());
    let days = file.with_extension("json");
    fs::create_dir_all(world.places().folder).unwrap();
    fs::write(&file, "## Marta\nMy partner\n## Nora\nMy sister").unwrap();
    fs::write(&days, r#"{"Marta": "2020-01-01", "Nora": "2020-01-01"}"#).unwrap();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    let own = world.brains.started().last().unwrap().remembered.clone();
    assert_eq!((own.told(), world.knows().len()), (None, 2));
    own.need(|_| vec!["Marta".into()]);
    world.say("say", json!({"text": "Done."})).await;
    assert!(own.told().is_some_and(|told| told.ends_with("\n- Marta: My partner")));
    let kept: HashMap<String, HashMap<String, u64>> =
        serde_json::from_str(&fs::read_to_string(&days).unwrap()).unwrap();
    let [marta, nora] = ["Marta", "Nora"].map(|name| &kept[name]);
    assert_eq!((marta["kept"], nora.len()), (nora["kept"], 1), "{kept:?}");
    assert!(marta["used"] > marta["kept"], "{kept:?}");
    world.wish(Wish::Forget).await;
    assert!(!file.exists() && !days.exists());
}

/// What they wrote there themselves and nobody may hear is known to no brain, and goes with the rest.
#[tokio::test(flavor = "local")]
async fn no_brain_gets_a_secret_and_forget_all_takes_it() {
    let mut world = World::new();
    let theirs = "- I walk\n\n## The door\nIts code is 4711\n";
    fs::create_dir_all(world.places().folder).unwrap();
    fs::write(knows_file(&world.places()), theirs).unwrap();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    assert_eq!(world.knows(), ["I walk"]);
    let own = world.brains.started().last().unwrap().remembered.clone();
    own.change(|all| all[0] = "I run".into());
    world.say("say", json!({"text": "Noted."})).await;
    assert!(world.known().ends_with("- I run\n\n## The door\nIts code is 4711\n"));
    own.clear();
    world.say("say", json!({"text": "Gone."})).await;
    assert!(!knows_file(&world.places()).exists());
    assert!(!world.view().knows_them);
}

/// Also what an older app noted by itself, and what they asked for lately.
#[tokio::test(flavor = "local")]
async fn forget_all_leaves_nothing_in_either_file() {
    let mut world = World::new();
    let (theirs, before) = (knows_file(&world.places()), memory_file(&world.places()));
    fs::write(&theirs, "## Marta\nMy partner").unwrap();
    let noted = r#"{"tasks": [{"text": "open Notes"}], "preferences": [{"text": "I use Arc"}],
        "remembered": [{"text": "I walk"}]}"#;
    fs::write(&before, noted).unwrap();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    assert_eq!(world.knows()[0], "I walk");
    world.brains.started().last().unwrap().remembered.clear();
    world.say("say", json!({"text": "Gone."})).await;
    assert_eq!(world.knows(), [""; 0]);
    assert!(!theirs.exists());
    let left = Memory::load(&before);
    assert_eq!(left.context(), "");
    assert_eq!(left.told(), [""; 0]);
}

/// The request that told it says it as well, and stays no longer than that.
#[tokio::test(flavor = "local")]
async fn what_they_have_forgotten_is_gone_from_their_last_requests() {
    let mut world = World::new();
    let before = memory_file(&world.places());
    fs::create_dir_all(world.places().folder).unwrap();
    let asked = r#"{"tasks": [{"text": "open Notes"}, {"text": "Remember that I walk."}], "preferences": [],
        "remembered": [{"text": "I walk"}, {"text": "I run"}]}"#;
    fs::write(&before, asked).unwrap();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    let own = world.brains.started().last().unwrap().remembered.clone();
    own.change(|all| all.retain(|one| *one != "I walk"));
    world.say("say", json!({"text": "Gone."})).await;
    assert_eq!(world.knows(), ["I run"]);
    let left = Memory::load(&before);
    assert_eq!(left.context(), "Recent tasks (newest first): open Notes");
}

#[tokio::test(flavor = "local")]
async fn delete_all_takes_the_file_too() {
    let mut world = World::new();
    fs::create_dir_all(world.places().folder).unwrap();
    fs::write(knows_file(&world.places()), "## Marta\nMy partner").unwrap();
    world.start();
    world.until(|view| view.knows_them).await;
    settle().await;
    assert_eq!(world.knows(), ["Marta: My partner"]);
    world.wish(Wish::Forget).await;
    assert!(!knows_file(&world.places()).exists());
    assert_eq!(world.knows(), [""; 0]);
    assert!(!world.view().keeps_anything());
}

fn marta() -> Card {
    Card {
        name: "Marta".into(),
        text: "My partner".into(),
        ..Card::default()
    }
}

/// The one request that is still under way learns a card, and no other begins before that.
#[tokio::test(flavor = "local")]
async fn what_they_tell_it_after_delete_all_is_kept() {
    let mut world = World::new();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    world.wish(Wish::Forget).await;
    let own = world.brains.started().last().unwrap().remembered.clone();
    own.change_book(|book| book.cards.push(marta()));
    world.say("say", json!({"text": "Noted."})).await;
    assert_eq!(world.known(), "# What Dardo knows of you\n\n## Marta\nMy partner\n");
    assert_eq!(world.knows(), ["Marta: My partner"]);
}

/// A session that ends because of that can still learn one.
#[tokio::test(flavor = "local")]
async fn what_they_tell_it_as_their_settings_break_is_kept() {
    let mut world = World::new();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    let own = world.brains.started().last().unwrap().remembered.clone();
    world.set("cards = ");
    world.change(|settings| settings.model = Some(GEMINI.into())).await;
    assert!(world.view().problem.is_some());
    own.change_book(|book| book.cards.push(marta()));
    world.wish(Wish::Stop).await;
    assert_eq!(world.known(), "# What Dardo knows of you\n\n## Marta\nMy partner\n");
}

#[tokio::test(flavor = "local")]
async fn what_waits_in_their_file_is_told_once_they_want_memory() {
    let mut world = World::new();
    world.settings.memory = false;
    let theirs = "- I walk\n\n## Marta\nMy partner\n";
    fs::write(knows_file(&world.places()), theirs).unwrap();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    assert_eq!(world.known(), theirs);
    world.change(|settings| settings.memory = true).await;
    assert_eq!(world.knows(), ["I walk", "Marta: My partner"]);
}

#[tokio::test(flavor = "local")]
async fn without_memory_the_file_is_neither_read_nor_written() {
    let mut world = World::new();
    world.settings.memory = false;
    let theirs = "- I walk\n## Marta\nMy partner";
    fs::create_dir_all(world.places().folder).unwrap();
    fs::write(knows_file(&world.places()), theirs).unwrap();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    let own = world.brains.started().last().unwrap().remembered.clone();
    assert!(own.book().is_none());
    world.wish(Wish::Ask("write to Marta".into())).await;
    assert_eq!((own.told(), world.known()), (None, theirs.into()));
    // They want one, and later none again.
    world.change(|settings| settings.memory = true).await;
    world.wish(Wish::Ask("write to Marta".into())).await;
    assert_eq!(world.knows(), ["I walk", "Marta: My partner"]);
    world.change(|settings| settings.memory = false).await;
    assert!(own.book().is_none());
    assert_eq!(world.known(), theirs);
}

#[tokio::test(flavor = "local")]
async fn a_rehearsal_only_shows_what_it_would_do() {
    let world = World::ready().await;
    world.wish(Wish::Rehearse("open Notes".into())).await;
    world.after_sessions(1).await;
    let heard = world.brain().heard();
    let ClientEvent::SessionCreate(greeting) = &heard[0] else {
        panic!("{heard:?}")
    };
    assert_eq!(greeting.mode, Mode::DryRun);
    let again = |event: &ClientEvent| matches!(event, ClientEvent::InputTextAppend(said) if said.replay == Some(true));
    assert!(heard.iter().any(again), "{heard:?}");
    world.task(1, "active", "open Notes").await;
    world.say("say", json!({"text": "Two steps."})).await;
    let view = world.view();
    assert_eq!(view.rehearsal, Some(Rehearsal::Runs));
    assert!(!view.knows_them, "nobody asked to have it done");
    world.task(1, "done", "open Notes").await;
    world.until(|view| view.rehearsal == Some(Rehearsal::Done)).await;
    world.after_sessions(2).await;
    let heard = world.brain().heard();
    assert!(matches!(&heard[0], ClientEvent::SessionCreate(greeting) if greeting.mode == Mode::Drive));
}

#[tokio::test(flavor = "local")]
async fn a_rehearsal_makes_room_for_what_they_really_want() {
    let world = World::hearing().await;
    world.wish(Wish::Rehearse("open Notes".into())).await;
    world.after_sessions(1).await;
    assert_eq!(
        (world.view().talk, world.sound.is_open()),
        (Talk::LiveStarts, false),
        "nobody disturbs it"
    );
    world.wish(Wish::Ask("open Mail".into())).await;
    world.after_sessions(2).await;
    assert_eq!(world.view().rehearsal, None);
    world.speak(&[1]).await;
    let heard = world.brain().heard();
    assert!(matches!(&heard[0], ClientEvent::SessionCreate(greeting) if greeting.mode == Mode::Drive));
    let goes_live = |event: &ClientEvent| matches!(event, ClientEvent::LiveStart(_));
    assert!(
        heard.iter().any(asked("open Mail")) && heard.iter().any(goes_live),
        "{heard:?}"
    );
}

#[tokio::test(flavor = "local")]
async fn a_rehearsal_needs_their_yes_too() {
    let mut world = World::new();
    world.settings.agreed = None;
    world.start();
    world.until(|view| view.asks).await;
    world.wish(Wish::Rehearse("open Notes".into())).await;
    assert_eq!(world.view().rehearsal, Some(Rehearsal::Runs));
    world.wish(Wish::Agree(false)).await;
    assert_eq!((world.view().rehearsal, world.brain().sessions()), (None, 0));
}

#[tokio::test(flavor = "local")]
async fn a_rehearsal_says_why_it_failed() {
    let stopped = json!({"task_id": 1, "state": "stopped", "title": "x", "notes": ["one", "No such app."]});
    let error = json!({"code": "timeout", "message": "The model did not answer."});
    for (kind, data, why) in [
        ("task.updated", stopped, "No such app."),
        ("error", error, "The model did not answer."),
    ] {
        let world = World::ready().await;
        world.wish(Wish::Rehearse("open Notes".into())).await;
        world.after_sessions(1).await;
        world.say(kind, data).await;
        let view = world.until(|view| view.rehearsal != Some(Rehearsal::Runs)).await;
        assert_eq!(view.rehearsal, Some(Rehearsal::Failed(why.into())));
    }
    let world = World::ready().await;
    world.wish(Wish::Rehearse("open Notes".into())).await;
    world.wish(Wish::Stop).await;
    let failed = Some(Rehearsal::Failed(ENGLISH.orders.ended.by_hand.into()));
    world.until(|view| view.rehearsal == failed).await;
}

#[tokio::test(flavor = "local")]
async fn a_rehearsal_that_cannot_begin_has_failed() {
    let mut world = World::new();
    world.mac.access.borrow_mut().insert(Permission::Screen, Access::Denied);
    world.start();
    world.until(|view| view.sharing.is_some()).await;
    world.wish(Wish::Rehearse("open Notes".into())).await;
    let view = world.view();
    let Some(Rehearsal::Failed(why)) = view.rehearsal else {
        panic!("{view:?}")
    };
    assert_eq!(why, Lack::Screen.fix());
}

#[tokio::test(flavor = "local")]
async fn it_looks_where_they_are_when_they_ask() {
    let world = World::ready().await;
    let looks_at = |display| Some(Sight::Screen(Some(display)));
    let is_at = |x: f64| world.mac.desk.point(Point::new(x, 100.0));
    is_at(100.0);
    world.wish(Wish::Ask("what is this?".into())).await;
    assert_eq!(world.mac.looks_at(), looks_at(LEFT));
    is_at(500.0);
    world.task(1, "active", "what is this?").await;
    world.wish(Wish::Ask("and this?".into())).await;
    world.wish(Wish::Talk(true)).await;
    assert_eq!(world.mac.looks_at(), looks_at(LEFT), "it works there");
    world.let_go().await;
    world.task(1, "done", "what is this?").await;
    world.wish(Wish::Talk(true)).await;
    assert_eq!(world.mac.looks_at(), looks_at(RIGHT));
    is_at(100.0);
    world.wish(Wish::Ask("and this?".into())).await;
    assert_eq!(world.mac.looks_at(), looks_at(LEFT));
    world.task(2, "active", "and this?").await;
    world.another_session().await;
    is_at(500.0);
    world.let_go().await;
    world.wish(Wish::Talk(true)).await;
    assert_eq!(world.mac.looks_at(), looks_at(RIGHT), "that went with its session");
}

/// They ask about what lies under the pointer, on the right, and leave it there. The app with the keys is on the left.
#[tokio::test(flavor = "local")]
async fn an_answer_takes_the_pictures_to_no_other_display() {
    let world = World::ready().await;
    let looks_at = |display| Some(Sight::Screen(Some(display)));
    let desk = &world.mac.desk;
    desk.open_app(EDITOR, "Editor", "org.example.editor");
    desk.open_window(1, EDITOR, Rect::new(0.0, 0.0, 400.0, 200.0));
    desk.point(Point::new(500.0, 100.0));
    world.wish(Wish::Ask("what is this?".into())).await;
    assert_eq!(world.mac.looks_at(), looks_at(RIGHT));
    let mapping = Mapping {
        width: 200,
        height: 100,
        display: RIGHT,
        area: Rect::new(400.0, 0.0, 400.0, 200.0),
    };
    let shot = Shot {
        jpeg: b"a chart".into(),
        mapping,
        windows: None,
        changed: None,
        captured: now(),
    };
    world.mac.see(Seen::Shot(shot));
    settle().await;
    assert!(world.line("done \"It is a chart.\"").await);
    settle().await;
    world.wish(Wish::Ask("and what is this?".into())).await;
    assert_eq!(world.mac.looks_at(), looks_at(RIGHT), "the pointer lies there still");
}

/// They read on the right, with the pointer there, and the app with the keys is on the left. They ask twice, and move
/// nothing in between.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_second_question_is_about_what_they_look_at_too() {
    let mut world = World::new();
    world.settings.mode = Mode::Background;
    world.start();
    world.until(|view| view.doing.is_some()).await;
    world.see().await;
    world.mac.desk.point(Point::new(600.0, 10.0));
    let mut looked = vec![];
    for at in [10.0, 20.0] {
        world.wish(Wish::Talk(true)).await;
        looked.push(world.mac.looks_at());
        world.let_go().await;
        let asked = json!({"at": at, "said": "what does this say?"});
        world.say("order.began", asked).await;
        sleep(Duration::from_millis(1200)).await;
        settle().await;
        looked.push(world.mac.looks_at());
    }
    let theirs = Some(Sight::Screen(Some(RIGHT)));
    assert!(looked.iter().all(|at| *at == theirs), "{looked:?}");
}

#[tokio::test(flavor = "local")]
async fn it_looks_where_they_are_each_time_they_talk_in_live() {
    let world = World::hearing().await;
    let looks_at = |display| Some(Sight::Screen(Some(display)));
    let is_at = |x: f64| world.mac.desk.point(Point::new(x, 100.0));
    for (x, display) in [(100.0, LEFT), (500.0, RIGHT), (100.0, LEFT)] {
        is_at(x);
        world.say("live.activity", talks(true)).await;
        assert_eq!(world.mac.looks_at(), looks_at(display));
        world.say("live.activity", talks(false)).await;
    }
    world.task(1, "active", "what is this?").await;
    is_at(500.0);
    world.say("live.activity", talks(true)).await;
    assert_eq!(world.mac.looks_at(), looks_at(LEFT), "it works there");
}

#[tokio::test(flavor = "local")]
async fn what_went_on_ends_with_its_session() {
    for asks in [false, true] {
        let mut world = World::new();
        world.settings.agreed = Some(["Anthropic".to_owned()].into());
        world.start();
        world.until(|view| view.doing.is_some()).await;
        world.see().await;
        world.label("Working").await;
        world.task(1, "active", "open Notes").await;
        let check = json!({"cmd_id": "c1", "target": {"x": 10, "y": 10}, "frame_seq": 1});
        world.say("computer.safety.started", check).await;
        if asks {
            let question = json!({"confirm_id": "q1", "summary": "Press Send", "countdown_s": 3.0});
            world.say("confirm.request", question).await;
        }
        let hushed = world.sound.hushed.get();
        // There is no other session before they agree.
        world.change(|settings| settings.model = Some(GEMINI.into())).await;
        let view = world.until(|view| view.asks).await;
        let seen = world.scene();
        assert_eq!((seen.asks, seen.goes_to, &*seen.pill), (None, None, ""));
        assert_eq!(view.doing, None);
        assert_eq!(world.sound.hushed.get(), hushed + 1);
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn an_answer_is_shown_and_read_aloud_if_they_want_that() {
    let world = World::aloud().await;
    world.change(|settings| settings.speaks = false).await;
    world.say("say", json!({"text": "It is Tuesday."})).await;
    assert_eq!(world.scene().bubble.as_deref(), Some("It is Tuesday."));
    assert!(world.sound.read.borrow().is_empty());
    world.change(|settings| settings.speaks = true).await;
    world.say("say", json!({"text": "It is **Tuesday**."})).await;
    assert_eq!(*world.sound.read.borrow(), ["It is Tuesday."]);
    assert_eq!(world.scene().bubble.as_deref(), Some("It is Tuesday."));
    world.wish(Wish::Ask("open Notes".into())).await;
    assert_eq!(world.scene().bubble, None, "that was about something else");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_did_not_work_is_read_aloud_as_an_answer_is() {
    let world = World::aloud().await;
    let error = json!({"code": "save", "message": "The disk is full."});
    world.say("error", error).await;
    assert!(world.sound.read.borrow().is_empty(), "nobody asked for that");
    let error = json!({"code": "failed", "message": "It is gone.", "tried": ["Look in Downloads"]});
    world.say("error", error).await;
    assert_eq!(*world.sound.read.borrow(), ["It is gone."]);
}

#[tokio::test(flavor = "local")]
async fn what_did_not_work_is_on_a_card_until_they_ask_for_more() {
    let world = World::ready().await;
    let fails = |tried: Value| {
        let error = json!({"code": "failed", "message": "It is gone.", "tried": tried});
        world.say("error", error)
    };
    fails(json!(["Look in Downloads: no"])).await;
    assert_eq!(
        world.failure().await,
        "It is gone.",
        "what was tried is for whoever makes the app"
    );
    let seen = world.scene();
    assert_eq!((seen.bubble, &*seen.pill), (None, ""), "it is said once");
    world.wish(Wish::Ask("open Notes".into())).await;
    assert_eq!(world.scene().failed, None, "that was about something else");
    fails(json!([])).await;
    assert_eq!(world.failure().await, "It is gone.");
    world.mac.touch(Takeover::Escape);
    settle().await;
    assert_eq!(world.scene().failed, None);
}

#[test]
fn an_answer_is_not_said_twice() {
    for (speaks, has_voice_over) in [(false, false), (false, true), (true, false), (true, true)] {
        let settings = Settings {
            speaks,
            ..Settings::default()
        };
        let view = View {
            settings: settings.into(),
            ..View::default()
        };
        let is_ours = choices(&view, has_voice_over).speaks;
        assert_eq!(is_ours, speaks && !has_voice_over, "{speaks} {has_voice_over}");
    }
}

// ------------------------------------------------------------- they talk

#[tokio::test(flavor = "local")]
async fn they_talk_for_as_long_as_they_hold_the_keys() {
    let world = World::ready().await;
    world.change(|settings| settings.microphone = Some("desk".into())).await;
    world.say("say", json!({"text": "It is Tuesday."})).await;
    world.wish(Wish::Talk(true)).await;
    assert_eq!(*world.sound.opened.borrow(), [Some("desk".into())]);
    assert_eq!(
        (world.sound.hushed.get(), world.scene().bubble),
        (1, None),
        "not another word meanwhile"
    );
    assert_eq!((world.view().talk, &*world.scene().pill), (Talk::Held, "Listening"));
    world.sound.speak(&[1, 2]);
    settle().await;
    assert_eq!((world.brain().voice(), world.scene().voice), (vec![1, 2], 0.5));
    world.sound.speak(&[3]);
    world.let_go().await;
    assert_eq!(world.brain().voice(), [3], "it was on its way");
    let heard = world.brain().heard();
    assert!(matches!(heard[..], [ClientEvent::InputAudioEnd(_)]), "{heard:?}");
    assert!(!world.sound.is_open());
    let seen = world.scene();
    assert_eq!((world.view().talk, &*seen.pill, seen.voice), (Talk::Off, "", 0.0));
}

#[tokio::test(flavor = "local")]
async fn they_can_talk_again_before_it_has_heard_the_last_of_it() {
    let world = World::ready().await;
    world.wish(Wish::Talk(true)).await;
    world.sound.speak(&[1]);
    sleep(Duration::from_millis(300)).await;
    for on in [false, true] {
        world.running().wishes.send(Wish::Talk(on)).unwrap();
    }
    settle().await;
    let heard = world.brain().heard();
    assert!(matches!(heard[..], [ClientEvent::InputAudioEnd(_)]), "{heard:?}");
    world.sound.speak(&[2]);
    settle().await;
    assert_eq!((world.brain().voice(), world.view().talk), (vec![1, 2], Talk::Held));
    world.let_go().await;
    assert!(matches!(world.brain().heard()[..], [ClientEvent::InputAudioEnd(_)]));
}

#[tokio::test(flavor = "local")]
async fn they_can_talk_as_soon_as_it_has_started() {
    let mut world = World::new();
    world.start();
    // They were faster than the brain.
    world.wish(Wish::Talk(true)).await;
    assert_eq!(world.scene().pill, "Still starting");
    world.until(|view| view.talk == Talk::Held).await;
    assert!(world.sound.is_open());
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn macos_understands_them_when_the_brain_cannot() {
    let world = World::ready().await;
    let error = json!({"code": "audio", "message": "Speech service timed out.", "speech_fallback": true});
    world.wish(Wish::Talk(true)).await;
    world.sound.speak(&[1, 2]);
    world.let_go().await;
    world.sound.words.replace(Some(" open Notes ".into()));
    world.say("error", error.clone()).await;
    let heard = world.brain().heard();
    let spoken = |event: &ClientEvent| matches!(event, ClientEvent::InputTextAppend(said) if said.spoken == Some(true));
    assert!(
        heard.iter().any(spoken) && heard.iter().any(asked("open Notes")),
        "{heard:?}"
    );
    assert_eq!(world.scene().bubble.as_deref(), Some("open Notes"));
    sleep(Duration::from_millis(2500)).await;
    assert_eq!(world.scene().bubble, None, "they have let go of the keys");

    world.sound.is_slow.set(true);
    world.wish(Wish::Talk(true)).await;
    world.sound.speak(&[1, 2]);
    world.let_go().await;
    world.say("error", error.clone()).await;
    world.wish(Wish::Stop).await;
    sleep(Duration::from_millis(20)).await;
    let heard = world.brain().heard();
    assert!(!heard.iter().any(spoken), "they stopped it: {heard:?}");
    world.sound.is_slow.set(false);

    world.say("error", error.clone()).await;
    assert_eq!(
        world.scene().pill,
        "Speech service timed out.",
        "they said nothing since then"
    );
    world.sound.words.replace(None);
    world.wish(Wish::Talk(true)).await;
    world.sound.speak(&[1, 2]);
    world.let_go().await;
    world.say("say", json!({"text": ""})).await;
    world.say("error", error).await;
    assert_eq!(world.scene().pill, "Speech service timed out.");
}

#[tokio::test(flavor = "local")]
async fn what_they_said_before_a_stop_is_for_no_request() {
    let world = World::ready().await;
    world.sound.words.replace(Some("open Notes".into()));
    for lets_go in [false, true] {
        world.wish(Wish::Talk(true)).await;
        world.sound.speak(&[1, 2]);
        settle().await;
        if lets_go {
            world.let_go().await;
        }
        world.brain().heard();
        world.touch(Touch::Stop).await;
        assert_eq!((world.view().talk, world.sound.is_open()), (Talk::Off, false));
        world.let_go().await;
        // The brain had begun with it.
        let error = json!({"code": "audio", "message": "It timed out.", "speech_fallback": true});
        world.say("error", error).await;
        let heard = world.brain().heard();
        assert!(matches!(heard[..], [ClientEvent::InputNack(_)]), "{heard:?}");
    }
}

#[tokio::test(flavor = "local")]
async fn without_the_microphone_nobody_listens() {
    let world = World::ready().await;
    world
        .mac
        .access
        .borrow_mut()
        .insert(Permission::Microphone, Access::Denied);
    world.wish(Wish::Talk(true)).await;
    let view = world.view();
    assert_eq!((view.talk, world.sound.is_open()), (Talk::Off, false));
    assert_eq!(view.problem.unwrap().fix, Fix::Allow(Lack::Microphone));
    assert!(world.scene().pill.starts_with("Turn on Microphone"));
    world
        .mac
        .access
        .borrow_mut()
        .insert(Permission::Microphone, Access::NotAsked);
    world.wish(Wish::SeePermissions).await;
    assert!(world.view().problem.is_some(), "it is still not allowed");
    world.wish(Wish::Talk(true)).await;
    assert!(world.sound.is_open(), "macOS asks them");
    world.let_go().await;
    world
        .mac
        .access
        .borrow_mut()
        .insert(Permission::Microphone, Access::Denied);
    world.wish(Wish::Talk(true)).await;
    assert!(world.view().problem.is_some());
    world.mac.access.borrow_mut().remove(&Permission::Microphone);
    world.wish(Wish::SeePermissions).await;
    assert_eq!(world.view().problem, None);
}

/// Such as a Mac mini.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_mac_without_a_microphone_needs_one() {
    for (language, short, full) in [
        (
            "en-GB",
            "This Mac has no microphone: connect one",
            "This Mac has no microphone. Connect one, or a headset that has one.",
        ),
        (
            "es-ES",
            "Este Mac no tiene micrófono: conecta uno",
            "Este Mac no tiene micrófono. Conecta uno, o unos auriculares que lo tengan.",
        ),
    ] {
        let world = World::live();
        world.mac.languages.replace(vec![language.into()]);
        let world = world.hears().await;
        let finds_none = async || {
            world.sound.tell(Heard::Lost(Lost::NoMicrophone));
            settle().await;
        };
        for says in ["", short] {
            finds_none().await;
            assert_eq!(
                world.scene().pill,
                says,
                "while devices change there is none for a moment"
            );
            assert_eq!(world.view().live_waits.unwrap().full, full);
            sleep(Duration::from_secs(3)).await;
            settle().await;
        }
        world.wish(Wish::Live(false)).await;
        world.wish(Wish::Talk(true)).await;
        finds_none().await;
        let seen = world.scene();
        assert_eq!((&*seen.pill, seen.bubble.as_deref()), (short, Some(full)));
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn they_hear_of_a_microphone_that_gives_no_sound() {
    let world = World::ready().await;
    world.wish(Wish::Talk(true)).await;
    sleep(Duration::from_secs(3)).await;
    assert_eq!(world.scene().pill, "No microphone audio");
    world.sound.speak(&[1]);
    settle().await;
    assert_eq!(world.scene().pill, "Listening");
    world.brain().heard();
    world.sound.tell(Heard::Lost(Lost::Gone));
    settle().await;
    assert_eq!((world.view().talk, world.sound.is_open()), (Talk::Off, false));
    let seen = world.scene();
    assert_eq!(seen.pill, "Microphone stopped");
    assert_eq!(seen.bubble.as_deref(), Some("The microphone stopped: it is gone."));
    assert!(matches!(world.brain().heard()[..], [ClientEvent::InputAudioEnd(_)]));

    world.label("Working").await;
    world.wish(Wish::Talk(true)).await;
    sleep(Duration::from_secs(3)).await;
    assert_eq!(world.scene().pill, "Listening", "they wait for something else now");
    sleep(Duration::from_secs(10)).await;
    assert_eq!(
        (world.view().talk, &*world.scene().pill),
        (Talk::Off, "Microphone stopped")
    );
    assert!(world.brain().heard().is_empty(), "they said nothing");
}

// ------------------------------------------------------------------ Live

/// The brain says that Live is on.
async fn lives(world: &World) {
    let on = json!({"on": true, "provider": CLAUDE, "fps": 1.0});
    world.say("live.state", on).await;
}

/// How many times the brain heard that Live begins, since it was asked last.
fn begins(world: &World) -> usize {
    let heard = world.brain().heard();
    heard
        .iter()
        .filter(|event| matches!(event, ClientEvent::LiveStart(_)))
        .count()
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn live_goes_on_from_the_start_until_they_turn_it_off() {
    let mut world = World::live();
    world.settings.speaks = true;
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    assert_eq!((world.view().talk, world.sound.is_open()), (Talk::LiveStarts, true));
    assert_eq!(begins(&world), 0, "nobody knows yet whether the microphone works");
    world.speak(&[1, 2]).await;
    let heard = world.brain().heard();
    assert!(
        matches!(&heard[..], [ClientEvent::LiveStart(live)] if live.speak == Some(false)),
        "{heard:?}"
    );
    world.speak(&[3]).await;
    assert_eq!((world.brain().voice(), begins(&world)), (vec![1, 2, 3], 0));
    lives(&world).await;
    let live = Talk::Live {
        with: "claude-opus-5-6".into(),
        fps: Some(1.0),
    };
    assert_eq!((world.view().talk, &*world.scene().pill), (live, "Listening"));

    let hushed = world.sound.hushed.get();
    world.wish(Wish::Live(false)).await;
    assert_eq!((world.view().talk, world.sound.is_open()), (Talk::Off, false));
    assert_eq!(world.sound.hushed.get(), hushed + 1);
    assert!(matches!(world.brain().heard()[..], [ClientEvent::LiveStop]));
    lives(&world).await;
    assert_eq!(world.view().talk, Talk::Off);
    assert!(matches!(world.brain().heard()[..], [ClientEvent::LiveStop]), "too late");

    assert!(!Settings::load(&settings_file(&world.places())).live);
    sleep(Duration::from_secs(600)).await;
    assert!(!world.sound.is_open(), "it stays as they left it");
    world.wish(Wish::Live(true)).await;
    assert!(world.sound.is_open() && Settings::load(&settings_file(&world.places())).live);
}

#[tokio::test(flavor = "local")]
async fn what_is_said_in_live_is_shown_and_read_aloud() {
    let world = World::hearing().await;
    world.change(|settings| settings.speaks = true).await;
    world.speak(&[1]).await;
    lives(&world).await;
    let live = world.view().talk;
    world.wish(Wish::Talk(true)).await;
    assert_eq!(world.view().talk, live, "it hears them anyway");
    world.let_go().await;
    let words = |role: &str, text: &str| json!({"role": role, "text": text});
    world.say("live.transcript", words("user", "Open Notes")).await;
    assert_eq!(world.scene().bubble.as_deref(), Some("Open Notes"));
    world.say("live.transcript", words("agent", "Done.")).await;
    assert_eq!(world.scene().bubble.as_deref(), Some("Done."));
    assert!(world.sound.read.borrow().is_empty(), "it may go on");
    world.say("live.transcript", words("agent", "")).await;
    assert_eq!(*world.sound.read.borrow(), ["Done."]);
}

/// These words are there for so many seconds. `is_final`: they have finished.
async fn stays(world: &World, text: &str, is_final: bool, seconds: f64) {
    let heard = json!({"role": "user", "text": text, "final": is_final});
    world.say("live.transcript", heard).await;
    after(seconds - 0.2).await;
    assert_eq!(world.scene().bubble.as_deref(), Some(text), "final: {is_final}");
    after(0.6).await;
    assert_eq!(world.scene().bubble, None, "{text}, final: {is_final}");
}

/// They know what they said. Who stops in the middle of a sentence looks for the rest of it, and finds where they were.
#[tokio::test(flavor = "local")]
async fn what_they_have_said_goes_two_seconds_later() {
    let world = World::ready().await;
    stays(&world, "Open Notes", true, 2.0).await;
    stays(&world, "¿Qué hora es?", true, 2.0).await;
    stays(&world, "Open Notes", false, 6.0).await;
    stays(&world, "Open the", true, 6.0).await;
    stays(&world, "Escribe un correo a Ana y", true, 6.0).await;

    let mut world = World::live();
    world.settings.language = "de".into();
    let world = world.hears().await;
    stays(&world, "Öffne Notizen", true, 2.0).await;
    stays(&world, "Öffne Notizen und", true, 6.0).await;
}

#[tokio::test(flavor = "local")]
async fn they_can_see_what_today_has_used() {
    let world = World::ready().await;
    assert_eq!(world.view().tokens, None, "an older brain never says it");
    let used = json!({"input": 5000, "cached": 4000, "output": 60});
    world.say("tokens.today", used).await;
    let (used, at) = world.view().tokens.unwrap();
    assert_eq!((used.input, used.cached, used.output), (5000, 4000, 60));
    assert_eq!(used.microdollars, 0, "an older brain counts no money");
    let used = json!({"input": 5000, "cached": 4000, "output": 60, "microdollars": 3000, "unpriced": 7});
    world.say("tokens.today", used).await;
    let used = world.view().tokens.unwrap().0;
    assert_eq!((used.microdollars, used.unpriced), (3000, 7));
    let age = SystemTime::now().duration_since(UNIX_EPOCH + Duration::from_secs_f64(at));
    assert!(age.unwrap() < Duration::from_secs(60));
}

#[tokio::test(flavor = "local")]
async fn they_see_how_far_it_is_with_what_they_asked_for() {
    let world = World::ready().await;
    world.label("Working").await;
    let steps = ["Find the invoice", "Write it to Ana"];
    for done in [0, 1] {
        world.say("plan.updated", json!({"steps": steps, "done": done})).await;
        assert_eq!(world.scene().plan, Some((steps.map(String::from).to_vec(), done)));
    }
}

/// With their words, or because a model shows them.
#[tokio::test(flavor = "local")]
async fn all_the_steps_stay_when_they_ask_for_them() {
    let world = World::ready().await;
    world.label("Working").await;
    let steps = ["Find the invoice", "Copy the total", "Write it to Ana"];
    world.say("plan.updated", json!({"steps": steps, "done": 1})).await;
    let stay = || world.scene().keeps_the_list;
    assert!(!stay(), "they go back by themselves");
    for open in [true, false] {
        world.say("plan.show", json!({"open": open})).await;
        assert_eq!(stay(), open);
    }
    assert!(world.line("open \"Dardo steps\"").await);
    assert!(stay());
    assert_eq!(world.scene().bubble, None);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn who_asks_for_steps_that_are_not_there_is_told_so_and_who_listens_hears_it() {
    let world = World::aloud().await;
    let heard = || world.sound.read.borrow().last().cloned();
    for (asks, told) in [
        ("Show me the list", "There are no steps to see now"),
        ("Enséñame los pasos", "Ahora no hay pasos que ver"),
    ] {
        world.wish(Wish::Ask(asks.into())).await;
        assert!(world.line("open \"Dardo steps\"").await);
        assert_eq!((world.scene().bubble, heard()), (Some(told.into()), Some(told.into())));
    }
}

/// Nobody else can go on with it.
#[tokio::test(flavor = "local")]
async fn the_list_goes_with_the_brain() {
    let world = World::ready().await;
    world.label("Working").await;
    let steps = ["Find the invoice", "Write it to Ana"];
    world.say("plan.updated", json!({"steps": steps, "done": 1})).await;
    assert!(world.scene().plan.is_some());
    world.brain().refuse("It ran out of memory.");
    world.until(|view| view.problem.is_some()).await;
    assert_eq!(world.scene().plan, None);
}

#[tokio::test(flavor = "local")]
async fn they_see_what_waits_until_it_is_through_with_the_rest() {
    let world = World::ready().await;
    world.label("Working").await;
    let steps = ["Write it to Ana", "Book the court"];
    for done in [0, 1, 2] {
        let plan = json!({"steps": steps, "done": done, "added": [1]});
        world.say("plan.updated", plan).await;
        assert_eq!(world.scene().plan, Some((vec![steps[1].into()], done / 2)));
    }
}

/// What Live waits for, and how it comes.
struct Missing {
    /// As they find it.
    without: fn(&World),
    /// What the app says about it.
    says: fn(&View) -> bool,
    comes: fn(&World),
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn live_begins_by_itself_once_nothing_is_missing() {
    let cases = [
        Missing {
            without: |world| world.lack(Permission::Microphone, Access::NotAsked),
            says: |view| view.problem.as_ref().unwrap().fix == Fix::Allow(Lack::Microphone),
            comes: |world| world.mac.access.borrow_mut().clear(),
        },
        Missing {
            without: |world| world.lack(Permission::Screen, Access::Denied),
            says: |view| view.problem.as_ref().unwrap().fix == Fix::Allow(Lack::Screen),
            comes: |world| world.mac.access.borrow_mut().clear(),
        },
        Missing {
            without: |world| {
                let claude = provider("claude-code", Some(signed_out("Claude Code")));
                world.brains.providers.replace(vec![claude]);
            },
            says: |view| view.problem.as_ref().unwrap().notice.full == signed_out("Claude Code").to_string(),
            comes: |world| {
                world.brains.providers.replace(vec![provider("claude-code", None)]);
            },
        },
        Missing {
            without: |world| world.mac.deaf.set(true),
            says: |view| view.problem.as_ref().unwrap().fix == Fix::Again,
            comes: |world| world.mac.deaf.set(false),
        },
        Missing {
            without: |world| world.brains.break_with(Some("Claude Code is not installed.")),
            says: |view| view.problem.as_ref().unwrap().notice.full == "Claude Code is not installed.",
            comes: |world| world.brains.break_with(None),
        },
    ];
    for case in cases {
        let mut world = World::live();
        (case.without)(&world);
        world.start();
        sleep(Duration::from_secs(60)).await;
        let view = world.view();
        assert!((case.says)(&view), "{view:#?}");
        assert_eq!((view.talk, view.live_waits), (Talk::LiveStarts, None), "that says it");
        let seen = world.scene();
        assert_eq!((seen.bubble, &*seen.pill), (None, ""), "nobody is disturbed");
        assert!(world.sound.opened.borrow().is_empty() && world.mac.allowed.borrow().is_empty());
        (case.comes)(&world);
        let comes = async {
            while !world.sound.is_open() {
                sleep(Duration::from_millis(100)).await;
            }
        };
        timeout(Duration::from_secs(61), comes).await.expect("by itself");
        assert_eq!(world.view().problem, None);
        world.speak(&[1]).await;
        assert_eq!(begins(&world), 1);
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_thinks_answers_in_live_too() {
    let mut world = World::live();
    world.settings.model = None;
    // As `dardo use` and the window of the app write it.
    world.set("provider = 'ollama:qwen3-vl:4b'\nlive_provider = 'ollama:qwen3-vl:4b'");
    world.brains.providers.replace(vec![provider("ollama", None)]);
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    assert_eq!((world.view().live_waits, world.sound.is_open()), (None, true));
    world.speak(&[1]).await;
    assert_eq!(begins(&world), 1);
}

/// Whoever wrote only who does things did so when that had no Live, and no update opens
/// their microphone.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nobody_hears_them_when_no_model_runs_live() {
    for file in ["provider = 'ollama:qwen3-vl:4b'", "live_provider = 'off'"] {
        let mut world = World::live();
        world.settings.model = None;
        world.set(file);
        let there = ["claude-code", "ollama"].map(|vendor| provider(vendor, None));
        world.brains.providers.replace(there.into());
        world.start();
        sleep(Duration::from_secs(60)).await;
        let view = world.view();
        assert_eq!(
            (view.problem, view.live_waits.unwrap().short),
            (None, "No model runs Live".into()),
            "{file}"
        );
        assert!(world.sound.opened.borrow().is_empty(), "{file}");
        world.wish(Wish::Talk(true)).await;
        assert_eq!(world.view().talk, Talk::Held, "the keys work all the same");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_microphone_stays_closed_before_they_agree() {
    let mut world = World::live();
    world.settings.agreed = None;
    world.start();
    sleep(Duration::from_secs(60)).await;
    let view = world.view();
    assert!(view.asks && !world.sound.is_open() && view.live_waits.is_none());
    assert_eq!(world.brain().sessions(), 0);
    world.tap().await;
    world.wish(Wish::Agree(false)).await;
    assert!(world.view().settings.live, "that was about more than Live");
    world.wish(Wish::Agree(true)).await;
    settle().await;
    assert!(world.sound.is_open());
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn live_goes_on_when_the_microphone_is_back() {
    let world = World::hearing().await;
    let unplug = async || {
        world.sound.tell(Heard::Lost(Lost::Gone));
        settle().await;
    };
    unplug().await;
    let view = world.view();
    assert_eq!((view.talk, world.sound.is_open()), (Talk::LiveStarts, false));
    assert_eq!(view.live_waits.unwrap().short, "Live waits for the microphone");
    let seen = world.scene();
    assert_eq!((seen.bubble, &*seen.pill), (None, ""), "it may be back at once");
    sleep(Duration::from_secs(1)).await;
    settle().await;
    assert!(world.sound.is_open());
    begins(&world);
    world.speak(&[1]).await;
    assert_eq!((begins(&world), world.view().live_waits), (1, None));

    for says in ["Live waits for the microphone", "", ""] {
        unplug().await;
        let seen = world.scene();
        assert_eq!((&*seen.pill, seen.bubble), (says, None), "once is enough");
        sleep(Duration::from_secs(10)).await;
        settle().await;
        assert!(world.sound.is_open());
    }
    // It gives no sound at all.
    sleep(Duration::from_secs(5)).await;
    assert_eq!((&*world.scene().pill, begins(&world)), ("", 0));
    let waits = world.view().live_waits.unwrap();
    assert!(waits.full.contains("it is gone"), "{waits:?}");
    world.wish(Wish::Live(true)).await;
    assert_eq!(
        (&*world.scene().pill, world.view().live_waits),
        ("", None),
        "that was before"
    );
}

#[tokio::test(flavor = "local")]
async fn live_comes_back_after_a_brain_that_ended() {
    let world = World::hearing().await;
    world.brain().refuse("It ran out of memory.");
    world.until(|view| view.problem.is_some()).await;
    assert!(world.scene().bubble.unwrap().contains("It ran out of memory."));
    assert!(!world.sound.is_open());
    world.after_sessions(1).await;
    assert_eq!(world.view().problem, None);
    world.speak(&[1]).await;
    assert_eq!(begins(&world), 1);
    world.brain().refuse("And once more.");
    let view = world.until(|view| view.problem.is_some()).await;
    assert!(view.problem.unwrap().notice.full.contains("And once more."));
    let says = world.scene().bubble.unwrap_or_default();
    assert!(!says.contains("And once more."), "they know that already");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn live_says_why_it_stopped_and_tries_again() {
    let mut world = World::live();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    // Whether they are told of it.
    let refuse = async |why: &str| {
        world.say("live.state", json!({"on": false, "error": why})).await;
        world.scene().bubble.as_deref() == Some(why)
    };
    world.speak(&[1]).await;
    lives(&world).await;
    world.say("live.state", json!({"on": false})).await;
    assert!(matches!(world.view().talk, Talk::Live { .. }), "an echo of before");
    assert!(refuse("The plan has no use left.").await);
    assert_eq!((world.view().talk, world.sound.is_open()), (Talk::LiveStarts, false));
    assert_eq!(world.scene().pill, "Live stopped");
    assert!(world.view().settings.live, "they did not turn it off");

    sleep(Duration::from_secs(1)).await;
    settle().await;
    begins(&world);
    world.speak(&[1]).await;
    assert_eq!(
        (begins(&world), &*world.scene().pill),
        (1, "Live stopped"),
        "they still read"
    );
    assert!(!refuse("Not yet.").await, "they know");
    assert_eq!(world.view().live_waits.unwrap().full, "Not yet.");
    sleep(Duration::from_secs(1)).await;
    settle().await;
    assert!(!world.sound.is_open(), "less and less often");
    sleep(Duration::from_secs(1)).await;
    settle().await;
    world.speak(&[1]).await;
    // Now it fails at something they said.
    lives(&world).await;
    assert!(refuse("It is used up again.").await);
    world.wish(Wish::Live(true)).await;
    assert!(world.sound.is_open(), "they want it now");
    world.speak(&[1]).await;
    assert!(refuse("Not today.").await, "and want to know why not");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_was_signed_out_meanwhile_hears_what_to_do() {
    let world = World::hearing().await;
    let claude = |problem| world.brains.providers.replace(vec![provider("claude-code", problem)]);
    claude(Some(signed_out("Claude Code")));
    world
        .say("live.state", json!({"on": false, "error": "Claude Code answered 401."}))
        .await;
    let view = world.view();
    assert_eq!(
        view.problem.unwrap().notice.full,
        "Nobody is signed in to Claude Code. Type “claude auth login” in a terminal and sign in."
    );
    let opened = world.sound.opened.borrow().len();
    sleep(Duration::from_secs(60)).await;
    assert_eq!(world.sound.opened.borrow().len(), opened);
    claude(None);
    sleep(Duration::from_secs(11)).await;
    assert_eq!(
        (world.view().problem, world.sound.opened.borrow().len()),
        (None, opened + 1)
    );
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_answers_in_live_has_to_be_ready_too() {
    let mut world = World::live();
    world.set("live_provider = 'openai:gpt-realtime'\ndecider = 'local'");
    world.give_key("OPENAI_API_KEY");
    world.settings.speech = Some("off".into());
    let away = Trouble::Unreached { of: "OpenAI" };
    let openai = provider("openai", Some(away.clone()));
    world
        .brains
        .providers
        .replace(vec![provider("claude-code", None), openai]);
    world.start();
    sleep(Duration::from_secs(60)).await;
    let view = world.view();
    assert_eq!(view.problem.unwrap().notice.full, away.to_string());
    assert!(view.doing.is_some() && !world.sound.is_open());
    world.wish(Wish::Live(false)).await;
    assert_eq!(world.view().problem, None, "nobody needs it");
}

#[tokio::test(flavor = "local")]
async fn live_begins_after_the_last_of_what_they_said_with_the_keys() {
    let world = World::ready().await;
    world.wish(Wish::Talk(true)).await;
    world.wish(Wish::Live(true)).await;
    assert_eq!(world.view().talk, Talk::Held);
    world.speak(&[1]).await;
    world.brain().heard();
    world.sound.speak(&[2]);
    world.let_go().await;
    let heard = world.brain().heard();
    assert!(matches!(heard[..], [ClientEvent::InputAudioEnd(_)]), "{heard:?}");
    assert_eq!((world.brain().voice(), world.sound.is_open()), (vec![1, 2], true));
    world.speak(&[3]).await;
    assert_eq!(begins(&world), 1);
}

#[tokio::test(flavor = "local")]
async fn who_turns_live_on_hears_what_is_missing() {
    let world = World::ready().await;
    world.lack(Permission::Microphone, Access::NotAsked);
    world.wish(Wish::Live(true)).await;
    assert_eq!(*world.mac.allowed.borrow(), [Permission::Microphone], "macOS asks them");
    assert_eq!((&*world.scene().pill, world.sound.is_open()), ("", false));
    world.lack(Permission::Microphone, Access::Denied);
    world.wish(Wish::Live(true)).await;
    assert!(
        world.scene().pill.starts_with("Turn on Microphone"),
        "{:?}",
        world.scene()
    );
    assert_eq!(world.mac.allowed.borrow().len(), 1);

    let mut world = World::new();
    world.brains.speech_models.replace(vec![speech_model(EAR, false)]);
    world.start();
    world.until(|view| view.doing.is_some()).await;
    world.wish(Wish::Live(true)).await;
    assert_eq!(world.scene().pill, "Live waits for its speech model");
}

/// They want to say what to do instead.
#[tokio::test(flavor = "local")]
async fn live_goes_on_when_they_stop_everything() {
    let world = World::hearing().await;
    world.wish(Wish::Stop).await;
    let heard = world.brain().heard();
    assert!(matches!(heard[..], [ClientEvent::InputNack(_)]), "{heard:?}");
    assert!(matches!(world.view().talk, Talk::Live { .. }) && world.sound.is_open());
    world.speak(&[2]).await;
    assert_eq!((world.brain().voice(), begins(&world)), (vec![2], 0));
    assert_eq!(world.sound.opened.borrow().len(), 1, "it was open all the time");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_tap_of_the_talk_keys_turns_live_off_and_on() {
    let world = World::hearing().await;
    let keys = TalkKey::Keys("option+cmd+k".parse().unwrap());
    world.wish(Wish::TalkKeys(Ok(keys.clone()))).await;
    world.tap().await;
    assert_eq!((world.view().talk, world.sound.is_open()), (Talk::Off, false));
    assert_eq!(world.scene().bubble.as_deref(), Some("Muted. Press ⌥⌘K to unmute."));
    assert_eq!(world.scene().keys, Some(keys.keys(ENGLISH)), "one sees them");
    assert!(matches!(world.brain().heard()[..], [ClientEvent::LiveStop]));
    sleep(Duration::from_secs(600)).await;
    let saved = || Settings::load(&settings_file(&world.places())).live;
    assert_eq!((world.sound.is_open(), saved()), (false, false), "it stays like that");

    world.tap().await;
    assert_eq!((world.view().talk, saved()), (Talk::LiveStarts, true));
    assert_eq!(
        world.sound.opened.borrow().len(),
        2,
        "the one that opened with the keys"
    );
    // Some microphones take their time.
    sleep(Duration::from_secs(4)).await;
    assert_eq!(world.scene().bubble, None, "nobody hears them yet");
    world.speak(&[7]).await;
    assert_eq!(world.scene().bubble.as_deref(), Some("Listening"));
    let heard = world.brain().heard();
    assert!(
        matches!(heard[..], [ClientEvent::LiveStop, ClientEvent::LiveStart(_)]),
        "it forgets what it heard of the tap: {heard:?}"
    );

    world
        .say("live.transcript", json!({"role": "user", "text": "open"}))
        .await;
    let why = json!({"on": false, "error": "The plan has no use left."});
    world.say("live.state", why).await;
    sleep(Duration::from_secs(1)).await;
    settle().await;
    world.speak(&[1]).await;
    assert_eq!(begins(&world), 1);
    let says = world.scene().bubble;
    assert_eq!(says.as_deref(), Some("The plan has no use left."), "they know the rest");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn control_twice_mutes_and_unmutes() {
    let twice = async |world: &World, seconds: f64, ends: Twice| {
        world.mac.touch(Takeover::Control(Twice::Down));
        settle().await;
        let talk = world.view().talk;
        sleep(Duration::from_secs_f64(seconds)).await;
        world.mac.touch(Takeover::Control(ends));
        settle().await;
        (talk, world.view().settings.live)
    };
    let world = World::hearing().await;
    assert!(!twice(&world, 0.1, Twice::Up).await.1);
    let says = world.scene();
    assert_eq!(says.bubble.as_deref(), Some("Muted. Press Control twice to unmute."));
    assert_eq!(says.keys, Some(TalkKey::ControlTwice.keys(ENGLISH)));
    assert_eq!(
        twice(&world, 2.0, Twice::Up).await,
        (Talk::Held, false),
        "they say one thing and it is muted again"
    );
    assert!(!twice(&world, 0.1, Twice::Lost).await.1, "it was a shortcut");
    assert!(twice(&world, 0.1, Twice::Up).await.1);

    let theirs = "option+cmd+k".parse().unwrap();
    world.change(|settings| settings.talk = Some(theirs)).await;
    assert!(twice(&world, 0.1, Twice::Up).await.1, "they talk with other keys");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn modifiers_alone_mute_and_unmute_when_they_are_the_keys_to_talk() {
    let world = World::hearing().await;
    let heard = || world.mac.guard().talks_with.get();
    assert_eq!(heard(), None);
    let theirs: Shortcut = "option+shift+cmd".parse().unwrap();
    let keys = TalkKey::Keys(theirs.clone());
    world.change(|settings| settings.talk = Some(theirs)).await;
    world.wish(Wish::TalkKeys(Ok(keys.clone()))).await;
    assert_eq!(heard(), Some(0x1A_0000), "macOS has no shortcut of those");

    // A tap comes at once, when it is over.
    world.mac.touch(Takeover::Modifiers(Twice::Down));
    world.mac.touch(Takeover::Modifiers(Twice::Up));
    settle().await;
    assert!(!world.view().settings.live);
    let says = world.scene();
    assert_eq!(says.bubble.as_deref(), Some("Muted. Press ⌥⇧⌘ to unmute."));
    assert_eq!(says.keys, Some(keys.keys(ENGLISH)));

    world.mac.touch(Takeover::Modifiers(Twice::Down));
    settle().await;
    assert_eq!(world.view().talk, Talk::Held);
    sleep(Duration::from_secs(2)).await;
    world.mac.touch(Takeover::Modifiers(Twice::Up));
    settle().await;
    assert!(!world.view().settings.live, "they said one thing");

    world.change(|settings| settings.talk = None).await;
    assert_eq!(heard(), None);
}

/// To stop it with a key is to take over, and nobody waits for the app then.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_keys_that_mute_it_or_open_the_box_stop_nothing() {
    let world = World::hearing().await;
    let keys = |text: &str| text.parse::<Shortcut>().unwrap();
    let [open, talk] = ["shift+cmd+space", "option+m"].map(|text| keys(text).stroke().unwrap());
    let left = || world.mac.guard().leaves.borrow().clone();
    assert_eq!(left(), [open]);
    let (mutes, stops) = (keys("option+m"), keys("option+cmd+k"));
    let change = move |settings: &mut Settings| (settings.talk, settings.stop) = (Some(mutes), Some(stops));
    world.change(change).await;
    assert_eq!(left(), [talk, open]);
    let none = |settings: &mut Settings| (settings.talk, settings.open) = (None, None);
    world.change(none).await;
    assert_eq!(left(), []);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn keys_that_are_held_are_no_tap() {
    let world = World::hearing().await;
    world.wish(Wish::Talk(true)).await;
    world.let_go().await;
    assert!(
        world.view().settings.live && world.sound.is_open(),
        "it heard them anyway"
    );
    let world = World::ready().await;
    world.wish(Wish::Talk(true)).await;
    world.let_go().await;
    assert!(!world.view().settings.live && !world.sound.is_open());
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_tap_turns_live_off_while_it_waits_too() {
    let mut world = World::live();
    world.brains.speech_models.take();
    world.start();
    world.until(|view| view.doing.is_some()).await;
    world.brain().heard();
    let why = "Another app uses ⌃Space.".to_owned();
    world.wish(Wish::TalkKeys(Err(why))).await;
    world.tap().await;
    assert_eq!((world.view().talk, world.sound.is_open()), (Talk::Off, false));
    assert!(matches!(world.brain().heard()[..], [ClientEvent::LiveStop]));
    assert_eq!(
        world.scene().bubble.as_deref(),
        Some("Muted. Unmute it in the menu of Dardo.")
    );
}

#[tokio::test(flavor = "local")]
async fn they_can_say_that_nobody_is_to_listen() {
    let world = World::hearing().await;
    let muted = json!({"on": false, "muted": true});
    world.say("live.state", muted.clone()).await;
    let view = world.view();
    assert_eq!((view.settings.live, view.talk), (false, Talk::Off));
    assert!(!world.sound.is_open());
    assert_eq!(
        world.scene().bubble.as_deref(),
        Some("Muted. Press Control twice to unmute.")
    );
    world.wish(Wish::Live(true)).await;
    world.say("live.state", muted).await;
    assert!(world.view().settings.live, "that was before");
}

#[tokio::test(flavor = "local")]
async fn esc_twice_stops_what_runs() {
    use Takeover::{Interrupt, StopAll};
    let world = World::hearing().await;
    let hears = || (world.view().settings.live, world.sound.is_open());
    // The first Esc ends it, before the second one comes.
    world.label("Working").await;
    world.escape(Some(Interrupt)).await;
    world.label("Paused").await;
    world.escape(Some(StopAll)).await;
    assert_eq!((hears(), &*world.scene().pill), ((true, true), "Stopped"));
    // It began in between.
    world.label("Listening").await;
    world.escape(None).await;
    world.task(1, "active", "tidy up").await;
    world.escape(Some(StopAll)).await;
    assert_eq!((hears(), &*world.scene().pill), ((true, true), "Stopped"));
}

/// In a terminal it is an everyday gesture. On a call somebody talks.
#[tokio::test(flavor = "local", start_paused = true)]
async fn esc_twice_mutes_only_while_somebody_talks() {
    let talks = async |world: &World, who: &str, active: bool| {
        let activity = json!({"who": who, "active": active});
        world.say("live.activity", activity).await;
    };
    // The microphone hears the room meanwhile.
    let passes = async |world: &World, seconds: u32| {
        for _ in 0..seconds {
            sleep(Duration::from_secs(1)).await;
            world.speak(&[0]).await;
        }
    };
    let twice = async |world: &World| {
        world.brain().heard();
        world.escape(None).await;
        world.escape(Some(Takeover::StopAll)).await;
        let heard = world.brain().heard();
        assert!(
            matches!(heard[0], ClientEvent::InputNack(_)),
            "it stops all the same: {heard:?}"
        );
        let seen = world.scene();
        let hears = world.view().settings.live && world.sound.is_open();
        (hears, seen.pill, seen.bubble.unwrap_or_default())
    };
    let nothing = (true, "Listening".to_owned(), String::new());
    let muted = (false, String::new(), "Muted. Press Esc twice to unmute.".to_owned());

    let world = World::hearing().await;
    assert_eq!(twice(&world).await, nothing, "nobody has said anything");
    talks(&world, "agent", true).await;
    assert_eq!(twice(&world).await, nothing, "that was the agent");
    talks(&world, "user", true).await;
    talks(&world, "user", false).await;
    passes(&world, 11).await;
    assert_eq!(twice(&world).await, nothing, "it has been quiet since then");
    talks(&world, "user", true).await;
    passes(&world, 60).await;
    assert_eq!(twice(&world).await, muted);
    let esc = Cap {
        sign: None,
        name: "esc".into(),
    };
    assert_eq!(world.scene().keys, Some(Keys::Twice(esc)));

    let world = World::hearing().await;
    talks(&world, "user", true).await;
    talks(&world, "user", false).await;
    passes(&world, 9).await;
    assert_eq!(twice(&world).await, muted, "now they listen to the other one");
    world.wish(Wish::Live(true)).await;
    world.speak(&[1]).await;
    lives(&world).await;
    assert!(twice(&world).await.0, "that was before");

    let world = World::ready().await;
    assert_eq!(twice(&world).await, <_>::default(), "there is nothing to mute");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn esc_twice_unmutes_what_it_muted() {
    let twice = async |world: &World| {
        world.escape(None).await;
        world.escape(Some(Takeover::StopAll)).await;
        world.view().settings.live
    };
    let world = World::hearing().await;
    let activity = json!({"who": "user", "active": true});
    world.say("live.activity", activity.clone()).await;
    assert!(!twice(&world).await);
    sleep(Duration::from_secs(3600)).await;
    assert!(twice(&world).await, "the call is over");
    world.speak(&[1]).await;
    lives(&world).await;
    assert!(!twice(&world).await, "somebody calls again, and nobody has talked yet");
    assert!(twice(&world).await);
    sleep(Duration::from_secs(11)).await;
    assert!(twice(&world).await, "that is for the terminal");

    world.task(1, "active", "tidy up").await;
    world.wish(Wish::Live(false)).await;
    assert!(!twice(&world).await, "it stops the task");
    world.task(1, "done", "tidy up").await;
    assert!(!twice(&world).await, "what they muted in the menu stays muted");
}

#[tokio::test(flavor = "local")]
async fn live_waits_for_their_yes_to_whoever_hears_them() {
    let mut world = World::live();
    world.set("live_provider = 'openai:gpt-realtime'\ndecider = 'local'");
    world.give_key("OPENAI_API_KEY");
    world.settings.speech = Some("groq:whisper-large-v3-turbo".into());
    world.settings.agreed = Some(["Anthropic", "Groq"].map(String::from).into());
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    let view = world.view();
    assert!(view.asks && view.sharing.unwrap().to().contains(&"OpenAI".to_owned()));
    assert!(!world.sound.is_open(), "the rest goes on");
    world.wish(Wish::Ask("open Notes".into())).await;
    assert!(world.brain().heard().iter().any(asked("open Notes")));
    world.wish(Wish::Talk(true)).await;
    assert_eq!((world.view().talk, &*world.scene().pill), (Talk::Held, "Listening"));
    world.let_go().await;

    world.wish(Wish::Agree(false)).await;
    let view = world.view();
    assert_eq!((view.asks, view.talk, view.settings.live), (false, Talk::Off, false));
    world.wish(Wish::Live(true)).await;
    assert_eq!(world.scene().pill, "First see what is sent");
    world.wish(Wish::Agree(true)).await;
    let view = world.view();
    assert_eq!(
        (view.asks, view.talk, world.sound.is_open()),
        (false, Talk::LiveStarts, true)
    );
}

#[tokio::test(flavor = "local")]
async fn live_does_not_send_a_voice_that_should_stay() {
    let mut world = World::live();
    world.set("live_provider = 'openai:gpt-realtime'");
    world.give_key("OPENAI_API_KEY");
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    let view = world.view();
    assert_eq!(
        (view.asks, world.scene().bubble, world.sound.is_open()),
        (false, None, false)
    );
    let why = view.live_waits.unwrap().full;
    assert!(why.contains("openai:gpt-realtime") && why.contains(EAR), "{why}");
}

#[tokio::test(flavor = "local")]
async fn live_goes_on_after_what_they_change() {
    let world = World::hearing().await;
    world.brain().heard();
    world
        .change(|settings| (settings.rate, settings.speaks) = (0.7, true))
        .await;
    assert_eq!(*world.sound.opened.borrow(), [None], "it hears them as before");
    world.change(|settings| settings.microphone = Some("desk".into())).await;
    assert_eq!(*world.sound.opened.borrow(), [None, Some("desk".into())]);
    world.speak(&[1]).await;
    assert!(matches!(world.view().talk, Talk::Live { .. }));
    let heard = world.brain().heard();
    assert!(heard.is_empty(), "the conversation goes on: {heard:?}");

    world.change(|settings| settings.only_app = Some("Notes".into())).await;
    world.after_sessions(1).await;
    assert_eq!((world.view().talk, world.sound.is_open()), (Talk::LiveStarts, true));
    world.speak(&[1]).await;
    assert_eq!(begins(&world), 1);
}

#[tokio::test(flavor = "local")]
async fn the_model_speaks_only_to_who_wants_to_hear_it() {
    let world = World::ready().await;
    world.brain().speak(&[1, 2]);
    settle().await;
    assert!(world.sound.played.borrow().is_empty());
    world
        .change(|settings| (settings.speaks, settings.holds_to_talk) = (true, true))
        .await;
    world.mac.voice_over.set(true);
    world.brain().speak(&[5, 6]);
    settle().await;
    assert!(world.sound.played.borrow().is_empty(), "that says it");
    world.mac.voice_over.set(false);
    world.brain().speak(&[3, 4]);
    settle().await;
    assert_eq!(*world.sound.played.borrow(), [3, 4]);
    let hushed = world.sound.hushed.get();
    let activity = |interrupted: bool| json!({"who": "agent", "active": false, "interrupted": interrupted});
    world.say("live.activity", activity(false)).await;
    assert_eq!(world.sound.hushed.get(), hushed);
    world.say("live.activity", activity(true)).await;
    assert_eq!(world.sound.hushed.get(), hushed + 1);
}

// --------------------------------------------- what they see on the screen

#[tokio::test(flavor = "local")]
async fn they_say_whether_it_may() {
    let world = World::ready().await;
    let ask = async |id: &str| {
        let question = json!({"confirm_id": id, "summary": "Press Send", "countdown_s": 3.0});
        world.say("confirm.request", question).await;
    };
    let answers = || answers(&world);
    ask("q1").await;
    assert_eq!(world.scene().asks.as_deref(), Some("Press Send"));
    world.touch(Touch::Yes).await;
    assert_eq!((answers(), world.scene().asks), (vec![("q1".into(), true)], None));
    ask("q2").await;
    world.touch(Touch::No).await;
    assert_eq!(answers(), [("q2".into(), false)]);
    ask("q3").await;
    world.label("Working").await;
    assert_eq!((world.scene().asks, answers()), (None, vec![]), "nobody needs it now");
    ask("q4").await;
    pause();
    sleep(Duration::from_secs_f64(3.1)).await;
    assert_eq!((answers(), world.scene().asks), (vec![("q4".into(), false)], None));
}

/// With the talk keys held, too. Nothing else shows beside a question.
#[tokio::test(flavor = "local")]
async fn its_card_says_that_nobody_heard_them() {
    let world = World::ready().await;
    let error = json!({"code": "audio", "message": "No speech heard"});
    let question = json!({"confirm_id": "q1", "summary": "Press Send?", "countdown_s": 60.0});
    world.say("confirm.request", question).await;
    for _ in 0..2 {
        world.say("error", error.clone()).await;
        assert_eq!(world.scene().pill, "No speech heard\nPress Send?");
    }
    world.touch(Touch::Yes).await;
    assert_eq!((answers(&world), world.scene().asks), (vec![("q1".into(), true)], None));
    world.say("error", error).await;
    assert_eq!(world.scene().pill, "No speech heard");
}

/// What the user, or their silence, said to each question.
fn answers(world: &World) -> Vec<(String, bool)> {
    let heard = world.brain().heard().into_iter();
    let replies = heard.filter_map(|event| match event {
        ClientEvent::ConfirmReply(reply) => Some((reply.confirm_id, reply.approved)),
        _ => None,
    });
    replies.collect()
}

#[tokio::test(flavor = "local")]
async fn what_is_about_to_happen_happens_unless_they_stop_it() {
    let world = World::ready().await;
    let shown = || world.scene().notice;
    let says = || world.scene().bubble;
    announce(&world, "q1").await;
    assert_eq!(world.scene().asks, None, "nobody has to say yes");
    assert_eq!(shown(), Some(("Press Send".into(), "Press Esc to cancel".into())));
    after(3.4).await;
    assert_eq!((answers(&world), shown()), (vec![("q1".into(), true)], None));
    assert_eq!(says(), None);

    announce(&world, "q2").await;
    world.mac.touch(Takeover::Escape);
    settle().await;
    assert_eq!((answers(&world), shown()), (vec![("q2".into(), false)], None));
    assert_eq!(says().as_deref(), Some("Stopped"));

    // They said something, and the brain goes on with it.
    after(9.0).await;
    announce(&world, "q3").await;
    world.label("Working").await;
    assert_eq!((answers(&world), shown(), says()), (vec![], None, None));

    // In their language, and not while they talk.
    world.wish(Wish::Ask("envíaselo a Ana".into())).await;
    announce(&world, "q4").await;
    assert_eq!(shown().unwrap().1, "Pulsa Esc para cancelar");
    world.say("live.activity", talks(true)).await;
    after(20.0).await;
    assert_eq!(answers(&world), []);
    world.say("live.activity", talks(false)).await;
    after(3.4).await;
    assert_eq!(answers(&world), [("q4".into(), true)]);

    // They said "cancela", and nothing goes on.
    announce(&world, "q5").await;
    world.label("Listening").await;
    assert_eq!((answers(&world), shown()), (vec![], None));
    assert_eq!(says().as_deref(), Some("Parado"));
}

#[tokio::test(flavor = "local")]
async fn they_see_where_it_acts_and_what_it_draws() {
    let world = World::ready().await;
    world.see().await;
    let check = json!({"cmd_id": "c1", "target": {"x": 10, "y": 10}, "frame_seq": 1});
    world.say("computer.safety.started", check).await;
    assert_eq!(world.scene().goes_to, Some(Point::new(21.0, 21.0)));
    let blocked = json!({"cmd_id": "c1", "outcome": "block", "reason": "That deletes it."});
    world.say("computer.safety.finished", blocked).await;
    let seen = world.scene();
    assert_eq!((seen.goes_to, &*seen.pill), (None, "That deletes it."));

    assert!(world.line("box 10 10 50 20 @a").await);
    assert_eq!(world.scene().drawings, 1);
    world.mac.touch(Takeover::Escape);
    settle().await;
    assert_eq!(world.scene().drawings, 0);
    let heard = world.brain().heard();
    let cleared = |event: &ClientEvent| matches!(event, ClientEvent::DrawEvent(news) if news.kind == DrawKind::Cleared);
    assert!(heard.iter().any(cleared), "{heard:?}");
}

/// Whether the app has the arrow only when it has something to tell or to do.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_arrow_goes_when_they_do_not_want_it_beside_their_mouse() {
    let is_hidden = |world: &World| world.scene().is_hidden;
    for (live, mode) in [
        (true, Mode::Drive),
        (true, Mode::Background),
        (false, Mode::Drive),
        (false, Mode::Background),
    ] {
        let mut world = World::live();
        world.settings.mode = mode;
        let world = world.hears().await;
        world.wish(Wish::Live(live)).await;
        updating::pass(&world, 20).await;
        assert!(!is_hidden(&world));
        world.change(|settings| settings.companion = false).await;
        assert!(is_hidden(&world), "at once: {live}, {mode:?}");

        world.label("Working").await;
        assert_eq!((is_hidden(&world), &*world.scene().pill), (false, "Working"));
        world.label("Paused").await;
        assert!(is_hidden(&world), "they have stopped it");
        world.say("say", json!({"text": "It is Tuesday."})).await;
        let seen = world.scene();
        assert_eq!(
            (seen.is_hidden, seen.bubble.as_deref()),
            (false, Some("It is Tuesday."))
        );
        updating::pass(&world, 20).await;
        assert!(is_hidden(&world), "they have read it");
        world.change(|settings| settings.companion = true).await;
        assert!(!is_hidden(&world), "it is back");
    }
}

#[tokio::test(flavor = "local")]
async fn what_they_do_on_the_screen_is_done() {
    let world = World::ready().await;
    world.touch(Touch::Copy("Dear Ana,".into())).await;
    assert_eq!(*world.mac.copied.borrow(), "Dear Ana,");
    world.touch(Touch::Stop).await;
    assert!(matches!(&world.brain().heard()[..], [ClientEvent::InputNack(stop)] if stop.scope == NackScope::Escape));
}

#[tokio::test(flavor = "local")]
async fn they_can_take_over_at_any_time() {
    let world = World::ready().await;
    let hushed = world.sound.hushed.get();
    let stops = || {
        let heard = world.brain().heard().into_iter();
        let scopes = heard.filter_map(|event| match event {
            ClientEvent::InputNack(stop) => Some(stop.scope),
            _ => None,
        });
        scopes.collect::<Vec<_>>()
    };
    world.mac.touch(Takeover::Escape);
    settle().await;
    assert_eq!((world.sound.hushed.get(), stops()), (hushed + 1, vec![]));
    world.see().await;
    world.label("Working").await;
    let check = json!({"cmd_id": "c1", "target": {"x": 10, "y": 10}, "frame_seq": 1});
    world.say("computer.safety.started", check).await;
    assert!(world.scene().goes_to.is_some());
    world.mac.touch(Takeover::Interrupt);
    settle().await;
    assert_eq!(world.scene().goes_to, None);
    assert_eq!(
        (world.sound.hushed.get(), stops()),
        (hushed + 1, vec![NackScope::UserInput])
    );
    world.escape(Some(Takeover::StopAll)).await;
    assert_eq!(stops(), [NackScope::Escape]);
    assert_eq!(
        (world.sound.hushed.get(), &*world.scene().pill),
        (hushed + 3, "Stopped")
    );
}

#[tokio::test(flavor = "local")]
async fn they_know_when_it_cannot_see() {
    let world = World::ready().await;
    world.mac.see(Seen::Held(Hold::PageUnknown));
    settle().await;
    let advice = world.scene().bubble.unwrap();
    assert_eq!(advice, ENGLISH.unseen.page_unknown);
    world
        .mac
        .access
        .borrow_mut()
        .insert(Permission::Accessibility, Access::Denied);
    world.mac.see(Seen::Held(Hold::NoAccess));
    let view = world.until(|view| view.problem.is_some()).await;
    assert_eq!(
        (view.problem.unwrap().fix, view.doing),
        (Fix::Allow(Lack::Accessibility), None)
    );

    let allow_all = async || {
        world.mac.access.borrow_mut().clear();
        world.wish(Wish::SeePermissions).await;
        world.until(|view| view.doing.is_some()).await;
    };
    let lost = |why| Seen::Lost { why, again: false };
    allow_all().await;
    world.mac.access.borrow_mut().insert(Permission::Screen, Access::Denied);
    world.mac.see(lost(dardo_eyes::Lost::NotAllowed));
    let view = world.until(|view| view.problem.is_some()).await;
    assert_eq!(view.problem.unwrap().fix, Fix::Allow(Lack::Screen));
    let says = world.scene().bubble;
    let what_to_do = Some(ENGLISH.notices.screen.full);
    assert_ne!(says.as_deref(), what_to_do, "the window says it");
    allow_all().await;
    world.mac.see(lost(dardo_eyes::Lost::AppEnded));
    settle().await;
    assert_eq!(world.scene().bubble.as_deref(), Some(ENGLISH.unseen.app_ended));
}

/// The bubble has said it once, and that can be a while ago.
#[tokio::test(flavor = "local", start_paused = true)]
async fn who_hears_that_nothing_was_done_hears_what_helps_too() {
    let world = World::ready().await;
    let fails = async |why: &str| {
        world.say("error", json!({"code": "instant", "message": why})).await;
        world.scene().bubble.unwrap()
    };
    let both = |texts: &Texts| format!("{} {}", texts.not_done.held, texts.unseen.page_unknown);
    world.mac.see(Seen::Held(Hold::PageUnknown));
    settle().await;
    assert_eq!(fails(ENGLISH.not_done.held).await, both(ENGLISH));
    let another = "“Open Trains” did not run: no app, folder or file by that name";
    assert_eq!(fails(another).await, another);
    // In Live the brain says the same, and it is no error there.
    world.say("say", json!({"text": ENGLISH.not_done.held})).await;
    assert_eq!(world.scene().bubble, Some(both(ENGLISH)));

    // They speak another language than the one of the windows.
    let spanish = Written::of("es").unwrap().texts();
    world.wish(Wish::Ask("Baja un poco.".into())).await;
    assert_eq!(fails(spanish.not_done.held).await, both(spanish));

    world.see().await;
    assert_eq!(fails(spanish.not_done.held).await, spanish.not_done.held);
}

#[tokio::test(flavor = "local")]
async fn why_a_line_was_refused_is_for_them() {
    let world = World::ready().await;
    world
        .say(
            "computer.safety.finished",
            json!({"cmd_id": "c1", "outcome": "block", "reason": "That deletes it."}),
        )
        .await;
    assert_eq!(world.scene().pill, "That deletes it.");
    world
        .say(
            "error",
            json!({"code": "stuck", "message": "The same thing three times over, and nothing changed."}),
        )
        .await;
    let seen = world.scene();
    assert_eq!(seen.pill, "Stuck on the same step, so I stopped");
    assert!(seen.bubble.unwrap().starts_with("The same thing"));
}

// ------------------------------------------------------ what they change

#[tokio::test(flavor = "local")]
async fn what_they_choose_is_saved_and_holds_at_once() {
    let world = World::ready().await;
    world
        .change(|settings| {
            settings.tolerance = Tolerance::Sensitive;
            settings.speed = Speed::Fast;
            settings.text_size = TextSize::Large;
            settings.countdown = 99;
        })
        .await;
    assert_eq!(world.mac.guard().tolerance.get(), Tolerance::Sensitive);
    assert_eq!(world.scene().text_size, TextSize::Large);
    let saved = Settings::load(&settings_file(&world.places()));
    assert_eq!((saved.speed, saved.countdown), (Speed::Fast, 10));
    assert_eq!((&saved, world.brain().sessions()), (&*world.view().settings, 1));
    world.brain().heard();
    world.change(|settings| settings.ask_first = true).await;
    let heard = world.brain().heard();
    assert!(matches!(&heard[..], [ClientEvent::SessionUpdate(new)] if new.confirmations == Some(true)));
}

#[tokio::test(flavor = "local")]
async fn what_the_agent_learned_and_what_it_forgot_is_saved() {
    let world = World::ready().await;
    world.change(|settings| settings.words = vec!["Supabase".into()]).await;
    let started = world.brains.started();
    let words = &started[0].words;
    assert_eq!(words.list(), ["Supabase"], "the brain that runs has it");
    words.learn("STAGE", true).unwrap();
    world.say("say", json!({"text": "I know STAGE now."})).await;
    let saved = || Settings::load(&settings_file(&world.places())).words;
    assert_eq!(saved(), ["Supabase", "STAGE"]);
    assert_eq!(world.view().settings.words, saved());
    // One was wrong, and they said so.
    words.learn("Supabase", false).unwrap();
    world.say("say", json!({"text": "It is gone."})).await;
    assert_eq!(saved(), ["STAGE"]);
    world.change(|settings| settings.words.clear()).await;
    assert_eq!((words.list(), world.brains.started().len()), (vec![], 1));
    // So is what they want to say for something longer.
    let mail = SpokenShortcut {
        says: "correo".into(),
        means: "abre Gmail".into(),
    };
    started[0].shortcuts.change(|own| own.push(mail.clone()));
    world.say("say", json!({"text": "Got it."})).await;
    assert_eq!(Settings::load(&settings_file(&world.places())).shortcuts, [mail]);
}

#[tokio::test(flavor = "local")]
async fn the_brain_knows_which_apps_there_are() {
    let world = World::ready().await;
    let apps = &world.brains.started()[0].apps;
    assert_eq!(apps.list(), ["Chat", "Editor"]);
    world.mac.installed.borrow_mut().push("Kiosk".into());
    world.another_session().await;
    assert_eq!(apps.list(), ["Chat", "Editor", "Kiosk"], "a new session looks again");
}

#[tokio::test(flavor = "local")]
async fn the_brain_knows_what_is_open_when_they_begin_to_talk() {
    let world = World::hearing().await;
    let open = world.brains.started()[0].open.clone();
    let has_window = |name: &str| {
        let window = FakeElement::new("AXWindow").titled(name);
        let app = FakeElement::new("AXApplication").around(std::slice::from_ref(&window));
        let app = app.with("AXWindows", Attribute::Elements(vec![window]));
        world.mac.desk.open_app(500, "Notes", "com.apple.Notes");
        world.mac.desk.describe(500, app);
    };
    let begins = async || {
        for active in [false, true] {
            let activity = json!({"who": "user", "active": active});
            world.say("live.activity", activity).await;
        }
    };
    for name in ["Invoices", "Holidays"] {
        has_window(name);
        begins().await;
        assert_eq!(open.list(), [name], "as it is now");
    }
    // The apps are still being asked.
    let (say, later) = oneshot::channel();
    world.mac.open_later.replace(Some(later));
    begins().await;
    world.change(|settings| settings.only_app = Some("Mail".into())).await;
    assert!(open.list().is_empty(), "only Mail is shared");
    let _ = say.send(());
    begins().await;
    assert!(open.list().is_empty(), "nor what comes late");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_cannot_be_saved_is_said() {
    let world = World::ready().await;
    // It stands still until the old recordings have been looked for there.
    sleep(Duration::from_secs(1)).await;
    let folder = world.places().folder;
    fs::remove_dir_all(&folder).unwrap();
    fs::write(&folder, "").unwrap();
    world.change(|settings| settings.speaks = true).await;
    assert!(world.view().settings.speaks, "it holds until they quit");
    let says = world.scene().bubble.unwrap();
    assert!(says.starts_with("Dardo could not save your settings"), "{says}");
}

#[tokio::test(flavor = "local")]
async fn what_it_was_told_of_their_apps_can_be_forgotten() {
    let mut world = World::new();
    let data = Config::load(Sources {
        env: world.env.clone(),
        ..Sources::default()
    });
    let notes = Notes::in_folder(&data.unwrap().data_dir);
    notes.add("Mail", "Be brief").unwrap();
    world.start();
    let view = world.until(|view| view.doing.is_some()).await;
    assert!(view.knows_them && view.keeps_anything());
    world.wish(Wish::Forget).await;
    assert!(!world.view().keeps_anything());
    assert!(!notes.path().exists() && world.scene().bubble.is_none());
    // A folder in its place cannot be deleted as a file is.
    fs::create_dir_all(notes.path().join("full")).unwrap();
    world.wish(Wish::Forget).await;
    let says = world.scene().bubble.expect("it says so");
    assert!(says.contains("cannot delete"), "{says}");
}

/// The countdown of the app, for something that goes by itself.
async fn announce(world: &World, id: &str) {
    let about = json!({"confirm_id": id, "summary": "Press Send", "countdown_s": 60.0, "by_itself": true});
    world.say("confirm.request", about).await;
}

#[tokio::test(flavor = "local")]
async fn ultra_fast_nobody_counts_down() {
    let world = World::ready().await;
    world.change(|settings| settings.ultra_fast = true).await;
    world.label("Working").await;
    // The brain says so before each of them, and no light may flash for what goes on at once.
    world.label("Waiting for you").await;
    let is_at = || (world.scene().pill, world.view().status());
    assert_eq!(is_at(), ("Working".into(), Status::Working));
    announce(&world, "q1").await;
    assert_eq!(
        (answers(&world), world.scene().notice),
        (vec![("q1".into(), true)], None)
    );
    assert_eq!(is_at(), ("Working".into(), Status::Working));
    // What waits for a yes still does.
    world.label("Waiting for you").await;
    let question = json!({"confirm_id": "q2", "summary": "Pay $41.20?", "countdown_s": 60.0});
    world.say("confirm.request", question).await;
    assert_eq!(
        (answers(&world), world.scene().asks.as_deref()),
        (vec![], Some("Pay $41.20?"))
    );
    assert_eq!(is_at(), ("Pay $41.20?".into(), Status::Asking));
}

/// Nobody else can do it, whatever they chose for the rest: they tick it, say so, or leave it.
#[tokio::test(flavor = "local")]
async fn what_only_they_can_do_waits_for_them_also_at_once() {
    let world = World::ready().await;
    world.change(|settings| settings.ultra_fast = true).await;
    let ask = async |id: &str| {
        let theirs = json!({"confirm_id": id, "summary": "Tick the box", "countdown_s": 180.0, "theirs": true});
        world.say("confirm.request", theirs).await;
        let scene = world.scene();
        assert_eq!(
            (scene.asks.as_deref(), scene.answers),
            (Some("Tick the box"), Some(["Leave it", "Done"]))
        );
    };
    ask("ticked").await;
    after(170.0).await;
    assert_eq!(
        (answers(&world), world.scene().left),
        (vec![], None),
        "nothing counts down"
    );
    world.label("Working").await;
    assert_eq!(
        (answers(&world), world.scene().asks),
        (vec![], None),
        "the card goes by itself"
    );
    for (touch, done) in [(Touch::Yes, true), (Touch::No, false)] {
        ask("pressed").await;
        world.touch(touch).await;
        assert_eq!(
            (answers(&world), world.scene().asks),
            (vec![("pressed".into(), done)], None)
        );
    }
    ask("escaped").await;
    world.escape(None).await;
    assert_eq!(
        (answers(&world), world.scene().asks),
        (vec![("escaped".into(), false)], None)
    );
}

/// Whatever they chose for all the rest, they have three seconds to stop it.
#[tokio::test(flavor = "local")]
async fn money_always_counts_down() {
    let world = World::ready().await;
    let pays = async |id: &str| {
        let about = json!({"confirm_id": id, "summary": "Pay $5", "countdown_s": 60.0, "by_itself": true, "pays": true, "payment": {}});
        world.say("confirm.request", about).await;
    };
    let shown = || world.scene().notice;
    let card = || world.scene().payment;
    for (n, ultra_fast) in [true, false].into_iter().enumerate() {
        world
            .change(move |settings| (settings.ultra_fast, settings.countdown) = (ultra_fast, 1))
            .await;
        let id = format!("goes{n}");
        pays(&id).await;
        assert_eq!(shown(), Some(("Pay $5".into(), "Press Esc to cancel".into())));
        after(2.8).await;
        assert_eq!(
            (answers(&world), card()),
            (vec![], Some("counts")),
            "at once: {ultra_fast}"
        );
        after(0.6).await;
        assert_eq!(
            (answers(&world), shown(), card()),
            (vec![(id, true)], None, Some("pays"))
        );

        let id = format!("stops{n}");
        pays(&id).await;
        after(2.5).await;
        world.mac.touch(Takeover::Escape);
        settle().await;
        assert_eq!(
            (answers(&world), shown(), card()),
            (vec![(id, false)], None, Some("cancelled"))
        );

        // They said "cancela", and nothing goes on.
        pays("aloud").await;
        world.label("Listening").await;
        after(4.0).await;
        assert_eq!((answers(&world), shown(), card()), (vec![], None, None));
    }
}

/// Whoever turns off meanwhile what lets it go by itself does not have to say "cancel", too.
#[tokio::test(flavor = "local")]
async fn what_they_turn_off_while_it_counts_down_does_not_go() {
    let turns_off: [fn(&mut Settings); 3] = [
        |settings| settings.pays = false,
        |settings| settings.act(crate::Before::Asks),
        |settings| settings.sends = false,
    ];
    for turns_off in turns_off {
        let world = World::ready().await;
        world
            .change(|settings| (settings.pays, settings.countdown) = (true, 10))
            .await;
        let about = json!({"confirm_id": "q1", "summary": "Pay $5", "countdown_s": 60.0, "by_itself": true, "pays": true, "payment": {}});
        world.say("confirm.request", about).await;
        let card = || world.scene().payment;
        // They let more go, or change something else.
        world
            .change(|settings| (settings.signs_in, settings.countdown) = (true, 5))
            .await;
        after(1.0).await;
        assert_eq!((answers(&world), card()), (vec![], Some("counts")));
        world.change(turns_off).await;
        assert_eq!(
            (answers(&world), world.scene().notice, card()),
            (vec![("q1".into(), false)], None, Some("cancelled"))
        );
    }
}

/// The page says how many seconds they have, and what counts down there has as many.
#[tokio::test(flavor = "local")]
async fn the_seconds_that_they_choose_while_it_counts_down_are_the_ones_it_waits() {
    for (from, to, waits) in [(3, 10, 10.0), (10, 1, 3.0)] {
        let world = World::ready().await;
        world.change(move |settings| settings.countdown = from).await;
        let about = json!({"confirm_id": "q1", "summary": "Pay $5", "countdown_s": 60.0, "by_itself": true, "pays": true, "payment": {}});
        world.say("confirm.request", about).await;
        after(1.0).await;
        world.change(move |settings| settings.countdown = to).await;
        after(waits - 0.5).await;
        assert_eq!(
            (answers(&world), world.scene().payment),
            (vec![], Some("counts")),
            "{from} to {to}"
        );
        after(1.0).await;
        assert_eq!(answers(&world), [("q1".into(), true)], "{from} to {to}");
    }
}

/// To mute it stops nothing. But nobody hears them say "cancel" then. The keys for that are there
/// to talk with as well.
#[tokio::test(flavor = "local")]
async fn who_mutes_it_while_it_counts_down_reads_which_key_stops_it() {
    let payment = json!({"confirm_id": "q1", "summary": "Pay $5", "countdown_s": 60.0, "by_itself": true, "pays": true, "payment": {}});
    let press = json!({"confirm_id": "q1", "summary": "Press Send", "countdown_s": 60.0, "by_itself": true});
    for (about, with_keys) in [(payment, false), (press, true)] {
        let world = World::hearing().await;
        world.say("confirm.request", about).await;
        let how = || world.scene().notice.map(|(_, how)| how);
        assert_eq!(how().as_deref(), Some("Say “cancel” to cancel"));
        if with_keys {
            for control in [Twice::Down, Twice::Up] {
                world.mac.touch(Takeover::Control(control));
                settle().await;
            }
        } else {
            world.wish(Wish::Live(false)).await;
        }
        assert_eq!(how().as_deref(), Some("Press Esc to cancel"));
        assert_eq!(answers(&world), []);
        after(4.0).await;
        assert_eq!(answers(&world), [("q1".into(), true)]);
    }
}

/// They said "sí" and no more. What to say is on its card already, and it goes on waiting.
#[tokio::test(flavor = "local")]
async fn a_yes_that_says_too_little_pays_nothing() {
    let world = World::ready().await;
    let first = "¿Pago 41,20 €? Di «sí, confirma el pago»";
    let ask = async |about: &str| {
        let question = json!({"confirm_id": "q1", "summary": about, "countdown_s": 60.0, "pays": true, "payment": {}});
        world.say("confirm.request", question).await;
        let scene = world.scene();
        assert_eq!((scene.asks.as_deref(), scene.payment), (Some(first), Some("asks")));
    };
    ask(first).await;
    after(90.0).await;
    ask("Para pagar, di «sí, confirma el pago». ¿Pago 41,20 €?").await;
    after(90.0).await;
    assert_eq!(answers(&world), [], "they have all the time that they need");
    world.label("Working").await;
    assert_eq!((answers(&world), world.scene().asks), (vec![], None));
}

/// "Buy the domain" for the program in a terminal: that is no payment, and whoever reads it may pay. So it takes the same yes and
/// all the time that they need, and looks like any other question.
#[tokio::test(flavor = "local")]
async fn a_text_that_may_make_somebody_pay_has_no_card_of_a_payment() {
    let world = World::ready().await;
    let first = "Write “Buy the domain”? Say “yes, pay”";
    let more = "To pay, say “yes, pay”. Write “Buy the domain”?";
    for about in [first, more] {
        let question = json!({"confirm_id": "q1", "summary": about, "countdown_s": 60.0, "pays": true});
        world.say("confirm.request", question).await;
        let scene = world.scene();
        assert_eq!((scene.asks.as_deref(), scene.payment), (Some(about), None));
        assert_eq!(scene.answers, Some(["No", "Yes"]));
        after(90.0).await;
        assert_eq!(answers(&world), [], "they have all the time that they need");
    }
    world.label("Working").await;
    // Where nobody is asked about money, it is told, and there is as much time to stop it as there is for a payment.
    world
        .change(|settings| (settings.ultra_fast, settings.countdown) = (true, 1))
        .await;
    let about = json!({"confirm_id": "goes", "summary": "Write “Buy the domain”", "countdown_s": 60.0, "by_itself": true, "pays": true});
    world.say("confirm.request", about).await;
    after(2.8).await;
    let shown = world.scene();
    assert_eq!((answers(&world), shown.payment), (vec![], None));
    assert_eq!(
        shown.notice.map(|(words, _)| words).as_deref(),
        Some("Write “Buy the domain”")
    );
    after(0.6).await;
    assert_eq!(answers(&world), vec![("goes".to_owned(), true)]);
}

/// The brain hears what they say aloud, and the card follows what it tells of that.
#[tokio::test(flavor = "local")]
async fn what_they_say_to_a_payment_is_seen_on_its_card() {
    let world = World::ready().await;
    let ask = async |id: &str| {
        let question =
            json!({"confirm_id": id, "summary": "Pay $5?", "countdown_s": 60.0, "pays": true, "payment": {}});
        world.say("confirm.request", question).await;
        assert_eq!(world.scene().payment, Some("asks"));
    };
    let shown = || (world.scene().asks, world.scene().payment);
    ask("yes").await;
    world.say("payment.began", json!({"confirm_id": "yes"})).await;
    world.label("Working").await;
    after(1.0).await;
    assert_eq!(shown(), (None, Some("pays")));

    ask("no").await;
    world
        .say("payment.ended", json!({"confirm_id": "no", "ended": "not paid"}))
        .await;
    after(0.8).await;
    assert_eq!(shown(), (None, Some("cancelled")));
    assert_eq!(answers(&world), [], "nobody has pressed anything");
}

/// Neither their yes nor the press says that it is paid, and what is not known is not said.
#[tokio::test(flavor = "local")]
async fn what_came_of_a_payment_is_what_the_page_says() {
    let world = World::aloud().await;
    let unclear = "I can't tell whether it was paid.";
    for (n, (ended, why, card, says)) in [
        ("paid", None, Some("paid"), None),
        (
            "not paid",
            Some("The card was declined."),
            Some("failed"),
            Some("It was not paid. The card was declined."),
        ),
        // They took their yes back in time.
        ("not paid", None, Some("cancelled"), None),
        ("unknown", Some(unclear), Some("failed"), Some(unclear)),
        // Nobody has looked, and there is nothing to say.
        ("unknown", None, None, None),
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("q{n}");
        let payment = json!({"amount": "18,40 €", "to": "Tostado"});
        let question = json!({
            "confirm_id": id, "summary": "Pay 18,40 € to Tostado?", "countdown_s": 60.0, "pays": true, "payment": payment,
        });
        world.say("confirm.request", question).await;
        world.touch(Touch::Yes).await;
        assert_eq!(answers(&world), [(id.clone(), true)]);
        world.say("payment.began", json!({"confirm_id": id})).await;
        world.label("Working").await;
        after(1.0).await;
        let scene = world.scene();
        assert_eq!(
            (scene.asks, &*scene.pill, scene.payment),
            (None, "Working", Some("pays"))
        );
        world.sound.read.take();
        world
            .say("payment.ended", json!({"confirm_id": id, "ended": ended, "why": why}))
            .await;
        after(0.7).await;
        let scene = world.scene();
        assert_eq!(scene.payment, card, "{ended}: {why:?}");
        assert_eq!(scene.pill == "Done", ended == "paid", "{ended}");
        if let Some(says) = says {
            assert_eq!(scene.pill, says);
        }
        assert_eq!(world.sound.read.take(), Vec::from_iter(says.map(str::to_owned)));
        after(10.0).await;
    }
}

/// The page that says what comes of it is under the card, and the bank can want a code there.
#[tokio::test(flavor = "local")]
async fn the_card_of_a_payment_is_off_the_page_once_dardo_sees_that() {
    let world = World::ready().await;
    let question = json!({"confirm_id": "q1", "summary": "Pay $5?", "countdown_s": 60.0, "pays": true, "payment": {}});
    world.say("confirm.request", question).await;
    world.touch(Touch::Yes).await;
    world.say("payment.began", json!({"confirm_id": "q1"})).await;
    after(2.0).await;
    assert_eq!(world.scene().payment, Some("pays"));
    world.say("payment.seen", json!({"confirm_id": "q1"})).await;
    after(0.5).await;
    assert_eq!(world.scene().payment, None);
    after(90.0).await;
    world
        .say("payment.ended", json!({"confirm_id": "q1", "ended": "paid"}))
        .await;
    after(0.5).await;
    assert_eq!(world.scene().payment, Some("paid"));
}

/// The money may be gone, and nobody will ever hear what came of it.
#[tokio::test(flavor = "local")]
async fn who_loses_the_brain_while_it_pays_hears_that_nobody_knows() {
    let world = World::ready().await;
    let question = json!({"confirm_id": "q1", "summary": "Pay $5?", "countdown_s": 60.0, "pays": true, "payment": {}});
    world.say("confirm.request", question).await;
    world.touch(Touch::Yes).await;
    world.say("payment.began", json!({"confirm_id": "q1"})).await;
    after(1.0).await;
    world.brain().refuse("It ran out of memory.");
    world.until(|view| view.problem.is_some()).await;
    let scene = world.scene();
    assert_eq!(scene.payment, Some("failed"));
    let says = scene.bubble.unwrap();
    assert!(says.starts_with("I can't tell whether it was paid."), "{says}");
    assert!(says.contains("It ran out of memory."), "{says}");
}

/// Nobody can see it there and stop it, so it is a question.
#[tokio::test(flavor = "local")]
async fn nothing_goes_by_itself_behind_a_locked_screen() {
    let world = World::ready().await;
    world.change(|settings| settings.ultra_fast = true).await;
    world.mac.locked.set(true);
    announce(&world, "q1").await;
    after(5.0).await;
    assert_eq!(
        (answers(&world), world.scene().asks.as_deref()),
        (vec![], Some("Press Send?"))
    );
    after(56.0).await;
    assert_eq!(answers(&world), [("q1".into(), false)]);
}

/// They ask for something and lock it, before it has gone.
#[tokio::test(flavor = "local")]
async fn what_counts_down_is_a_question_once_the_screen_is_locked() {
    let payment = json!({"confirm_id": "q1", "summary": "Pay $5", "countdown_s": 60.0, "by_itself": true, "pays": true, "payment": {}});
    let press = json!({"confirm_id": "q1", "summary": "Press Send", "countdown_s": 60.0, "by_itself": true});
    for (about, asks) in [(payment, "Pay $5?"), (press, "Press Send?")] {
        let world = World::ready().await;
        world.say("confirm.request", about).await;
        after(1.0).await;
        world.mac.locked.set(true);
        after(20.0).await;
        assert_eq!((answers(&world), world.scene().asks.as_deref()), (vec![], Some(asks)));
        assert_eq!(world.view().status(), Status::Asking);
        world.mac.locked.set(false);
        world.touch(Touch::Yes).await;
        assert_eq!(answers(&world), [("q1".into(), true)]);
    }
}

/// The count of the app is only for what goes by itself.
#[tokio::test(flavor = "local")]
async fn there_is_time_to_think_about_a_question() {
    let world = World::hearing().await;
    let question = json!({"confirm_id": "q1", "summary": "Pay $41.20?", "countdown_s": 60.0});
    world.say("confirm.request", question).await;
    after(59.0).await;
    // They are about to answer.
    world.say("live.activity", talks(true)).await;
    after(20.0).await;
    assert_eq!(answers(&world), []);
    world.say("live.activity", talks(false)).await;
    after(2.0).await;
    assert_eq!(answers(&world), [("q1".into(), false)]);
}

async fn after(seconds: f64) {
    pause();
    sleep(Duration::from_secs_f64(seconds)).await;
    tokio::time::resume();
}

fn talks(active: bool) -> Value {
    json!({"who": "user", "active": active})
}

/// Their words can be a no, so nothing goes before it is known what they were.
#[tokio::test(flavor = "local")]
async fn a_notice_stands_still_until_it_is_known_what_they_said() {
    // They talk already when it comes.
    let world = World::hearing().await;
    world.say("live.activity", talks(true)).await;
    announce(&world, "q1").await;
    after(5.0).await;
    assert_eq!(answers(&world), []);
    world.say("live.activity", talks(false)).await;
    after(3.4).await;
    assert_eq!(answers(&world), [("q1".into(), true)]);

    // With the talk keys it is written down after they go up, which takes a
    // while.
    let world = World::ready().await;
    world.wish(Wish::Talk(true)).await;
    announce(&world, "q2").await;
    after(5.0).await;
    world.speak(&[1]).await;
    world.wish(Wish::Talk(false)).await;
    after(5.0).await;
    assert_eq!(answers(&world), []);
    world.say("live.activity", talks(false)).await;
    after(3.4).await;
    assert_eq!(answers(&world), [("q2".into(), true)]);
}

/// What they said is for nobody any more, or whoever heard it is gone.
#[tokio::test(flavor = "local")]
async fn a_notice_waits_for_no_words_from_before() {
    for stops in [true, false] {
        let world = World::ready().await;
        world.wish(Wish::Talk(true)).await;
        world.speak(&[1]).await;
        world.let_go().await;
        if stops {
            world.wish(Wish::Stop).await;
        } else {
            world.another_session().await;
        }
        announce(&world, "q1").await;
        after(3.4).await;
        assert_eq!(answers(&world), [("q1".into(), true)], "{stops}");
    }
}

/// The brain could not understand them, and this Mac may.
#[tokio::test(flavor = "local")]
async fn what_nobody_understands_is_no_yes() {
    let error = json!({"code": "audio", "message": "It timed out.", "speech_fallback": true});
    let other = json!({"code": "audio_busy", "message": "Still transcribing, try again"});
    for (words, errors, waits) in [
        (Some("espera"), &[&error][..], true),
        (None, &[&error], false),
        // The sound is gone with the first one.
        (Some("espera"), &[&other, &error], false),
    ] {
        let world = World::ready().await;
        world.sound.words.replace(words.map(String::from));
        announce(&world, "q1").await;
        world.wish(Wish::Talk(true)).await;
        world.speak(&[1]).await;
        world.let_go().await;
        for error in errors {
            world.say("error", (*error).clone()).await;
        }
        after(5.0).await;
        let no = Some(("q1".into(), false)).filter(|_| !waits);
        assert_eq!(answers(&world).pop(), no, "{words:?}: the brain hears them now");
        assert_eq!(world.scene().notice.is_some(), waits);
    }
    // The microphone went before it gave a sound.
    let world = World::ready().await;
    announce(&world, "q1").await;
    world.wish(Wish::Talk(true)).await;
    world.sound.tell(Heard::Lost(Lost::Gone));
    settle().await;
    assert_eq!(answers(&world), [("q1".into(), false)]);
}

/// So that it does not stand still for ever.
#[tokio::test(flavor = "local")]
async fn a_notice_is_over_when_live_ends_while_they_talk() {
    for (talk, goes) in [(true, false), (false, true)] {
        let world = World::hearing().await;
        announce(&world, "q1").await;
        world.say("live.activity", talks(true)).await;
        world.say("live.activity", talks(talk)).await;
        world
            .say("live.state", json!({"on": false, "error": "no network"}))
            .await;
        after(3.4).await;
        assert_eq!(answers(&world), [("q1".into(), goes)]);
        assert_eq!(world.scene().notice, None);
    }
}

/// It is noticed a moment after they begin.
#[tokio::test(flavor = "local")]
async fn they_can_still_say_no_at_the_very_end() {
    let world = World::hearing().await;
    announce(&world, "q1").await;
    after(3.1).await;
    assert_eq!(answers(&world), []);
    world.say("live.activity", talks(true)).await;
    after(5.0).await;
    assert_eq!(answers(&world), []);
}

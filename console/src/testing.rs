//! What the tests of this crate and of the two programs share.

use std::collections::{BTreeSet, VecDeque};
use std::env::consts::EXE_SUFFIX;
use std::f64::consts::TAU;
use std::fs::{self, File};
use std::future::ready;
use std::io;
use std::iter::successors;
use std::mem;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use dardo::{Installed, Outside, Settings};
use dardo_http::Http;
use dardo_kernel::config::{ConfigError, Env};
use dardo_kernel::connection::{Connection, Message};
use dardo_kernel::model::System as Instructions;
use dardo_kernel::speech::{Samples, SpeechError};
use dardo_kernel::{Config, Conversation, Model as Thinker, Recognizer};
use dardo_picture::Picture;
use dardo_protocol::media::{MediaKind, decode};
use dardo_protocol::{Label, Mode};
use dardo_voice::{Heard, Lost, Whom};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::args::Args;
use crate::link::{Link, Outsiders};
use crate::runner::{System, run};
use crate::terminal::Terminal;
use crate::voice::ears::{Ears, Model, Told};

/// The environment of somebody without any settings, whose files are in
/// `home`.
pub fn env(home: &Path, more: &[(&str, &str)]) -> Env {
    let home = home.to_str().expect("a folder with a plain name");
    let homes = ["HOME", "USERPROFILE"].map(|name| (name, home));
    let all = homes.iter().chain(more);
    all.map(|(name, value)| (name.to_string(), value.to_string())).collect()
}

/// Of a brain that works without a model, a key or the network.
pub fn quiet(home: &Path) -> Config {
    let settings = Settings::default()
        .with("provider", "fake:demo")
        .with("decider", "local");
    let settings = settings.with("stt", "off").with("live_provider", "off");
    settings.load(env(home, &[])).expect("these settings are right")
}

/// The other end of a [`Link`]: it says what a test says, and tells what the
/// session told it.
pub struct FakeBrain(Connection);

impl FakeBrain {
    pub fn start() -> (Link, FakeBrain) {
        let (ours, its) = Connection::pair();
        (Link::to(ours).expect("a runtime"), FakeBrain(its))
    }

    pub fn say(&self, kind: &str, data: Value) {
        let event = json!({"type": kind, "id": "e", "session": "s", "ts": 0.0, "data": data});
        self.0
            .told
            .send(Message::Text(event.to_string()))
            .expect("a session that listens");
    }

    /// Lines about the picture with that number.
    pub fn ask_for(&self, lines: &[&str], picture: u32) {
        let lines: Vec<Value> = lines
            .iter()
            .enumerate()
            .map(|(n, line)| json!({"cmd_id": n.to_string(), "line": line, "frame_seq": picture}))
            .collect();
        self.say("computer.commands", json!({ "cmds": lines }));
    }

    pub fn label(&self, label: Label) {
        self.say("computer.label.updated", json!({"label": label.as_str()}));
    }

    /// A brain that nobody talks to. The test plays this one elsewhere meanwhile.
    pub fn leaves(&mut self) -> FakeBrain {
        mem::replace(self, FakeBrain(Connection::pair().0))
    }

    /// What it was told since it was last asked: the name of the event and
    /// its data, `picture` with its number, and `sound` with its first sample.
    pub fn heard(&mut self) -> Vec<(String, Value)> {
        let mut all = vec![];
        while let Ok(message) = self.0.heard.try_recv() {
            all.push(match message {
                Message::Text(text) => {
                    let mut event: Value = serde_json::from_str(&text).expect("an event");
                    let kind = event["type"].as_str().expect("its name").to_owned();
                    (kind, event["data"].take())
                }
                Message::Media(bytes) => match decode(&bytes).expect("a picture or a sound") {
                    (MediaKind::AudioIn, _, _, sound) => {
                        let first = [0, 1].map(|n| sound.get(n).copied().unwrap_or_default());
                        ("sound".into(), i16::from_le_bytes(first).into())
                    }
                    (_, _, number, _) => ("picture".into(), number.into()),
                },
            });
        }
        all
    }

    /// The pictures that it was sent since it was last asked, as it sees them.
    pub fn sees(&mut self) -> Vec<Picture> {
        let mut all = vec![];
        while let Ok(message) = self.0.heard.try_recv() {
            if let Message::Media(bytes) = message
                && let (MediaKind::ScreenFrame, _, _, jpeg) = decode(&bytes).expect("a picture or a sound")
            {
                all.push(Picture::from_jpeg(jpeg).expect("one that can be read"));
            }
        }
        all
    }

    /// The data of the events with that name among what it was told since it
    /// was last asked.
    pub fn told(&mut self, kind: &str) -> Vec<Value> {
        let all = self.heard().into_iter();
        all.filter(|(name, _)| name == kind).map(|(_, data)| data).collect()
    }
}

/// A microphone, the other programs that use one and a speech model, as a test plays
/// them. Whoever hears with it is on another thread.
#[derive(Clone, Default)]
pub struct Room(Arc<Mutex<InTheRoom>>);

#[derive(Default)]
pub struct InTheRoom {
    pub trouble: Option<String>,
    /// So many bytes of the model are still to come. Otherwise it is there at once.
    pub missing: Option<u64>,
    /// How often they wanted it after it did not come.
    pub asked_again: usize,
    /// How often the microphone was opened.
    pub opened: usize,
    /// What the brain has not heard yet of what was said here.
    said: VecDeque<String>,
    /// The other programs that have a microphone open.
    users: Vec<Whom>,
    /// The system takes a moment to tell of them.
    pub is_slow: bool,
    model: Option<UnboundedSender<Model>>,
    others: Option<UnboundedSender<Vec<Whom>>>,
    microphone: Option<UnboundedSender<Heard>>,
    /// It is open for somebody.
    is_open: bool,
    /// As a real one it always gives some sound, however busy the program is.
    hums: bool,
}

/// It closes when it is dropped. What it has heard is still on its way then.
struct Device(Room);

impl Drop for Device {
    fn drop(&mut self) {
        self.0.inside().is_open = false;
    }
}

impl Room {
    pub fn inside(&self) -> MutexGuard<'_, InTheRoom> {
        // A test that fails in it says why, and not that this did.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_open(&self) -> bool {
        self.inside().is_open
    }

    /// What comes from the microphone. `false`: nobody waits for it.
    pub fn gives(&self, heard: Heard) -> bool {
        let inside = self.inside();
        inside.microphone.as_ref().is_some_and(|told| told.send(heard).is_ok())
    }

    /// 40 ms of it, and each sample is this one.
    pub fn sounds(&self, sample: i16) -> bool {
        let samples = vec![sample; 960].into();
        self.gives(Heard::Sound { samples, level: 0.5 })
    }

    /// As long as it is open. `opened`: how often it was by then.
    fn hums(&self, opened: usize) {
        let room = self.clone();
        let is_it = move |room: &Room| {
            let inside = room.inside();
            inside.is_open && inside.opened == opened
        };
        spawn(move || {
            while is_it(&room) && room.gives(Heard::Hears) && room.sounds(1) {
                sleep(Duration::from_millis(20));
            }
        });
    }

    /// Somebody says that, for about a second, and then nothing for two.
    pub fn says(&self, words: &str) {
        let tone = |i: usize| (6_000.0 * (TAU * 200.0 * i as f64 / 24_000.0).sin()) as i16;
        self.is_written_down((0..960 * 25).map(tone).collect(), words);
    }

    /// Something rustles for as long, as loud as that. Nobody says anything, and the speech model
    /// writes down these words all the same.
    pub fn rustles(&self, words: &str) {
        let next = |last: &u32| Some(last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
        let hiss = successors(Some(3), next).map(|it: u32| (it >> 18) as i16 - 8_192);
        self.is_written_down(hiss.take(960 * 25).collect(), words);
    }

    /// If anybody hears it.
    fn is_written_down(&self, sound: Vec<i16>, words: &str) {
        if !self.is_open() {
            return;
        }
        self.inside().said.push_back(words.into());
        for samples in [sound, vec![1; 960 * 50]] {
            for samples in samples.chunks(960) {
                let samples = samples.into();
                self.gives(Heard::Sound { samples, level: 0.5 });
            }
        }
    }

    /// The last sound has come.
    pub fn is_through(&self) {
        self.inside().microphone = None;
    }

    pub fn loses_it(&self, why: Lost) {
        self.gives(Heard::Lost(why));
        self.is_through();
    }

    /// Whoever watches is told of it, now or once somebody does.
    pub fn is_used_by(&self, them: &[&str]) {
        let mut inside = self.inside();
        inside.users = them.iter().map(|name| Whom::App((*name).into())).collect();
        if let Some(told) = &inside.others {
            told.send(inside.users.clone()).expect("somebody who still watches");
        }
    }

    /// The system does not tell of them any more.
    pub fn nobody_watches(&self) {
        self.inside().others = None;
    }

    pub fn model(&self, model: Model) {
        let told = self.inside().model.clone();
        told.expect("somebody who waits for it")
            .send(model)
            .expect("and still does");
    }
}

impl Ears for Room {
    fn trouble(&mut self, _: &Config) -> Option<String> {
        self.inside().trouble.clone()
    }

    fn missing(&self, _: &Config) -> Option<u64> {
        self.inside().missing
    }

    fn prepare(&mut self, _: &Config) -> UnboundedReceiver<Model> {
        let (told, news) = unbounded_channel();
        let mut inside = self.inside();
        if inside.missing.is_none() {
            told.send(Model::Ready).expect("somebody who waits for it");
        }
        inside.model = Some(told);
        news
    }

    fn fetch_again(&mut self) {
        self.inside().asked_again += 1;
    }

    fn listen(&mut self) -> Told<Heard> {
        let (told, heard) = unbounded_channel();
        let mut inside = self.inside();
        (inside.is_open, inside.microphone) = (true, Some(told));
        inside.opened += 1;
        if inside.hums {
            self.hums(inside.opened);
        }
        (Box::new(Device(self.clone())), heard)
    }

    fn others(&mut self) -> Told<Vec<Whom>> {
        let (told, them) = unbounded_channel();
        let mut inside = self.inside();
        if !inside.is_slow {
            told.send(inside.users.clone()).expect("somebody who watches");
        }
        inside.others = Some(told);
        (Box::new(()), them)
    }

    fn outsiders(&self) -> Outsiders {
        let room = self.clone();
        Box::new(move || Rc::new(InTheirRoom(room)))
    }
}

/// Their Claude Code and their services, with an ear that reads from a script.
struct InTheirRoom(Room);

type Soon<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

impl Outside for InTheirRoom {
    fn model(&self, spec: &str, config: &Config, http: &Http) -> Result<Rc<dyn Thinker>, ConfigError> {
        Installed.model(spec, config, http)
    }

    fn conversation(
        &self,
        spec: &str,
        config: &Config,
        http: &Http,
        system: Instructions,
    ) -> Option<Box<dyn Conversation>> {
        Installed.conversation(spec, config, http, system)
    }

    fn ask_limits<'a>(&self, config: &'a Config) -> Soon<'a, ()> {
        Installed.ask_limits(config)
    }

    fn ear(&self, _: &Config) -> Result<Rc<dyn Recognizer>, String> {
        Ok(Rc::new(InTheirRoom(self.0.clone())))
    }
}

impl Recognizer for InTheirRoom {
    fn name(&self) -> &str {
        "fake"
    }

    fn transcribe(&self, _: Samples, _: u32) -> Soon<'_, Result<String, SpeechError>> {
        let words = self.0.inside().said.pop_front();
        Box::pin(ready(Ok(words.unwrap_or_default())))
    }
}

/// What somebody does who has read this line: they may say something, and they may type
/// one.
pub type Plays = Box<dyn FnMut(&str) -> Option<String>>;

/// Longer than anything takes. A test that waits for nothing says so then.
const PATIENCE: Duration = Duration::from_secs(30);

/// Somebody at a terminal who gives these answers, one after another, and
/// then is gone.
pub struct Script {
    answers: VecDeque<String>,
    is_there: bool,
    /// What was typed before anybody asked.
    pub waiting: VecDeque<String>,
    /// What they type once a question stands, one for each.
    pub replies: VecDeque<String>,
    /// Where they sit, with a microphone that hears them, and what they do there.
    pub room: Option<Room>,
    pub plays: Option<Plays>,
    /// They have closed the window that they typed in.
    pub is_over: bool,
    /// What they do nothing about yet.
    unread: VecDeque<String>,
    /// Since when they have read nothing new.
    waits: Option<Instant>,
    /// They have read what stands there now.
    reads: bool,
    pub asked: Vec<String>,
    /// What they were asked for where nothing shows it.
    pub unseen: Vec<String>,
    pub told: Vec<String>,
    /// What stood there for a moment.
    pub shown: Vec<String>,
    /// A bell rang for one of them.
    pub rang: bool,
}

impl Script {
    pub fn new<'a>(answers: impl IntoIterator<Item = &'a str>) -> Script {
        let answers: VecDeque<String> = answers.into_iter().map(String::from).collect();
        Script {
            is_there: !answers.is_empty(),
            answers,
            waiting: VecDeque::new(),
            replies: VecDeque::new(),
            room: None,
            plays: None,
            is_over: false,
            unread: VecDeque::new(),
            waits: None,
            reads: false,
            asked: vec![],
            unseen: vec![],
            told: vec![],
            shown: vec![],
            rang: false,
        }
    }

    /// Who types these, one for each question that stands while the agent works.
    pub fn replying<'a>(self, replies: impl IntoIterator<Item = &'a str>) -> Script {
        Script {
            is_there: true,
            replies: replies.into_iter().map(String::from).collect(),
            ..self
        }
    }

    /// Nobody hears what they say while they are asked something in the terminal. The microphone closes on a thread of
    /// its own, and they need a moment to read.
    fn reads_unheard(&self, question: &str) {
        let since = Instant::now();
        while self.room.as_ref().is_some_and(Room::is_open) {
            assert!(since.elapsed() < PATIENCE, "the microphone is open at {question:?}");
            sleep(Duration::from_millis(5));
        }
    }
}

impl Terminal for Script {
    fn is_there(&self) -> bool {
        self.is_there
    }

    fn ears(&self) -> Option<Box<dyn Ears>> {
        let room = self.room.clone()?;
        room.inside().hums = true;
        Some(Box::new(room))
    }

    fn is_over(&self) -> bool {
        self.is_over
    }

    fn forget(&mut self) {
        self.waiting.clear();
    }

    fn read(&mut self, prompt: &str) -> Option<String> {
        self.reads_unheard(prompt);
        self.asked.push(prompt.into());
        self.waiting.pop_front().or_else(|| self.answers.pop_front())
    }

    fn ask_unseen(&mut self, question: &str) -> io::Result<Option<String>> {
        self.reads_unheard(question);
        self.unseen.push(question.into());
        Ok(self.answers.pop_front())
    }

    fn typed(&mut self) -> Option<String> {
        if self.room.is_some() {
            let waits = self.waits.get_or_insert_with(Instant::now).elapsed();
            assert!(waits < PATIENCE, "nothing happens any more: {:?}", self.told);
        }
        let reply = |script: &mut Script| mem::take(&mut script.reads).then(|| script.replies.pop_front())?;
        let typed = self.waiting.pop_front().or_else(|| reply(self));
        let plays = self.plays.as_mut().filter(|_| typed.is_none());
        typed.or_else(|| {
            let plays = plays?;
            self.unread.drain(..).find_map(|line| plays(&line))
        })
    }

    fn tell(&mut self, words: &str) {
        self.told.push(words.into());
        self.unread.push_back(words.into());
        self.waits = None;
    }

    fn show(&mut self, now: &str, rings: bool) {
        self.rang |= rings;
        // It stands there once more when other words came below it.
        if self.shown.last().is_none_or(|last| last != now) {
            self.unread.push_back(now.into());
        }
        self.shown.push(now.into());
        (self.reads, self.waits) = (true, None);
    }
}

/// A computer with no settings, where the whole program runs with its real
/// brain and a model that gives these replies, one after another, for every
/// task.
pub struct Computer {
    pub home: TempDir,
}

impl Computer {
    pub fn new(replies: &[&str]) -> Computer {
        let home = tempfile::tempdir().expect("a folder");
        fs::write(home.path().join("script"), replies.join("\n---\n")).expect("a file in it");
        Computer { home }
    }

    pub fn run(&self, system: &System, given: &[&str], user: &mut Script) -> Result<(), String> {
        let offline = ["--decider", "local", "--provider", "fake:script"];
        let args: Vec<String> = offline.iter().chain(given).map(|arg| arg.to_string()).collect();
        let script = self.home.path().join("script");
        let script = script.to_str().expect("a folder with a plain name");
        let env = env(self.home.path(), &[("DARDO_FAKE_SCRIPT_FILE", script)]);
        run(system, Args::read(&args)?, &env, user)
    }
}

/// Of a company whose model nobody asked for.
pub const KEY: &str = "sk-test-not-real";

/// Somebody with a Claude Code of the test's own, and the whole program at work for
/// them. The model of a [`Computer`] never gets the mouse.
pub struct Home {
    /// Where its own installer puts it.
    pub claude: PathBuf,
    folder: TempDir,
}

impl Home {
    /// `stand_in`: the program of `fixtures/claude.rs`. It gives these replies, one
    /// for each turn.
    pub fn new(stand_in: &str, replies: &[&str]) -> Home {
        let folder = tempfile::tempdir().expect("a folder");
        let bin = folder.path().join(".local").join("bin");
        fs::create_dir_all(&bin).expect("a folder in it");
        let claude = bin.join(format!("claude{EXE_SUFFIX}"));
        fs::copy(stand_in, &claude).expect("the program");
        fs::write(claude.with_extension("script"), replies.join("\n---\n")).expect("a file beside it");
        Home { claude, folder }
    }

    /// What it was told, and how it ended.
    pub fn run(&self, system: &System, mode: Mode, given: &[&str]) -> (Vec<String>, Result<(), String>) {
        let given = [&["--text", "try it"][..], given].concat();
        let mut nobody = Script::new([]);
        let end = self.start(system, mode, &given, &mut nobody);
        (nobody.told, end)
    }

    /// What `user` asks for in these words, with their mouse and keyboard.
    pub fn does(&self, system: &System, words: &str, user: &mut Script) -> Result<(), String> {
        self.start(system, Mode::Drive, &["--text", words], user)
    }

    /// With nothing behind its name, by somebody who agreed to these before.
    pub fn starts_again(&self, system: &System, agreed: &str, user: &mut Script) -> Result<(), String> {
        let before = self.path().join(".dardo");
        fs::create_dir_all(&before).expect("a folder in it");
        fs::write(before.join("client-consent.json"), agreed).expect("a file in it");
        self.begin(system, Mode::Drive, &[], user)
    }

    /// Whoever thinks for them from now on. Nobody asks them for that when it starts.
    fn chooses(&self, provider: &str) {
        let settings = self.path().join(".config/dardo");
        fs::create_dir_all(&settings).expect("a folder in it");
        fs::write(settings.join("config.toml"), format!("provider = {provider:?}\n")).expect("a file in it");
    }

    /// The folder of the user.
    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    fn begins_to_renew(&self) {
        let renewing = self.claude.with_extension("renewing");
        wait_for("Claude Code to renew the login", || renewing.exists());
    }

    /// Lets it come to the end of that, and waits until none of them runs any more. True: whoever began has the new login.
    fn has_renewed(&self) -> bool {
        let beside = |name| self.claude.with_extension(name);
        fs::write(beside("answered"), "").expect("a file beside it");
        let runs = File::open(beside("runs")).expect("it was started");
        wait_for("the end of Claude Code", || runs.try_lock().is_ok());
        let [began, ended] = ["renewing", "renewed"].map(|name| {
            let all = fs::read_to_string(beside(name)).unwrap_or_default();
            all.lines().map(str::to_owned).collect::<BTreeSet<_>>()
        });
        began == ended
    }

    /// `user` says and types what they like, until they leave.
    pub fn talks(&self, system: &System, given: &[&str], user: &mut Script) -> Result<(), String> {
        self.start(system, Mode::Drive, given, user)
    }

    /// The words that the model was given, turn by turn.
    pub fn heard(&self) -> Vec<String> {
        let all = fs::read_to_string(self.claude.with_extension("heard")).unwrap_or_default();
        let words = |message: &str| {
            let message: Value = serde_json::from_str(message).expect("a message");
            let parts = message["message"]["content"].as_array().cloned().unwrap_or_default();
            let words: Vec<&str> = parts.iter().filter_map(|part| part["text"].as_str()).collect();
            words.join("\n")
        };
        all.lines().map(words).collect()
    }

    fn start(&self, system: &System, mode: Mode, given: &[&str], user: &mut Script) -> Result<(), String> {
        self.begin(system, mode, &[&["--yes"], given].concat(), user)
    }

    fn begin(&self, system: &System, mode: Mode, given: &[&str], user: &mut Script) -> Result<(), String> {
        let mut vars = vec![("ANTHROPIC_API_KEY", KEY)];
        let windows = std::env::var("SystemRoot").ok();
        vars.extend(windows.as_deref().map(|folder| ("SystemRoot", folder)));
        let env = env(self.folder.path(), &vars);
        let always = ["--decider", "local"];
        let given: Vec<String> = always.iter().chain(given).map(|arg| arg.to_string()).collect();
        let mut args = Args::read(&given).expect("what the program takes");
        args.mode = mode;
        if user.room.is_some() {
            // To the microphone, which --yes alone does not open.
            user.answers.push_front("y".into());
        }
        run(system, args, &env, user)
    }
}

fn wait_for(what: &str, is_there: impl Fn() -> bool) {
    let too_late = Instant::now() + Duration::from_secs(20);
    while !is_there() {
        assert!(Instant::now() < too_late, "waited in vain for {what}");
        sleep(Duration::from_millis(10));
    }
}

/// A terminal of its own with the real program in it. It stays open until it is dropped.
pub trait Window {
    fn open(home: &Home) -> Self;
    fn types(&mut self, keys: &str);
    /// More of what stands there. Nothing: it is over.
    fn shows(&mut self) -> String;
    fn closes(&mut self);
    /// The program, by somebody else and at once.
    fn kills(&mut self);
    /// Waits for the end of the program, and for no other. True: it says that all was well.
    fn ends(&mut self) -> bool;
}

fn read_until(words: &str, window: &mut impl Window) {
    let mut all = String::new();
    while !all.contains(words) {
        let more = window.shows();
        assert_ne!(more, "", "no {words:?} in {all:?}");
        all += &more;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ends {
    Leaves,
    CtrlC,
    WindowCloses,
    Killed,
}

/// Claude Code renews the login of its user while the program ends. Stopped in the middle of
/// that it signs them out, and it does not run on for nobody either.
pub fn renews_a_login_to_its_end<W: Window>(stand_in: &str) {
    let ends = [Ends::CtrlC, Ends::WindowCloses, Ends::Killed];
    // Whoever has chosen nobody yet is asked who should think, and before that Claude Code says who is signed in: nobody
    // can type anything yet.
    let at_first = ends.map(|how| (&["renews"][..], how));
    // And after each step the next one is started ahead.
    let ahead = &["done \"All set\"", "renews"][..];
    let ahead = ends.into_iter().chain([Ends::Leaves]).map(|how| (ahead, how));
    let is_broken_off = |(replies, how): &(&[&str], Ends)| {
        let home = Home::new(stand_in, replies);
        let has_chosen = replies.len() > 1;
        if has_chosen {
            home.chooses("claude-code");
        }
        let mut window = W::open(&home);
        if has_chosen {
            read_until("What should Dardo do?", &mut window);
            window.types("try it\r");
        }
        home.begins_to_renew();
        match how {
            Ends::Leaves => {
                read_until("What should Dardo do?", &mut window);
                window.types("exit\r");
            }
            Ends::CtrlC => window.types("\x03"),
            Ends::WindowCloses => window.closes(),
            Ends::Killed => window.kills(),
        }
        assert_eq!(window.ends(), *how == Ends::Leaves, "{replies:?} {how:?}");
        !home.has_renewed()
    };
    let broken_off: Vec<_> = at_first.into_iter().chain(ahead).filter(is_broken_off).collect();
    assert!(broken_off.is_empty(), "{broken_off:?}");
}

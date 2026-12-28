//! Their Claude, their ear and their app are played. All else in these sessions is the program itself.

use std::cell::{Cell, RefCell};
use std::future::ready;
use std::rc::Rc;
use std::time::Duration;

use dardo_http::Http;
use dardo_kernel::config::ConfigError;
use dardo_kernel::connection::{Connection, Message};
use dardo_kernel::model::{Space, System};
use dardo_kernel::speech::{Samples, SpeechError};
use dardo_kernel::testing::{Reply, ScriptedModel, ScriptedRecognizer};
use dardo_kernel::{Config, Conversation, Frame, Job, Model, ModelError, Recognizer, StreamTiming, split_spec};
use dardo_picture::Picture;
use dardo_protocol::media::{MediaKind, decode, encode};
use dardo_server::Brain;
use futures_util::future::LocalBoxFuture;
use futures_util::stream::LocalBoxStream;
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::time::{Instant, sleep};

use crate::adapters::Adapters;
use crate::outside::Outside;

/// What Claude answers when it is asked that.
pub type Answers = fn(who: Who, asked: &str) -> Reply;

/// Which Claude it is, as its instructions say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Live,
    /// It writes the list of what they want, while they still talk.
    List,
    Task,
}

impl Who {
    fn of(instructions: &str) -> Who {
        match () {
            () if instructions.contains("through an open microphone") => Who::Live,
            () if instructions.contains("You keep the list of what they want") => Who::List,
            () => Who::Task,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Who::Live => "Live",
            Who::List => "the list",
            Who::Task => "a task",
        }
    }
}

/// All that Claude is asked and the app is told while they do what `plays` says, in its order. `said`: what the ear
/// writes down, one recording after the other: "FAILS" is one that it could not read.
pub async fn a_session(
    config: Config,
    said: impl IntoIterator<Item = &'static str>,
    answers: Answers,
    plays: impl AsyncFnOnce(&App),
) -> Vec<String> {
    let home = tempfile::tempdir().unwrap();
    let record = Record::default();
    let config = Rc::new(Config {
        provider: "claude-code:m".into(),
        live_provider: "claude-code:m".into(),
        data_dir: home.path().join("data"),
        env: [("HOME".to_owned(), home.path().to_str().unwrap().to_owned())]
            .into_iter()
            .collect(),
        ..config
    });
    config.remembered.set(Some(vec![]));
    let read = |words: &str| match words {
        "FAILS" => Err(SpeechError::TimedOut),
        _ => Ok(words.to_owned()),
    };
    let played = Played {
        record: record.clone(),
        ear: ScriptedRecognizer::new(said.into_iter().map(read).collect::<Vec<_>>()),
        answers,
    };
    let adapters = Adapters::new(config.clone(), Rc::new(played));
    let brain = Brain::new("1.2.3", config, Rc::new(adapters)).unwrap();
    let (ours, Connection { heard, told }) = Connection::pair();
    let serving = Job::spawn(async move { brain.attend(ours).await });
    let app = Rc::new(App {
        record: record.clone(),
        told,
        sent: Cell::default(),
        looks: Cell::default(),
        tasks: RefCell::default(),
        began: Cell::default(),
        timed: Cell::default(),
    });
    let attending = Job::spawn(app.clone().attends(heard));

    // The settings that everybody has, and all that the app for the Mac can do.
    let greeting = json!({
        "client": "Dardo.app", "platform": "macos", "modes": ["dry-run", "background", "drive"], "mode": "drive",
        "drive_consent": true, "confirmations": false, "ultra_fast": false, "sends": false, "pays": false,
        "signs_in": false,
        "capabilities": [
            "ax.at", "ax.focus", "ax.app", "ax.kept", "ax.looks", "ax.menus", "cancel", "countdown", "draw",
            "draw.visible", "orders", "payments", "repeats", "tokens", "undo",
        ],
    });
    app.says("session.create", greeting);
    app.shows();
    let state = json!({"held": [], "frontmost_app": "Mail", "frontmost_bundle": "com.apple.mail",
                       "pointer": {"x": 10, "y": 10}, "drive_consent": true});
    app.does("THEY TURN LIVE ON", "client.state", state, 0).await;
    app.does("AND ARE HEARD", "live.start", json!({}), 500).await;
    plays(&app).await;
    app.does("THEY TURN IT OFF", "live.stop", json!({}), 1000).await;
    drop((attending, serving));
    record.take()
}

/// What happened, in the order in which it came. Only a question with a picture stands behind what the app is told at the
/// same moment of who talks and what: when there was another picture, somebody compares the two on another thread until
/// then, and nobody knows who is quicker.
#[derive(Clone, Default)]
struct Record(Rc<RefCell<Vec<Happened>>>);

struct Happened {
    at: Instant,
    is_compared: bool,
    what: String,
}

/// Who talks, what they have said so far, and that it goes on where they had stopped it.
const TALK: [&str; 7] = [
    r#"tells the app live.activity: {"active":false,"who":"agent"}"#,
    r#"tells the app live.activity: {"active":true,"who":"user"}"#,
    r#"tells the app live.transcript: {"final":false"#,
    r#"tells the app computer.label.updated: {"label":"Listening"}"#,
    "tells the app order.began",
    "tells the app plan.updated",
    r#"tells the app computer.label.updated: {"label":"Paused","thinks":true}"#,
];

impl Record {
    fn writes(&self, what: String) {
        self.happens(what, false);
    }

    fn happens(&self, what: String, is_compared: bool) {
        let at = Instant::now();
        self.0.borrow_mut().push(Happened { at, is_compared, what });
    }

    fn len(&self) -> usize {
        self.0.borrow().len()
    }

    fn take(&self) -> Vec<String> {
        let mut all = self.0.take();
        for asked in (0..all.len()).rev() {
            let Happened { at, is_compared, .. } = all[asked];
            let is_talk = |it: &&Happened| it.at == at && TALK.iter().any(|talk| it.what.starts_with(talk));
            let many = all[asked + 1..].iter().take_while(is_talk).count();
            if is_compared {
                all[asked..=asked + many].rotate_left(1);
            }
        }
        all.into_iter().map(|it| it.what).collect()
    }
}

struct Played {
    record: Record,
    ear: Rc<ScriptedRecognizer>,
    answers: Answers,
}

impl Outside for Played {
    fn model(&self, spec: &str, _: &Config, _: &Http) -> Result<Rc<dyn Model>, ConfigError> {
        Err(ConfigError::new(format!(
            "nobody is asked who is not a conversation: {spec}"
        )))
    }

    fn conversation(&self, spec: &str, _: &Config, _: &Http, system: System) -> Option<Box<dyn Conversation>> {
        let instructions = system(Space::default());
        let who = Who::of(&instructions);
        let first = instructions.lines().next().unwrap_or_default();
        let (_, model) = split_spec(spec);
        let begins = format!("begins Claude {model} for {}: {first}", who.name());
        self.record.writes(begins);
        Some(Box::new(Claude {
            who,
            answers: self.answers,
            now: Rc::default(),
            is_new: true,
            record: self.record.clone(),
        }))
    }

    fn ask_limits<'a>(&self, _: &'a Config) -> LocalBoxFuture<'a, ()> {
        Box::pin(ready(()))
    }

    fn ear(&self, _: &Config) -> Result<Rc<dyn Recognizer>, String> {
        Ok(Rc::new(Ear {
            it: self.ear.clone(),
            record: self.record.clone(),
        }))
    }
}

struct Claude {
    who: Who,
    answers: Answers,
    /// It plays the answer that it gives now.
    now: Rc<ScriptedModel>,
    /// It remembers nothing.
    is_new: bool,
    record: Record,
}

impl Conversation for Claude {
    fn name(&self) -> &str {
        "claude-code:m"
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        Box::pin(ready(Ok(self.is_new)))
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        let (who, many) = (self.who.name(), images.len());
        let asked = format!("asks Claude for {who}, with {many} pictures:\n{text}");
        self.record.happens(asked, many > 0 && !self.is_new);
        self.now = ScriptedModel::new([(self.answers)(self.who, text)]);
        self.is_new = false;
        self.now.ask(text, images, timing)
    }
}

struct Ear {
    it: Rc<ScriptedRecognizer>,
    record: Record,
}

impl Recognizer for Ear {
    fn name(&self) -> &str {
        "fake"
    }

    fn transcribe(&self, samples: Samples, rate: u32) -> LocalBoxFuture<'_, Result<String, SpeechError>> {
        let words = self.it.texts.borrow().front().cloned();
        let ms = samples.len() * 1000 / rate as usize;
        self.record.writes(format!("reads {ms} ms: {words:?}"));
        self.it.transcribe(samples, rate)
    }
}

/// The app at the other end, and whoever sits in front of it.
pub struct App {
    record: Record,
    told: UnboundedSender<Message>,
    /// Numbers its pictures and its sound.
    sent: Cell<u32>,
    /// What the screen looks like: a grey.
    looks: Cell<u8>,
    /// The brain numbers its tasks from a number that is another one each time.
    tasks: RefCell<Vec<Value>>,
    /// Since when it tells the time.
    began: Cell<Option<Instant>>,
    /// So much of the record had its time.
    timed: Cell<usize>,
}

impl App {
    /// It does each line that it is told, and answers what it is asked.
    async fn attends(self: Rc<Self>, mut heard: UnboundedReceiver<Message>) {
        while let Some(message) = heard.recv().await {
            let mut event: Value = match message {
                Message::Text(text) => serde_json::from_str(&text).unwrap(),
                Message::Media(bytes) => {
                    let (kind, _, _, sound) = decode(&bytes).unwrap();
                    self.writes(format!("{kind:?} of {} bytes", sound.len()));
                    continue;
                }
            };
            let (kind, mut data) = (event["type"].take(), event["data"].take());
            let kind = kind.as_str().unwrap();
            self.is_the_same_each_time(kind, &mut data);
            self.writes(format!("tells the app {kind}: {data}"));
            match kind {
                "computer.commands" => {
                    for line in data["cmds"].as_array().unwrap() {
                        // An app that starts for the first time takes its time, and all else goes on beside it.
                        if line["line"] == "open \"Photoshop\"" {
                            let (app, id) = (self.clone(), line["cmd_id"].clone());
                            tokio::task::spawn_local(async move {
                                sleep(Duration::from_secs(4)).await;
                                let result = json!({"cmd_id": id, "ok": true, "at": 1.0});
                                app.says("computer.command.results", json!({"results": [result]}));
                                app.looks.set((app.looks.get() + 70) % 210);
                                app.shows();
                            });
                            continue;
                        }
                        sleep(Duration::from_millis(300)).await;
                        let mut result = json!({"cmd_id": line["cmd_id"], "ok": true, "at": 1.0});
                        // What it did it can always put back.
                        if line["undoes"].is_array() {
                            let back = json!({"lines": line["undoes"], "what": "front", "became": "back"});
                            result["observed"] = json!({"taken": [back]});
                        }
                        self.says("computer.command.results", json!({"results": [result]}));
                        // Each line changes something.
                        self.looks.set((self.looks.get() + 70) % 210);
                        self.shows();
                    }
                }
                "ax.query" => self.says(
                    "ax.result",
                    json!({"query_id": data["query_id"], "elements": what_is_there(&data)}),
                ),
                _ => {}
            }
        }
    }

    fn writes(&self, what: String) {
        self.record.writes(what);
    }

    /// What is another number each time is left out.
    fn is_the_same_each_time(&self, kind: &str, data: &mut Value) {
        if kind == "session.created" {
            data["session"] = json!("the session");
        }
        if let Some(task) = data.get_mut("task_id") {
            let mut tasks = self.tasks.borrow_mut();
            let at = tasks.iter().position(|one| one == task).unwrap_or_else(|| {
                tasks.push(task.clone());
                tasks.len() - 1
            });
            *task = json!(format!("task {}", at + 1));
        }
        times(data);
    }

    fn says(&self, kind: &str, data: Value) {
        let event = json!({"type": kind, "ts": 1.0, "data": data}).to_string();
        let _ = self.told.send(Message::Text(event));
    }

    fn next(&self) -> u32 {
        self.sent.set(self.sent.get() + 1);
        self.sent.get()
    }

    fn shows(&self) {
        let n = self.next();
        let (width, height) = (640, 400);
        let picture = Picture {
            width,
            height,
            rgb: vec![self.looks.get(); width * height * 3],
        };
        let _ = self.told.send(Message::Media(encode(
            MediaKind::ScreenFrame,
            f64::from(n),
            n,
            &picture.to_jpeg(80),
        )));
    }

    /// Sound as it comes from a microphone, 20 ms at a time, and a picture each second, also when nothing has changed.
    async fn hears(&self, sound: Vec<i16>) {
        for (at, chunk) in sound.chunks(480).enumerate() {
            if at % 50 == 49 {
                self.shows();
            }
            let bytes: Vec<u8> = chunk.iter().flat_map(|sample| sample.to_le_bytes()).collect();
            let n = self.next();
            let _ = self
                .told
                .send(Message::Media(encode(MediaKind::AudioIn, f64::from(n), n, &bytes)));
            sleep(Duration::from_millis(20)).await;
            self.tells(self.began.get());
        }
    }

    /// From now on the record says when each thing came, to 20 ms.
    pub fn tells_the_time(&self) {
        self.began.set(Some(Instant::now()));
    }

    fn tells(&self, began: Option<Instant>) {
        if let Some(began) = began
            && self.record.len() > self.timed.get()
        {
            self.writes(format!("    … at {} ms", began.elapsed().as_millis()));
            self.timed.set(self.record.len());
        }
    }

    /// They talk for so many milliseconds, and are silent for so many.
    pub async fn talks(&self, ms: usize, silent: usize) {
        self.writes(format!("THEY TALK FOR {ms} MS, AND ARE SILENT FOR {silent}"));
        let tone = |i: usize| (6_000.0 * (std::f64::consts::TAU * 200.0 * i as f64 / 24_000.0).sin()) as i16;
        self.hears((0..24 * ms).map(tone).collect()).await;
        // A room is never without any sound.
        self.hears(vec![1; 24 * silent]).await;
    }

    pub async fn does(&self, what: &str, kind: &str, data: Value, silent: usize) {
        self.writes(format!("{what}, AND SILENCE FOR {silent}"));
        self.says(kind, data);
        self.hears(vec![0; 24 * silent]).await;
    }
}

/// A moment of today is another number each time.
fn times(data: &mut Value) {
    match data {
        Value::Number(number) if number.as_f64().is_some_and(|number| number > 1e9) => *data = json!("a time"),
        Value::Array(all) => all.iter_mut().for_each(times),
        Value::Object(all) => all.values_mut().for_each(times),
        _ => {}
    }
}

/// What the app finds there: a mail that is written, with its button, one that pays, and a field for a password.
fn what_is_there(query: &Value) -> Value {
    let (mail, shop) = ("com.apple.mail", "com.apple.Safari");
    match () {
        () if query["menus"] == true || query["chooses"].is_string() || query["looks"].is_string() => json!([]),
        () if query["focus"] == true => one(mail, "AXTextArea", "Message", 300),
        () => match (query["opens"].as_str(), query["at"]["y"].as_i64()) {
            (Some(name), _) => one("", "AXApplication", name, 0),
            (_, Some(300..)) => one(mail, "AXButton", "Delete", 300),
            (_, Some(200..)) => one(shop, "AXSecureTextField", "Password", 240),
            (_, Some(100..)) => one(shop, "AXButton", "Pay €24.00", 140),
            _ => one(mail, "AXButton", "Send", 40),
        },
    }
}

/// So far from the top of the picture.
fn one(app: &str, role: &str, title: &str, y: i64) -> Value {
    json!([{"role": role, "title": title, "app": app, "x": 40, "y": y, "w": 120, "h": 40}])
}

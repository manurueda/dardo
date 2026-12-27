//! A whole session of the program, with all that the brain asks Claude and tells the app. Nobody has switched on that Dardo
//! works while they talk, so it is as before that came: `as_ever.txt` was written by the code of 0.5.6, which knows nothing
//! of it, and this file passes there as it stands here.
//!
//! Who changes what the brain asks or tells everybody changes that text with it. The test prints what it is now.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::future::ready;
use std::rc::Rc;
use std::time::Duration;

use dardo_http::Http;
use dardo_kernel::config::ConfigError;
use dardo_kernel::connection::{Connection, Message};
use dardo_kernel::speech::{Samples, SpeechError};
use dardo_kernel::testing::{ScriptedModel, ScriptedRecognizer};
use dardo_kernel::{Config, Conversation, Frame, Job, Model, ModelError, Recognizer, StreamTiming};
use dardo_picture::Picture;
use dardo_protocol::media::{MediaKind, decode, encode};
use dardo_server::Brain;
use futures_util::future::LocalBoxFuture;
use futures_util::stream::LocalBoxStream;
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::time::sleep;

use crate::adapters::Adapters;
use crate::outside::Outside;

const AS_EVER: &str = include_str!("as_ever.txt");

/// What the ear writes down, one recording after the other.
const SAID: &[&str] = &[
    "Write to Ada that I am late.",
    "Open the calendar and",
    "go to Friday.",
    "Answer Ada, Theo and Ana.",
    "And tell me what time it is.",
    "Show me the list.",
    "Send it.",
    "Yes.",
    "Move all of these to the archive.",
    "Stop.",
    "Go on.",
    "Close the window.",
    "Put the notes in order.",
];

/// What Claude answers them in Live.
const ANSWERS: &[&str] = &[
    "press cmd+n\ntype \"Ada\"\npress tab\ntype \"I am late.\"\nDONE It is written.",
    "open \"Calendar\"\npress cmd+t\nDONE",
    "plan about \"Answers\" \"Ada\" \"Theo\" \"Ana\"\npress cmd+1\ntype \"See you at 5\"\ntick\npress cmd+2\ntype \"Thank you\"\n\
     tick\npress cmd+3\ntype \"On my way\"\ntick\nDONE All three are written.",
    "It is five.\npress cmd+2\ntype \"Thank you\"\ntick\npress cmd+3\ntype \"On my way\"\ntick\nDONE All three are written.",
    "click 100 60\nDONE It is sent.",
    "press cmd+a\npress control+cmd+a\npress cmd+shift+a\nDONE They are in the archive.",
    "press control+cmd+a\nDONE They are in the archive.",
    "press cmd+w\nDONE",
    "press cmd+1\npress cmd+2\npress cmd+3\nDONE They are in order.",
    "press cmd+3\nDONE They are in order.",
];

/// And whoever does what they type.
const TYPED: &[&str] = &["press cmd+shift+n\ntype \"Papers\"\npress return\nDONE The folder is there."];

type Record = Rc<RefCell<Vec<String>>>;

/// Their Claude and their ear are played. All else is the program.
struct Played {
    record: Record,
    ear: Rc<ScriptedRecognizer>,
}

impl Outside for Played {
    fn model(&self, spec: &str, _: &Config, _: &Http) -> Result<Rc<dyn Model>, ConfigError> {
        Err(ConfigError::new(format!(
            "nobody is asked who is not a conversation: {spec}"
        )))
    }

    fn claude(&self, _: &Config, model: &str, system: Box<dyn Fn() -> String>) -> Box<dyn Conversation> {
        let is_live = system().contains("through an open microphone");
        let (who, answers) = if is_live { ("Live", ANSWERS) } else { ("a task", TYPED) };
        let first = system().lines().next().unwrap_or_default().to_owned();
        self.record
            .borrow_mut()
            .push(format!("begins Claude {model} for {who}: {first}"));
        Box::new(Claude {
            who,
            it: ScriptedModel::new(answers.iter().copied()),
            record: self.record.clone(),
        })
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
    who: &'static str,
    it: Rc<ScriptedModel>,
    record: Record,
}

impl Conversation for Claude {
    fn name(&self) -> &str {
        "claude-code:m"
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        self.it.ready()
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        let asked = format!("asks Claude for {}, with {} pictures:\n{text}", self.who, images.len());
        self.record.borrow_mut().push(asked);
        self.it.ask(text, images, timing)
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
        self.record.borrow_mut().push(format!("reads {ms} ms: {words:?}"));
        self.it.transcribe(samples, rate)
    }
}

/// The app at the other end, and whoever sits in front of it.
struct App {
    record: Record,
    told: UnboundedSender<Message>,
    /// Numbers its pictures and its sound.
    sent: Cell<u32>,
    /// The brain numbers its tasks from a number that is another one each time.
    tasks: RefCell<Vec<Value>>,
    /// The questions that nobody has answered.
    asked: RefCell<VecDeque<String>>,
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
                        sleep(Duration::from_millis(300)).await;
                        let result = json!({"cmd_id": line["cmd_id"], "ok": true, "at": 1.0});
                        self.says("computer.command.results", json!({"results": [result]}));
                        self.shows();
                    }
                }
                "ax.query" => self.says(
                    "ax.result",
                    json!({"query_id": data["query_id"], "elements": what_is_there(&data)}),
                ),
                "confirm.request" => {
                    let id = data["confirm_id"].as_str().unwrap().to_owned();
                    self.asked.borrow_mut().push_back(id);
                }
                _ => {}
            }
        }
    }

    fn writes(&self, what: String) {
        self.record.borrow_mut().push(what);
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
        for time in ["at", "began", "ended", "ts"] {
            if data.get(time).is_some_and(Value::is_number) {
                data[time] = json!("a time");
            }
        }
    }

    fn says(&self, kind: &str, data: Value) {
        let event = json!({"type": kind, "ts": 1.0, "data": data}).to_string();
        let _ = self.told.send(Message::Text(event));
    }

    fn next(&self) -> u32 {
        self.sent.set(self.sent.get() + 1);
        self.sent.get()
    }

    /// Another picture than the last one.
    fn shows(&self) {
        let n = self.next();
        let (width, height) = (640, 400);
        let picture = Picture {
            width,
            height,
            rgb: vec![(n * 7 % 200) as u8; width * height * 3],
        };
        let _ = self.told.send(Message::Media(encode(
            MediaKind::ScreenFrame,
            f64::from(n),
            n,
            &picture.to_jpeg(80),
        )));
    }

    /// Sound as it comes from a microphone, 20 ms at a time.
    async fn hears(&self, sound: Vec<i16>) {
        for chunk in sound.chunks(480) {
            let bytes: Vec<u8> = chunk.iter().flat_map(|sample| sample.to_le_bytes()).collect();
            let n = self.next();
            let _ = self
                .told
                .send(Message::Media(encode(MediaKind::AudioIn, f64::from(n), n, &bytes)));
            sleep(Duration::from_millis(20)).await;
        }
    }

    /// They talk for so many milliseconds, and are silent for so many.
    async fn talks(&self, ms: usize, silent: usize) {
        self.writes(format!("THEY TALK FOR {ms} MS, AND ARE SILENT FOR {silent}"));
        let tone = |i: usize| (6_000.0 * (std::f64::consts::TAU * 200.0 * i as f64 / 24_000.0).sin()) as i16;
        self.hears((0..24 * ms).map(tone).collect()).await;
        self.hears(vec![0; 24 * silent]).await;
    }

    async fn does(&self, what: &str, kind: &str, data: Value, silent: usize) {
        self.writes(format!("{what}, AND SILENCE FOR {silent}"));
        self.says(kind, data);
        self.hears(vec![0; 24 * silent]).await;
    }
}

/// What the app finds there: a mail that is written, with its button.
fn what_is_there(query: &Value) -> Value {
    let of_mail = |role: &str, title: &str, x: i64| json!({"role": role, "title": title, "app": "com.apple.mail", "x": x, "y": 40, "w": 120, "h": 40});
    let (button, field) = (of_mail("AXButton", "Send", 40), of_mail("AXTextArea", "Message", 200));
    match query {
        _ if query["opens"].is_string() => {
            json!([{"role": "AXApplication", "title": query["opens"], "x": 0, "y": 0, "w": 0, "h": 0}])
        }
        _ if query["focus"] == true => json!([field]),
        _ if query["at"].is_object() || query["kept"] == true => json!([button]),
        _ if query["menus"] == true || query["chooses"].is_string() || query["looks"].is_string() => json!([]),
        _ => json!([button, field]),
    }
}

/// All of it, as it is now.
async fn a_whole_session() -> Vec<String> {
    let home = tempfile::tempdir().unwrap();
    let record = Record::default();
    let config = Rc::new(Config {
        provider: "claude-code:m".into(),
        live_provider: "claude-code:m".into(),
        data_dir: home.path().join("data"),
        env: [("HOME".to_owned(), home.path().to_str().unwrap().to_owned())].into(),
        ..Config::default()
    });
    let played = Played {
        record: record.clone(),
        ear: ScriptedRecognizer::saying(SAID.iter().copied()),
    };
    let adapters = Adapters::new(config.clone(), Rc::new(played));
    let brain = Brain::new("1.2.3", config, Rc::new(adapters)).unwrap();
    let (ours, Connection { heard, told }) = Connection::pair();
    let _serving = Job::spawn(async move { brain.attend(ours).await });
    let app = Rc::new(App {
        record: record.clone(),
        told,
        sent: Cell::default(),
        tasks: RefCell::default(),
        asked: RefCell::default(),
    });
    let _app = Job::spawn(app.clone().attends(heard));

    // The settings that everybody has, and all that the app for the Mac can do.
    let greeting = json!({
        "client": "Dardo.app", "platform": "macos", "modes": ["dry-run", "background", "drive"], "mode": "drive",
        "drive_consent": true, "confirmations": false, "ultra_fast": false, "sends": false, "pays": false,
        "signs_in": false,
        "capabilities": [
            "ax.at", "ax.focus", "ax.app", "ax.kept", "ax.looks", "ax.menus", "cancel", "countdown", "orders",
            "payments", "tokens", "undo", "draw", "draw.visible",
        ],
    });
    app.says("session.create", greeting);
    app.shows();
    let state = json!({"held": [], "frontmost_app": "Mail", "frontmost_bundle": "com.apple.mail",
                       "pointer": {"x": 10, "y": 10}, "drive_consent": true});
    app.does("THEY TURN LIVE ON", "client.state", state, 0).await;
    app.does("AND ARE HEARD", "live.start", json!({}), 500).await;

    // One thing said, and the end of it.
    app.talks(900, 4000).await;
    // A pause in the middle.
    app.talks(700, 900).await;
    app.talks(500, 4000).await;
    // Three things, and something else while it is at the first.
    app.talks(900, 1500).await;
    app.talks(700, 4000).await;
    app.talks(600, 1500).await;
    // It is asked for them, and they say yes.
    app.talks(500, 2000).await;
    app.talks(400, 3000).await;
    // They stop it, and it goes on.
    app.talks(900, 1100).await;
    app.talks(400, 2000).await;
    app.talks(400, 3000).await;
    app.talks(500, 2500).await;
    // Their hand is on the mouse, and they only wanted to look.
    app.talks(700, 1100).await;
    let hand = json!({"scope": "user-input", "cmd_ids": [], "released": []});
    app.does("THEY TAKE THE MOUSE", "computer.input.nack", hand, 1000).await;
    app.does("THEY LET GO", "input.go_on", json!({}), 3000).await;
    app.does(
        "THEY TYPE",
        "input.text.append",
        json!({"text": "make a folder for my papers"}),
        4000,
    )
    .await;
    app.does("THEY TURN IT OFF", "live.stop", json!({}), 1000).await;
    drop((_app, _serving));
    record.take()
}

/// It asks Claude the same, and tells the app the same, in the same order.
#[tokio::test(flavor = "local", start_paused = true)]
async fn with_the_switch_off_a_whole_session_is_word_for_word_as_before() {
    let now = a_whole_session().await.join("\n----\n");
    let was: Vec<&str> = AS_EVER.lines().collect();
    let is: Vec<&str> = now.lines().collect();
    let other = (0..was.len().max(is.len())).find(|&at| was.get(at) != is.get(at));
    if let Some(at) = other {
        println!("BEGINS\n{now}\nENDS");
        panic!("line {}: {:?} was {:?}", at + 1, is.get(at), was.get(at));
    }
}

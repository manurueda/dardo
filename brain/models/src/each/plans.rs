//! The plans: a program of theirs that the user signed in to. A shell script stands in
//! for it. It writes what the file has, and keeps what it is told.

use dardo_kernel::{Config, Conversation, StreamTiming};
use dardo_language::ENGLISH;
use dardo_providers::{Speaks, Where};
use futures_util::TryStreamExt;
use serde_json::{Value, json};

use super::{QUESTIONS, Refusal, SYSTEM, Try, base64, picture, texts};
use crate::make::talk_with;
use crate::testing::Stub;

impl Try<'_> {
    pub async fn plan(&mut self) {
        let one = self.one;
        let stub = self.program(&writes(&one.answers));
        let mut talk = self.talk_to(&stub);
        let space = self.talks(&mut *talk).await;
        self.points(space);
        let (started, asked) = (command_line(&stub), told(&stub));
        let is_so = started.starts_with(&one.asks.path);
        self.notes.holds(is_so, format!("it is started with {started:?}"));
        // It keeps the conversation itself, so it is told only what is new.
        let starts = stub.seen("pids").len();
        self.notes.same("how often it starts", &starts, &1);
        let [first, next] = &asked[..] else {
            let otherwise = format!("it was asked {} times", asked.len());
            return self.notes.holds(false, otherwise);
        };
        self.is_asked(first);
        let knows = started.contains(SYSTEM) || has_text(first, SYSTEM);
        self.notes.holds(knows, "it is not told what Dardo is");
        for what in [QUESTIONS[1], &base64(QUESTIONS[1])] {
            let otherwise = format!("the second question lacks {what:?}");
            self.notes.holds(has_text(next, what), otherwise);
        }
        for (pointer, has) in &one.goes_on {
            let sent = next.pointer(pointer).unwrap_or(&Value::Null);
            self.notes.within(pointer, sent, has);
        }
        self.notes.never(next, &one.asks.never);
        self.notes.tried.push(format!("2 questions to {}", one.model));
        for (i, refusal) in one.refuses.iter().enumerate() {
            self.plan_refuses(refusal, &refusal.name(i)).await;
        }
    }

    async fn plan_refuses(&mut self, refusal: &Refusal, name: &str) {
        let stub = match &refusal.body {
            Value::Array(lines) => self.program(&writes(lines)),
            Value::String(said) => {
                let ends = format!("{} >&2; exit {}", line(said), refusal.status);
                self.program(&ends)
            }
            _ => self.program(""),
        };
        if refusal.body.is_null() {
            stub.set("account=null");
        }
        let mut talk = self.talk_to(&stub);
        let (timing, shown) = (StreamTiming::start(), [picture(QUESTIONS[0])]);
        let reply: Result<String, _> = match talk.ready().await {
            Ok(_) => talk.ask(QUESTIONS[0], &shown, &timing).try_collect().await,
            Err(e) => Err(e),
        };
        match reply {
            Ok(text) => {
                let otherwise = format!("{name} counts as an answer: {text:?}");
                self.notes.holds(false, otherwise);
            }
            Err(e) => self.is_told(refusal, name, e.trouble(), &e.told(ENGLISH)),
        }
    }

    /// `turn`: what it does when it is asked, in shell.
    fn program(&self, turn: &str) -> Stub {
        if self.provider.speaks == Speaks::Codex {
            Stub::codex(turn)
        } else {
            Stub::claude(turn)
        }
    }

    fn talk_to(&self, stub: &Stub) -> Box<dyn Conversation> {
        let env = stub.env();
        let config = Config {
            data_dir: env.home().join("data"),
            choose_in: Where::Settings("dardo"),
            env,
            ..Config::default()
        };
        let system = Box::new(|_| SYSTEM.to_owned());
        let talk = talk_with(self.provider, &self.one.model, &config, self.http, system);
        talk.unwrap()
    }
}

/// What it was started with last.
fn command_line(stub: &Stub) -> String {
    // Codex is first asked what it has.
    let last = stub.seen("runs").pop();
    last.unwrap_or_else(|| stub.seen("args").join(" "))
}

/// What it was told with each question. Codex hears apart what holds for all of them.
fn told(stub: &Stub) -> Vec<Value> {
    let (mut thread, mut told) = (Value::Null, vec![]);
    for message in stub.messages() {
        match message["method"].as_str() {
            Some("thread/start") => thread = message["params"].clone(),
            Some("turn/start") => told.push(json!({"thread": thread, "turn": message["params"]})),
            _ if message["type"] == "user" => told.push(message),
            _ => {}
        }
    }
    told
}

fn has_text(sent: &Value, what: &str) -> bool {
    texts(sent).iter().any(|text| text.contains(what))
}

fn writes(lines: &[Value]) -> String {
    let as_text = |event: &Value| event.as_str().map_or_else(|| event.to_string(), str::to_owned);
    let written: Vec<_> = lines.iter().map(|event| line(&as_text(event))).collect();
    written.join("\n")
}

/// The command that writes it. The first thread of Codex stands for the one that is asked.
fn line(text: &str) -> String {
    let text = text.replace('\'', r"'\''");
    format!(r"printf '%s\n' '{}'", text.replace("thr_1", "'$thread'"))
}

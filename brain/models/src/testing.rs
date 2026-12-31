//! What the tests of the adapters share.

#[cfg(unix)]
use std::path::{Path, PathBuf};
use std::rc::Rc;

use dardo_http::Http;
use dardo_http::testing::{Answer, StubServer};
use dardo_kernel::config::Env;
use dardo_kernel::lookup::{Back, Rules, Use};
use dardo_kernel::model::Cause;
use dardo_kernel::{Config, Frame, Message, Model, ModelError, Role, StreamTiming, Turn, split_spec};
use dardo_language::ENGLISH;
use dardo_providers::{Trouble, find};
use futures_util::TryStreamExt;
use serde_json::Value;

use crate::endpoint::Ending;
#[cfg(unix)]
use crate::program::{Program, Programs};
use crate::thoughts::answered;

pub fn env(vars: &[(&str, &str)]) -> Env {
    vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

pub fn settings(spec: &str, address: String, vars: &[(&str, &str)]) -> Config {
    let provider = find(&split_spec(spec).0).expect(spec);
    Config {
        env: env(vars),
        base_urls: [(provider.place().to_owned(), address)].into(),
        ..Config::default()
    }
}

/// The model that `spec` names, at `address` instead of where it is, with these
/// variables set. It has answered before, so its reply is handed on as it comes.
pub fn made(spec: &str, address: String, vars: &[(&str, &str)]) -> Rc<dyn Model> {
    answered(&address, split_spec(spec).1);
    made_anew(spec, address, vars)
}

/// The same, and nobody knows yet how it answers.
pub fn made_anew(spec: &str, address: String, vars: &[(&str, &str)]) -> Rc<dyn Model> {
    crate::make(spec, &settings(spec, address, vars), &Http::new()).unwrap()
}

/// What a reply with this event is for whoever talks with the model, and after how many
/// requests: they ask again where that may help.
pub async fn comes_of(spec: &str, key: (&str, &str), event: Value) -> (Ending, usize) {
    let (server, timing) = (StubServer::start([events(&[event])]), StreamTiming::start());
    answered(&server.url("/v1"), split_spec(spec).1);
    let config = settings(spec, server.url("/v1"), &[key]);
    let talk = crate::conversation(spec, &config, &Http::new(), Box::new(|_| "SYS".into()));
    let mut talk = talk.expect(spec);
    talk.ready().await.unwrap();
    let answer: Result<String, _> = talk.ask("go", &[], &timing).try_collect().await;
    let ending = match answer.map_err(|e| (e.cause, e.told(ENGLISH), e.trouble().cloned())) {
        Ok(_) if timing.truncated.get() => Ending::TooLong,
        Ok(_) => Ending::Whole,
        Err((Cause::Refused, told, None)) if told == ENGLISH.gave_up.no_answer => Ending::Refused,
        Err((Cause::Network, _, Some(Trouble::BrokeOff { .. }))) => Ending::BrokeOff,
        Err(e) => panic!("{e:?}"),
    };
    (ending, server.requests().len())
}

/// A screenshot whose bytes are not a picture: no adapter looks inside.
pub fn frame(width: u32, height: u32) -> Rc<Frame> {
    Rc::new(Frame::new(b"\xff\xd8jpeg".to_vec(), width, height, 0.0))
}

/// The pieces of the reply to one user message.
pub async fn reply_to(
    model: &dyn Model,
    text: &str,
    images: &[Rc<Frame>],
    timing: &StreamTiming,
) -> Result<Vec<String>, ModelError> {
    let asks = Message::new(Role::User, text).showing(images);
    let messages = [Message::new(Role::System, "SYS"), asks];
    model
        .stream(Turn {
            messages: &messages,
            max_tokens: 800,
            timing,
        })
        .try_collect()
        .await
}

pub async fn text_of(model: &dyn Model, images: &[Rc<Frame>]) -> String {
    let pieces = reply_to(model, "go", images, &StreamTiming::start()).await;
    pieces.expect("a reply").concat()
}

/// The tokens it read, those of them that it had kept, and those it wrote.
pub fn counted(timing: &StreamTiming) -> (Option<u64>, Option<u64>, Option<u64>) {
    let StreamTiming {
        input_tokens,
        cached_tokens,
        output_tokens,
        ..
    } = timing;
    (input_tokens.get(), cached_tokens.get(), output_tokens.get())
}

/// A reply of a service: its events, and the end.
pub fn events(events: &[Value]) -> Answer {
    Answer::ok(written(events) + "data: [DONE]\n\n")
}

/// The same without the end, as of one that broke off and closed its body well.
pub fn unended(events: &[Value]) -> Answer {
    Answer::ok(written(events)).header("content-type", "text/event-stream")
}

fn written(events: &[Value]) -> String {
    events.iter().map(|event| format!("data: {event}\n\n")).collect()
}

/// The same of Ollama: a line for each event, and nothing else.
pub fn lines(events: &[Value]) -> Answer {
    let lines: String = events.iter().map(|event| format!("{event}\n")).collect();
    Answer::ok(lines).header("content-type", "application/x-ndjson")
}

/// The bodies a server was sent.
pub fn sent(server: &StubServer) -> Vec<Value> {
    server.requests().iter().map(|r| r.json()).collect()
}

/// Rules that let every search pass, and a page once a search has found it.
#[derive(Default)]
pub struct OnlyFound {
    pub heard: Vec<Heard>,
}

/// What rules are asked and told.
#[derive(Debug, PartialEq)]
pub enum Heard {
    Wants(Use),
    Came(Back),
}

/// What the model hears of any other page.
pub const NOT_FOUND: &str = "No search has found this page. Search for it first.";

impl Rules for OnlyFound {
    fn may(&mut self, wants: &Use) -> Result<(), String> {
        self.heard.push(Heard::Wants(wants.clone()));
        let mut lists = self.heard.iter().filter_map(|heard| match heard {
            Heard::Came(back) => Some(&back.found),
            Heard::Wants(_) => None,
        });
        match wants {
            Use::Page(page) if !lists.any(|found| found.contains(page)) => Err(NOT_FOUND.into()),
            _ => Ok(()),
        }
    }

    fn came(&mut self, back: &Back) {
        self.heard.push(Heard::Came(back.clone()));
    }
}

/// An executable shell script called `name` in `folder`. Another process writes
/// it: a file that this one writes is open for a moment in every program that a
/// test beside this one starts just then, and Linux runs no file that somebody
/// has open for writing.
#[cfg(unix)]
pub fn script(folder: &Path, name: &str, body: &str) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap();
    let path = folder.join(name);
    let written = std::process::Command::new("/bin/sh")
        .args(["-c", r#"printf %s "$1" > "$0" && chmod 755 "$0""#])
        .arg(&path)
        .arg(format!("#!/bin/sh\n{body}\n"))
        .status();
    assert!(written.unwrap().success());
    path
}

/// Waits for something a program or a server does. That takes real time,
/// whatever the clock of the test says.
pub async fn until(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..5000 {
        if done() {
            return;
        }
        let pause = || std::thread::sleep(std::time::Duration::from_millis(2));
        tokio::task::spawn_blocking(pause).await.unwrap();
    }
    panic!("this never happened: {what}");
}

/// For a test whose clock is paused: no time passes as long as this lives,
/// however busy the machine is. Afterwards a time limit passes as soon as
/// nothing else happens.
#[must_use]
pub fn stand_still() -> std::sync::mpsc::Sender<()> {
    let (held, released) = std::sync::mpsc::channel();
    // Tokio does not move a paused clock while a blocking task runs.
    tokio::task::spawn_blocking(move || released.recv());
    held
}

/// Stands in for a program the user installed: a shell script that writes
/// down what it is given.
#[cfg(unix)]
pub struct Stub(tempfile::TempDir);

#[cfg(unix)]
impl Stub {
    fn new(name: &str, body: &str) -> Stub {
        let dir = tempfile::tempdir().unwrap();
        let start = format!(
            "seen='{}'\nenv > \"$seen/env\"\npwd > \"$seen/folder\"\n",
            dir.path().display()
        );
        script(&dir.path().join("bin"), name, &(start + body));
        Stub(dir)
    }

    /// `turn` is run for every message, in shell. It can use `$n` (the
    /// message's number) and these: `start`, `say TEXT` (as JSON writes it),
    /// `event JSON`, `stop`, `result`, `fail FIELDS` (a result that is an
    /// error), and `interrupted`, which goes on until it is interrupted and
    /// ends as the CLI does then. An interrupt between two turns gets `heard`.
    /// `wait_for NAME` waits until the test tells it NAME.
    ///
    /// One that looks something up has other words. `looks` is its start.
    /// `asks ID TOOL INPUT` is a use from the model (`uses`), the question
    /// whether it may (`wants`), and waiting for the answer (`hear`). Then
    /// comes `back ID CONTENT RESULT`, or `nothing ID TEXT` if it failed or
    /// was refused, and in the end `over TEXT`. INPUT, CONTENT and RESULT are
    /// JSON.
    pub fn claude(turn: &str) -> Stub {
        Stub::new("claude", &include_str!("testing/claude.sh").replace("TURN", turn))
    }

    /// `turn` is run for every turn, in shell. It can use `$thread` and
    /// these: `lines ID CALL LINES` (a call of the tool, and its answer),
    /// `ask ID METHOD PARAMS`, `note METHOD PARAMS`, `chat TEXT`, `finish`,
    /// `interrupted`, which goes on until it is interrupted, and `wait_for NAME`.
    pub fn codex(turn: &str) -> Stub {
        Stub::new("codex", &include_str!("testing/codex.sh").replace("TURN", turn))
    }

    /// Other values for the variables at the top of `codex.sh`, from the
    /// next start on.
    pub fn set(&self, variables: &str) {
        std::fs::write(self.0.path().join("settings"), variables).unwrap();
    }

    /// The same Codex, as the ChatGPT app has it inside.
    pub fn in_the_app(&self) -> Program {
        let apps = self.0.path().join("apps");
        let inside = match cfg!(target_os = "macos") {
            true => apps.join("ChatGPT.app/Contents/Resources/codex-cli/bin"),
            false => apps.join("chatgpt/resources"),
        };
        std::fs::create_dir_all(&inside).unwrap();
        let codex = self.0.path().join("bin").join("codex");
        std::os::unix::fs::symlink(codex, inside.join("codex")).unwrap();
        let programs = Programs::only(&self.env(), vec![]).with_apps(vec![apps]);
        programs.find("codex", None).unwrap()
    }

    /// The brain's environment, with this program chosen and a key in it.
    pub fn env(&self) -> Env {
        let bin = |name| self.0.path().join("bin").join(name).to_str().unwrap().to_owned();
        env(&[
            ("HOME", self.0.path().to_str().unwrap()),
            ("PATH", ""),
            ("DARDO_CLAUDE_BIN", &bin("claude")),
            ("DARDO_CODEX_BIN", &bin("codex")),
            ("ANTHROPIC_API_KEY", "sk-ant-test-not-real"),
        ])
    }

    /// The line that Claude Code writes when it is asked how much of the plan is used.
    pub fn answers_for_the_plan(&self, line: &Value) {
        std::fs::write(self.0.path().join("plan"), format!("{line}\n")).unwrap();
    }

    /// Somebody signs in to Claude Code in a terminal. A process that starts after that has them as `$who`.
    pub fn signs_in(&self, name: &str) {
        std::fs::write(self.0.path().join("signed_in"), format!("{name}\n")).unwrap();
    }

    /// Lets a program go on that said `wait_for NAME`.
    pub fn tell(&self, name: &str) {
        std::fs::write(self.0.path().join(name), "").unwrap();
    }

    /// The lines of what it wrote down.
    pub fn seen(&self, what: &str) -> Vec<String> {
        let text = std::fs::read_to_string(self.0.path().join(what)).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    /// The messages it was sent.
    pub fn messages(&self) -> Vec<Value> {
        self.seen("messages")
            .iter()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// Waits until it wrote down `n` lines of `what`.
    pub async fn wait_seen(&self, what: &str, n: usize) -> Vec<String> {
        until(&format!("{n} lines of {what}"), || self.seen(what).len() >= n).await;
        self.seen(what)
    }

    /// Waits until the process of start `i` is gone. The runtime has to run
    /// meanwhile: it collects the processes that were dropped.
    pub async fn wait_gone(&self, i: usize) {
        // It writes it down as it starts, which takes a moment.
        let pid = self.wait_seen("pids", i + 1).await[i]
            .parse()
            .ok()
            .and_then(rustix::process::Pid::from_raw)
            .unwrap();
        until(&format!("process {i} is gone"), || {
            rustix::process::test_kill_process(pid).is_err()
        })
        .await;
    }
}

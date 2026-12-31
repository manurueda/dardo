//! Dardo with the real Claude Code, as npm brings the newest: the model and the effort that the user chose have to
//! arrive where the model runs, and a model that is refused has to give way. Nobody signs in to anything: a service on
//! this computer stands for Anthropic's, and the key is invented.
//!
//! `cargo test -p dardo-models --test claude -- --ignored --test-threads=1`. It needs npm and Node.js.
#![cfg(unix)]

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use dardo_http::Http;
use dardo_kernel::{Config, Conversation, ModelError, StreamTiming};
use dardo_models::conversation;
use dardo_providers::{Kept, Trouble, find};
use futures_util::StreamExt;
use serde_json::{Value, json};
use tempfile::TempDir;

const SONNET: &str = "claude-sonnet-5-6";
const OPUS: &str = "claude-opus-5-6";
const HAIKU: &str = "claude-haiku-5-5";
/// So long somebody needs at least from the menu to their next words.
const A_MOMENT: Duration = Duration::from_secs(3);

static CLAUDE: LazyLock<PathBuf> = LazyLock::new(|| {
    let folder = env::temp_dir().join("dardo-tries-claude");
    fs::create_dir_all(&folder).unwrap();
    let mut npm = Command::new("npm");
    npm.args(["install", "--no-audit", "--no-fund", "--loglevel=error", "--prefix"]);
    npm.arg(&folder).arg("@anthropic-ai/claude-code@latest");
    assert!(npm.status().expect("npm is there").success());
    let claude = folder.join("node_modules/.bin/claude");
    let version = Command::new(&claude).arg("--version").output().unwrap();
    println!("Claude Code {}", String::from_utf8_lossy(&version.stdout).trim());
    claude
});

/// What a service says to a question: the status, and the text.
type Answer = (u16, String);

/// Stands for the service behind Claude Code, and keeps what it was asked.
struct Service {
    port: u16,
    asked: Arc<Mutex<Vec<Value>>>,
}

impl Service {
    fn start(answer: impl Fn(&Value) -> Answer + Send + Sync + 'static) -> Service {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let service = Service {
            port: listener.local_addr().unwrap().port(),
            asked: Arc::default(),
        };
        let (asked, answer) = (service.asked.clone(), Arc::new(answer));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (asked, answer) = (asked.clone(), answer.clone());
                thread::spawn(move || serve(stream, &asked, &*answer));
            }
        });
        service
    }

    /// The last question with these words in it.
    fn asked(&self, words: &str) -> Value {
        let all = self.asked.lock().unwrap();
        let has = |question: &&Value| question["messages"].to_string().contains(words);
        all.iter().rev().find(has).cloned().expect(words)
    }
}

fn serve(mut stream: TcpStream, asked: &Mutex<Vec<Value>>, answer: &dyn Fn(&Value) -> Answer) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let line = line.trim().to_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let is_question = first.starts_with("POST /v1/messages") && !first.contains("count_tokens");
    let (status, said) = if is_question {
        let question = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let answer = answer(&question);
        asked.lock().unwrap().push(question);
        answer
    } else {
        (404, "{}".into())
    };
    let kind = if said.starts_with("event:") {
        "text/event-stream"
    } else {
        "application/json"
    };
    let head = format!(
        "HTTP/1.1 {status} X\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        said.len()
    );
    stream.write_all((head + &said).as_bytes())
}

fn says(text: &str) -> Answer {
    let message = json!({"id": "msg_1", "type": "message", "role": "assistant", "model": SONNET, "content": [],
        "stop_reason": null, "stop_sequence": null, "usage": {"input_tokens": 1, "output_tokens": 1}});
    let events = [
        json!({"type": "message_start", "message": message}),
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": text}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": "end_turn", "stop_sequence": null},
            "usage": {"output_tokens": 1}}),
        json!({"type": "message_stop"}),
    ];
    let named = |event: &Value| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().unwrap());
    (200, events.iter().map(named).collect())
}

/// How Anthropic says that there is no such model for them.
fn has_no(model: &str) -> Answer {
    let error = json!({"type": "not_found_error", "message": format!("model: {model}")});
    (404, json!({"type": "error", "error": error}).to_string())
}

/// Somebody new on this computer, whose Claude Code asks this service. `None`: it asks Anthropic, and nobody has
/// signed in to it.
fn config(home: &TempDir, service: Option<&Service>) -> Config {
    let place = |path: &Path| path.to_str().unwrap().to_owned();
    let (path, claude) = (env::var("PATH").unwrap(), place(&CLAUDE));
    let asks = service.map(|service| {
        let address = format!("http://127.0.0.1:{}", service.port);
        format!("export ANTHROPIC_BASE_URL='{address}' ANTHROPIC_API_KEY='sk-ant-invented'\n")
    });
    let script = format!(
        "#!/bin/sh\nexport PATH='{path}' DISABLE_AUTOUPDATER=1\n{}exec '{claude}' \"$@\"\n",
        asks.unwrap_or_default()
    );
    let bin = home.path().join("claude");
    fs::write(&bin, script).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let vars = [("HOME", home.path()), ("DARDO_CLAUDE_BIN", &bin)];
    Config {
        env: vars
            .map(|(name, path)| (name.to_owned(), place(path)))
            .into_iter()
            .collect(),
        data_dir: home.path().join("data"),
        ..Config::default()
    }
}

/// As the app does it at a press in the menus.
fn choose(config: &mut Config, model: &str, effort: &str) {
    let kept = Kept {
        model: Some(model.into()),
        effort: effort.into(),
    };
    config.choose(find("claude-code").unwrap(), &kept);
    config.tell();
}

fn talk(config: &Config) -> Box<dyn Conversation> {
    let spec = config.now().provider;
    conversation(&spec, config, &Http::new(), Box::new(|_| "SYS".into())).unwrap()
}

/// The answer, and how long its first word took.
async fn ask(talk: &mut dyn Conversation, words: &str) -> Result<(String, Duration), ModelError> {
    let (began, timing) = (Instant::now(), StreamTiming::start());
    talk.ready().await?;
    let mut answer = talk.ask(words, &[], &timing);
    let (mut all, mut first) = (String::new(), None);
    while let Some(piece) = answer.next().await {
        all += &piece?;
        first.get_or_insert_with(|| began.elapsed());
    }
    Ok((all, first.unwrap_or_else(|| began.elapsed())))
}

#[tokio::test]
#[ignore = "it fetches Claude Code from npm"]
async fn what_they_chose_arrives_where_the_model_runs() {
    let service = Service::start(|_| says("press cmd+t"));
    for (model, effort) in [
        (SONNET, "low"),
        (SONNET, "high"),
        (OPUS, "max"),
        (OPUS, "medium"),
        (HAIKU, "xhigh"),
    ] {
        let home = tempfile::tempdir().unwrap();
        let mut config = config(&home, Some(&service));
        choose(&mut config, model, effort);
        let words = format!("open the notes of {model} at {effort}");
        let (said, _) = ask(&mut *talk(&config), &words).await.unwrap();
        assert_eq!(said, "press cmd+t", "{model}");
        let asked = service.asked(&words);
        println!("{model} {effort}: {} {}", asked["output_config"], asked["thinking"]);
        assert_eq!(asked["model"], model, "{effort}");
        assert_eq!(asked["output_config"]["effort"], effort, "{model}");
    }
}

/// While they have chosen nothing it is the one that was measured, as little as it was asked to think then.
#[tokio::test]
#[ignore = "it fetches Claude Code from npm"]
async fn whoever_has_chosen_nothing_gets_sonnet_at_low() {
    let service = Service::start(|_| says("press cmd+t"));
    let home = tempfile::tempdir().unwrap();
    let config = config(&home, Some(&service));
    ask(&mut *talk(&config), "open the notes").await.unwrap();
    let asked = service.asked("open the notes");
    assert_eq!(asked["model"], SONNET);
    assert_eq!(asked["output_config"]["effort"], "low");
}

/// In the words of the program itself, whatever those are this week.
#[tokio::test]
#[ignore = "it fetches Claude Code from npm"]
async fn a_model_that_they_do_not_have_gives_way_and_the_order_is_carried_out() {
    let service = Service::start(|question| match question["model"].as_str() {
        Some(model) if model.contains("opus") => has_no(model),
        _ => says("press cmd+t"),
    });
    let home = tempfile::tempdir().unwrap();
    let mut config = config(&home, Some(&service));
    choose(&mut config, OPUS, "high");
    let mut talk = talk(&config);
    let (said, took) = ask(&mut *talk, "open the notes").await.unwrap();
    println!("refused, and answered by the other one after {took:?}");
    let sonnet = format!("claude-code:{SONNET}");
    assert_eq!((said.as_str(), talk.name()), ("press cmd+t", &*sonnet));
    assert_eq!(config.now().provider, sonnet);
    assert_eq!(service.asked("open the notes")["model"], SONNET);
}

/// The program knows each name and each effort: what it says is that nobody has signed in.
#[tokio::test]
#[ignore = "it fetches Claude Code from npm"]
async fn signed_out_it_takes_every_model_and_every_effort() {
    for model in [SONNET, OPUS, HAIKU] {
        for effort in ["low", "medium", "high", "xhigh", "max"] {
            let home = tempfile::tempdir().unwrap();
            let mut config = config(&home, None);
            choose(&mut config, model, effort);
            let answer = ask(&mut *talk(&config), "open the notes").await;
            let why = answer.expect_err("nobody has signed in");
            assert!(
                matches!(why.trouble(), Some(Trouble::NoSignIn(_))),
                "{model} {effort}: {why}"
            );
        }
    }
}

/// The new one starts at once, so that it stands ready when they speak, as the one before did.
#[tokio::test]
#[ignore = "it fetches Claude Code from npm"]
async fn the_first_order_after_a_change_is_as_quick_as_any() {
    let service = Service::start(|_| says("press cmd+t"));
    let home = tempfile::tempdir().unwrap();
    let mut config = config(&home, Some(&service));
    let mut talk = talk(&config);
    talk.ready().await.unwrap();
    tokio::time::sleep(A_MOMENT).await;
    let (_, before) = ask(&mut *talk, "the first of all").await.unwrap();
    let (_, warm) = ask(&mut *talk, "the second").await.unwrap();
    println!("ready for a moment: {before:?}, in the same conversation: {warm:?}");
    let mut worst = Duration::ZERO;
    for (nth, effort) in ["high", "low", "max", "medium", "xhigh"].into_iter().enumerate() {
        let another = talk.changed();
        let pressed = Instant::now();
        choose(&mut config, [OPUS, SONNET][nth % 2], effort);
        another.await;
        assert!(talk.renew());
        talk.ready().await.unwrap();
        let began = pressed.elapsed();
        assert!(began < Duration::from_millis(200), "{began:?}");
        // The last time they speak at once.
        let is_at_once = nth == 4;
        if !is_at_once {
            tokio::time::sleep(A_MOMENT).await;
        }
        let (_, after) = ask(&mut *talk, "the first after a change").await.unwrap();
        println!("{effort}: the new one began {began:?} after the press, at once: {is_at_once}, first word {after:?}");
        if !is_at_once {
            worst = worst.max(after);
        }
    }
    assert!(
        worst < before + Duration::from_millis(500),
        "{worst:?} after a change, {before:?} before it"
    );
}

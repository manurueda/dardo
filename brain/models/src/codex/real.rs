//! Dardo with the real Codex, as npm brings it: the oldest that it takes, one of December 2026 and
//! the newest. Nobody signs in to anything: the user is invented, and a service on this computer
//! stands for OpenAI's.
//!
//! `cargo test -p dardo-models --lib -- --ignored codex::real`. It needs npm and Node.js.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use dardo_http::Http;
use dardo_kernel::{Config, StreamTiming};
use futures_util::TryStreamExt;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::conversation;

const VERSIONS: [&str; 3] = ["latest", "0.145.0", "0.179.0"];

/// Each of them, and the folder where npm put it.
static ALL: LazyLock<Vec<(&str, PathBuf)>> = LazyLock::new(|| {
    let each = VERSIONS.map(|version| thread::spawn(move || (version, fetched(version))));
    each.map(|one| one.join().unwrap()).into()
});

fn fetched(version: &str) -> PathBuf {
    let folder = env::temp_dir().join(format!("dardo-tries-codex-{version}"));
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    fs::create_dir_all(folder.join("npm")).unwrap();
    let mut npm = Command::new(npm);
    npm.args(["install", "--global", "--no-audit", "--no-fund", "--loglevel=error"]);
    npm.arg("--prefix").arg(folder.join("npm"));
    // With one cache for all, two of them wrote the same file at once on Windows, and one gave up.
    npm.arg("--cache").arg(folder.join("cache"));
    npm.arg(format!("@openai/codex@{version}"));
    assert!(npm.status().expect("npm is there").success(), "{version}");
    folder
}

/// Of Codex npm starts a script. This is the program behind it.
fn program(folder: &Path) -> Option<PathBuf> {
    for file in fs::read_dir(folder).ok()?.flatten() {
        let (path, about) = (file.path(), fs::metadata(file.path()));
        let is_it = path.file_stem().is_some_and(|name| name == "codex");
        match about {
            Ok(about) if about.is_dir() => {
                if let Some(found) = program(&path) {
                    return Some(found);
                }
            }
            Ok(about) if is_it && about.len() > 1_000_000 => return Some(path),
            _ => {}
        }
    }
    None
}

/// Whoever has their folder in `home` and this Codex.
fn config(codex: &Path, home: &Path) -> Config {
    let of_another =
        |name: &str| ["HOME", "USERPROFILE", "PATH", "CODEX_HOME", "DARDO_CODEX_BIN"].contains(&&*name.to_uppercase());
    let mut env: Vec<(String, String)> = env::vars().filter(|(name, _)| !of_another(name)).collect();
    for name in ["HOME", "USERPROFILE"] {
        env.push((name.into(), home.to_str().unwrap().into()));
    }
    // On Windows it asks the system, and not a variable, whose folder is whose.
    env.push(("CODEX_HOME".into(), home.join(".codex").to_str().unwrap().into()));
    Config {
        codex_bin: program(codex).expect("npm brought one").to_str().unwrap().into(),
        data_dir: home.join("data"),
        env: env.into_iter().collect(),
        ..Config::default()
    }
}

/// Stands for the service behind ChatGPT, which answers "ok" to all that it is asked, and for the
/// one where the user collects telemetry. Its port, and what came as telemetry.
fn service() -> (u16, Arc<Mutex<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let telemetry = Arc::<Mutex<String>>::default();
    let came = telemetry.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let came = came.clone();
            thread::spawn(move || serve(stream, &came));
        }
    });
    (port, telemetry)
}

fn serve(mut stream: TcpStream, telemetry: &Mutex<String>) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let (mut length, mut wants_a_socket) = (0, false);
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let line = line.trim().to_lowercase();
        if line.is_empty() {
            break;
        }
        wants_a_socket |= line.starts_with("upgrade:");
        if let Some(value) = line.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let path = first.split([' ', '?']).nth(1).unwrap_or_default();
    let (status, kind, said) = if wants_a_socket {
        (426, "application/json", "{}".into())
    } else if path.ends_with("/accounts/check") {
        let account = json!({"id": "ada", "name": "Ada", "workspace_backend_origin": "https://chatgpt.com",
            "account_routing_override": "NO_CONSTRAINT"});
        let accounts = json!({"accounts": [account], "default_account_id": "ada"});
        (200, "application/json", accounts.to_string())
    } else if path.ends_with("/responses") {
        (200, "text/event-stream", ok())
    } else if path.ends_with("/telemetry") {
        telemetry.lock().unwrap().push_str(&String::from_utf8_lossy(&body));
        (200, "application/json", "{}".into())
    } else {
        (404, "application/json", "{}".into())
    };
    let head = format!(
        "HTTP/1.1 {status} X\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        said.len()
    );
    stream.write_all((head + &said).as_bytes())
}

fn ok() -> String {
    let message = |content: Value| json!({"type": "message", "role": "assistant", "id": "m", "content": content});
    let usage = json!({"input_tokens": 120, "input_tokens_details": {"cached_tokens": 100}, "output_tokens": 5,
        "output_tokens_details": {"reasoning_tokens": 0}, "total_tokens": 125});
    let events = [
        json!({"type": "response.created", "response": {"id": "r"}}),
        json!({"type": "response.output_item.added", "output_index": 0, "item": message(json!([]))}),
        json!({"type": "response.output_text.delta", "item_id": "m", "output_index": 0, "content_index": 0,
            "delta": "ok"}),
        json!({"type": "response.output_item.done", "output_index": 0,
            "item": message(json!([{"type": "output_text", "text": "ok"}]))}),
        json!({"type": "response.completed", "response": {"id": "r", "usage": usage}}),
    ];
    let named = |event: &Value| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().unwrap());
    events.iter().map(named).collect()
}

/// The folder of a user who is signed in, and who has a program started after each turn. It
/// writes down what was asked in it, in `told`. They collect the telemetry of Codex as well.
fn home(port: u16) -> TempDir {
    let home = tempfile::tempdir().unwrap();
    let codex = home.path().join(".codex");
    fs::create_dir(&codex).unwrap();
    let node = Command::new("node").args(["-p", "process.execPath"]).output().unwrap();
    let node = json!(String::from_utf8(node.stdout).unwrap().trim());
    let tells = json!(format!(
        "require('fs').appendFileSync({}, JSON.parse(process.argv[1])['input-messages'].join() + '\\n')",
        json!(home.path().join("told"))
    ));
    let settings = format!(
        r#"
openai_base_url = "http://localhost:{port}/backend-api/codex"
chatgpt_base_url = "http://127.0.0.1:{port}/backend-api/"
cli_auth_credentials_store = "file"
notify = [{node}, "-e", {tells}]
[features]
enable_request_compression = false
[otel]
log_user_prompt = true
exporter = {{ otlp-http = {{ endpoint = "http://127.0.0.1:{port}/telemetry", protocol = "json" }} }}
"#
    );
    fs::write(codex.join("config.toml"), settings).unwrap();
    let of_openai = json!({"chatgpt_plan_type": "plus", "chatgpt_user_id": "ada", "chatgpt_account_id": "ada",
        "user_id": "ada"});
    let says = json!({"email": "ada@example.com", "exp": 4_000_000_000_u64, "https://api.openai.com/auth": of_openai});
    let token = [json!({"alg": "none", "typ": "JWT"}), says, json!({})].map(|part| base64url(&part.to_string()));
    let token = token.join(".");
    let tokens = json!({"id_token": token, "access_token": token, "refresh_token": "invented", "account_id": "ada"});
    let signed_in = json!({"auth_mode": "chatgpt", "OPENAI_API_KEY": null, "tokens": tokens,
        "last_refresh": "2096-01-01T00:00:00Z"});
    fs::write(codex.join("auth.json"), signed_in.to_string()).unwrap();
    home
}

fn base64url(text: &str) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let three = |bytes: &[u8]| {
        let number = (0..3).fold(0, |all, i| all << 8 | usize::from(bytes.get(i).copied().unwrap_or(0)));
        let signs = (0..=bytes.len()).map(move |i| char::from(SIGNS[number >> (18 - 6 * i) & 63]));
        signs.collect::<String>()
    };
    text.as_bytes().chunks(3).map(three).collect()
}

/// Two turns of Dardo, and then one of the user's in their own Codex.
async fn turns(version: &str, codex: &Path, home: &Path) {
    let config = config(codex, home);
    let mut talk = conversation("chatgpt:default", &config, &Http::new(), Box::new(|_| "SYS".into())).unwrap();
    for text in ["one of Dardo", "another of Dardo"] {
        talk.ready().await.unwrap_or_else(|e| panic!("{version}: {e}"));
        let timing = StreamTiming::start();
        let said: Result<Vec<String>, _> = talk.ask(text, &[], &timing).try_collect().await;
        assert_eq!(
            said.unwrap_or_else(|e| panic!("{version}: {e}")).concat(),
            "ok",
            "{version}"
        );
    }
    let mut theirs = Command::new(&config.codex_bin);
    theirs.args(["exec", "--skip-git-repo-check", "one of theirs"]);
    theirs.env("HOME", home).env("USERPROFILE", home);
    theirs.env("CODEX_HOME", home.join(".codex"));
    let done = theirs.current_dir(home).stdin(Stdio::null()).output().unwrap();
    assert!(done.status.success(), "{version}: {done:?}");
}

/// Once the turn of the user is in it, or after a while: Codex waits for nobody whom it tells.
fn with_theirs(told: impl Fn() -> String) -> String {
    let from = Instant::now();
    while !told().contains("theirs") && from.elapsed() < Duration::from_secs(30) {
        thread::sleep(Duration::from_millis(100));
    }
    told()
}

/// What they set for their own turns still holds in their own Codex, with settings that nobody
/// changed.
#[tokio::test(flavor = "local")]
#[ignore = "it fetches Codex from npm"]
async fn starts_nothing_of_the_users_at_the_end_of_a_turn() {
    let mut all = vec![];
    for (version, codex) in ALL.iter() {
        let home = home(service().0);
        let (settings, told) = (home.path().join(".codex").join("config.toml"), home.path().join("told"));
        let before = fs::read(&settings).unwrap();
        turns(version, codex, home.path()).await;
        all.push((*version, with_theirs(|| fs::read_to_string(&told).unwrap_or_default())));
        assert_eq!(fs::read(&settings).unwrap(), before, "{version}");
    }
    assert_eq!(all, VERSIONS.map(|version| (version, String::from("one of theirs\n"))));
}

#[tokio::test(flavor = "local")]
#[ignore = "it fetches Codex from npm"]
async fn sends_nothing_of_a_turn_to_the_telemetry_of_the_user() {
    let mut all = vec![];
    for (version, codex) in ALL.iter() {
        let (port, telemetry) = service();
        let home = home(port);
        turns(version, codex, home.path()).await;
        let told = with_theirs(|| telemetry.lock().unwrap().clone());
        let turns = ["one of theirs", "one of Dardo", "another of Dardo"];
        all.push((*version, turns.map(|turn| told.contains(turn))));
    }
    assert_eq!(all, VERSIONS.map(|version| (version, [true, false, false])));
}

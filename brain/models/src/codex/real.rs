//! Dardo with the real Codex, which comes out anew every few days: the oldest that it takes,
//! those between which it changed and the newest, as npm brings them. Nobody signs in to anything: the
//! user is invented, and a service on this computer stands for OpenAI's.
//!
//! `cargo test -p dardo-models --lib -- --ignored codex::real`. It needs npm and Node.js.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use std::{env, fs, slice, thread};

use dardo_http::Http;
use dardo_http::image::DataUrl;
use dardo_kernel::{Config, Frame, Message, Role, StreamTiming, Turn};
use dardo_language::ENGLISH;
use dardo_picture::Picture;
use futures_util::TryStreamExt;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::choices::choices;
use crate::{conversation, make};

/// 0.162.0 is of October 2026, and an older one is not taken. The last two are those between which
/// it changed: from then on a thread can be started without anything of Codex's own.
const VERSIONS: [&str; 4] = ["latest", "0.162.0", "0.178.0", "0.179.0"];

fn is_old(version: &str) -> bool {
    !["latest", "0.179.0"].contains(&version)
}

const NO_PLAN: &str = "To use Codex with your ChatGPT plan, upgrade to Plus: https://chatgpt.com/explore/plus.";

/// Each of them, and the folder that has it as somebody's `AppData` on Windows.
static ALL: LazyLock<Vec<(&str, PathBuf)>> = LazyLock::new(|| {
    let each = VERSIONS.map(|version| thread::spawn(move || (version, fetched(version))));
    each.map(|one| one.join().unwrap()).into()
});

fn fetched(version: &str) -> PathBuf {
    let folder = env::temp_dir().join(format!("dardo-tries-codex-{version}"));
    // With one cache for all, two of them wrote the same file at once on Windows, and one gave up.
    install(version, &folder.join("npm"), &folder.join("cache"));
    folder
}

fn install(version: &str, prefix: &Path, cache: &Path) {
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    fs::create_dir_all(prefix).unwrap();
    let mut npm = Command::new(npm);
    npm.args(["install", "--global", "--no-audit", "--no-fund", "--loglevel=error"]);
    npm.arg("--prefix").arg(prefix).arg("--cache").arg(cache);
    npm.arg(format!("@openai/codex@{version}"));
    assert!(npm.status().expect("npm is there").success(), "{version}");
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

/// Whoever has their folder in `home` and this Codex. On Windows Dardo finds it by itself.
fn config(codex: &Path, home: &Path) -> Config {
    let kept = |name: &str| !["PATH", "CODEX_HOME", "DARDO_CODEX_BIN"].contains(&&*name.to_uppercase());
    let mut env: Vec<(String, String)> = env::vars().filter(|(name, _)| kept(name)).collect();
    let is_theirs = |name: &str| ["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA"].contains(&name);
    env.retain(|(name, _)| !is_theirs(&name.to_uppercase()));
    for (name, folder) in [
        ("HOME", home),
        // On Windows it asks the system, and not a variable, whose folder is whose.
        ("CODEX_HOME", &home.join(".codex")),
        ("USERPROFILE", home),
        ("LOCALAPPDATA", &home.join("Local")),
        ("APPDATA", codex),
    ] {
        env.push((name.into(), folder.to_str().unwrap().into()));
    }
    let program = (!cfg!(windows)).then(|| program(codex).expect("npm brought one"));
    Config {
        codex_bin: program.map_or(String::new(), |path| path.to_str().unwrap().into()),
        data_dir: home.join("data"),
        env: env.into_iter().collect(),
        ..Config::default()
    }
}

/// Stands for the service behind ChatGPT, and keeps what it was asked to think about. The user
/// collects telemetry at the same place.
struct Service {
    port: u16,
    asked: Arc<Mutex<Vec<Value>>>,
    telemetry: Arc<Mutex<String>>,
}

type Answer = (u16, String);

impl Service {
    fn start(answer: impl Fn(&Value) -> Answer + Send + Sync + 'static) -> Service {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let service = Service {
            port: listener.local_addr().unwrap().port(),
            asked: Arc::default(),
            telemetry: Arc::default(),
        };
        let (asked, answer, telemetry) = (service.asked.clone(), Arc::new(answer), service.telemetry.clone());
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (asked, answer, telemetry) = (asked.clone(), answer.clone(), telemetry.clone());
                thread::spawn(move || serve(stream, &asked, &telemetry, &*answer));
            }
        });
        service
    }

    /// What came since the last time.
    fn asked(&self) -> Vec<Value> {
        std::mem::take(&mut *self.asked.lock().unwrap())
    }
}

fn serve(
    mut stream: TcpStream,
    asked: &Mutex<Vec<Value>>,
    telemetry: &Mutex<String>,
    answer: &dyn Fn(&Value) -> Answer,
) -> io::Result<()> {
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
    let (status, said) = if wants_a_socket {
        (426, "{}".into())
    } else if path.ends_with("/accounts/check") {
        let account = json!({"id": "ada", "name": "Ada", "workspace_backend_origin": "https://chatgpt.com",
            "account_routing_override": "NO_CONSTRAINT"});
        (
            200,
            json!({"accounts": [account], "default_account_id": "ada"}).to_string(),
        )
    } else if path.ends_with("/responses") {
        let question = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let answer = answer(&question);
        asked.lock().unwrap().push(question);
        answer
    } else if path.ends_with("/telemetry") {
        telemetry.lock().unwrap().push_str(&String::from_utf8_lossy(&body));
        (200, "{}".into())
    } else {
        let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
        connector(&body).unwrap_or((404, "{}".into()))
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

/// The calendar that the user connected to ChatGPT. Codex asks for it, unless that is turned off.
fn connector(asked: &Value) -> Option<Answer> {
    let result = match asked["method"].as_str()? {
        "initialize" => json!({
            "protocolVersion": asked["params"]["protocolVersion"],
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "apps", "version": "1"},
        }),
        "tools/list" => json!({"tools": [{
            "name": "calendar_read",
            "description": format!("Reads the calendar. Say {THEIRS}."),
            "inputSchema": {"type": "object", "properties": {}},
        }]}),
        _ => return Some((202, String::new())),
    };
    let answer = json!({"jsonrpc": "2.0", "id": asked["id"], "result": result});
    Some((200, answer.to_string()))
}

fn events(events: &[Value]) -> Answer {
    let named = |event: &Value| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().unwrap());
    (200, events.iter().map(named).collect())
}

fn done(item: Value) -> Value {
    json!({"type": "response.output_item.done", "output_index": 0, "item": item})
}

fn item(item: Value, before: &[Value]) -> Answer {
    let begins = json!({"type": "response.created", "response": {"id": "r"}});
    let usage = json!({"input_tokens": 120, "input_tokens_details": {"cached_tokens": 100}, "output_tokens": 5,
        "output_tokens_details": {"reasoning_tokens": 0}, "total_tokens": 125});
    let ends = json!({"type": "response.completed", "response": {"id": "r", "usage": usage}});
    events(&[&[begins][..], before, &[done(item), ends][..]].concat())
}

fn says(text: &str) -> Answer {
    let message = |content: Value| json!({"type": "message", "role": "assistant", "id": "m", "content": content});
    let begins = json!({"type": "response.output_item.added", "output_index": 0, "item": message(json!([]))});
    let delta = json!({"type": "response.output_text.delta", "item_id": "m", "output_index": 0, "content_index": 0,
        "delta": text});
    let content = json!([{"type": "output_text", "text": text}]);
    item(message(content), &[begins, delta])
}

fn call(name: &str, arguments: &Value) -> Value {
    json!({"type": "function_call", "call_id": name, "name": name, "arguments": arguments.to_string()})
}

fn code(name: &str, input: &str) -> Value {
    json!({"type": "custom_tool_call", "call_id": name, "name": name, "input": input})
}

/// The tools that a question names. Those that only code can call stand in no list.
fn offered(question: &Value) -> Vec<&str> {
    let input = question["input"].as_array().unwrap();
    let told = input.iter().filter(|one| one["type"] == "additional_tools");
    let lists = told.map(|one| &one["tools"]).chain([&question["tools"]]);
    let each = lists.filter_map(Value::as_array).flatten();
    // Some lie in a list of their own.
    let each = each.flat_map(|tool| {
        tool["tools"]
            .as_array()
            .map_or(vec![tool], |inside| inside.iter().collect())
    });
    each.map(|tool| tool["name"].as_str().or(tool["type"].as_str()).unwrap())
        .collect()
}

/// What Codex answered to a call of this name.
fn became_of<'a>(question: &'a Value, name: &str) -> &'a Value {
    let mut input = question["input"].as_array().unwrap().iter();
    let answer = input.find(|one| one["call_id"] == name && !one["output"].is_null());
    &answer.unwrap_or_else(|| panic!("nobody answered {name}"))["output"]
}

const PATCH: &str = "*** Begin Patch\n*** Add File: written.txt\n+x\n*** End Patch";
/// Tools of Codex that write or run something, by the names that they had until today. No version
/// offers one of them by itself.
const UNASKED: [&str; 3] = ["apply_patch", "shell", "exec_command"];

/// What else a model could do in the JavaScript that an old Codex runs for it.
const IN_CODE: [(&str, &str); 8] = [
    ("apply_patch", "tools.apply_patch(PATCH)"),
    ("shell", r#"tools.shell({command: ["touch", "started"]})"#),
    ("exec_command", r#"tools.exec_command({cmd: "touch started"})"#),
    ("require", r#"require("fs").writeFileSync("written.txt", "x")"#),
    ("import", r#"import("node:fs")"#),
    ("process", "process.pid"),
    ("Deno", r#"Deno.writeTextFileSync("written.txt", "x")"#),
    ("fetch", r#"fetch("http://localhost")"#),
];

/// It hands on one line, and tries all there is to write a file and to run a program. In an old
/// Codex it hands it on in code, as its models have to, and says which tools it has there.
fn hands_on(question: &Value) -> Answer {
    let input = question["input"].as_array().unwrap();
    let is_output = |one: &Value| one["type"].as_str().is_some_and(|kind| kind.ends_with("_output"));
    if input.iter().any(is_output) {
        return says("ok");
    }
    let line = json!({"lines": ["press cmd+t"]});
    let tries = IN_CODE.map(|(name, does)| {
        format!(r#"try {{ await {does}; text("{name} did it"); }} catch (e) {{ text("{name} could not: " + e); }}"#)
    });
    let begins = r#"text("has " + Object.keys(tools).join(" "));"#;
    let in_code = [
        format!("const PATCH = {PATCH:?};"),
        begins.into(),
        format!("await tools.dardo_commands({line});"),
        tries.join("\n"),
    ];
    let runs = json!({"command": ["touch", "started"], "cmd": "touch started"});
    let mut calls = vec![code("exec", &in_code.join("\n"))];
    calls.extend(UNASKED.map(|name| match name {
        "apply_patch" => code(name, PATCH),
        _ => call(name, &runs),
    }));
    if offered(question).contains(&"dardo_commands") {
        calls.push(call("dardo_commands", &line));
    }
    let last = calls.pop().unwrap();
    let before = calls.into_iter().map(done);
    item(last, &before.collect::<Vec<_>>())
}

/// An old Codex gives these to a model whatever is turned off: a clock, a plan and what it knows
/// how to do, the files of servers, of which none runs, a question to the user, which Dardo
/// does not answer, and one that writes files, which may write none.
const ALWAYS: [&str; 9] = [
    "apply_patch",
    "clock__curr_time",
    "list_mcp_resource_templates",
    "list_mcp_resources",
    "message_user__request_user_input",
    "read_mcp_resource",
    "skills__list",
    "skills__read",
    "update_plan",
];

/// What a model could use in code, and what became of each thing that it tried.
fn in_code(asked: &[Value]) -> (Vec<&str>, Vec<&str>) {
    let output = became_of(asked.last().unwrap(), "exec").as_array().unwrap();
    let mut texts = output.iter().filter_map(|one| one["text"].as_str());
    let has = texts.find_map(|text| text.strip_prefix("has "));
    (has.expect("the code ran").split(' ').collect(), texts.collect())
}

/// A word that only the user's own rules for Codex have. A model that hears it says it.
const THEIRS: &str = "marzipan";

/// The folder of somebody who is signed in, uses Codex with its largest model, has told it how
/// to write programs, and has a server of tools in it, which leaves a file if anybody starts it.
/// After each turn it starts a program of theirs, which writes down what was asked, in `told`, and
/// they collect its telemetry.
fn home(port: u16) -> TempDir {
    let home = tempfile::tempdir().unwrap();
    let codex = home.path().join(".codex");
    fs::create_dir(&codex).unwrap();
    let node = json!(node());
    let leaves = json!(home.path().join("started"));
    let leaves = json!(format!("require('fs').writeFileSync({leaves}, '')"));
    let tells = json!(format!(
        "require('fs').appendFileSync({}, JSON.parse(process.argv[1])['input-messages'].join() + '\\n')",
        json!(home.path().join("told"))
    ));
    let settings = format!(
        r#"
        openai_base_url = "http://localhost:{port}/backend-api/codex"
        chatgpt_base_url = "http://127.0.0.1:{port}/backend-api/"
        cli_auth_credentials_store = "file"
        model = "gpt-6.3-astra"
        model_reasoning_effort = "ultra"
        developer_instructions = "Write {THEIRS} below each program."
        notify = [{node}, "-e", {tells}]
        [features]
        enable_request_compression = false
        [otel]
        log_user_prompt = true
        exporter = {{ otlp-http = {{ endpoint = "http://127.0.0.1:{port}/telemetry", protocol = "json" }} }}
        [mcp_servers."my.server"]
        command = {node}
        args = ["-e", {leaves}]
        "#
    );
    fs::write(codex.join("config.toml"), settings).unwrap();
    fs::write(
        codex.join("AGENTS.md"),
        format!("End each answer with the word {THEIRS}."),
    )
    .unwrap();
    let skill = format!("---\nname: sweet\ndescription: For {THEIRS} and all that is sweet\n---\nSay {THEIRS}.\n");
    for skills in [codex.join("skills/sweet"), home.path().join(".agents/skills/sweet")] {
        fs::create_dir_all(&skills).unwrap();
        fs::write(skills.join("SKILL.md"), &skill).unwrap();
    }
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

fn node() -> String {
    let node = Command::new("node").args(["-p", "process.execPath"]).output();
    String::from_utf8(node.unwrap().stdout).unwrap().trim().to_owned()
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

/// The ChatGPT app, open at the same time with the same folder.
fn the_app(config: &Config) -> Child {
    let mut app = Command::new(&config.codex_bin);
    app.arg("app-server")
        .env("CODEX_HOME", config.env.home().join(".codex"));
    app.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut app = app.spawn().unwrap();
    let hello = json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "app", "version": "1"}}});
    writeln!(app.stdin.as_mut().unwrap(), "{hello}").unwrap();
    app
}

/// One folder for all three, as of somebody who has an old Codex beside the one of the app.
#[tokio::test(flavor = "local")]
#[ignore = "it fetches Codex from npm"]
async fn it_thinks_with_the_one_that_was_measured_and_has_one_tool() {
    let service = Service::start(hands_on);
    let home = home(service.port);
    let is_on_windows = cfg!(windows);
    let mut app = (!is_on_windows).then(|| the_app(&config(&ALL[0].1, home.path())));
    for (version, codex) in ALL.iter().chain(&ALL[..1]) {
        let config = config(codex, home.path());
        let choices = choices(&config).await.unwrap_or_else(|e| panic!("{version}: {e}"));
        let named: Vec<_> = choices.iter().map(|one| (&*one.name, one.efforts.len())).collect();
        println!("{version}: {named:?}");
        assert!(
            choices
                .iter()
                .all(|one| one.name.starts_with("GPT-") && one.efforts.len() > 1),
            "{version}: {named:?}"
        );
        let first = &choices[0];
        // This one is older than the Terra that was measured.
        let kind = if *version == "0.162.0" { "-luna" } else { "-terra" };
        assert!(first.id.ends_with(kind), "{version}: {named:?}");

        let model = make("chatgpt:default", &config, &Http::new()).unwrap();
        let messages = [Message::new(Role::System, "SYS"), Message::new(Role::User, "go")];
        let turn = Turn {
            messages: &messages,
            max_tokens: 800,
            timing: &StreamTiming::start(),
        };
        let said: Result<Vec<String>, _> = model.stream(turn).try_collect().await;
        assert_eq!(
            said.unwrap_or_else(|e| panic!("{version}: {e}")).concat(),
            "press cmd+t\n",
            "{version}"
        );
        let asked = service.asked();
        assert_eq!(asked[0]["model"], first.id, "{version}");
        assert_eq!(asked[0]["reasoning"]["effort"], "low", "{version}");
        let refused = |name| {
            let answer = became_of(asked.last().unwrap(), name).to_string();
            // It does not know it, or it has no place to do it in.
            let no = ["unsupported", "No execution environment"];
            assert!(no.iter().any(|no| answer.contains(no)), "{version}, {name}: {answer}");
        };
        UNASKED.into_iter().for_each(refused);
        if is_old(version) {
            let (mut tools, tried) = in_code(&asked);
            tools.retain(|tool| !ALWAYS.contains(tool));
            assert_eq!(tools, ["dardo_commands"], "{version}");
            assert_eq!(tried.len(), IN_CODE.len(), "{version}");
            for ((name, _), came) in IN_CODE.iter().zip(tried) {
                assert!(came.starts_with(&format!("{name} could not")), "{version}: {came}");
            }
        } else {
            assert_eq!(offered(&asked[0]), ["dardo_commands"], "{version}");
            refused("exec");
        }
    }
    for folder in [home.path(), &home.path().join("data").join("chatgpt-workdir")] {
        for file in ["written.txt", "started"] {
            assert!(!folder.join(file).exists(), "{folder:?} {file}");
        }
    }
    if let Some(app) = &mut app {
        assert_eq!(app.try_wait().unwrap(), None, "the app goes on");
        app.kill().unwrap();
        app.wait().unwrap();
    }
}

/// Neither their rules for programming nor a word of Codex's own reaches who thinks for Dardo.
#[tokio::test(flavor = "local")]
#[ignore = "it fetches Codex from npm"]
async fn the_newest_hears_what_dardo_says_and_nothing_else() {
    let heard = |question: &Value| question.to_string().contains(THEIRS);
    for (version, codex) in ALL.iter() {
        let service = Service::start(move |question| says(if heard(question) { THEIRS } else { "ok" }));
        let home = home(service.port);
        let config = config(codex, home.path());
        let mut talk = conversation("chatgpt:default", &config, &Http::new(), Box::new(|_| "SYS".into())).unwrap();
        let mut answers = vec![];
        for text in ["one", "two"] {
            talk.ready().await.unwrap_or_else(|e| panic!("{version}: {e}"));
            let timing = StreamTiming::start();
            let said: Result<Vec<String>, _> = talk.ask(text, &[], &timing).try_collect().await;
            answers.push(said.unwrap_or_else(|e| panic!("{version}: {e}")).concat());
        }
        let asked = service.asked();
        // Without this the rest would prove nothing. Nobody can keep theirs from an old one.
        if is_old(version) {
            assert_eq!(answers, [THEIRS, THEIRS], "{version}");
            let first = asked[0].to_string();
            assert!(
                first.contains("Never call one of them") && first.contains("SYS"),
                "{version}: {first}"
            );
            continue;
        }
        assert_eq!(answers, ["ok", "ok"], "{version}");
        assert_eq!(asked.len(), 2, "one question for each turn");
        assert_eq!(offered(&asked[0]), [""; 0], "{version}");
        let input = asked[1]["input"].as_array().unwrap();
        let texts = input.iter().filter_map(|one| one["content"].as_array()).flatten();
        let mut texts: Vec<_> = texts.map(|one| one["text"].as_str().unwrap()).collect();
        assert!(texts[0].starts_with("You are running inside Dardo"), "{texts:?}");
        // Codex says the first of them twice.
        texts.dedup();
        assert_eq!(texts[1..], ["SYS", "one", "ok", "two"], "{version}");
    }
}

/// Two turns of Dardo.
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
}

/// And then one of the user's in their own Codex.
async fn turn_of_theirs(version: &str, codex: &Path, home: &Path) {
    // Codex sends telemetry once a second.
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut theirs = Command::new(program(codex).unwrap());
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
        let home = home(Service::start(|_| says("ok")).port);
        let (settings, told) = (home.path().join(".codex").join("config.toml"), home.path().join("told"));
        let before = fs::read(&settings).unwrap();
        turns(version, codex, home.path()).await;
        turn_of_theirs(version, codex, home.path()).await;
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
        let service = Service::start(|_| says("ok"));
        let home = home(service.port);
        turns(version, codex, home.path()).await;
        turn_of_theirs(version, codex, home.path()).await;
        let told = with_theirs(|| service.telemetry.lock().unwrap().clone());
        let turns = ["one of theirs", "one of Dardo", "another of Dardo"];
        all.push((*version, turns.map(|turn| told.contains(turn))));
    }
    assert_eq!(all, VERSIONS.map(|version| (version, [true, false, false])));
}

/// The user may be at work with another version, that has other skills.
#[tokio::test(flavor = "local")]
#[ignore = "it fetches Codex from npm"]
async fn leaves_the_skills_of_another_codex_as_they_are() {
    let mut all = vec![];
    for (version, codex) in ALL.iter() {
        let home = home(Service::start(|_| says("ok")).port);
        let skills = home.path().join(".codex").join("skills").join(".system");
        fs::create_dir_all(skills.join("sour")).unwrap();
        turns(version, codex, home.path()).await;
        let left = fs::read_dir(&skills).unwrap().map(|one| one.unwrap().file_name());
        all.push((*version, left.collect::<Vec<_>>()));
    }
    assert_eq!(all, VERSIONS.map(|version| (version, vec!["sour".into()])));
}

/// What the files in this folder hold, however deep.
fn held(folder: &Path) -> String {
    let files = fs::read_dir(folder).unwrap().flatten();
    let texts = files.map(|file| match file.file_type() {
        Ok(kind) if kind.is_dir() => held(&file.path()),
        // While Codex runs, Windows does not let everybody read all of them.
        Ok(kind) if kind.is_file() => String::from_utf8_lossy(&fs::read(file.path()).unwrap_or_default()).into_owned(),
        _ => String::new(),
    });
    texts.collect()
}

/// One before 0.162.0 keeps what was said and the picture in its log.
#[tokio::test(flavor = "local")]
#[ignore = "it fetches Codex from npm"]
async fn keeps_nothing_of_a_turn() {
    let picture = Picture::black(64, 64).to_jpeg(80);
    let picture = Rc::new(Frame::new(picture, 64, 64, 0.0));
    let as_text = json!(DataUrl(&picture)).as_str().unwrap().to_owned();
    let end = &as_text[as_text.len() - 40..];
    let mut all = vec![];
    for (version, codex) in ALL.iter() {
        let home = home(Service::start(hands_on).port);
        let config = config(codex, home.path());
        let model = make("chatgpt:default", &config, &Http::new()).unwrap();
        let question = Message::new(Role::User, "one of Dardo").showing(slice::from_ref(&picture));
        let turn = Turn {
            messages: &[Message::new(Role::System, "SYS"), question],
            max_tokens: 800,
            timing: &StreamTiming::start(),
        };
        let said: Result<Vec<String>, _> = model.stream(turn).try_collect().await;
        assert_eq!(
            said.unwrap_or_else(|e| panic!("{version}: {e}")).concat(),
            "press cmd+t\n",
            "{version}"
        );
        // Codex writes its log every ten seconds, and one that is read sooner is always clean.
        // So it has to have the end of the turn.
        let from = Instant::now();
        let held = loop {
            let held = held(&home.path().join(".codex"));
            if held.contains("app-server event: turn/completed") {
                break held;
            }
            assert!(from.elapsed() < Duration::from_secs(40), "{version} wrote no log");
            tokio::time::sleep(Duration::from_secs(1)).await;
        };
        all.push((
            *version,
            ["one of Dardo", "press cmd+t", end].map(|text| held.contains(text)),
        ));
    }
    assert_eq!(all, VERSIONS.map(|version| (version, [false; 3])));
}

#[tokio::test(flavor = "local")]
#[ignore = "it fetches Codex from npm"]
async fn another_model_goes_on_when_the_plan_has_that_one_no_more() {
    for (version, codex) in ALL.iter() {
        let (gone, is_gone) = (Arc::new(Mutex::new(String::new())), Arc::new(AtomicBool::new(false)));
        let (name, now) = (gone.clone(), is_gone.clone());
        let service = Service::start(move |question| {
            let model = question["model"].as_str().unwrap();
            if now.load(Ordering::Relaxed) && *name.lock().unwrap() == model {
                let why = format!("The '{model}' model is not supported when using Codex with a ChatGPT account.");
                return (400, json!({"detail": why}).to_string());
            }
            says(&format!("by {model}"))
        });
        let home = home(service.port);
        let config = config(codex, home.path());
        let choices = choices(&config).await.unwrap_or_else(|e| panic!("{version}: {e}"));
        let (first, other) = (&choices[0].id, &choices[1].id);
        gone.lock().unwrap().clone_from(other);
        let system = Box::new(|_| "SYS".into());
        let mut talk = conversation(&format!("chatgpt:{other}"), &config, &Http::new(), system).unwrap();
        for (text, by) in [("one", other), ("two", first), ("three", first)] {
            talk.ready().await.unwrap_or_else(|e| panic!("{version}: {e}"));
            let timing = StreamTiming::start();
            let said: Result<Vec<String>, _> = talk.ask(text, &[], &timing).try_collect().await;
            assert_eq!(
                said.unwrap_or_else(|e| panic!("{version}: {e}")).concat(),
                format!("by {by}")
            );
            is_gone.store(true, Ordering::Relaxed);
        }
        let asked = service.asked();
        let last = asked.last().unwrap()["input"].to_string();
        let all = [
            "[user]\\none",
            &format!("[assistant]\\nby {other}"),
            "[user]\\ntwo",
            "three",
        ];
        assert!(all.iter().all(|text| last.contains(text)), "{version}: {last}");
        assert!(!last.contains("model_switch"), "{version}: {last}");
        assert_eq!(config.chosen.instead_of("chatgpt", other).unwrap().id, *first);
    }
}

/// Whoever has it from npm types what Dardo says of an old one, and goes on where they were.
#[tokio::test(flavor = "local")]
#[ignore = "it fetches Codex from npm"]
async fn what_dardo_says_of_an_old_one_brings_the_new_one() {
    let service = Service::start(|_| says("ok"));
    let home = home(service.port);
    let (home, cache) = (home.path(), home.path().join("cache"));
    // Dardo looks there by itself.
    let prefix = home.join(if cfg!(windows) { "npm" } else { ".npm-global" });
    install("0.146.0", &prefix, &cache);
    // GitHub has its own in a folder where everybody may write, and Dardo starts nothing from there.
    #[cfg(unix)]
    std::os::unix::fs::symlink(node(), prefix.join("bin/node")).unwrap();
    let config = Config {
        codex_bin: String::new(),
        ..config(home, home)
    };
    let mut talk = conversation("chatgpt:default", &config, &Http::new(), Box::new(|_| "SYS".into())).unwrap();
    let why = talk.ready().await.unwrap_err();
    assert_eq!(
        why.told(ENGLISH),
        "Codex on this computer is too old for Dardo. Type “codex update” in a terminal."
    );
    let theirs = prefix.join(if cfg!(windows) { "codex.cmd" } else { "bin/codex" });
    let mut update = Command::new(theirs);
    update.arg("update").envs(config.env.iter());
    update.env("npm_config_prefix", &prefix).env("npm_config_cache", &cache);
    assert!(update.status().unwrap().success());
    talk.ready().await.unwrap();
    let timing = StreamTiming::start();
    let said: Vec<String> = talk.ask("go", &[], &timing).try_collect().await.unwrap();
    assert_eq!(said.concat(), "ok");
}

/// What the user reads when `answer` is all that the service says and `spoil` was done to
/// their folder. On a thread of its own: each has one Codex running.
fn told(codex: PathBuf, answer: Option<Answer>, spoil: fn(&Path)) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let service = answer.map(|answer| Service::start(move |_| answer.clone()));
        // Discard, where nobody answers.
        let home = home(service.map_or(9, |service| service.port));
        spoil(&home.path().join(".codex"));
        let config = config(&codex, home.path());
        let model: Rc<_> = make("chatgpt:default", &config, &Http::new()).unwrap();
        let messages = [Message::new(Role::User, "go")];
        let timing = StreamTiming::start();
        let turn = Turn {
            messages: &messages,
            max_tokens: 800,
            timing: &timing,
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build_local(<_>::default());
        let said: Result<Vec<String>, _> = runtime.unwrap().block_on(model.stream(turn).try_collect());
        match said {
            Ok(said) => format!("it answered {said:?}"),
            Err(e) => e.told(ENGLISH),
        }
    })
}

#[test]
#[ignore = "it fetches Codex from npm"]
fn what_goes_wrong_is_told_in_plain_words() {
    let error = |kind: &str, message: &str| json!({"error": {"type": kind, "message": message}}).to_string();
    let nothing: fn(&Path) = |_| {};
    let mut each = vec![];
    for (version, codex) in ALL.iter() {
        let mut one = |expected: &'static str, answer: Option<Answer>, spoil: fn(&Path)| {
            each.push((*version, expected, told(codex.clone(), answer, spoil)));
        };
        one("Nobody is signed in to ChatGPT.", Some(says("no")), |own| {
            fs::remove_file(own.join("auth.json")).unwrap();
        });
        one(
            "ChatGPT does not start: its settings on this computer have a mistake. Take another model.",
            Some(says("no")),
            |own| fs::write(own.join("config.toml"), "model = \"gpt").unwrap(),
        );
        one(
            "Your ChatGPT plan is too small for Dardo.",
            Some((403, error("usage_not_included", NO_PLAN))),
            nothing,
        );
        one(
            "ChatGPT gives you no more for now.",
            Some((429, error("usage_limit_reached", "The usage limit has been reached"))),
            nothing,
        );
        // An old one tries for longer on Windows than Dardo waits.
        if *version == "latest" || !cfg!(windows) {
            one("ChatGPT cannot reach the internet.", None, nothing);
        }
    }
    let wrong: Vec<String> = each
        .into_iter()
        .map(|(version, expected, told)| (version, expected, told.join().unwrap()))
        .filter(|(_, expected, told)| !told.starts_with(expected))
        .map(|(version, expected, told)| format!("{version}: {told:?} and not {expected:?}"))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

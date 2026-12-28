//! The program as whoever starts it meets it.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::Duration;

use dardo_http::testing::{Answer, StubServer};
use dardo_providers::typed_path;
use tempfile::TempDir;

/// As a test types it.
const DARDO: &str = env!("CARGO_BIN_EXE_dardo");

/// The program in a home of its own, with no settings and no keys.
fn dardo(home: &TempDir, args: &[&str]) -> Command {
    started_by(DARDO.as_ref(), home, args)
}

/// The same, by this name.
fn started_by(typed: &Path, home: &TempDir, args: &[&str]) -> Command {
    let mut command = Command::new(typed);
    command
        .args(args)
        .env_clear()
        .env("HOME", home.path())
        .current_dir(home.path());
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn ran(args: &[&str]) -> (i32, String, String) {
    let home = tempfile::tempdir().unwrap();
    let Output { status, stdout, stderr } = dardo(&home, args).output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (status.code().unwrap(), text(stdout), text(stderr))
}

/// People paste what it says where others read it.
#[test]
fn the_doctor_does_not_say_who_is_signed_in() {
    let home = tempfile::tempdir().unwrap();
    let claude = home.path().join("claude");
    let says = r#"#!/bin/sh
echo '{"loggedIn": true, "email": "ana@example.com", "orgName": "Example", "subscriptionType": "max"}'"#;
    // Not by this process: Linux runs no file that a program started just then still has open.
    let writes = ["-c", r#"printf '%s\n' "$1" > "$0" && chmod 755 "$0""#];
    let written = Command::new("/bin/sh").args(writes).arg(&claude).arg(says).status();
    assert!(written.unwrap().success());
    let Output { status, stdout, stderr } = dardo(&home, &["doctor"])
        .env("DARDO_CLAUDE_BIN", &claude)
        .output()
        .unwrap();
    let said = String::from_utf8([stdout, stderr].concat()).unwrap();
    assert!(
        status.success() && said.contains("Claude (claude): signed in"),
        "{said}"
    );
    for secret in ["ana@", "example.com", "Example"] {
        assert!(!said.contains(secret), "{secret} in {said}");
    }
}

/// It listens; also what it said first.
fn started(command: &mut Command) -> (Child, String) {
    let mut brain = command.spawn().unwrap();
    let mut output = BufReader::new(brain.stdout.take().unwrap());
    let mut said = String::new();
    while !said.contains("brain listening on ws://127.0.0.1:") {
        assert_ne!(output.read_line(&mut said).unwrap(), 0, "it ended: {said}");
    }
    (brain, said)
}

/// However long that takes on a busy computer. Cargo names a test that waits
/// for what never comes.
fn ended(brain: &mut Child) -> Option<i32> {
    brain.wait().unwrap().code()
}

#[test]
fn a_mistake_in_the_command_is_not_a_failure_of_the_program() {
    assert_eq!(ran(&["--version"]).1, format!("dardo {}\n", env!("CARGO_PKG_VERSION")));
    let (code, _, why) = ran(&["serve", "--pointer", "x"]);
    assert_eq!(
        (code, &why[..]),
        (
            2,
            &*format!("error: there is no option --pointer: see {DARDO} --help\n")
        )
    );
    let (code, _, why) = ran(&["serve", "--port", "0", "--stt-language", "klingon"]);
    assert_eq!(code, 2);
    assert!(why.starts_with("error: unknown language \"klingon\""), "{why}");
}

/// On a Mac nothing is called `dardo` until they say so, and they type the whole path.
#[test]
fn what_they_are_to_type_begins_as_they_began() {
    let home = tempfile::tempdir().unwrap();
    let there = home.path().join("Free Fall");
    symlink(DARDO, &there).unwrap();
    let typed = typed_path(&there);
    let ran = |args: &[&str]| {
        let Output { stdout, stderr, .. } = started_by(&there, &home, args).output().unwrap();
        String::from_utf8([stdout, stderr].concat()).unwrap()
    };
    for (args, line) in [
        (&["key", "claude-code"][..], "To think with it: PROGRAM use claude-code"),
        (&["use", "ollamma"], "(PROGRAM models lists them all)"),
        (&["use", "azure:m"], "PROGRAM use azure:MODEL --at ADDRESS"),
        (&["models"], "Save its key:      PROGRAM key NAME"),
        (&["doctor"], "PROGRAM key openrouter, then PROGRAM use openrouter"),
        (&["notes"], "no app notes yet: PROGRAM notes add <App>"),
    ] {
        let said = ran(args);
        assert!(said.contains(&line.replace("PROGRAM", typed)), "{args:?}: {said}");
        assert!(
            !said.contains(" dardo use") && !said.contains(" dardo key"),
            "{args:?}: {said}"
        );
    }
    // Their own words stay as they are.
    ran(&["notes", "add", "Notes", "I type dardo use here"]);
    assert!(ran(&["notes"]).contains("- I type dardo use here\n"));
}

#[cfg(feature = "speech-models")]
#[test]
fn it_says_which_speech_models_are_here() {
    let (code, models, _) = ran(&["speech-model"]);
    assert_eq!(code, 0);
    let first = "cohere:transcribe-2-nano   481 MB  not here  understands best, in 14 languages\n";
    assert!(models.starts_with(first), "{models}");
    assert!(
        models.lines().count() > 1 && models.lines().all(|line| line.contains("  not here  ")),
        "{models}"
    );
}

#[test]
fn a_taken_port_is_said() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let (code, _, why) = ran(&["serve", "--port", &port, "--provider", "openai:m"]);
    assert_eq!(code, 2);
    assert!(why.contains("is already in use"), "{why}");
}

const SERVE: [&str; 5] = ["serve", "--port", "0", "--provider", "openai:m"];

fn goes_on(brain: &mut Child) -> bool {
    std::thread::sleep(Duration::from_millis(50));
    brain.try_wait().unwrap().is_none()
}

fn tell(brain: &Child, signal: &str) {
    let told = Command::new("kill").args([signal, &brain.id().to_string()]).status();
    assert!(told.unwrap().success());
}

/// By another program, or with the terminal that it runs in.
#[test]
fn a_brain_goes_on_until_it_is_told_to_end() {
    for signal in ["-TERM", "-HUP"] {
        let home = tempfile::tempdir().unwrap();
        let (mut brain, said) = started(&mut dardo(&home, &SERVE));
        assert!(said.contains("(provider=openai:m decider=local)"), "{said}");
        assert!(goes_on(&mut brain));
        tell(&brain, signal);
        assert_eq!(ended(&mut brain), Some(0), "{signal}");
        let mut why = String::new();
        brain.stderr.take().unwrap().read_to_string(&mut why).unwrap();
        assert_eq!(why, "");
        let left = home.path().join(".dardo").read_dir().unwrap();
        assert_eq!(left.count(), 0, "nothing says that a brain is there");
    }
}

/// It starts a program as `nohup` does.
#[test]
fn a_brain_that_is_to_outlive_its_terminal_goes_on_without_it() {
    let home = tempfile::tempdir().unwrap();
    let deaf = r#"trap "" HUP; exec "$0" "$@""#;
    let mut command = Command::new("/bin/sh");
    let command = command.args(["-c", deaf, env!("CARGO_BIN_EXE_dardo")]).args(SERVE);
    let command = command.env_clear().env("HOME", home.path()).stdin(Stdio::null());
    let (mut brain, _) = started(command.stdout(Stdio::piped()).stderr(Stdio::null()));
    tell(&brain, "-HUP");
    assert!(goes_on(&mut brain));
    tell(&brain, "-TERM");
    assert_eq!(ended(&mut brain), Some(0));
}

#[test]
fn whoever_was_chosen_in_the_terminal_thinks_for_every_brain_after_that() {
    let home = tempfile::tempdir().unwrap();
    let mut choose = dardo(&home, &["use", "openai:m"]);
    let said = String::from_utf8(choose.env("OPENAI_API_KEY", "x").output().unwrap().stdout).unwrap();
    assert!(said.starts_with("From now on openai:m thinks for Dardo.\n"), "{said}");
    let (mut brain, said) = started(&mut dardo(&home, &["serve", "--port", "0"]));
    assert!(said.contains("(provider=openai:m decider=local)"), "{said}");
    tell(&brain, "-TERM");
    assert_eq!(ended(&mut brain), Some(0));
}

/// Where there is no desktop, it asks for none: nothing there could keep it.
#[test]
fn a_key_that_nobody_takes_is_not_said_again() {
    let home = tempfile::tempdir().unwrap();
    let refuses = StubServer::start([Answer::status(401, r#"{"error": "gsk-typed-1234 is no key"}"#)]);
    let mut command = dardo(&home, &["key", "groq"]);
    command
        .env("DARDO_GROQ_BASE_URL", refuses.url("/v1"))
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nowhere/bus")
        .stdin(Stdio::piped());
    let mut program = command.spawn().unwrap();
    // It may have ended by now.
    let _ = writeln!(program.stdin.take().unwrap(), "gsk-typed-1234");
    let Output { status, stderr, .. } = program.wait_with_output().unwrap();
    let why = String::from_utf8(stderr).unwrap();
    assert_eq!(status.code(), Some(1));
    let says = match cfg!(target_os = "macos") {
        true => "error: Groq does not take this key, so it is not saved (",
        false => "error: Nobody is signed in to a desktop here, and only that has a keyring. Set GROQ_API_KEY in",
    };
    assert!(why.starts_with(says), "{why}");
    assert!(!why.contains("gsk-typed"), "{why}");
}

/// Nor is it written down.
#[test]
fn a_key_in_the_place_of_a_name_is_not_said_again() {
    let key = "a1B2".repeat(8);
    for (command, typed, whose) in [
        ("use", format!("mistral:{key}"), "mistral"),
        ("use", key.clone(), "NAME"),
        ("key", key, "NAME"),
    ] {
        let home = tempfile::tempdir().unwrap();
        let Output { status, stdout, stderr } = dardo(&home, &[command, &typed]).output().unwrap();
        let why =
            format!("error: that looks like a key and not like a model. To give Dardo a key: {DARDO} key {whose}\n");
        assert_eq!((status.code(), String::from_utf8(stderr).unwrap()), (Some(2), why));
        assert!(stdout.is_empty() && !home.path().join(".config").exists());
    }
}

/// Letters alone, so nobody could know by its shape what it is.
#[test]
fn a_key_of_the_environment_is_not_said_again_either() {
    let key = "nightferrytotheislands";
    let home = tempfile::tempdir().unwrap();
    let body = format!(r#"{{"error": "{key} is no key"}}"#);
    let refuses = StubServer::start([Answer::status(401, body)]);
    let mut command = dardo(&home, &["models", "groq"]);
    command
        .env("GROQ_API_KEY", key)
        .env("DARDO_GROQ_BASE_URL", refuses.url("/v1"));
    let Output { status, stderr, .. } = command.output().unwrap();
    assert_eq!(status.code(), Some(1));
    assert_eq!(
        String::from_utf8(stderr).unwrap(),
        format!(
            "error: Groq wants a key, or another one than it got: {DARDO} key groq (HTTP 401 from 127.0.0.1: \
             [redacted] is no key)\n"
        )
    );
}

#[test]
fn another_agent_gets_its_answers_over_stdio() {
    let home = tempfile::tempdir().unwrap();
    let mut mcp = dardo(&home, &["mcp"]).stdin(Stdio::piped()).spawn().unwrap();
    let mut input = mcp.stdin.take().unwrap();
    writeln!(input, r#"{{"jsonrpc": "2.0", "id": 1, "method": "ping"}}"#).unwrap();
    let mut answer = String::new();
    BufReader::new(mcp.stdout.take().unwrap())
        .read_line(&mut answer)
        .unwrap();
    assert_eq!(answer, "{\"id\":1,\"jsonrpc\":\"2.0\",\"result\":{}}\n");
    drop(input);
    assert_eq!(ended(&mut mcp), Some(0));
}

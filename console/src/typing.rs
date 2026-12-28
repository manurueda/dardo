//! The real program in a real terminal, for the tests of the two programs: somebody reads
//! what it asks there, and types. Without their eyes nobody would see a key that stands
//! on the screen.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;
use std::{fs, thread};

use dardo_http::testing::{Answer, StubServer};

use crate::testing::KEY;

const OTHER_KEY: &str = "sk-of-another-server";

/// For one question, on a busy computer.
const PATIENCE: Duration = Duration::from_secs(120);

/// Somebody starts Dardo for the first time, takes a server of their own with a key, and
/// later another model of it and another server. `terminal`: this program with these words,
/// in a terminal that shows what is typed. The key goes to where this computer keeps them,
/// and away again.
pub fn takes_a_server_of_their_own(program: &Path, terminal: impl Fn(&Path, &[&str]) -> Command) {
    let has = || Answer::models(&["reads", "sees"]);
    let done = || Answer::words("done \"All set\"");
    let sees = || Answer::words("Yellow");
    // Later it is looked at for the list, too.
    let server = StubServer::start([has(), sees(), done(), done(), has(), has(), sees()]);
    let address = server.url("/v1");
    let folder = tempfile::tempdir().expect("a folder");
    let theirs = |mut program: Command| {
        let nobody = ["DARDO_CLAUDE_BIN", "DARDO_CODEX_BIN"].map(|name| (name, "/nowhere"));
        let home = ["HOME", "USERPROFILE"].map(|name| (name, folder.path()));
        program.envs(nobody).envs(home);
        program
    };
    let without = |words: &[&str]| {
        let mut program = Command::new(program);
        program.args(words).stdin(Stdio::null());
        let ended = theirs(program).output().expect("the program");
        String::from_utf8_lossy(&[ended.stdout, ended.stderr].concat()).into_owned()
    };
    let offline = ["--fake", "--decider", "local"];
    let settings = folder.path().join(".config/dardo/config.toml");

    let begins = [
        ("such as openrouter:", "openai-compatible"),
        ("Its address (Enter for http://localhost:8000/v1):", &*address),
    ];
    let its_key = "Its key. Nothing shows while you type or paste it (Enter if it needs none):";
    let ctrl_c = (its_key, "\u{3}");
    let shown = talk(theirs(terminal(program, &offline)), &[&begins[..], &[ctrl_c]].concat());
    assert!(!settings.exists(), "{shown}");

    let goes_on = [
        (its_key, KEY),
        ("Its model, by number or by name:", "2"),
        ("What should Dardo do?", "try it"),
        ("What should Dardo do?", "exit"),
    ];
    let shown = talk(theirs(terminal(program, &offline)), &[&begins[..], &goes_on].concat());
    // What they typed stands there, but for the key.
    for words in [
        "From now on openai-compatible:sees thinks for Dardo.",
        &address,
        "All set",
    ] {
        assert!(shown.contains(words), "{shown}");
    }
    assert!(!shown.contains(KEY), "{shown}");
    let settings = fs::read_to_string(settings).expect("their settings");
    assert!(settings.contains("openai-compatible:sees") && !settings.contains(KEY));

    let told = without(&[&offline[..], &["--text", "try it"]].concat());
    assert!(told.contains("All set"), "{told}");
    let key_sent = Some(format!("Bearer {KEY}"));
    for request in server.requests() {
        assert_eq!(request.header("authorization"), key_sent.as_deref(), "{}", request.path);
    }

    let shown = talk(
        theirs(terminal(program, &["use"])),
        &[
            ("such as openrouter:", "openai-compatible:reads"),
            (&format!("Its address (Enter for {address}):"), ""),
            ("while you type or paste it (Enter for the one in", ""),
            ("Its model, by number or by name (Enter for reads):", ""),
        ],
    );
    assert!(
        shown.contains("From now on openai-compatible:reads thinks for Dardo."),
        "{shown}"
    );
    // Another server gets a key of its own, and not the one that they saved.
    let other = StubServer::start([has(), has()]);
    let other_address = other.url("/v1");
    let moves = ["use", "openai-compatible:reads", "--at", &other_address];
    let shown = talk(theirs(terminal(program, &moves)), &[(its_key, OTHER_KEY)]);
    let stays = format!("is for {address}, and does not go to {other_address}.");
    assert!(shown.contains(&stays) && shown.contains("It is ready"), "{shown}");
    assert!(!shown.contains(OTHER_KEY), "{shown}");
    let key_sent = Some(format!("Bearer {OTHER_KEY}"));
    let requests = other.requests();
    assert!(!requests.is_empty(), "nobody tried it");
    for request in requests {
        assert_eq!(request.header("authorization"), key_sent.as_deref(), "{}", request.path);
    }

    let told = without(&["key", "openai-compatible", "--forget"]);
    assert!(told.contains("is no longer in"), "{told}");
}

/// What stood in the terminal until the program ended. Each line is typed once the words
/// before it stand there.
fn talk(mut terminal: Command, lines: &[(&str, &str)]) -> String {
    terminal.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut window = Window::of(terminal.spawn().expect("a terminal"));
    for (asks, types) in lines {
        window.waits_for(asks);
        let line = format!("{types}\r");
        window.keys.write_all(line.as_bytes()).expect("a program that reads");
    }
    window.shows_until_it_ends()
}

struct Window {
    terminal: Child,
    keys: ChildStdin,
    more: Receiver<Vec<u8>>,
    bytes: Vec<u8>,
    /// They have read so far, in what [`plain`] says.
    read: usize,
}

impl Window {
    fn of(mut terminal: Child) -> Window {
        let mut screen = terminal.stdout.take().expect("a pipe");
        let (tells, more) = channel();
        thread::spawn(move || {
            let mut some = [0; 4096];
            while let Ok(many @ 1..) = screen.read(&mut some) {
                if tells.send(some[..many].to_vec()).is_err() {
                    break;
                }
            }
        });
        Window {
            keys: terminal.stdin.take().expect("a pipe"),
            terminal,
            more,
            bytes: vec![],
            read: 0,
        }
    }

    fn waits_for(&mut self, words: &str) {
        loop {
            let shown = plain(&self.bytes);
            if let Some(at) = shown.get(self.read..).and_then(|new| new.find(words)) {
                self.read += at + words.len();
                return;
            }
            match self.more.recv_timeout(PATIENCE) {
                Ok(more) => self.bytes.extend(more),
                Err(why) => panic!("“{words}” does not come ({why}):\n{shown}"),
            }
        }
    }

    fn shows_until_it_ends(mut self) -> String {
        loop {
            match self.more.recv_timeout(PATIENCE) {
                Ok(more) => self.bytes.extend(more),
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => panic!("it does not end:\n{}", plain(&self.bytes)),
            }
        }
        // It has the keys until now: a terminal that is gone takes the program with it.
        self.terminal.wait().expect("its end");
        plain(&self.bytes)
    }
}

/// Without what moves the cursor or colours the letters.
fn plain(shown: &[u8]) -> String {
    let shown = String::from_utf8_lossy(shown);
    let mut letters = shown.chars();
    let mut plain = String::new();
    while let Some(letter) = letters.next() {
        if letter != '\x1b' {
            plain.push(letter);
            continue;
        }
        match letters.next() {
            Some('[') => letters.find(|letter| ('@'..='~').contains(letter)),
            // The title of the window.
            Some(']') => letters.find(|letter| *letter == '\x07'),
            other => other,
        };
    }
    plain
}

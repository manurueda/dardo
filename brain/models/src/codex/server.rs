//! A running `codex app-server`, one for all turns: JSON messages, one per
//! line, both ways. An answer goes to who asked, and what Codex says about a
//! thread to who reads that thread.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::process::Stdio;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dardo_kernel::{Job, ModelError};
use dardo_providers::Trouble;
use futures_util::future::join4;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout};
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, WeakUnboundedSender, unbounded_channel};
use tokio::sync::{Mutex, oneshot};
use tokio::time::timeout;

use super::choices::Models;
use super::launch::{Launch, too_old};
use super::problem::{Asked, HAS_TOOLS, last_words, late, more_in, not_ready, not_started, odd, problem, stopped};
use super::sign_in_hint;
use crate::program::Program;

const START_LIMIT: Duration = Duration::from_secs(30);
const REQUEST_LIMIT: Duration = Duration::from_secs(60);
/// The user waits for the reason why nothing comes. This would only add to it.
const PLAN_LIMIT: Duration = Duration::from_secs(5);
/// Once its input ends it stops by itself, and finishes what it is at. It may be renewing the
/// user's sign-in just then. The old one is worth nothing any more by that time, so without the new
/// one they would be signed out, in every Codex of theirs. It gives itself 45 s for all of it.
pub const END_LIMIT: Duration = Duration::from_secs(60);
/// So long its last words may take once it has stopped.
const WORDS_LIMIT: Duration = Duration::from_secs(2);
const MAX_PAGES: usize = 50;

thread_local! {
    /// The one that runs. It outlives the models that use it, so the next
    /// task does not wait for a start.
    static RUNNING: Rc<Mutex<Option<Rc<Server>>>> = Rc::default();
}

pub struct Server {
    program: Program,
    launch: Launch,
    /// The process, with whoever writes to it and whoever reads it. `None`: it was told to end.
    running: Option<(Child, [Job<()>; 2])>,
    input: UnboundedSender<Vec<u8>>,
    inbox: Rc<Inbox>,
    next_id: Cell<u64>,
    /// What there is to think with, once it was asked.
    models: OnceCell<Models>,
}

/// Who waits for what.
#[derive(Default)]
struct Inbox {
    answers: RefCell<HashMap<u64, oneshot::Sender<Value>>>,
    threads: RefCell<HashMap<String, UnboundedSender<Value>>>,
    /// The end of its error output, once it stopped.
    stopped: OnceCell<String>,
}

#[derive(Serialize)]
struct Request<'a, P> {
    id: u64,
    method: &'a str,
    params: &'a P,
}

impl Server {
    /// The running one when it has this command line. A caller that comes
    /// during a start waits for that one.
    pub async fn shared(codex: &Program, launch: &Launch, folder: &Path) -> Result<Rc<Server>, ModelError> {
        let running = RUNNING.with(Rc::clone);
        let mut running = running.lock().await;
        if let Some(server) = running.as_ref().filter(|s| s.is_running(codex, launch)) {
            return Ok(server.clone());
        }
        *running = None;
        let server = Rc::new(Server::start(codex, launch, folder)?);
        server.prepare().await?;
        *running = Some(server.clone());
        Ok(server)
    }

    /// Whoever asks next starts another one.
    pub async fn leave(&self) {
        let running = RUNNING.with(Rc::clone);
        running.lock().await.take_if(|server| std::ptr::eq(&**server, self));
    }

    fn is_running(&self, codex: &Program, launch: &Launch) -> bool {
        !self.has_stopped() && self.program.path() == codex.path() && self.launch == *launch
    }

    pub fn models(&self) -> &Models {
        self.models.get_or_init(Models::default)
    }

    /// Whether its models have tools that Dardo did not give them.
    pub fn is_old(&self) -> bool {
        self.launch.is_old()
    }

    /// `why` is for the diary.
    pub fn too_old(&self, why: &str) -> ModelError {
        too_old(why, &self.program, &self.launch.version)
    }

    pub fn has_stopped(&self) -> bool {
        self.inbox.stopped.get().is_some()
    }

    fn start(codex: &Program, launch: &Launch, folder: &Path) -> Result<Server, ModelError> {
        let mut command = codex.command();
        command.args(&launch.args).current_dir(folder).kill_on_drop(false);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(not_started)?;
        let stdin = child.stdin.take().expect("a pipe");
        let stdout = child.stdout.take().expect("a pipe");
        let stderr = child.stderr.take().expect("a pipe");
        let (input, lines) = unbounded_channel();
        let inbox = Rc::new(Inbox::default());
        // The input ends with the last who may write to it, and whoever reads does not count.
        let reader = read(stdout, stderr, inbox.clone(), input.downgrade());
        Ok(Server {
            program: codex.clone(),
            launch: launch.clone(),
            running: Some((child, [Job::spawn(write(stdin, lines)), Job::spawn(reader)])),
            input,
            inbox,
            next_id: Cell::new(0),
            models: OnceCell::new(),
        })
    }

    /// Before any thread: signed in, and without a tool of somebody else.
    async fn prepare(&self) -> Result<(), ModelError> {
        // It wants a version too, and only passes it on.
        let client = json!({"name": "dardo", "title": "Dardo", "version": "1"});
        // The tool Dardo offers is still an experiment of this protocol.
        let hello = json!({"clientInfo": client, "capabilities": {"experimentalApi": true}});
        self.request_within("initialize", &hello, START_LIMIT).await?;
        self.send(&json!({"method": "initialized"}));
        // All at once: the services behind Codex are asked for some of it.
        let ask = |method, params| self.request_within(method, params, START_LIMIT);
        let (nothing, every, own) = (json!({}), json!({"limit": 100}), json!({"includeLayers": false}));
        let (account, servers, list, settings) = join4(
            ask("account/read", &nothing),
            self.check_servers_are_off(),
            ask("model/list", &every),
            ask("config/read", &own),
        )
        .await;
        let account = account?;
        servers?;
        // One that cannot say it is asked for whatever its own settings have.
        let known = Models::read(&list.unwrap_or_default(), &settings.unwrap_or_default());
        let _ = self.models.set(known);
        // It reads the sign-in once, at its start. A signed-out one is not
        // kept, so that the next request sees a `codex login`.
        if account["account"].is_null() {
            let is = self.program.signed_out();
            let message = format!("the Codex CLI is not signed in. {}", sign_in_hint(is));
            return Err(not_ready(&message, is));
        }
        Ok(())
    }

    /// Asks the running Codex itself. It may only name servers that were
    /// turned off, without tools.
    async fn check_servers_are_off(&self) -> Result<(), ModelError> {
        let unsure = |why: &str| {
            let message =
                format!("could not confirm that Codex MCP servers are off ({why}), so Dardo will not use this Codex");
            odd(&message, HAS_TOOLS)
        };
        let mut ask = json!({"detail": "toolsAndAuthOnly"});
        for _ in 0..MAX_PAGES {
            let page = self.request_within("mcpServerStatus/list", &ask, START_LIMIT).await;
            let page = page.map_err(|e| unsure(&e.to_string()))?;
            for server in page["data"].as_array().ok_or_else(|| unsure("unexpected answer"))? {
                let name = server["name"].as_str().unwrap_or_default();
                let tools = server["tools"]
                    .as_object()
                    .map_or(!server["tools"].is_null(), |t| !t.is_empty());
                if tools || !self.launch.servers_off.iter().any(|off| off == name) {
                    let message =
                        format!("the Codex MCP server {name:?} is still on, so Dardo will not use this Codex");
                    return Err(odd(&message, HAS_TOOLS));
                }
            }
            match page["nextCursor"].as_str() {
                Some(next) if !next.is_empty() => ask["cursor"] = next.into(),
                _ => return Ok(()),
            }
        }
        Err(unsure("too many pages"))
    }

    pub async fn request(&self, method: &str, params: &impl Serialize) -> Result<Value, ModelError> {
        self.request_within(method, params, REQUEST_LIMIT).await
    }

    async fn request_within(
        &self,
        method: &str,
        params: &impl Serialize,
        limit: Duration,
    ) -> Result<Value, ModelError> {
        let (sender, answer) = oneshot::channel();
        let id = self.request_and_forget(method, params);
        self.inbox.answers.borrow_mut().insert(id, sender);
        if self.has_stopped() {
            return Err(self.stopped("", false));
        }
        let is_late = |_| {
            let why = format!("the Codex CLI did not answer {method} in {} s", limit.as_secs());
            late(&why, limit)
        };
        let mut answer = timeout(limit, answer)
            .await
            .map_err(is_late)?
            .map_err(|_| self.stopped("", false))?;
        match answer.get("error") {
            Some(error) => Err(self.problem(&format!("Codex {method} failed"), error, None)),
            None => Ok(answer["result"].take()),
        }
    }

    /// A request whose answer nobody needs.
    pub fn request_and_forget(&self, method: &str, params: &impl Serialize) -> u64 {
        let id = self.next_id.get() + 1;
        self.next_id.set(id);
        self.send(&Request { id, method, params });
        id
    }

    pub fn send(&self, message: &impl Serialize) {
        // When it is gone the reader says so to everyone who waits.
        let _ = self.input.send(line(message));
    }

    /// What Codex says about `thread` from now on.
    pub fn listen(&self, thread: &str) -> UnboundedReceiver<Value> {
        let (sender, messages) = unbounded_channel();
        if !self.has_stopped() {
            self.inbox.threads.borrow_mut().insert(thread.to_owned(), sender);
        }
        messages
    }

    pub fn stop_listening(&self, thread: &str) {
        self.inbox.threads.borrow_mut().remove(thread);
    }

    /// What went wrong there. Whoever has it from the app signs in there again.
    pub fn problem(&self, what: &str, error: &Value, asked: Asked) -> ModelError {
        let e = problem(what, error, asked);
        match e.trouble() {
            Some(&Trouble::NoSignIn(codex)) if self.program.is_from_an_app() => {
                e.means(Trouble::NoSignIn(codex.in_its_app()))
            }
            _ => e,
        }
    }

    /// With how long the user has to wait, where their plan is used up.
    pub async fn with_the_wait(&self, e: ModelError) -> ModelError {
        let Some(&Trouble::NoMore { of, .. }) = e.trouble() else {
            return e;
        };
        let read = self
            .request_within("account/rateLimits/read", &Value::Null, PLAN_LIMIT)
            .await;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let wait = more_in(&read.unwrap_or_default()["rateLimits"], now.as_secs());
        e.means(Trouble::NoMore { of, wait })
    }

    /// The error of whoever waited for a Codex that is gone. `has_begun`: some of what they
    /// asked for had come.
    pub fn stopped(&self, when: &str, has_begun: bool) -> ModelError {
        let said = self.inbox.stopped.get().map_or("", String::as_str);
        stopped(when, said, has_begun)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Without a runtime this program ends as well. That closes the input, and nobody kills it.
        if let (Some((mut child, jobs)), Ok(runtime)) = (self.running.take(), Handle::try_current()) {
            runtime.spawn(async move {
                // It still hears all that it was told, and somebody reads what it writes.
                let _jobs = jobs;
                if timeout(END_LIMIT, child.wait()).await.is_err() {
                    let _ = child.kill().await;
                }
            });
        }
    }
}

fn line(message: &impl Serialize) -> Vec<u8> {
    let mut line = serde_json::to_vec(message).expect("text and pictures are JSON");
    line.push(b'\n');
    line
}

async fn write(mut input: ChildStdin, mut lines: UnboundedReceiver<Vec<u8>>) {
    while let Some(line) = lines.recv().await {
        if input.write_all(&line).await.is_err() {
            return;
        }
    }
}

async fn read(output: ChildStdout, errors: ChildStderr, inbox: Rc<Inbox>, replies: WeakUnboundedSender<Vec<u8>>) {
    let errors = Job::spawn(last_lines(errors));
    let (mut output, mut bytes) = (BufReader::new(output), vec![]);
    while output.read_until(b'\n', &mut bytes).await.is_ok_and(|n| n > 0) {
        if let Ok(message) = serde_json::from_slice::<Value>(&bytes) {
            inbox.deliver(message, &replies);
        }
        bytes.clear();
    }
    let why = timeout(WORDS_LIMIT, errors).await.unwrap_or_default();
    let _ = inbox.stopped.set(last_words(&why));
    inbox.answers.take();
    inbox.threads.take();
}

impl Inbox {
    fn deliver(&self, message: Value, replies: &WeakUnboundedSender<Vec<u8>>) {
        let id = message.get("id").cloned();
        if message.get("method").is_none() {
            let waiting = id.and_then(|id| self.answers.borrow_mut().remove(&id.as_u64()?));
            if let Some(waiting) = waiting {
                let _ = waiting.send(message);
            }
            return;
        }
        let threads = self.threads.borrow();
        match (message["params"]["threadId"].as_str().and_then(|t| threads.get(t)), id) {
            (Some(reader), _) => drop(reader.send(message)),
            // It asks for something outside any turn.
            (None, Some(id)) => {
                if let Some(replies) = replies.upgrade() {
                    let _ = replies.send(line(&refusal(&id)));
                }
            }
            (None, None) => {}
        }
    }
}

pub fn refusal(id: &Value) -> Value {
    json!({"id": id, "error": {"code": -32601, "message": "not supported by Dardo"}})
}

/// The last lines a program wrote, when it ends.
async fn last_lines(errors: ChildStderr) -> String {
    let mut lines = BufReader::new(errors).split(b'\n');
    let mut last = VecDeque::new();
    while let Ok(Some(line)) = lines.next_segment().await {
        if last.len() == 3 {
            last.pop_front();
        }
        last.push_back(String::from_utf8_lossy(&line).trim_end().to_owned());
    }
    Vec::from(last).join(" | ")
}

#[cfg(all(test, unix))]
mod tests {
    use dardo_kernel::model::Cause;
    use dardo_language::ENGLISH;

    use super::*;
    use crate::codex::newest::Version;
    use crate::codex::problem::MAX_LAST_WORDS;
    use crate::program::Programs;
    use crate::testing::{Stub, until};

    fn launch() -> Launch {
        Launch {
            args: vec!["app-server".into()],
            servers_off: vec![],
            version: Version::default(),
        }
    }

    fn codex(stub: &Stub) -> Program {
        let env = stub.env();
        let chosen = env.get("DARDO_CODEX_BIN");
        Programs::new(&env).find("codex", chosen).unwrap()
    }

    fn started(stub: &Stub) -> Server {
        Server::start(&codex(stub), &launch(), &stub.env().home()).unwrap()
    }

    #[tokio::test(flavor = "local")]
    async fn nobody_waits_for_one_that_stopped() {
        let stub = Stub::codex("");
        stub.set("exit 1");
        let server = started(&stub);
        until("it stops", || server.inbox.stopped.get().is_some()).await;
        assert!(server.listen("thr_1").recv().await.is_none());
        let error = server.request("thread/start", &json!({})).await.unwrap_err();
        assert_eq!(error.to_string(), "the Codex CLI stopped");
        assert!(!server.is_running(&codex(&stub), &launch()));
    }

    #[tokio::test(flavor = "local")]
    async fn no_half_of_a_key_is_left_where_its_last_words_are_cut() {
        let (stub, more) = (Stub::codex(""), "and so on ".repeat(38));
        stub.set(&format!(
            "echo 'Error: q8Zr2Lx9Wm4Tb7Vn3Kc6Yd1 is no key {more}' >&2; exit 1"
        ));
        let server = started(&stub);
        until("it stops", || server.inbox.stopped.get().is_some()).await;
        let why = server.inbox.stopped.get().unwrap();
        assert_eq!(why.chars().count(), MAX_LAST_WORDS);
        assert!(why.starts_with("[redacted] is no key and so on"), "{why}");
    }

    /// Before the first question, and when OpenAI says it later.
    #[tokio::test(flavor = "local")]
    async fn whoever_has_only_the_app_signs_in_there() {
        let stub = Stub::codex("");
        stub.set("account=null");
        let terminal = "Nobody is signed in to ChatGPT. Type “codex login” in a terminal and sign in.";
        let app = "Nobody is signed in to ChatGPT. Open the ChatGPT app and sign in.";
        for (codex, expected) in [(codex(&stub), terminal), (stub.in_the_app(), app)] {
            let launch = Launch::locked_down(&codex).await.unwrap();
            let server = Server::start(&codex, &launch, &stub.env().home()).unwrap();
            let first = server.prepare().await.unwrap_err();
            let gone = json!({"message": "x", "codexErrorInfo": "unauthorized"});
            for error in [first, server.problem("x", &gone, None)] {
                assert_eq!((error.cause, &*error.told(ENGLISH)), (Cause::SignedOut, expected));
            }
            // What else goes wrong is the same for both.
            let used_up = json!({"message": "x", "codexErrorInfo": "usageLimitExceeded"});
            let error = server.problem("x", &used_up, None);
            assert!(matches!(error.trouble(), Some(Trouble::NoMore { .. })), "{error}");
        }
    }

    /// It ends Dardo there, and is no word to Codex.
    #[tokio::test(flavor = "local")]
    async fn ctrl_c_in_a_terminal_does_not_reach_it() {
        let stub = Stub::codex("");
        let _server = started(&stub);
        let id = stub.wait_seen("pids", 1).await[0]
            .parse()
            .ok()
            .and_then(rustix::process::Pid::from_raw);
        assert_eq!(rustix::process::getpgid(id).ok(), id, "a group of its own");
    }
}

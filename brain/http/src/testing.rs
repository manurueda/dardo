//! A stub server on this computer: it answers in order and keeps what it was
//! sent. A real socket, so a test covers the whole way a request goes. It
//! runs on its own threads, so it also works under a paused clock.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

/// Discard, which no computer serves any more. The port of a server that is
/// gone may be the next test's.
const NOBODY: u16 = 9;

/// One scripted answer.
#[derive(Debug, Clone)]
pub struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    delay: Duration,
    last: Last,
}

/// What comes behind the body.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Last {
    /// That was all of it.
    End,
    /// More was to come, and the connection breaks.
    Break,
    /// More was to come, and nothing does.
    Nothing,
    /// The connection breaks, and nobody has said a word.
    Unsaid,
}

impl Answer {
    pub fn status(status: u16, body: impl Into<Vec<u8>>) -> Answer {
        Answer {
            status,
            headers: vec![],
            body: body.into(),
            delay: Duration::ZERO,
            last: Last::End,
        }
    }

    pub fn ok(body: impl Into<Vec<u8>>) -> Answer {
        Answer::status(200, body)
    }

    pub fn header(mut self, name: &str, value: &str) -> Answer {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn after(mut self, delay: Duration) -> Answer {
        self.delay = delay;
        self
    }

    /// The connection is gone before the end of the body.
    pub fn breaks_off(mut self) -> Answer {
        self.last = Last::Break;
        self
    }

    /// The connection is gone, and none of this was said: whoever was to answer is.
    pub fn hangs_up(mut self) -> Answer {
        self.last = Last::Unsaid;
        self
    }

    /// The body was to go on, and nothing more comes.
    pub fn stands_still(mut self) -> Answer {
        self.last = Last::Nothing;
        self
    }
}

/// As a server says it that speaks like OpenAI's.
impl Answer {
    /// Which models it has.
    pub fn models(ids: &[&str]) -> Answer {
        let all: Vec<Value> = ids.iter().map(|id| json!({ "id": id })).collect();
        Answer::ok(json!({ "data": all }).to_string())
    }

    /// These words of a model, and it had no more to say.
    pub fn words(words: &str) -> Answer {
        let all = json!({"choices": [{"delta": {"content": words}, "finish_reason": "stop"}]});
        Answer::ok(format!("data: {all}\n\ndata: [DONE]\n\n"))
    }
}

#[derive(Debug, Clone)]
pub struct Received {
    pub method: String,
    pub path: String,
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Received {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Of its headers, as they came.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.headers.iter().map(|(name, _)| name.as_str())
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
}

#[derive(Default)]
struct State {
    answers: VecDeque<Answer>,
    requests: Vec<Received>,
}

pub struct StubServer {
    port: u16,
    state: Arc<Mutex<State>>,
}

impl StubServer {
    /// Without answers nobody listens: a server that is not there.
    pub fn start(answers: impl IntoIterator<Item = Answer>) -> StubServer {
        let state = Arc::new(Mutex::new(State {
            answers: answers.into_iter().collect(),
            requests: vec![],
        }));
        if lock(&state).answers.is_empty() {
            return StubServer { port: NOBODY, state };
        }
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let port = listener.local_addr().expect("a bound socket").port();
        let shared = state.clone();
        thread::spawn(move || {
            for socket in listener.incoming().flatten() {
                let state = shared.clone();
                thread::spawn(move || serve(socket, &state));
            }
        });
        StubServer { port, state }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    pub fn requests(&self) -> Vec<Received> {
        lock(&self.state).requests.clone()
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// Until the client closes the connection or the script ends.
fn serve(socket: TcpStream, state: &Mutex<State>) -> Option<()> {
    let mut socket = BufReader::new(socket);
    loop {
        let request = read_request(&mut socket)?;
        let answer = {
            let mut state = lock(state);
            state.requests.push(request);
            state.answers.pop_front()?
        };
        thread::sleep(answer.delay);
        if answer.last == Last::Unsaid {
            return None;
        }
        let missing = usize::from(answer.last != Last::End);
        let mut head = format!(
            "HTTP/1.1 {} Stub\r\ncontent-length: {}\r\n",
            answer.status,
            answer.body.len() + missing
        );
        for (name, value) in &answer.headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        let to = socket.get_mut();
        to.write_all(&[head.as_bytes(), &answer.body].concat()).ok()?;
        if answer.last == Last::Break {
            return None;
        }
    }
}

fn read_request(socket: &mut impl BufRead) -> Option<Received> {
    let first = read_line(socket)?;
    let mut words = first.split_whitespace();
    let (method, path) = (words.next()?.to_owned(), words.next()?.to_owned());
    let mut headers = vec![];
    while let Some((name, value)) = read_line(socket)?.split_once(':') {
        headers.push((name.trim().to_owned(), value.trim().to_owned()));
    }
    let mut request = Received {
        method,
        path,
        headers,
        body: vec![],
    };
    let length = request
        .header("content-length")
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    request.body = vec![0; length];
    socket.read_exact(&mut request.body).ok()?;
    Some(request)
}

/// `None` at the end of the stream.
fn read_line(socket: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    socket.read_line(&mut line).ok().filter(|n| *n > 0)?;
    Some(line)
}

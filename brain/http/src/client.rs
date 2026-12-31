//! Requests over pooled connections.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use async_stream::try_stream;
use dardo_kernel::config::is_loopback_url;
use dardo_kernel::model::StreamTiming;
use futures_util::{Stream, TryStreamExt, pin_mut};
use reqwest::{Client, ClientBuilder, RequestBuilder, Response, redirect::Policy};
use serde::Serialize;
use serde_json::Value;
use tokio::time::{Instant, timeout_at};
use url::Url;

use crate::error::{HttpError, Problem, seconds};
use crate::events::{EventParser, LINES};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// A program on this computer takes a connection at once. Where there is none, a Mac says that
/// at once, too, and Windows after about two seconds.
const LOCAL_CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
/// Between two pieces of a reply, the first one included.
const READ_TIMEOUT: Duration = Duration::from_secs(60);
/// A model server on this computer may need minutes to read a screenshot
/// before its first word. Nothing is billed and nothing leaves the machine;
/// the task's own time limit still ends a run that takes too long.
const LOCAL_READ_TIMEOUT: Duration = Duration::from_secs(300);
/// From its first word to its last. Whoever still goes on then has no end, by a fault or to do harm: a model at home
/// that writes two words a second has said all that it may by then.
const WHOLE_ANSWER: Duration = Duration::from_secs(30 * 60);
/// In bytes. The longest are lists of all the models of a service, of some megabytes.
const LONGEST_ANSWER: usize = 32 * 1024 * 1024;
const USER_AGENT: &str = "dardo";

#[derive(Debug)]
pub struct Request<'a, P: ?Sized = Value> {
    pub url: &'a str,
    pub headers: &'a [(&'a str, String)],
    /// Written straight into the body. A type of its own instead of a `Value`
    /// saves a copy of every text and screenshot in it.
    pub payload: &'a P,
    /// For the whole answer, on top of the client's own limits.
    pub timeout: Option<Duration>,
}

impl<P: ?Sized> Clone for Request<'_, P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P: ?Sized> Copy for Request<'_, P> {}

/// A key as the header `authorization` takes it.
pub fn bearer(key: &str) -> String {
    format!("Bearer {key}")
}

/// Cheap to clone: clones share the pooled connections.
#[derive(Debug, Clone)]
pub struct Http {
    services: Client,
    /// The same with the patience of `local`. It is made for the first model that is to think much.
    patient: Arc<OnceLock<Client>>,
    is_patient: bool,
    /// For servers on this computer: more patience, and never through a proxy.
    local: Client,
    /// Without HTTP/2, which shares a connection between requests and so can
    /// never hand it over.
    upgrades: Client,
}

fn client(connect: Duration, read: Duration) -> ClientBuilder {
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(connect)
        .read_timeout(read)
        // A redirect could carry a key or a screenshot to another host.
        .redirect(Policy::none())
}

impl Http {
    pub fn new() -> Http {
        Http {
            services: client(CONNECT_TIMEOUT, READ_TIMEOUT)
                .build()
                .expect("the TLS library starts"),
            patient: Arc::default(),
            is_patient: false,
            upgrades: client(CONNECT_TIMEOUT, READ_TIMEOUT)
                .http1_only()
                .build()
                .expect("the TLS library starts"),
            local: client(LOCAL_CONNECT_TIMEOUT, LOCAL_READ_TIMEOUT)
                .no_proxy()
                .build()
                .expect("the TLS library starts"),
        }
    }

    /// For a model that is to think much: its service may say nothing for minutes meanwhile.
    pub fn patient(&self) -> Http {
        let patient = client(CONNECT_TIMEOUT, LOCAL_READ_TIMEOUT);
        let patient = || patient.build().expect("the TLS library starts");
        Http {
            services: self.patient.get_or_init(patient).clone(),
            is_patient: true,
            ..self.clone()
        }
    }

    fn client(&self, url: &str) -> &Client {
        if is_loopback_url(url) {
            &self.local
        } else {
            &self.services
        }
    }

    /// How long it waits for the next piece of an answer from there, the first one
    /// included.
    pub fn patience(&self, url: &str) -> Duration {
        if self.is_patient || is_loopback_url(url) {
            LOCAL_READ_TIMEOUT
        } else {
            READ_TIMEOUT
        }
    }

    /// A POST for bodies that are not JSON, such as audio in a form.
    pub fn post(&self, url: &str) -> RequestBuilder {
        self.client(url).post(url)
    }

    pub fn get(&self, url: &str) -> RequestBuilder {
        self.client(url).get(url)
    }

    /// The request that turns its connection into something else, such as a
    /// WebSocket. The answer to it is that connection ([`Response::upgrade`]).
    pub fn upgrade(&self, url: &str) -> RequestBuilder {
        let client = if is_loopback_url(url) {
            &self.local
        } else {
            &self.upgrades
        };
        client.get(url)
    }

    /// The answer to any request, or the error a status of 400 and up means.
    pub async fn send(&self, request: RequestBuilder) -> Result<Response, HttpError> {
        let (client, request) = request.build_split();
        let request = request.map_err(|_| HttpError::new(Problem::Unusable, "the request could not be built"))?;
        let host = host_of(request.url());
        let answer = client
            .execute(request)
            .await
            .map_err(|e| HttpError::transport(&host, &e))?;
        let code = answer.status().as_u16();
        if code < 400 {
            return Ok(answer);
        }
        let retry_after = answer
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(seconds);
        Err(HttpError::status(&host, code, retry_after, &whole(answer).await?))
    }

    async fn open<P: Serialize + ?Sized>(&self, request: Request<'_, P>) -> Result<Response, HttpError> {
        let mut post = self.post(request.url).json(request.payload);
        for (name, value) in request.headers {
            post = post.header(*name, value);
        }
        if let Some(limit) = request.timeout {
            post = post.timeout(limit);
        }
        let answer = self.send(post).await?;
        if answer.status().is_redirection() {
            let host = host_of(answer.url());
            let why = format!("{host} sends on to another address, and nothing goes there");
            return Err(HttpError::new(Problem::Unusable, why));
        }
        Ok(answer)
    }

    pub async fn post_json<P: Serialize + ?Sized>(&self, request: Request<'_, P>) -> Result<Value, HttpError> {
        json_body(self.open(request).await?).await
    }

    /// Each event's JSON object as it arrives. Dropping the stream closes the
    /// request. Whether `[DONE]` stood at the end is in `timing`: some say no more
    /// than that of a reply that is whole.
    pub fn events<'a, P: Serialize + ?Sized>(
        &'a self,
        request: Request<'a, P>,
        timing: &'a StreamTiming,
    ) -> impl Stream<Item = Result<Value, HttpError>> + 'a {
        try_stream! {
            let answer = self.open(request).await?;
            timing.mark_headers();
            let host = host_of(answer.url());
            let kind = content_type(&answer);
            let body = pieces(&host, answer.bytes_stream().map_err(|e| HttpError::transport(&host, &e)));
            pin_mut!(body);
            let mut parser = EventParser::of(&kind);
            while !parser.is_done() {
                let Some(piece) = body.try_next().await? else { break };
                for event in parser.push(&piece) {
                    yield event;
                }
            }
            for event in parser.finish() {
                yield event;
            }
            timing.said_done.set(parser.is_done());
            // A page, or a list. Whoever says that events come and sends none has
            // broken off, and whoever reads them misses their end.
            if !parser.saw_data() && !is_of_events(&kind) {
                let why = format!("{host} sent no stream events (reply type {kind})");
                Err(HttpError::new(Problem::Unusable, why))?;
            }
        }
    }
}

impl Default for Http {
    fn default() -> Http {
        Http::new()
    }
}

pub async fn json_body(answer: Response) -> Result<Value, HttpError> {
    let host = host_of(answer.url());
    serde_json::from_slice(&whole(answer).await?)
        .map_err(|_| HttpError::new(Problem::Unusable, format!("{host} sent a reply that is not JSON")))
}

async fn whole(answer: Response) -> Result<Vec<u8>, HttpError> {
    let host = host_of(answer.url());
    let body = pieces(
        &host,
        answer.bytes_stream().map_err(|e| HttpError::transport(&host, &e)),
    );
    pin_mut!(body);
    let mut all = vec![];
    while let Some(piece) = body.try_next().await? {
        all.extend_from_slice(&piece);
    }
    Ok(all)
}

/// What comes of an answer, up to where any answer has ended.
fn pieces<P: AsRef<[u8]>>(
    host: &str,
    body: impl Stream<Item = Result<P, HttpError>>,
) -> impl Stream<Item = Result<P, HttpError>> {
    try_stream! {
        let ends = Instant::now() + WHOLE_ANSWER;
        let mut size = 0;
        pin_mut!(body);
        loop {
            let late = |_| HttpError::new(Problem::TimedOut, format!("{host} came to no end"));
            let Some(piece) = timeout_at(ends, body.try_next()).await.map_err(late)?? else { break };
            size += piece.as_ref().len();
            if size > LONGEST_ANSWER {
                Err(HttpError::new(Problem::Unusable, format!("{host} sent more than an answer can be")))?;
            }
            yield piece;
        }
    }
}

fn host_of(url: &Url) -> String {
    url.host_str().unwrap_or("the server").to_owned()
}

fn content_type(answer: &Response) -> String {
    let whole = answer
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let kind = whole.split(';').next().unwrap_or("").trim();
    if kind.is_empty() {
        "no content type".into()
    } else {
        kind.to_owned()
    }
}

/// The type of an answer says that events are to come.
fn is_of_events(kind: &str) -> bool {
    kind == "text/event-stream" || kind == LINES
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::testing::{Answer, StubServer};
    use futures_util::{StreamExt, stream};
    use reqwest::dns::{Name, Resolve, Resolving};
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn read_events(server: &StubServer, timing: &StreamTiming) -> Result<Vec<Value>, HttpError> {
        let http = Http::new();
        let url = server.url("/v1/chat");
        let request = Request {
            url: &url,
            headers: &[],
            payload: &json!({}),
            timeout: None,
        };
        let events = http.events(request, timing);
        futures_util::pin_mut!(events);
        let mut out = vec![];
        while let Some(event) = events.next().await {
            out.push(event?);
        }
        assert!(timing.headers().is_some());
        Ok(out)
    }

    #[tokio::test]
    async fn streams_events_and_sends_what_it_was_given() {
        let server = StubServer::start([Answer::ok("data: {\"n\": 1}\n\ndata: [DONE]\n\n")]);
        let events = read_events(&server, &StreamTiming::start()).await;
        assert_eq!(events.unwrap(), [json!({"n": 1})]);
        let sent = &server.requests()[0];
        assert_eq!((sent.path.as_str(), sent.json()), ("/v1/chat", json!({})));
        assert_eq!(sent.header("user-agent"), Some("dardo"));
    }

    /// Of the last request, where several have one timing.
    #[tokio::test]
    async fn whether_done_stood_at_the_end_is_handed_on() {
        let one = "data: {\"n\": 1}\n\n";
        let server = StubServer::start([Answer::ok(format!("{one}data: [DONE]")), Answer::ok(one)]);
        let timing = StreamTiming::start();
        for said_done in [true, false] {
            assert_eq!(read_events(&server, &timing).await.unwrap(), [json!({"n": 1})]);
            assert_eq!(timing.said_done.get(), said_done);
        }
    }

    #[tokio::test]
    async fn a_reply_without_events_is_an_error() {
        let answer = |body: &str, kind| StubServer::start([Answer::ok(body).header("content-type", kind)]);
        let timing = StreamTiming::start();
        let page = answer("{}", "application/json; x=1");
        let e = read_events(&page, &timing).await.unwrap_err();
        assert_eq!(
            e.to_string(),
            "127.0.0.1 sent no stream events (reply type application/json)"
        );
        // These said that some come, so it is no page.
        for (body, kind) in [
            (": keepalive\n\n", "text/event-stream; charset=utf-8"),
            ("", "application/x-ndjson"),
        ] {
            let events = read_events(&answer(body, kind), &timing).await;
            assert_eq!((events, timing.said_done.get()), (Ok(vec![]), false), "{kind}");
        }
    }

    #[tokio::test]
    async fn an_error_status_keeps_its_message_and_wait() {
        let body = r#"{"error": {"message": "slow down"}}"#;
        let server = StubServer::start([Answer::status(429, body).header("retry-after", "3")]);
        let url = server.url("/x");
        let request = Request {
            url: &url,
            headers: &[],
            payload: &json!({}),
            timeout: None,
        };
        let e = Http::new().post_json(request).await.unwrap_err();
        assert_eq!(
            e.problem,
            Problem::Status {
                code: 429,
                retry_after: Some(3.0)
            }
        );
        assert_eq!(e.to_string(), "HTTP 429 from 127.0.0.1: slow down");
    }

    /// It would hold a task for ever, or fill the memory.
    #[tokio::test(start_paused = true)]
    async fn an_answer_that_comes_to_no_end_is_left() {
        let read = async |seconds, bytes: usize, times| {
            let body = stream::repeat(()).take(times).then(|()| async move {
                tokio::time::sleep(Duration::from_secs(seconds)).await;
                Ok(vec![b' '; bytes])
            });
            let (pieces, started) = (pieces("far.example", body), Instant::now());
            pin_mut!(pieces);
            let mut size = 0;
            loop {
                match pieces.try_next().await {
                    Ok(Some(piece)) => size += piece.len(),
                    end => return (size, started.elapsed().as_secs() / 60, end.err().map(|e| e.to_string())),
                }
            }
        };
        let (no_end, too_much) = (
            "far.example came to no end",
            "far.example sent more than an answer can be",
        );
        assert_eq!(read(70, 1, 100).await, (25, 30, Some(no_end.into())));
        assert_eq!(read(0, 1 << 20, 100).await, (LONGEST_ANSWER, 0, Some(too_much.into())));
        assert_eq!(read(70, 1, 25).await, (25, 29, None), "a slow one is read whole");
    }

    #[tokio::test]
    async fn however_it_is_read_it_has_a_longest_size() {
        let sends = |status| Answer::status(status, vec![b' '; LONGEST_ANSWER + 1]);
        let server = StubServer::start([sends(200), sends(500), sends(200).header("content-type", LINES)]);
        let url = server.url("/x");
        let request = Request {
            url: &url,
            headers: &[],
            payload: &json!({}),
            timeout: None,
        };
        let http = Http::new();
        let too_much = "127.0.0.1 sent more than an answer can be";
        for what in ["an answer", "an error"] {
            let e = http.post_json(request).await.unwrap_err();
            assert_eq!(e.to_string(), too_much, "{what}");
        }
        let e = read_events(&server, &StreamTiming::start()).await.unwrap_err();
        assert_eq!(e.to_string(), too_much);
    }

    #[tokio::test]
    async fn a_redirect_is_not_followed() {
        let other = StubServer::start([Answer::ok("{}")]);
        let server = StubServer::start([Answer::status(302, "").header("location", &other.url("/"))]);
        let url = server.url("/x");
        let request = Request {
            url: &url,
            headers: &[],
            payload: &json!({}),
            timeout: None,
        };
        let e = Http::new().post_json(request).await.unwrap_err();
        assert_eq!(e.problem, Problem::Unusable);
        assert!(e.to_string().contains("sends on to another address"), "{e}");
        assert!(other.requests().is_empty());
    }

    #[tokio::test]
    async fn says_when_nobody_answers_or_the_answer_is_late() {
        let http = Http::new();
        let ask = |url: String, timeout| {
            let http = http.clone();
            async move {
                http.post_json(Request {
                    url: &url,
                    headers: &[],
                    payload: &json!({}),
                    timeout,
                })
                .await
                .unwrap_err()
            }
        };
        let gone = StubServer::start([]).url("/x");
        assert_eq!(ask(gone, None).await.problem, Problem::Unreachable);
        let slow = StubServer::start([Answer::ok("{}").after(Duration::from_secs(5))]);
        assert_eq!(
            ask(slow.url("/x"), Some(Duration::from_millis(50))).await.problem,
            Problem::TimedOut
        );
    }

    /// Nobody ever hears from it where somebody is.
    struct Nowhere;

    impl Resolve for Nowhere {
        fn resolve(&self, _: Name) -> Resolving {
            Box::pin(std::future::pending())
        }
    }

    #[tokio::test(start_paused = true)]
    async fn who_does_not_even_take_a_connection_in_time_is_not_there() {
        let client = Client::builder().no_proxy().connect_timeout(CONNECT_TIMEOUT);
        let client = client.dns_resolver(Arc::new(Nowhere)).build().unwrap();
        let e = client.get("http://far.example/").send().await.unwrap_err();
        assert!(e.is_timeout(), "{e:?}");
        let e = HttpError::transport("far.example", &e);
        assert_eq!(e.problem, Problem::Unreachable);
        assert_eq!(e.to_string(), "far.example could not be reached");
    }

    #[test]
    fn a_server_on_this_computer_gets_more_patience() {
        let http = Http::new();
        for (http, expected) in [(http.patient(), [5, 5]), (http, [5, 1])] {
            let minutes = |url| http.patience(url).as_secs() / 60;
            let waits = ["http://localhost:8000/v1", "https://api.example/v1"].map(minutes);
            assert_eq!(waits, expected);
        }
    }

    #[tokio::test]
    async fn a_connection_can_become_something_else() {
        let switch = Answer::status(101, "")
            .header("connection", "upgrade")
            .header("upgrade", "echo");
        let server = StubServer::start([switch, Answer::ok("raw")]);
        let http = Http::new();
        let request = http
            .upgrade(&server.url("/live"))
            .header("connection", "upgrade")
            .header("upgrade", "echo");
        let answer = http.send(request).await.unwrap();
        assert_eq!(answer.status().as_u16(), 101);
        let mut raw = answer.upgrade().await.unwrap();
        // From here on nothing stands between the two ends.
        raw.write_all(b"HELLO there\r\n\r\n").await.unwrap();
        let mut heard = [0; 19];
        raw.read_exact(&mut heard).await.unwrap();
        assert_eq!(&heard, b"HTTP/1.1 200 Stub\r\n");
        let asked: Vec<_> = server.requests().into_iter().map(|r| (r.method, r.path)).collect();
        assert_eq!(
            asked,
            [("GET".into(), "/live".into()), ("HELLO".into(), "there".into())]
        );
    }

    #[test]
    fn reads_only_seconds_to_wait() {
        assert_eq!(seconds(" 1.5 "), Some(1.5));
        for bad in ["", "-1", "inf", "NaN", "Wed, 21 Oct 2026 07:28:00 GMT"] {
            assert_eq!(seconds(bad), None, "{bad}");
        }
    }
}

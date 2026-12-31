//! A model behind an address: one POST per turn, the reply as events.

use std::cell::Cell;

use async_stream::try_stream;
use dardo_http::{Http, HttpError, Problem, Request, bearer, error_text};
use dardo_kernel::config::Access;
use dardo_kernel::model::Cause;
use dardo_kernel::redact::redact_provider_text;
use dardo_kernel::{LimitsNow, ModelError, StreamTiming};
use dardo_providers::{Provider, Trouble, Where};
use dardo_text::text::prefix;
use futures_util::{Stream, StreamExt, TryStreamExt};
use serde::Serialize;
use serde_json::Value;

use crate::meant::{Meant, is_against_their_rules};
use crate::thoughts::{Thoughts, WasAThought};

/// So much of an error in the middle of a reply is shown.
const MAX_ERROR: usize = 200;

/// What the word means that a service gives for the end of a reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The model had no more to say.
    Whole,
    /// It is as long as it may be.
    TooLong,
    /// They do not answer to that.
    Refused,
    /// Something went wrong where the model is.
    BrokeOff,
}

pub struct Endpoint {
    http: Http,
    provider: Provider,
    model: String,
    /// The model as the settings name it, `vendor:model`.
    name: String,
    /// As the settings have it.
    address: String,
    url: String,
    headers: Vec<(&'static str, String)>,
    has_key: bool,
    /// The service needs one, so it is not asked.
    no_key: Option<ModelError>,
    choose_in: Where,
    limits: LimitsNow,
}

impl Endpoint {
    /// `path`: where the protocol asks a model, after the address of whoever
    /// speaks it.
    pub fn new(http: &Http, provider: &Provider, model: &str, access: Access<'_>, path: &str) -> Endpoint {
        let choose_in = access.choose_in;
        let (key, no_key) = match access.key {
            Ok(key) => (key, None),
            Err(missing) => {
                let e = ModelError::other(missing.to_string());
                (None, Some(e.means(missing.trouble(choose_in))))
            }
        };
        Endpoint {
            http: http.clone(),
            provider: *provider,
            model: model.into(),
            name: format!("{}:{model}", provider.id),
            url: format!("{}{path}", access.address),
            address: access.address,
            headers: key.map(|key| key_header(provider, key)).into_iter().collect(),
            has_key: key.is_some(),
            no_key,
            choose_in,
            limits: access.limits,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Who answers, as people know them.
    pub fn whose(&self) -> &'static str {
        self.provider.name
    }

    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Endpoint {
        self.headers.push((name, value.into()));
        self
    }

    /// Asked there, and not behind the address that the user knows.
    pub fn asked_at(self, url: String) -> Endpoint {
        Endpoint { url, ..self }
    }

    /// Whether `[DONE]` stood at the end is in `timing`.
    pub fn events<'a, P: Serialize>(
        &'a self,
        payload: &'a P,
        timing: &'a StreamTiming,
    ) -> impl Stream<Item = Result<Value, ModelError>> + 'a {
        try_stream! {
            if let Some(e) = &self.no_key {
                Err(e.clone())?;
            }
            let request = Request { url: &self.url, headers: &self.headers, payload, timeout: None };
            for await event in self.http.events(request, timing) {
                yield event.map_err(|e| self.failed(e, timing.first_token().is_some()))?;
            }
        }
    }

    /// The whole answer at once.
    pub async fn answer<P: Serialize>(&self, payload: &P) -> Result<Value, ModelError> {
        if let Some(e) = &self.no_key {
            return Err(e.clone());
        }
        let request = Request {
            url: &self.url,
            headers: &self.headers,
            payload,
            timeout: None,
        };
        self.http.post_json(request).await.map_err(|e| self.failed(e, false))
    }

    /// Of a reply that ended before they said that it was over. Its whole lines count, and
    /// whoever asked goes on from there, as after a connection that was lost.
    pub fn broke_off(&self, message: impl AsRef<str>) -> ModelError {
        ModelError::network(message).means(Trouble::BrokeOff { of: self.whose() })
    }

    /// Its address and its model. Under both stands what is known of its replies.
    pub fn place(&self) -> (String, String) {
        (self.address.clone(), self.model.clone())
    }

    /// Of its next reply.
    pub fn thoughts(&self) -> Thoughts {
        Thoughts::of(&self.address, &self.model)
    }

    /// What of this `piece` of a reply is for others. An error: so far all was a thought, and it
    /// went out. The next one is held back until that is known.
    pub fn said(&self, thoughts: &mut Thoughts, piece: &str, timing: &StreamTiming) -> Result<String, ModelError> {
        let text = thoughts.without(piece);
        timing.thought_aloud.set(text.is_err() || thoughts.ended_alone());
        text.map_err(|WasAThought| self.broke_off(format!("{}: the reply was a thought so far", self.whose())))
    }

    /// Nothing more came, and nothing said that this was all.
    pub fn ended_too_early(&self) -> ModelError {
        self.broke_off(format!("{}: the stream ended too early", self.whose()))
    }

    /// They do not answer to that, and this is their word for it.
    pub fn refused(&self, word: &str) -> ModelError {
        ModelError::refused(Some(&format!("{}: {}", self.whose(), shown(word))))
    }

    /// What a reply is that ended with this word of theirs. An error: it is not whole.
    pub fn ended(&self, ending: Ending, word: &str, timing: &StreamTiming) -> Result<(), ModelError> {
        match ending {
            Ending::Whole => Ok(()),
            Ending::TooLong => {
                timing.truncated.set(true);
                Ok(())
            }
            Ending::Refused => Err(self.refused(word)),
            Ending::BrokeOff => {
                let why = format!("{}: the reply ended with {}", self.whose(), shown(word));
                Err(self.broke_off(why))
            }
        }
    }

    /// With what is known of it besides its words. `has_begun`: they had written something
    /// by then.
    fn failed(&self, e: HttpError, has_begun: bool) -> ModelError {
        let trouble = match e.problem {
            Problem::Network | Problem::TimedOut if has_begun => return self.broke_off(e.to_string()),
            Problem::TimedOut => Some(Trouble::Slow {
                of: self.whose(),
                minutes: self.http.patience(&self.url).as_secs().div_ceil(60),
            }),
            Problem::Unreachable => Some(self.provider.away(&self.address)),
            // A page of a website, or a list of something.
            Problem::Unusable if self.is_where_they_say() => Some(self.bad_address()),
            _ => None,
        };
        let e = ModelError::from(e);
        match trouble {
            Some(trouble) => e.means(trouble),
            None => e,
        }
    }

    /// The user said the address. Where everybody finds somebody, it is right.
    fn is_where_they_say(&self) -> bool {
        self.provider.is_their_own() || self.provider.address() != Some(&*self.address)
    }

    /// A reply whose error says what stands in the way, where that is known. Whatever is
    /// asked another way after an error has to be inside.
    pub fn explained<'a, T>(
        &'a self,
        reply: impl Stream<Item = Result<T, ModelError>> + 'a,
    ) -> impl Stream<Item = Result<T, ModelError>> + 'a {
        let reply = reply.map_err(move |e| self.explain(e));
        reply.inspect(move |came| self.limits.another(came))
    }

    fn explain(&self, e: ModelError) -> ModelError {
        // That a reply made no sense to the server is nobody's setting.
        if e.trouble().is_some() || e.unreadable_reply() {
            return e;
        }
        let (code, wait) = match e.cause {
            Cause::Status { code, retry_after } => (Some(code), retry_after.filter(|wait| wait.is_finite())),
            Cause::Other => (None, None),
            Cause::Network | Cause::TimedOut | Cause::Refused | Cause::SignedOut => return e,
        };
        let said = e.to_string();
        if is_against_their_rules(without_server(&said)) {
            return ModelError::refused(Some(&said));
        }
        match Meant::of(code, without_server(&said)) {
            Some(meant) => e.means(self.trouble(meant, wait)),
            // Such as a country that they do not serve, or a key that the user left with ngrok.ai
            // for a maker. The one that Dardo has would be known by now.
            None if matches!(code, Some(401 | 403)) => ModelError::other(said),
            None => e,
        }
    }

    /// `wait`: seconds until they answer again, if they said it.
    fn trouble(&self, meant: Meant, wait: Option<f64>) -> Trouble {
        match meant {
            Meant::Key if !self.has_key => self.provider.no_key(self.choose_in),
            Meant::Limit => Trouble::NoMore {
                of: self.provider.name,
                wait: wait.map(|seconds| seconds.ceil() as u64),
            },
            Meant::Address if self.is_where_they_say() => self.bad_address(),
            _ => meant.trouble(&self.provider, &self.model, self.choose_in),
        }
    }

    fn bad_address(&self) -> Trouble {
        Trouble::BadAddress {
            of: self.provider.name,
            address: self.address.clone(),
        }
    }
}

/// How a key goes to a provider.
pub fn key_header(provider: &Provider, key: &str) -> (&'static str, String) {
    match provider.key.and_then(|key| key.header) {
        Some(own) => (own, key.to_owned()),
        None => ("authorization", bearer(key)),
    }
}

/// What was said in "HTTP 401 from api.example: no key", without the name of the
/// server, which can be any word.
pub fn without_server(error: &str) -> &str {
    error.split_once(": ").map_or(error, |(_, said)| said)
}

/// What a service says of an error in the middle of a reply. It is scrubbed
/// before it is cut, so a key is never left half visible.
pub fn shown(error: &str) -> String {
    prefix(&redact_provider_text(error), MAX_ERROR).to_owned()
}

/// The same of an error that comes as JSON: its message and its code, or all
/// there is when it has none.
pub fn told(error: &Value) -> String {
    prefix(&error_text(error.to_string().as_bytes()), MAX_ERROR).to_owned()
}

/// Their word for the end of a reply. Until there is one some write nothing there, and
/// some an empty text.
pub fn reason(word: &Value) -> Option<&str> {
    word.as_str().filter(|word| !word.is_empty())
}

/// Keeps a token count when `usage` has one. Some services tell it in parts.
pub fn count(tokens: &Cell<Option<u64>>, usage: &Value, parts: &[&str]) {
    let parts = parts.iter().filter_map(|part| usage[part].as_u64());
    if let Some(all) = parts.reduce(u64::saturating_add) {
        tokens.set(Some(all));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::UsedUp;
    use dardo_providers::find;
    use futures_util::future::join;
    use serde_json::json;

    use super::*;
    use crate::testing::{lines, made, reply_to, settings, stand_still, text_of, unended, until};

    /// Of each protocol. Whoever asked goes on from what it wrote until then.
    #[tokio::test]
    async fn a_reply_without_its_end_has_broken_off() {
        let delta = json!({"type": "text_delta", "text": "wait"});
        for (spec, key, of, piece, body) in [
            (
                "anthropic:m",
                "ANTHROPIC_API_KEY",
                "Anthropic",
                json!({"type": "content_block_delta", "delta": delta}),
                unended as fn(&[Value]) -> Answer,
            ),
            (
                "openai:m",
                "OPENAI_API_KEY",
                "OpenAI",
                json!({"type": "response.output_text.delta", "delta": "wait"}),
                unended,
            ),
            (
                "ollama:m",
                "OLLAMA_API_KEY",
                "Ollama",
                json!({"message": {"content": "wait"}, "done": false}),
                lines,
            ),
            (
                "groq:m",
                "GROQ_API_KEY",
                "Groq",
                json!({"choices": [{"delta": {"content": "wait"}}]}),
                unended,
            ),
            (
                "gemini:m",
                "GEMINI_API_KEY",
                "Gemini",
                json!({"candidates": [{"content": {"parts": [{"text": "wait"}]}}]}),
                unended,
            ),
        ] {
            let half = body(&[piece]);
            // The body ends well, or in the middle, or before the first word.
            for answer in [half.clone(), half.breaks_off(), body(&[])] {
                let server = StubServer::start([answer]);
                let model = made(spec, server.url("/v1"), &[(key, "k")]);
                let e = reply_to(&*model, "go", &[], &StreamTiming::start()).await.unwrap_err();
                assert_eq!(
                    (e.cause, e.trouble()),
                    (Cause::Network, Some(&Trouble::BrokeOff { of })),
                    "{e}"
                );
            }
        }
    }

    /// What goes on by itself waits for that, whoever thinks.
    #[tokio::test]
    async fn whoever_has_no_more_says_so_and_when_there_is() {
        for (spec, key, of) in [
            ("anthropic:m", "ANTHROPIC_API_KEY", "Anthropic"),
            ("openai:m", "OPENAI_API_KEY", "OpenAI"),
            ("ollama:m", "OLLAMA_API_KEY", "Ollama"),
            ("groq:m", "GROQ_API_KEY", "Groq"),
            ("gemini:m", "GEMINI_API_KEY", "Gemini"),
        ] {
            let no_more = Answer::status(429, "Rate limit reached").header("retry-after", "7200");
            let server = StubServer::start([no_more]);
            let config = settings(spec, server.url("/v1"), &[(key, "k")]);
            let model = crate::make(spec, &config, &Http::new()).unwrap();
            // The second time the connection breaks, and that says nothing of it.
            for _ in 0..2 {
                assert!(reply_to(&*model, "go", &[], &StreamTiming::start()).await.is_err());
                let used_up = config.limits.last_question().used_up;
                assert_eq!(used_up, Some(UsedUp::Other { of, wait: Some(7200) }));
            }
        }
        let server = StubServer::start([Answer::words("wait 1")]);
        let config = settings("vllm:m", server.url("/v1"), &[]);
        config.limits.answers(false);
        let model = crate::make("vllm:m", &config, &Http::new()).unwrap();
        assert_eq!(text_of(&*model, &[]).await, "wait 1");
        assert_eq!(config.limits.last_question().used_up, None);
    }

    /// Their connection is fine, and they do not read that they have to look at it.
    #[tokio::test(start_paused = true)]
    async fn whoever_says_nothing_for_long_is_slow_and_has_broken_off_if_it_had_begun() {
        let piece = json!({"choices": [{"delta": {"content": "wait"}}]});
        let of = "vLLM";
        for (answer, has_begun, cause, trouble) in [
            (
                Answer::ok("").after(Duration::from_secs(60)),
                false,
                Cause::TimedOut,
                Trouble::Slow { of, minutes: 5 },
            ),
            (
                unended(&[piece]).stands_still(),
                true,
                Cause::Network,
                Trouble::BrokeOff { of },
            ),
        ] {
            let (server, clock) = (StubServer::start([answer]), stand_still());
            let (model, timing) = (made("vllm:m", server.url("/v1"), &[]), StreamTiming::start());
            let time_passes = async {
                let is_asked = || server.requests().len() == 1 && timing.first_token().is_some() == has_begun;
                until("it has all that comes", is_asked).await;
                drop(clock);
            };
            let (reply, ()) = join(reply_to(&*model, "go", &[], &timing), time_passes).await;
            let e = reply.unwrap_err();
            assert_eq!((e.cause, e.trouble()), (cause, Some(&trouble)));
        }
    }

    /// The clients of OpenAI and of Anthropic wait for ten minutes. What was thought until then is paid for.
    #[cfg(unix)]
    #[tokio::test(start_paused = true)]
    async fn a_service_that_is_to_think_much_may_be_silent_for_five_minutes() {
        for (effort, minutes) in [("", 1), ("medium", 1), ("high", 5), ("xhigh", 5)] {
            let answer = Answer::ok("").after(Duration::from_secs(60));
            let (server, clock) = (StubServer::start([answer]), stand_still());
            // This computer by none of its names, which have five minutes in any case.
            let address = server.url("/v1").replace("127.0.0.1", "0.0.0.0");
            let vars = [("OPENAI_API_KEY", "k"), ("DARDO_ALLOW_CLEARTEXT_BASE_URL", "1")];
            let mut config = settings("openai:m", address, &vars);
            config.efforts.insert("openai".into(), effort.into());
            let model = crate::make("openai:m", &config, &Http::new()).unwrap();
            let (timing, began) = (StreamTiming::start(), tokio::time::Instant::now());
            let time_passes = async {
                until("it is asked", || server.requests().len() == 1).await;
                drop(clock);
            };
            let (reply, ()) = join(reply_to(&*model, "go", &[], &timing), time_passes).await;
            let slow = Trouble::Slow { of: "OpenAI", minutes };
            assert_eq!(reply.unwrap_err().trouble(), Some(&slow), "{effort}");
            assert_eq!(began.elapsed().as_secs() / 60, minutes, "{effort}");
        }
    }

    /// Everybody finds a service at its own address, so there it is the model.
    #[test]
    fn only_who_said_an_address_hears_that_it_is_wrong() {
        let groq = |address: Option<&str>| {
            let provider = find("groq").unwrap();
            let access = Access {
                address: address.or(provider.address()).unwrap().into(),
                key: Ok(Some("k")),
                choose_in: Where::Here,
                limits: LimitsNow::default(),
            };
            Endpoint::new(&Http::new(), provider, "m", access, "/chat/completions")
        };
        let trouble = |address, e: HttpError| {
            let groq = groq(address);
            groq.explain(groq.failed(e, false)).trouble().cloned()
        };
        let status = Problem::Status {
            code: 404,
            retry_after: None,
        };
        let gone = || HttpError::new(status, "HTTP 404 from there: 404 page not found");
        let page = || HttpError::new(Problem::Unusable, "there sent no stream events");
        let address = "https://proxy.example/groq";
        let bad = Trouble::BadAddress {
            of: "Groq",
            address: address.into(),
        };
        let no_model = Trouble::NoModel {
            of: "Groq",
            id: "groq",
            model: "m".into(),
            choose_in: Where::Here,
        };
        assert_eq!(trouble(None, gone()), Some(no_model));
        assert_eq!(trouble(Some(address), gone()), Some(bad.clone()));
        assert_eq!(trouble(None, page()), None, "a network in between");
        assert_eq!(trouble(Some(address), page()), Some(bad));
        let away = HttpError::new(Problem::Unreachable, "there could not be reached");
        let connection = Trouble::Unreached { of: "Groq" };
        assert_eq!(trouble(Some(address), away), Some(connection));
        let late = HttpError::new(Problem::TimedOut, "there did not answer in time");
        let slow = Trouble::Slow { of: "Groq", minutes: 1 };
        assert_eq!(trouble(Some(address), late), Some(slow));
    }

    /// At its own address.
    fn groq() -> Endpoint {
        let provider = find("groq").unwrap();
        let access = Access {
            address: provider.address().unwrap().into(),
            key: Ok(Some("k")),
            choose_in: Where::Here,
            limits: LimitsNow::default(),
        };
        Endpoint::new(&Http::new(), provider, "m", access, "/chat/completions")
    }

    #[test]
    fn their_word_for_the_end_of_a_reply_is_for_the_log() {
        let timing = StreamTiming::start();
        for (ending, word, says) in [
            (Ending::Whole, "stop", None),
            (Ending::TooLong, "length", None),
            (
                Ending::Refused,
                "content_filter",
                Some("The model gave no answer: Groq: content_filter"),
            ),
            (Ending::BrokeOff, "abort", Some("Groq: the reply ended with abort")),
        ] {
            timing.truncated.set(false);
            let why = groq().ended(ending, word, &timing).err().map(|e| e.to_string());
            assert_eq!(why.as_deref(), says, "{word}");
            assert_eq!(timing.truncated.get(), ending == Ending::TooLong, "{word}");
        }
    }

    #[test]
    fn how_long_to_wait_is_in_whole_seconds() {
        let groq = groq();
        for (retry_after, wait) in [
            (Some(61.2), Some(62)),
            (Some(0.0), Some(0)),
            (Some(f64::INFINITY), None),
            (None, None),
        ] {
            let e = groq.explain(ModelError::status(429, retry_after, "HTTP 429 from there: slow down"));
            assert_eq!(e.trouble(), Some(&Trouble::NoMore { of: "Groq", wait }));
        }
    }

    #[test]
    fn a_key_where_an_error_is_cut_is_not_left_half_visible() {
        let before = "x ".repeat(95);
        let error = format!("{before}q8Zr2Lx9Wm4Tb7Vn3Kc6Yd1 is no key");
        assert_eq!(shown(&error), format!("{before}[redacted]"));
    }
}

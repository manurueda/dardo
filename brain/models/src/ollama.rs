//! Ollama's own API. In the one that it shares with others nobody can say how much room
//! a model gets: it has 4,096 tokens on most computers, and what does not fit is
//! left out without a word. What Dardo tells a model is longer than that.

use std::cell::Cell;
use std::mem;
use std::rc::Rc;

use async_stream::try_stream;
use dardo_http::Http;
use dardo_http::image::Base64;
use dardo_kernel::config::{Access, Env, is_loopback_url};
use dardo_kernel::model::Space;
use dardo_kernel::{Config, Frame, Model, ModelError, Role, StreamTiming, Turn};
use dardo_providers::Provider;
use futures_util::Stream;
use futures_util::future::LocalBoxFuture;
use futures_util::stream::LocalBoxStream;
use serde::Serialize;
use serde_json::Value;
use url::Url;

use crate::endpoint::{Endpoint, count, shown};
use crate::manners;
use crate::openai_compatible::space_of;
use crate::prompt::written;

const PORT: u16 = 11434;
/// In tokens: what Dardo tells it, a full conversation with three screenshots, and its
/// answer, as every other server is asked to have. Each of them takes memory, and many
/// computers have little.
const ROOM: u32 = 20_480;

pub struct Ollama {
    model: String,
    endpoint: Endpoint,
    space: Space,
    /// `None`: as the model does by itself.
    think: Option<Value>,
    /// What it is told in place of that, which it refused: the user chose for every model that they have there.
    instead: Cell<Option<bool>>,
}

/// Any server at this port of this computer is Ollama, whatever they call it.
pub fn is_at(address: &str) -> bool {
    is_at_port(address, PORT)
}

/// Whether the app of Ollama listens there once it is open: at that port, or at the one that they gave all apps. Any other
/// is that of a container, for which it does nothing.
pub fn opens_at(address: &str, env: &Env) -> bool {
    let given = |place: &str| {
        let host = place.split_once("://").map_or(place, |(_, host)| host);
        host.split('/').next()?.rsplit_once(':')?.1.parse().ok()
    };
    is_at_port(address, env.get("OLLAMA_HOST").and_then(given).unwrap_or(PORT))
}

fn is_at_port(address: &str, port: u16) -> bool {
    let there = Url::parse(address).ok().and_then(|url| url.port());
    is_loopback_url(address) && there == Some(port)
}

impl Ollama {
    pub fn new(http: &Http, provider: &Provider, model: &str, access: Access<'_>, config: &Config) -> Ollama {
        // That is where the other one is.
        let root = access.address.strip_suffix("/v1").unwrap_or(&access.address);
        let url = format!("{root}/api/chat");
        Ollama {
            model: model.into(),
            endpoint: Endpoint::new(http, provider, model, access, "").asked_at(url),
            space: space_of(model),
            think: thinking(provider, model, config),
            instead: Cell::new(None),
        }
    }

    fn body<'a>(&'a self, messages: Vec<Said<'a>>, max_tokens: u32) -> Body<'a> {
        let instead = self.instead.get().map(Value::Bool);
        let think = instead.or_else(|| self.think.clone());
        let thinks = think != Some(Value::Bool(false));
        Body {
            model: &self.model,
            messages,
            stream: true,
            think,
            options: Options {
                num_ctx: ROOM,
                num_predict: max_tokens + if thinks { manners::ROOM } else { 0 },
                temperature: 0.2,
            },
        }
    }

    /// Whether what it was told of thinking is what is wrong, and it can be told something else.
    fn is_told_less(&self, why: &ModelError) -> bool {
        let said = why.to_string();
        let less = if said.contains("does not support thinking") {
            false
        } else if said.contains("think value") {
            // Before its version 0.18 only very few of its models took a word for how much.
            true
        } else {
            return false;
        };
        self.instead.replace(Some(less)) != Some(less)
    }

    fn ask<'a>(&'a self, turn: Turn<'a>) -> impl Stream<Item = Result<String, ModelError>> + 'a {
        try_stream! {
            let mut is_asked = true;
            while mem::take(&mut is_asked) {
                for await piece in self.once(turn) {
                    match piece {
                        Err(why) if self.is_told_less(&why) => is_asked = true,
                        piece => yield piece?,
                    }
                }
            }
        }
    }

    fn once<'a>(&'a self, turn: Turn<'a>) -> impl Stream<Item = Result<String, ModelError>> + 'a {
        let timing = turn.timing;
        try_stream! {
            let body = self.body(written(turn.messages, Said::new), turn.max_tokens);
            let mut thoughts = self.endpoint.thoughts();
            for await event in self.endpoint.events(&body, timing) {
                let event = event?;
                if let Some(error) = event["error"].as_str() {
                    Err(ModelError::other(format!("{} error: {}", self.endpoint.whose(), shown(error))))?;
                }
                let is_done = event["done"] == true;
                let piece = event["message"]["content"].as_str().unwrap_or_default();
                let mut text = self.endpoint.said(&mut thoughts, piece, timing)?;
                if is_done {
                    text += &thoughts.rest(is_cut(&event));
                }
                if !text.is_empty() {
                    timing.mark_token();
                    yield text;
                }
                if is_done {
                    ended(&event, timing);
                    return;
                }
            }
            Err(self.endpoint.ended_too_early())?;
        }
    }
}

impl Model for Ollama {
    fn name(&self) -> &str {
        self.endpoint.name()
    }

    fn space(&self) -> Space {
        self.space
    }

    /// It reads the model from its disk, unless it did so in the last minutes.
    fn warm(&self) -> LocalBoxFuture<'_, Result<(), ModelError>> {
        Box::pin(async move {
            // With as much room as the requests: otherwise it would read it again for them.
            let reads = async || self.endpoint.answer(&self.body(vec![], 0)).await.map(drop);
            let mut read = reads().await;
            while read.as_ref().is_err_and(|why| self.is_told_less(why)) {
                read = reads().await;
            }
            read
        })
    }

    fn stream<'a>(&'a self, turn: Turn<'a>) -> LocalBoxStream<'a, Result<String, ModelError>> {
        Box::pin(self.endpoint.explained(self.ask(turn)))
    }
}

/// As the user chose it, or has it in the settings: most would think for seconds before
/// the first command.
fn thinking(provider: &Provider, model: &str, config: &Config) -> Option<Value> {
    let chosen = config.efforts.get(provider.id).map(|effort| effort.trim());
    let chosen = chosen.filter(|effort| !effort.is_empty() && !config.is_quick);
    let effort = chosen.unwrap_or(config.reasoning_effort.trim());
    if chosen.is_none() && !config.ollama_thinks(model) || effort == "none" {
        return Some(false.into());
    }
    (!effort.is_empty()).then(|| effort.into())
}

fn is_cut(event: &Value) -> bool {
    event["done_reason"] == "length"
}

fn ended(event: &Value, timing: &StreamTiming) {
    timing.truncated.set(is_cut(event));
    count(&timing.input_tokens, event, &["prompt_eval_count"]);
    count(&timing.cached_tokens, event, &["prompt_eval_cached_count"]);
    count(&timing.output_tokens, event, &["eval_count"]);
    timing.mark_done();
}

#[derive(Serialize)]
struct Body<'a> {
    model: &'a str,
    messages: Vec<Said<'a>>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    think: Option<Value>,
    options: Options,
}

#[derive(Serialize)]
struct Options {
    num_ctx: u32,
    num_predict: u32,
    temperature: f64,
}

#[derive(Serialize)]
struct Said<'a> {
    role: &'static str,
    content: &'a str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    images: Vec<Base64<'a>>,
}

impl<'a> Said<'a> {
    fn new(role: Role, content: &'a str, images: &'a [Rc<Frame>]) -> Said<'a> {
        Said {
            role: role.as_str(),
            content,
            images: images.iter().map(|frame| Base64(frame)).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::config::Think;
    use dardo_providers::Trouble;
    use serde_json::json;

    use super::*;
    use crate::testing::{counted, env, frame, lines, made, made_anew, reply_to, sent, settings, text_of};

    fn text(text: &str) -> Value {
        json!({"message": {"role": "assistant", "content": text}, "done": false})
    }

    fn done() -> Value {
        json!({"message": {"role": "assistant", "content": ""}, "done": true, "done_reason": "stop"})
    }

    fn at(server: &StubServer) -> Rc<dyn Model> {
        made("ollama:qwen3-vl:4b", server.url("/v1"), &[])
    }

    #[tokio::test]
    async fn a_screenshot_goes_with_room_for_all_that_was_said() {
        let last = json!({"message": {"content": ""}, "done": true, "done_reason": "length",
                          "prompt_eval_count": 7, "eval_count": 2});
        let server = StubServer::start([lines(&[text("click 1 "), text("2\n"), last])]);
        let (model, timing) = (at(&server), StreamTiming::start());
        assert_eq!((model.name(), model.space()), ("ollama:qwen3-vl:4b", Space::Norm1000));
        let pieces = reply_to(&*model, "go", &[frame(4, 2)], &timing).await.unwrap();
        assert_eq!(pieces, ["click 1 ", "2\n"]);
        assert_eq!(counted(&timing), (Some(7), None, Some(2)));
        assert!(timing.truncated.get() && timing.first_token().is_some() && timing.done().is_some());
        let request = &server.requests()[0];
        assert_eq!(request.path, "/api/chat");
        assert_eq!(
            request.json(),
            json!({
                "model": "qwen3-vl:4b",
                "messages": [
                    {"role": "system", "content": "SYS"},
                    {"role": "user", "content": "go", "images": ["/9hqcGVn"]},
                ],
                "stream": true,
                "think": false,
                "options": {"num_ctx": 20480, "num_predict": 800, "temperature": 0.2},
            })
        );
    }

    #[tokio::test]
    async fn it_is_loaded_with_the_room_that_the_requests_have() {
        let loaded = json!({"message": {"content": ""}, "done": true, "done_reason": "load"});
        let server = StubServer::start([Answer::ok(loaded.to_string())]);
        at(&server).warm().await.unwrap();
        let asked = &sent(&server)[0];
        assert_eq!(
            (&asked["messages"], &asked["options"]["num_ctx"]),
            (&json!([]), &json!(20480))
        );
        assert!(at(&StubServer::start([])).warm().await.is_err());
    }

    /// It is asked beside that address, and nobody reads that `/v1` is missing who has it.
    #[tokio::test]
    async fn what_is_wrong_with_its_address_names_the_one_in_the_settings() {
        let page = Answer::ok("<html>hello</html>").header("content-type", "text/html");
        for (path, step) in [
            ("/v1", "Is that address right?"),
            ("/mine", "Is /v1 missing at the end?"),
        ] {
            let server = StubServer::start([page.clone()]);
            let (model, address) = (made("ollama:m", server.url(path), &[]), server.url(path));
            let e = reply_to(&*model, "go", &[], &StreamTiming::start()).await.unwrap_err();
            let says = format!("Ollama answers at {address}, but not as a model does. {step}");
            assert_eq!(e.trouble().unwrap().to_string(), says);
            let asked = server.requests()[0].path.clone();
            assert_eq!(asked, format!("{}/api/chat", path.trim_end_matches("/v1")));
        }
    }

    #[tokio::test]
    async fn what_it_thinks_is_no_part_of_the_reply() {
        let thinks = json!({"message": {"content": "", "thinking": "hm"}, "done": false});
        for pieces in [
            [thinks, text("ok"), done()],
            [text("<think>hm"), text("</think>ok"), done()],
            // Its instructions for the model end with the beginning.
            [text("hm"), text("</think>ok"), done()],
        ] {
            let server = StubServer::start([lines(&pieces)]);
            assert_eq!(
                text_of(&*made_anew("ollama:m", server.url("/v1"), &[]), &[]).await,
                "ok"
            );
        }
        // It had no room left, and nobody knows whether it had come to its reply.
        let cut = json!({"message": {"content": ""}, "done": true, "done_reason": "length"});
        let server = StubServer::start([lines(&[text("hm"), cut])]);
        assert_eq!(text_of(&*made_anew("ollama:m", server.url("/v1"), &[]), &[]).await, "");
    }

    #[tokio::test]
    async fn an_error_in_the_reply_and_an_early_end_are_none() {
        let full = json!({"error": "an error was encountered while running the model"});
        for (events, says) in [
            (
                vec![text("cl"), full],
                "Ollama error: an error was encountered while running the model",
            ),
            (vec![text("cl")], "Ollama: the stream ended too early"),
        ] {
            let server = StubServer::start([lines(&events)]);
            let e = reply_to(&*at(&server), "go", &[], &StreamTiming::start())
                .await
                .unwrap_err();
            assert_eq!(e.to_string(), says);
        }
        let gone = Answer::status(
            404,
            r#"{"error": "model \"qwen3-vl:4b\" not found, try pulling it first"}"#,
        );
        let server = StubServer::start([gone]);
        let e = reply_to(&*at(&server), "go", &[], &StreamTiming::start())
            .await
            .unwrap_err();
        assert!(
            matches!(e.trouble(), Some(Trouble::NoModel { of: "Ollama", .. })),
            "{e}"
        );
    }

    /// They had another one think, and that one is gone.
    #[tokio::test]
    async fn a_model_that_cannot_think_so_is_asked_for_less() {
        let refused = |why: &&str| Answer::status(400, json!({ "error": why }).to_string());
        let ok = || lines(&[text("ok"), done()]);
        let cannot = r#""llava" does not support thinking"#;
        let has_no_word = r#"think value "high" is not supported for this model"#;
        let ways = [
            (vec![cannot], false),
            (vec![has_no_word], true),
            (vec![has_no_word, cannot], false),
        ];
        for ((why, thinks), is_read_first) in ways.iter().flat_map(|way| [(way, false), (way, true)]) {
            let read = is_read_first.then(|| Answer::ok("{}"));
            let server = StubServer::start(why.iter().map(refused).chain(read).chain([ok(), ok()]));
            let mut config = settings("ollama:llava", server.url("/v1"), &[]);
            config.efforts.insert("ollama".into(), "high".into());
            let model = crate::make("ollama:llava", &config, &Http::new()).unwrap();
            if is_read_first {
                model.warm().await.unwrap();
            }
            for _ in 0..2 {
                assert_eq!(text_of(&*model, &[]).await, "ok");
            }
            let asked: Vec<_> = sent(&server).iter().map(|body| body["think"].clone()).collect();
            assert_eq!(asked[0], json!("high"));
            let since = &asked[why.len()..];
            assert!(since.iter().all(|think| *think == json!(thinks)), "{asked:?}");
        }
    }

    #[test]
    fn the_settings_decide_whether_it_thinks() {
        let with = |think, effort: &str| Config {
            ollama: dardo_kernel::config::Ollama { think },
            reasoning_effort: effort.into(),
            ..Config::default()
        };
        let some = || Think::Models(vec!["m".into()]);
        let ollama = dardo_providers::find("ollama").unwrap();
        for (config, expected) in [
            (Config::default(), Some(json!(false))),
            (with(Think::All(false), "high"), Some(json!(false))),
            (with(Think::All(true), ""), None),
            (with(some(), " low "), Some(json!("low"))),
            (with(some(), "none"), Some(json!(false))),
        ] {
            assert_eq!(thinking(ollama, "m", &config), expected);
        }
        assert_eq!(thinking(ollama, "other", &with(some(), "low")), Some(json!(false)));

        // What they chose in the window counts before that, and it is for whoever thinks.
        let mut config = with(some(), "low");
        for (effort, expected) in [("high", json!("high")), ("none", json!(false))] {
            config.efforts.insert("ollama".into(), effort.into());
            assert_eq!(thinking(ollama, "other", &config), Some(expected));
        }
        config.efforts.insert("ollama".into(), "high".into());
        config.is_quick = true;
        assert_eq!(thinking(ollama, "other", &config), Some(json!(false)));
    }

    #[test]
    fn it_is_known_by_its_port_on_this_computer() {
        for (address, expected) in [
            ("http://127.0.0.1:11434/v1", true),
            ("http://localhost:11434", true),
            ("http://localhost:1234/v1", false),
            ("https://example.com:11434/v1", false),
        ] {
            assert_eq!(is_at(address), expected, "{address}");
        }
    }

    #[test]
    fn its_app_listens_at_one_port() {
        let (usual, other) = ("http://localhost:11434/v1", "http://localhost:11500/v1");
        for (given, at_usual, at_other) in [
            ("", true, false),
            ("0.0.0.0", true, false),
            ("0.0.0.0:11500", false, true),
            ("http://127.0.0.1:11500/", false, true),
        ] {
            let env = env(&[("OLLAMA_HOST", given)]);
            let found = (opens_at(usual, &env), opens_at(other, &env));
            assert_eq!(found, (at_usual, at_other), "{given}");
        }
        assert!(!opens_at("https://ada.example:11434/v1", &Env::default()));
    }
}

//! Chat Completions, which most speak: the servers that people run, the services
//! that serve many labs' models, and most of the labs.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

use async_stream::try_stream;
use dardo_http::Http;
use dardo_http::image::DataUrl;
use dardo_kernel::config::Access;
use dardo_kernel::model::{Cause, Space};
use dardo_kernel::{Frame, Model, ModelError, Role, StreamTiming, Turn};
use dardo_providers::{Chat, Picture, Provider};
use futures_util::Stream;
use futures_util::stream::LocalBoxStream;
use regex::Regex;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::endpoint::{Ending, Endpoint, count, reason, shown, told};
use crate::manners::{Manner, Manners};
use crate::prompt;

/// After so many replies without a sign of their end, and none with one, there is no
/// reason to wait for a sign.
const NEVER_SAYS_IT: u32 = 3;

thread_local! {
    /// By address and model, the replies since this program started whose body ended without
    /// a sign that this was all, as those of a small server that somebody wrote themselves.
    /// `None`: one had a sign. A task makes its model anew, and would never come to know it.
    static WITHOUT_A_SIGN: RefCell<HashMap<(String, String), Option<u32>>> = RefCell::default();
}

pub struct OpenAiCompatible {
    model: String,
    endpoint: Endpoint,
    space: Space,
    picture: Picture,
    manners: Manners,
}

impl OpenAiCompatible {
    pub fn new(
        http: &Http,
        provider: &Provider,
        chat: &Chat,
        manners: Manners,
        model: &str,
        access: Access<'_>,
    ) -> OpenAiCompatible {
        let endpoint = Endpoint::new(http, provider, model, access, "/chat/completions");
        let manners = manners.at(endpoint.place());
        OpenAiCompatible {
            model: model.into(),
            endpoint: match chat.header {
                Some((name, value)) => endpoint.header(name, value),
                None => endpoint,
            },
            space: if chat.on_grid { Space::Norm1000 } else { space_of(model) },
            picture: chat.picture,
            manners,
        }
    }

    /// There are three signs that a reply is whole, and each service has its own of them:
    /// the reason of its end, a last event with the usage and no choice, and `[DONE]`. The
    /// end of the body is none: a gateway whose own service broke off ends it well, too.
    fn ask<'a>(&'a self, turn: Turn<'a>, manner: Manner) -> impl Stream<Item = Result<String, ModelError>> + 'a {
        let timing = turn.timing;
        try_stream! {
            let mark = manner.mark().cloned();
            let messages = prompt::with_at_most(turn.messages, manner.pictures);
            let body = Body {
                model: &self.model,
                messages: prompt::written(&*messages, |role, text, images| {
                    ChatMessage::new(role, text, images, self.picture, mark.as_ref())
                }),
                stream: true,
                rest: rest(manner),
            };
            let mut thoughts = self.endpoint.thoughts();
            let (mut has_begun, mut has_reason, mut is_last) = (false, false, false);
            for await event in self.endpoint.events(&body, timing) {
                let event = match event {
                    // It had said all before that happened to the connection.
                    Err(_) if has_reason || is_last => break,
                    event => event?,
                };
                has_begun = true;
                // The second one is Groq's, for why it stopped early.
                for error in [&event["error"], &event["x_groq"]["error"]] {
                    if !error.is_null() {
                        Err(self.refused(error))?;
                    }
                }
                // MiniMax says it here, with a number of its own, and that of HTTP is 200.
                let inner = &event["base_resp"];
                if inner["status_code"].as_i64().is_some_and(|code| code != 0) {
                    Err(self.refused(&inner["status_msg"]))?;
                }
                let choices = event["choices"].as_array().map_or(&[][..], Vec::as_slice);
                for choice in choices {
                    let text = self.endpoint.said(&mut thoughts, &written(&choice["delta"]["content"]), timing)?;
                    if !text.is_empty() {
                        timing.mark_token();
                        yield text;
                    }
                    if let Some(word) = reason(&choice["finish_reason"]) {
                        has_reason = true;
                        self.has_signed();
                        self.endpoint.ended(ending(word), word, timing)?;
                    }
                }
                // Some send what it cost behind that one.
                is_last = choices.is_empty() && (is_last || event["usage"].is_object());
                count_all(&event["usage"], timing);
            }
            let has_a_sign = has_reason || is_last || timing.said_done.get();
            if !self.is_whole(has_a_sign, has_begun) {
                Err(self.endpoint.ended_too_early())?;
            }
            let held = thoughts.rest(timing.truncated.get());
            if !held.is_empty() {
                timing.mark_token();
                yield held;
            }
            timing.mark_done();
        }
    }

    /// Whether a reply is whose body came to its end. One in which nothing came never is.
    fn is_whole(&self, has_a_sign: bool, has_begun: bool) -> bool {
        if has_a_sign {
            self.has_signed();
            return true;
        }
        if !has_begun {
            return false;
        }
        WITHOUT_A_SIGN.with_borrow_mut(|known| {
            let so_far = known.entry(self.endpoint.place()).or_insert(Some(0));
            *so_far = so_far.map(|replies| replies + 1);
            so_far.is_some_and(|replies| replies >= NEVER_SAYS_IT)
        })
    }

    fn has_signed(&self) {
        WITHOUT_A_SIGN.with_borrow_mut(|known| known.insert(self.endpoint.place(), None));
    }

    /// An error in the middle of the reply. Some have no words, only a number, which
    /// is the one that HTTP would have.
    fn refused(&self, error: &Value) -> ModelError {
        let said = error.as_str().map_or_else(|| told(error), shown);
        // LiteLLM writes the number as a word, and Merge by a name of its own.
        let number = |code: &Value| code.as_u64().or_else(|| code.as_str()?.parse().ok());
        let cause = match number(&error["code"]).or_else(|| number(&error["status_code"])) {
            Some(code @ 400..=599) => Cause::Status {
                code: code as u16,
                retry_after: None,
            },
            _ => Cause::Other,
        };
        ModelError::new(cause, format!("{} error: {said}", self.endpoint.whose()))
    }
}

impl Model for OpenAiCompatible {
    fn name(&self) -> &str {
        self.endpoint.name()
    }

    fn space(&self) -> Space {
        self.space
    }

    fn stream<'a>(&'a self, turn: Turn<'a>) -> LocalBoxStream<'a, Result<String, ModelError>> {
        let request = move |manner| self.ask(turn, manner);
        Box::pin(self.endpoint.explained(self.manners.ask(turn, request)))
    }
}

/// What a `finish_reason` means. Nobody knows all of them (`stop`, `tool_calls`, `eos`,
/// `COMPLETE`), and any other word is an end.
fn ending(word: &str) -> Ending {
    match &*word.to_lowercase() {
        "length" | "max_tokens" | "model_length" | "max_output_tokens" | "model_context_window_exceeded" => {
            Ending::TooLong
        }
        "content_filter" | "sensitive" | "safety" | "recitation" => Ending::Refused,
        "error" | "network_error" | "insufficient_system_resource" | "abort" | "aborted" => Ending::BrokeOff,
        _ => Ending::Whole,
    }
}

fn count_all(usage: &Value, timing: &StreamTiming) {
    // Cloudflare counts again behind the end, and for some models it counts nothing.
    if usage["prompt_tokens"] == 0 {
        return;
    }
    count(&timing.input_tokens, usage, &["prompt_tokens"]);
    // StepFun and Together say it beside the others.
    for of in [usage, &usage["prompt_tokens_details"]] {
        count(&timing.cached_tokens, of, &["cached_tokens"]);
    }
    count(&timing.output_tokens, usage, &["completion_tokens"]);
}

/// The text of a piece of the reply. Mistral sends a list while a model thinks,
/// with what it thinks beside what it writes.
fn written(content: &Value) -> String {
    if let Some(text) = content.as_str() {
        return text.into();
    }
    let parts = content.as_array().into_iter().flatten();
    let texts = parts.filter(|part| part["type"] == "text");
    texts.filter_map(|part| part["text"].as_str()).collect()
}

/// What goes with the messages, under the names that this service has for it.
fn rest(manner: Manner) -> Map<String, Value> {
    let mut rest = manner.fields;
    rest.insert(manner.longest.into(), manner.max_tokens.into());
    if manner.temperature {
        rest.insert("temperature".into(), json!(0.2));
    }
    if manner.usage {
        rest.insert("stream_options".into(), json!({"include_usage": true}));
    }
    rest
}

#[derive(Serialize)]
struct Body<'a> {
    model: &'a str,
    messages: Vec<ChatMessage<'a>>,
    stream: bool,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'static str,
    content: Content<'a>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Content<'a> {
    Text(&'a str),
    Parts(Vec<Part<'a>>),
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Part<'a> {
    ImageUrl {
        image_url: ImageUrl<'a>,
    },
    Text {
        text: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        cache_control: Option<&'a Value>,
    },
}

#[derive(Serialize)]
#[serde(untagged)]
enum ImageUrl<'a> {
    Object { url: DataUrl<'a> },
    Whole { url: DataUrl<'a>, detail: &'static str },
    Text(DataUrl<'a>),
}

impl<'a> ImageUrl<'a> {
    fn new(frame: &'a Frame, picture: Picture) -> ImageUrl<'a> {
        let url = DataUrl(frame);
        match picture {
            Picture::Object => ImageUrl::Object { url },
            Picture::Whole => ImageUrl::Whole { url, detail: "high" },
            Picture::Text => ImageUrl::Text(url),
        }
    }
}

impl<'a> ChatMessage<'a> {
    /// `mark`: for the instructions.
    fn new(
        role: Role,
        text: &'a str,
        images: &'a [Rc<Frame>],
        picture: Picture,
        mark: Option<&'a Value>,
    ) -> ChatMessage<'a> {
        let cache_control = mark.filter(|_| role == Role::System);
        let content = if images.is_empty() && cache_control.is_none() {
            Content::Text(text)
        } else {
            let images = images.iter().map(|frame| Part::ImageUrl {
                image_url: ImageUrl::new(frame, picture),
            });
            let text = (!text.is_empty()).then_some(Part::Text { text, cache_control });
            Content::Parts(images.chain(text).collect())
        };
        ChatMessage {
            role: role.as_str(),
            content,
        }
    }
}

/// Models that point on the grid whoever serves them. Their makers say so of
/// Gemini, Gemma 4, Qwen3-VL, Qwen3.5 to 3.8, Holo3 and 4, which are made from
/// those, Meta's Muse, ByteDance's Seed, a GLM with a V, MiniMax-M3, Liquid's LFM
/// and Nemotron 3.5. Whoever tried it says so of Qwen4, Step 3.7, Hy4, `MiMo` and
/// Ling. DeepSeek's lands on the target there, and often misses when it is asked for
/// pixels; no two write its name alike. Pixels, as their makers ask them: Qwen2.5-VL,
/// Kimi, GLM-5.3 and MiniMax-M3.1.
pub fn space_of(model: &str) -> Space {
    static ON_GRID: LazyLock<Regex> = LazyLock::new(|| {
        let families = [
            // Fireworks writes 3p7 for 3.7.
            r"qwen-?3-?vl",
            r"qwen-?3[.p-]?[5-8]",
            r"qwen-?4",
            r"gemma-?4",
            r"holo-?[34](\.\d+)?",
            r"muse-[a-z]+",
            r"seed",
            r"glm-?(4[.p-][156]|5)v",
            r"lfm-?(2[.p-]5|3)-(vl|omni)",
            r"step-?3[.p-]7",
            r"hy-?4(\.\d+)?",
            r"mimo-v2[.p-][56]",
            r"ling-?3[.p-][02]",
            r"nemotron-?3[.p-]5-super-vl",
        ]
        .join("|");
        // In front may stand a folder, the maker, or the maker and `_`.
        let whole = format!(r"(^|[^a-z0-9])(({families})($|[:-][^/\\]*$)|minimax-m3($|:|-[a-z]))");
        Regex::new(&format!("gemini|deepseek|{whole}")).expect("a constant")
    });
    if ON_GRID.is_match(&model.to_lowercase()) {
        Space::Norm1000
    } else {
        Space::Pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{comes_of, counted, events, frame, made, made_anew, reply_to, sent, text_of, unended};
    use dardo_http::testing::{Answer, StubServer};
    use dardo_providers::{Trouble, Where};

    fn at(server: &StubServer) -> Rc<dyn Model> {
        made("lmstudio:qwen", server.url("/v1"), &[])
    }

    fn openrouter(server: &StubServer) -> Rc<dyn Model> {
        let key = ("OPENROUTER_API_KEY", "o");
        made("openrouter:google/gemini-3.8-flash", server.url("/api/v1"), &[key])
    }

    fn text(text: &str) -> Value {
        json!({"choices": [{"delta": {"content": text}}]})
    }

    #[tokio::test]
    async fn streams_a_reply_to_a_screenshot() {
        let usage = json!({"prompt_tokens": 7, "prompt_tokens_details": {"cached_tokens": 5}, "completion_tokens": 2});
        let server = StubServer::start([events(&[
            json!({"choices": [{"delta": {"role": "assistant", "content": null, "reasoning_content": "hidden"}}]}),
            text("click 1 "),
            json!({"choices": [{"delta": {"content": "2\n"}, "finish_reason": "length"}], "usage": null, "error": null}),
            json!({"choices": [], "usage": usage}),
        ])]);
        let (model, timing) = (at(&server), StreamTiming::start());
        let pieces = reply_to(&*model, "go", &[frame(4, 2)], &timing).await.unwrap();
        assert_eq!(pieces, ["click 1 ", "2\n"]);
        assert_eq!(counted(&timing), (Some(7), Some(5), Some(2)));
        assert!(timing.truncated.get() && timing.first_token().is_some() && timing.done().is_some());
        let request = &server.requests()[0];
        assert_eq!(
            (request.path.as_str(), request.header("authorization")),
            ("/v1/chat/completions", None)
        );
        let image = json!({"type": "image_url", "image_url": {"url": "data:image/jpeg;base64,/9hqcGVn"}});
        assert_eq!(
            request.json(),
            json!({
                "model": "qwen",
                "messages": [
                    {"role": "system", "content": "SYS"},
                    {"role": "user", "content": [image, {"type": "text", "text": "go"}]},
                ],
                "stream": true,
                "max_tokens": 2848,
                "reasoning_effort": "none",
                "temperature": 0.2,
                "stream_options": {"include_usage": true},
            })
        );
    }

    fn ends(text: &str, word: Value) -> Value {
        json!({"choices": [{"delta": {"content": text}, "finish_reason": word}]})
    }

    /// Many send only one of them.
    #[tokio::test]
    async fn a_reply_with_one_of_three_signs_is_whole() {
        let line = || text("wait 1");
        let usage = || json!({"choices": [], "usage": {"completion_tokens": 2}});
        let cost = json!({"choices": [], "cost": "0"});
        for answer in [
            events(&[line()]),
            unended(&[ends("wait 1", json!("stop"))]),
            unended(&[line(), usage()]),
            unended(&[line(), usage(), cost]),
            // Whatever happens to the connection then.
            unended(&[ends("wait 1", json!("stop"))]).breaks_off(),
            unended(&[line(), usage()]).breaks_off(),
        ] {
            let (server, timing) = (StubServer::start([answer]), StreamTiming::start());
            let reply = reply_to(&*at(&server), "go", &[], &timing).await;
            assert_eq!(reply, Ok(vec!["wait 1".to_owned()]));
            assert!(timing.done().is_some());
        }
        for pieces in [
            [text("wait 1\n"), text("click 640 4")],
            // These are none.
            [usage(), text("click 640 4")],
            [ends("", json!("")), ends("click 640 4", json!(null))],
        ] {
            let (server, timing) = (StubServer::start([unended(&pieces)]), StreamTiming::start());
            let e = reply_to(&*at(&server), "go", &[], &timing).await.unwrap_err();
            assert_eq!(e.to_string(), "LM Studio: the stream ended too early");
            assert_eq!(timing.done(), None);
        }
    }

    /// And never by one that broke off and usually gives a sign.
    #[tokio::test]
    async fn who_never_gives_a_sign_is_believed_from_the_third_time_on() {
        let plain = || unended(&[text("wait 1")]);
        let signed = || events(&[text("wait 1")]);
        let nothing = || unended(&[]);
        for (answers, are_whole) in [
            ([plain(), plain(), plain(), plain()], [false, false, true, true]),
            ([plain(), plain(), signed(), plain()], [false, false, true, false]),
            ([signed(), plain(), plain(), plain()], [true, false, false, false]),
            (
                [plain(), unended(&[ends("", json!("abort"))]), plain(), plain()],
                [false; 4],
            ),
            // There is no reply whose end that could be.
            ([nothing(), nothing(), nothing(), plain()], [false; 4]),
            ([plain(), plain(), plain(), nothing()], [false, false, true, false]),
        ] {
            let server = StubServer::start(answers);
            let model = at(&server);
            for (n, is_whole) in are_whole.into_iter().enumerate() {
                let reply = reply_to(&*model, "go", &[], &StreamTiming::start()).await;
                assert_eq!(reply.is_ok(), is_whole, "{n} of {are_whole:?}");
            }
        }
    }

    /// Each with one request, also where nothing was written.
    #[tokio::test]
    async fn the_reason_of_its_end_says_what_a_reply_is() {
        for (line, word, ending) in [
            ("click 640 4", "stop", Ending::Whole),
            ("click 640 4", "tool_calls", Ending::Whole),
            ("click 640 4", "eos", Ending::Whole),
            ("click 640 4", "end_turn", Ending::Whole),
            ("click 640 4", "COMPLETE", Ending::Whole),
            ("click 640 4", "length", Ending::TooLong),
            ("click 640 4", "max_tokens", Ending::TooLong),
            ("click 640 4", "model_length", Ending::TooLong),
            ("click 640 4", "MAX_OUTPUT_TOKENS", Ending::TooLong),
            ("click 640 4", "model_context_window_exceeded", Ending::TooLong),
            ("", "content_filter", Ending::Refused),
            ("", "sensitive", Ending::Refused),
            ("", "safety", Ending::Refused),
            ("", "RECITATION", Ending::Refused),
            ("click 640 4", "error", Ending::BrokeOff),
            ("click 640 4", "network_error", Ending::BrokeOff),
            ("click 640 4", "insufficient_system_resource", Ending::BrokeOff),
            ("click 640 4", "abort", Ending::BrokeOff),
        ] {
            let came = comes_of("groq:m", ("GROQ_API_KEY", "k"), ends(line, json!(word))).await;
            assert_eq!(came, (ending, 1), "{word}");
        }
    }

    /// As vLLM says it, and whoever stands in front of a server and takes 1 MB.
    #[tokio::test]
    async fn a_server_that_takes_one_picture_gets_the_newest() {
        let pictures = [1, 2].map(|n| Rc::new(Frame::new(vec![n], 4, 2, n.into())));
        let too_many = r#"{"object": "error", "message": "At most 1 image(s) may be provided in one prompt."}"#;
        let too_heavy = "<html><h1>413 Request Entity Too Large</h1></html>";
        for refusal in [Answer::status(400, too_many), Answer::status(413, too_heavy)] {
            let answer = || events(&[text("wait 1")]);
            let server = StubServer::start([refusal, answer(), answer()]);
            let model = made("vllm:m", server.url("/v1"), &[]);
            for _ in 0..2 {
                let timing = StreamTiming::start();
                let reply = reply_to(&*model, "go", &pictures, &timing).await.unwrap();
                assert_eq!((reply.concat(), timing.left_out.get()), ("wait 1".into(), true));
            }
            let image = |data: &str| json!({"type": "image_url", "image_url": {"url": data}});
            let [old, new] = ["AQ==", "Ag=="].map(|data| image(&format!("data:image/jpeg;base64,{data}")));
            let go = json!({"type": "text", "text": "go"});
            let asked: Vec<_> = sent(&server)
                .iter()
                .map(|body| body["messages"][1]["content"].clone())
                .collect();
            assert_eq!(asked, [json!([old, new, go]), json!([new, go]), json!([new, go])]);
        }
        // Its pictures are not what is too much, and no waiting makes the next one smaller.
        let tokens = r#"{"error": {"message": "Request too large for model `m` on tokens per minute (TPM): Limit 8000, Requested 9211", "code": "rate_limit_exceeded"}}"#;
        let server = StubServer::start([Answer::status(413, tokens)]);
        let model = made("groq:m", server.url("/v1"), &[("GROQ_API_KEY", "k")]);
        let e = reply_to(&*model, "go", &pictures, &StreamTiming::start())
            .await
            .unwrap_err();
        let no_room = Trouble::NoRoom {
            id: "groq",
            model: "m".into(),
            choose_in: Where::default(),
        };
        assert_eq!(e.trouble(), Some(&no_room));
        assert_eq!(sent(&server).len(), 1);
    }

    #[tokio::test]
    async fn an_error_in_the_reply_is_shown_without_keys() {
        for (error, shown) in [
            (
                json!({"message": "XML syntax error on line 3"}),
                "LM Studio error: XML syntax error on line 3",
            ),
            (json!("plain words"), "LM Studio error: plain words"),
            // One of no known shape.
            (
                json!({"message": "bad key q8Zr2Lx9Wm4Tb7Vn3Kc6Yd1"}),
                "LM Studio error: bad key [redacted]",
            ),
            (
                json!("x ".repeat(200)),
                &format!("LM Studio error: {}", "x ".repeat(100)),
            ),
            (json!({"code": 1500}), r#"LM Studio error: {"code":1500}"#),
        ] {
            let server = StubServer::start([events(&[json!({"error": error})])]);
            let e = reply_to(&*at(&server), "go", &[], &StreamTiming::start())
                .await
                .unwrap_err();
            assert_eq!(e.to_string(), shown);
        }
    }

    /// Groq writes it in a field of its own, and says behind it that this was all.
    #[tokio::test]
    async fn half_a_reply_with_an_error_beside_it_is_not_whole() {
        let stopped = json!({"choices": [{"delta": {}}], "x_groq": {"error": "stopped early"}});
        let server = StubServer::start([events(&[text("click 640"), stopped])]);
        let model = made("groq:m", server.url("/v1"), &[("GROQ_API_KEY", "k")]);
        let e = reply_to(&*model, "go", &[], &StreamTiming::start()).await.unwrap_err();
        assert_eq!(e.to_string(), "Groq error: stopped early");
    }

    /// It is worth one more try, as the same number of HTTP is.
    #[tokio::test]
    async fn a_number_in_the_reply_is_that_of_http() {
        let of = "LM Studio";
        for (error, delay, trouble) in [
            (json!({"code": 500}), Some(1.0), Some(Trouble::Busy { of })),
            (
                json!({"message": "", "type": "overloaded", "code": 529}),
                Some(1.0),
                Some(Trouble::Busy { of }),
            ),
            (
                json!({"message": "Insufficient credits", "code": 402}),
                None,
                Some(Trouble::NoMore { of, wait: None }),
            ),
            (json!({"message": "went wrong", "code": 1500}), None, None),
            // LiteLLM and Merge write the number as a word, and Merge by a name of its own.
            (
                json!({"message": "went wrong", "code": "500"}),
                Some(1.0),
                Some(Trouble::Busy { of }),
            ),
            (
                json!({"message": "went wrong", "status_code": "503"}),
                Some(1.0),
                Some(Trouble::Busy { of }),
            ),
            // The word says it where there is no number.
            (
                json!({"message": "went wrong", "type": "server_error", "code": "rate_limit_exceeded"}),
                None,
                Some(Trouble::NoMore { of, wait: None }),
            ),
        ] {
            let server = StubServer::start([events(&[json!({"error": error})])]);
            let e = reply_to(&*at(&server), "go", &[], &StreamTiming::start())
                .await
                .unwrap_err();
            assert_eq!((e.blip_delay(), e.trouble()), (delay, trouble.as_ref()), "{e}");
        }
    }

    #[tokio::test]
    async fn a_model_the_server_does_not_have_is_named() {
        let server = StubServer::start([Answer::status(
            404,
            r#"{"error": {"message": "model gone"}, "user_id": "u1"}"#,
        )]);
        let e = reply_to(&*at(&server), "go", &[], &StreamTiming::start())
            .await
            .unwrap_err();
        let no_model = Trouble::NoModel {
            of: "LM Studio",
            id: "lmstudio",
            model: "qwen".into(),
            choose_in: Where::default(),
        };
        assert_eq!(e.trouble(), Some(&no_model));
        assert_eq!(e.to_string(), "HTTP 404 from 127.0.0.1: model gone");
    }

    /// Whoever gives an address of their own reads what is wrong with it.
    #[tokio::test]
    async fn a_server_that_is_no_model_is_told_from_one_that_is_not_there() {
        let page = || Answer::ok("<html>hello</html>").header("content-type", "text/html");
        let no_model = "answers at URL, but not as a model does. Is /v1 missing at the end?";
        for (answers, says) in [
            (vec![], "does not answer at URL. Is it running?"),
            (vec![page()], no_model),
            (vec![Answer::status(404, "404 page not found")], no_model),
            (
                vec![Answer::status(302, "").header("location", "https://example.org/")],
                no_model,
            ),
            (
                vec![Answer::status(401, r#"{"detail": "Unauthorized"}"#)],
                "needs a key. Type “dardo key openai-compatible” in a terminal, then start Dardo again.",
            ),
        ] {
            let server = StubServer::start(answers);
            let model = made("openai-compatible:m", server.url("/api"), &[]);
            let e = reply_to(&*model, "go", &[], &StreamTiming::start()).await.unwrap_err();
            let says = says.replace("URL", &server.url("/api"));
            assert_eq!(e.trouble().unwrap().to_string(), format!("OpenAI-compatible {says}"));
        }
    }

    /// As their pages say it.
    #[tokio::test]
    async fn everybody_is_asked_as_they_take_it() {
        let (mild, usage) = (json!(0.2), json!({"include_usage": true}));
        for (spec, variable, rest) in [
            (
                "deepseek:m",
                "DEEPSEEK_API_KEY",
                json!({"max_tokens": 800, "temperature": mild, "stream_options": usage,
                       "thinking": {"type": "disabled"}}),
            ),
            (
                "vercel:m",
                "AI_GATEWAY_API_KEY",
                json!({"max_tokens": 800, "temperature": mild, "stream_options": usage,
                       "reasoning": {"enabled": false},
                       "providerOptions": {"gateway": {"caching": "auto"}}}),
            ),
            (
                "mistral:m",
                "MISTRAL_API_KEY",
                json!({"max_tokens": 2848, "temperature": mild, "reasoning_effort": "low",
                       "prompt_cache_key": "dardo"}),
            ),
            (
                "kimi:m",
                "MOONSHOT_API_KEY",
                json!({"max_completion_tokens": 2848, "stream_options": usage, "reasoning_effort": "low"}),
            ),
            (
                "minimax:m",
                "MINIMAX_API_KEY",
                json!({"max_completion_tokens": 2848, "stream_options": usage, "reasoning_effort": "low"}),
            ),
            (
                "alibaba:m",
                "DASHSCOPE_API_KEY",
                json!({"max_completion_tokens": 800, "temperature": mild, "stream_options": usage,
                       "enable_thinking": false}),
            ),
        ] {
            let server = StubServer::start([events(&[text("ok")])]);
            assert_eq!(
                text_of(&*made(spec, server.url("/v1"), &[(variable, "k")]), &[]).await,
                "ok"
            );
            let request = &server.requests()[0];
            assert_eq!(request.header("authorization"), Some("Bearer k"), "{spec}");
            let mut body = request.json();
            for common in ["model", "messages", "stream"] {
                body.as_object_mut().unwrap().remove(common);
            }
            assert_eq!(body, rest, "{spec}");
        }
    }

    #[tokio::test]
    async fn the_instructions_of_claude_are_marked_to_be_kept() {
        let mark = json!({"type": "ephemeral"});
        let marked = json!([{"type": "text", "text": "SYS", "cache_control": mark}]);
        for (model, instructions, all) in [
            ("anthropic/claude-haiku-5.5", marked, mark),
            ("google/gemini-3.8-flash", json!("SYS"), Value::Null),
        ] {
            let server = StubServer::start([events(&[text("ok")])]);
            let key = ("OPENROUTER_API_KEY", "o");
            let model = made(&format!("openrouter:{model}"), server.url("/api/v1"), &[key]);
            text_of(&*model, &[]).await;
            let sent = &sent(&server)[0];
            assert_eq!(
                (&sent["messages"][0]["content"], &sent["cache_control"]),
                (&instructions, &all)
            );
            assert_eq!(sent["messages"][1]["content"], "go");
        }
    }

    #[tokio::test]
    async fn a_picture_goes_as_each_one_reads_it() {
        let data = "data:image/jpeg;base64,/9hqcGVn";
        for (spec, variable, image) in [
            ("groq:m", "GROQ_API_KEY", json!({"url": data})),
            ("mistral:m", "MISTRAL_API_KEY", json!(data)),
            ("stepfun:m", "STEP_API_KEY", json!({"url": data, "detail": "high"})),
        ] {
            let server = StubServer::start([events(&[text("ok")])]);
            let model = made(spec, server.url("/v1"), &[(variable, "k")]);
            text_of(&*model, &[frame(4, 2)]).await;
            let sent = &sent(&server)[0]["messages"][1]["content"][0];
            assert_eq!(*sent, json!({"type": "image_url", "image_url": image}), "{spec}");
        }
    }

    #[tokio::test]
    async fn what_a_model_thinks_is_no_part_of_the_reply() {
        let list = |parts: Value| json!({"choices": [{"delta": {"content": parts}}]});
        for pieces in [
            // Mistral.
            [
                list(json!([{"type": "thinking", "thinking": [{"type": "text", "text": "hm"}]}])),
                list(json!([{"type": "text", "text": "wait "}, {"type": "text", "text": "1"}])),
            ],
            // A server that does not take them apart.
            [text("<think>click 1 2</th"), text("ink>wait 1")],
        ] {
            let server = StubServer::start([events(&pieces)]);
            assert_eq!(text_of(&*at(&server), &[]).await, "wait 1");
        }
    }

    /// Of a model that always thinks, many a server leaves the end of that in the reply, and not the beginning. A line in
    /// it would run before the end told what it was.
    #[tokio::test]
    async fn nothing_of_what_a_model_only_thinks_is_handed_on() {
        let thinks = || {
            events(&[
                text("click 1 2\n"),
                text("No.\n</thi"),
                text("nk>wait 1\n"),
                text("wait 2"),
            ])
        };
        let plain = || events(&[text("wait 3\n"), text("wait 4")]);
        for (answers, given) in [
            (
                vec![thinks(), plain(), thinks()],
                vec![
                    vec!["wait 1\n", "wait 2"],
                    vec!["wait 3\nwait 4"],
                    vec!["wait 1\n", "wait 2"],
                ],
            ),
            // Once a whole reply had no thought, the next ones are handed on as they come.
            (
                vec![plain(), plain()],
                vec![vec!["wait 3\nwait 4"], vec!["wait 3\n", "wait 4"]],
            ),
        ] {
            let server = StubServer::start(answers);
            for given in given {
                // Each task has a model of its own.
                let model = made_anew("vllm:m", server.url("/v1"), &[]);
                assert_eq!(
                    reply_to(&*model, "go", &[], &StreamTiming::start()).await.unwrap(),
                    given
                );
            }
        }
    }

    /// Their server was started in another way meanwhile. Whoever asked goes on from there, as after any reply that
    /// broke off.
    #[tokio::test]
    async fn a_thought_that_was_handed_on_ends_its_reply() {
        let thinks = || events(&[text("click 1 2\n"), text("</think>\nclick 3 4")]);
        let server = StubServer::start([thinks(), thinks()]);
        let e = reply_to(&*at(&server), "go", &[], &StreamTiming::start())
            .await
            .unwrap_err();
        assert_eq!(
            (e.cause, e.trouble()),
            (Cause::Network, Some(&Trouble::BrokeOff { of: "LM Studio" }))
        );
        let again = made_anew("lmstudio:qwen", server.url("/v1"), &[]);
        assert_eq!(text_of(&*again, &[]).await, "\nclick 3 4");
    }

    #[tokio::test]
    async fn openrouter_is_asked_without_reasoning() {
        let server = StubServer::start([events(&[text("click 1 2")])]);
        assert_eq!(text_of(&*openrouter(&server), &[]).await, "click 1 2");
        let request = &server.requests()[0];
        assert_eq!(
            (request.header("authorization"), request.header("x-openrouter-title")),
            (Some("Bearer o"), Some("Dardo"))
        );
        let body = request.json();
        assert_eq!(
            (&body["reasoning"], &body["max_tokens"]),
            (&json!({"enabled": false}), &json!(800))
        );
    }

    const MANDATORY: &str =
        r#"{"error": {"message": "Reasoning is mandatory for this endpoint and cannot be disabled.", "code": 400}}"#;

    #[tokio::test]
    async fn a_model_that_must_reason_is_asked_again_with_room_for_it() {
        let answer = || events(&[text("click 1 2")]);
        let server = StubServer::start([Answer::status(400, MANDATORY), answer(), answer()]);
        let model = openrouter(&server);
        for _ in 0..2 {
            assert_eq!(text_of(&*model, &[]).await, "click 1 2");
        }
        let asked: Vec<_> = sent(&server)
            .iter()
            .map(|b| (b["reasoning"].clone(), b["max_tokens"].clone()))
            .collect();
        let low = (json!({"effort": "low", "exclude": true}), json!(2848));
        assert_eq!(asked, [(json!({"enabled": false}), json!(800)), low.clone(), low]);
    }

    #[tokio::test]
    async fn any_other_refusal_ends_the_turn() {
        for answers in [
            vec![Answer::status(
                400,
                r#"{"error": {"message": "max_tokens is too large"}}"#,
            )],
            vec![Answer::status(500, MANDATORY)],
            vec![Answer::status(400, MANDATORY), Answer::status(400, MANDATORY)],
        ] {
            let (asked, server) = (answers.len(), StubServer::start(answers));
            assert!(
                reply_to(&*openrouter(&server), "go", &[], &StreamTiming::start())
                    .await
                    .is_err()
            );
            assert_eq!(sent(&server).len(), asked);
        }
    }

    /// Nobody knows it: what it refuses is left out, one after the other.
    #[tokio::test]
    async fn a_server_of_the_users_is_asked_until_it_takes_it() {
        let refusal = |said: &str| Answer::status(400, json!({"error": {"message": said}}).to_string());
        let server = StubServer::start([
            refusal("Unsupported parameter: 'max_tokens'. Use 'max_completion_tokens' instead."),
            refusal("temperature: only the default (1) is supported"),
            refusal("Unrecognized request argument supplied: stream_options"),
            refusal("Unrecognized request argument supplied: reasoning_effort"),
            events(&[text("wait 1")]),
            events(&[text("wait 1")]),
        ]);
        let model = made("openai-compatible:mine", server.url("/v1"), &[]);
        for _ in 0..2 {
            assert_eq!(text_of(&*model, &[]).await, "wait 1");
        }
        let sent = sent(&server);
        assert_eq!(sent[0]["reasoning_effort"], "none");
        let mut last = sent[4].clone();
        assert_eq!((sent.len(), &sent[5]), (6, &last));
        last.as_object_mut().unwrap().remove("messages");
        assert_eq!(
            last,
            json!({"model": "mine", "stream": true, "max_completion_tokens": 2848})
        );
    }

    /// It never asked for that word, and nobody knows how it says no.
    #[tokio::test]
    async fn a_server_that_nobody_knows_is_asked_without_the_word_whatever_it_says() {
        let value = "Invalid value: 'none'. Supported values are: 'low', 'medium', and 'high'.";
        for (code, said) in [
            (
                400,
                json!({"error": {"message": value, "param": "reasoning_effort"}}).to_string(),
            ),
            (422, json!({"message": "The request could not be read."}).to_string()),
            (400, String::new()),
        ] {
            let server = StubServer::start([Answer::status(code, said.clone()), events(&[text("wait 1")])]);
            let model = made("openai-compatible:m", server.url("/v1"), &[]);
            assert_eq!(text_of(&*model, &[]).await, "wait 1", "{said}");
            let words: Vec<_> = sent(&server)
                .iter()
                .map(|asked| asked["reasoning_effort"].clone())
                .collect();
            assert_eq!(words, [json!("none"), Value::Null], "{said}");
        }
        // Without that word in it there is nothing left to leave out, and what is plain is not about it.
        for (said, asked) in [("Bad Request", 2), ("This model does not support image input", 1)] {
            let server = StubServer::start(vec![Answer::status(400, said); 3]);
            let model = made("openai-compatible:m", server.url("/v1"), &[]);
            let reply = reply_to(&*model, "go", &[], &StreamTiming::start()).await;
            assert_eq!((reply.is_err(), sent(&server).len()), (true, asked), "{said}");
        }
    }

    /// Each task makes its model anew. Another model there is another matter.
    #[tokio::test]
    async fn what_a_server_refused_is_not_sent_again_by_the_next_task() {
        let refused = || Answer::status(400, "Unrecognized request argument supplied: reasoning_effort");
        let answers = || events(&[text("wait 1")]);
        let server = StubServer::start([refused(), answers(), answers(), refused(), answers()]);
        for model in ["ours", "ours", "theirs"] {
            let model = made(&format!("openai-compatible:{model}"), server.url("/v1"), &[]);
            assert_eq!(text_of(&*model, &[]).await, "wait 1");
        }
        let had_the_word: Vec<_> = sent(&server)
            .iter()
            .map(|asked| asked.get("reasoning_effort").is_some())
            .collect();
        assert_eq!(had_the_word, [true, false, false, true, false]);
    }

    #[test]
    fn some_models_point_on_the_grid_whoever_serves_them() {
        let grid = "qwen3.5:4b qwen3.5:9b-q4_K_M Qwen/Qwen3.5-9B qwen3.5 qwen/qwen3-vl-8b qwen3.6:27b \
                    qwen/qwen3.7-plus Qwen/Qwen3.8-27B ahmadwaqar/holo-3.1:4b-q4 Hcompany/Holo3.1-4B holo3 \
                    Hcompany/Holo4-27B gemma4:e4b google/gemma-4-26b-a4b-it google/gemini-3.1-flash-lite \
                    qwen-3.8-27b @cf/qwen/qwen3.8-27b holo4-35b-a3b meta/muse-ember-1.1 muse-glimmer:12b \
                    deepseek/deepseek-v4.1-flash-1214 deepseek41-flash-20261214 deepseekv4.1-flash-1214 \
                    seed-2-0-mini-260428 dola-seed-2-1-turbo-260628 doubao-seed-2-0-mini-260428 \
                    bytedance-seed/seed-2.0-mini qwen-3-8-27b qwen38-27b qwen.qwen3-vl-235b-a22b \
                    glm-4.6v-flash zai-org/GLM-4.5V glm-5v-turbo MiniMax-M3 minimax/minimax-m3 \
                    /home/ada/models/Qwen3VL-4B-Instruct-Q4_K_M.gguf qwen3vl-it:4b \
                    C:\\models\\Qwen3VL-4B-Instruct-Q4_K_M.gguf google_gemma-4-E4B-it-Q4_K_M.gguf \
                    Qwen_Qwen3-VL-4B-Instruct-Q4_K_M.gguf Qwen/Qwen4-35B-A3B qwen4-max step-3.7-flash \
                    stepfun/step-3.7-flash tencent/hy4-flash xiaomi/mimo-v2.6-flash inclusionai/ling-3.2-flash \
                    LiquidAI/LFM2.5-VL-3B lfm3-vl-2b qwen-3-vl-235b:latest qwen35-397b-a17b google-gemma-4-31b-it \
                    accounts/fireworks/models/qwen3p7-plus e2ee-qwen3-vl-30b-a3b-p nvidia/nemotron-3.5-super-vl:free \
                    nvidia-nemotron-3-5-super-vl-120b-a12b tencent/hy4.1-flash";
        for model in grid.split_whitespace() {
            assert_eq!(space_of(model), Space::Norm1000, "{model}");
        }
        let pixels = "qwen2.5vl:7b qwen3:4b qwen3.50-fake qwen40 holo1.5:7b holonet gemma3:4b openai/gpt-5 \
                      qwen3.5/other C:\\qwen3.5\\other.gguf qwen3-8b qwen3-80b seedream-5-0-260128 \
                      bytedance-seed/ui-tars-1.5-7b kimi-k3.2-flash glm-5.3-flash glm-4.5-air \
                      MiniMax-M3.1-Flash minimax-m3-1-flash qwen-2.5-vl qwen25-vl-72b-instruct";
        for model in pixels.split_whitespace() {
            assert_eq!(space_of(model), Space::Pixels, "{model}");
        }
    }
}

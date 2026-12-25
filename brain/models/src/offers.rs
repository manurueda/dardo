//! The models that somebody offers, as their own list says: a service, or a server
//! that the user runs. Nobody is charged for it, and it says whether a key is good.

use std::fmt;
use std::time::Duration;

use dardo_http::{Http, HttpError, Problem, json_body};
use dardo_kernel::Config;
use dardo_kernel::config::is_loopback_url;
use dardo_providers::{Provider, Speaks, Trouble, bare_model, find};
use serde_json::Value;

use crate::anthropic;
use crate::endpoint::{key_header, without_server};

/// One on this computer answers at once, unless it is loading a model.
const HERE: Duration = Duration::from_secs(2);
const ELSEWHERE: Duration = Duration::from_secs(10);

/// What was found at the address of one.
#[derive(Debug)]
pub struct Found {
    pub address: String,
    pub models: Result<Vec<Offered>, NoList>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// As it is written after `vendor:`.
    pub id: String,
    /// Whether it takes pictures. `None`: their list does not say it.
    pub sees: Option<bool>,
}

/// What is there instead of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoList {
    /// The settings have no address, or one where nothing may go.
    Address(String),
    Nobody,
    /// They want a key, or another one: what they say of it.
    Key(String),
    /// They say no with this number of HTTP.
    Status(u16),
    Other,
}

impl fmt::Display for NoList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoList::Address(why) => f.write_str(why),
            NoList::Nobody => f.write_str("not running"),
            NoList::Key(_) => f.write_str("asks for a key"),
            NoList::Status(code) => write!(f, "HTTP {code}"),
            NoList::Other => f.write_str("unexpected response"),
        }
    }
}

impl Found {
    /// Without a model it cannot run a turn.
    pub fn can_think(&self) -> bool {
        self.names().next().is_some()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.models.iter().flatten().map(|model| &*model.id)
    }
}

pub async fn look_at_ollama(config: &Config, http: &Http) -> Found {
    look(find("ollama").expect("it is in the table"), config, http).await
}

/// With the key that the settings have, if there is one: some lists are for
/// everybody.
pub async fn look(provider: &Provider, config: &Config, http: &Http) -> Found {
    let access = config.access(provider);
    let key = access
        .as_ref()
        .ok()
        .and_then(|access| access.key.clone().ok().flatten());
    look_with(key, provider, config, http).await
}

/// With this key, whichever the settings have.
pub async fn look_with(key: Option<&str>, provider: &Provider, config: &Config, http: &Http) -> Found {
    match config.address_of(provider) {
        Ok(address) => Found {
            models: list(provider, &address, key, http).await,
            address,
        },
        Err(why) => Found {
            address: String::new(),
            models: Err(NoList::Address(why.to_string())),
        },
    }
}

async fn list(provider: &Provider, address: &str, key: Option<&str>, http: &Http) -> Result<Vec<Offered>, NoList> {
    let limit = if is_loopback_url(address) { HERE } else { ELSEWHERE };
    // These two give a page of some, unless they are asked for more.
    let all = match provider.speaks {
        Speaks::Messages => "?limit=1000",
        Speaks::Gemini | Speaks::GeminiComputer => "?pageSize=1000",
        _ => "",
    };
    let mut request = http.get(&format!("{address}/models{all}")).timeout(limit);
    if let Some(key) = key {
        let (name, value) = key_header(provider, key);
        request = request.header(name, value);
    }
    if provider.speaks == Speaks::Messages {
        let (name, value) = anthropic::VERSION;
        request = request.header(name, value);
    }
    let answer = http.send(request).await.map_err(|why| instead(&why))?;
    listed(&json_body(answer).await.unwrap_or_default()).ok_or(NoList::Other)
}

fn instead(why: &HttpError) -> NoList {
    let said = why.to_string();
    match (why.code(), why.problem) {
        (Some(code), _) if Trouble::of(Some(code), without_server(&said)) == Some(Trouble::Key) => NoList::Key(said),
        (Some(code), _) => NoList::Status(code),
        (None, Problem::Unusable) => NoList::Other,
        (None, _) => NoList::Nobody,
    }
}

/// Most have it as OpenAI does, Google calls it `models`, and with some it is all
/// there is.
fn listed(body: &Value) -> Option<Vec<Offered>> {
    let list = match body {
        Value::Array(_) => body,
        _ => body.get("data").or_else(|| body.get("models"))?,
    };
    match list {
        Value::Array(models) => Some(models.iter().filter_map(offered).collect()),
        // Ollama without a model.
        Value::Null => Some(vec![]),
        _ => None,
    }
}

fn offered(model: &Value) -> Option<Offered> {
    let id = model["id"].as_str().or(model["name"].as_str())?;
    Some(Offered {
        id: bare_model(id).into(),
        sees: sees(model),
    })
}

/// No two of them say it in the same way, and most do not say it at all.
fn sees(model: &Value) -> Option<bool> {
    let flags = [
        &model["capabilities"]["vision"],
        &model["capabilities"]["image_input"]["supported"],
        &model["supports_image_in"],
        &model["supports_vision"],
        &model["vision"],
    ];
    let lists = [
        &model["input_modalities"],
        &model["architecture"]["input_modalities"],
        &model["modalities"]["input"],
    ];
    let flag = flags.into_iter().find_map(Value::as_bool);
    let reads = || lists.into_iter().find_map(Value::as_array);
    flag.or_else(|| Some(reads()?.iter().any(|kind| kind == "image")))
}

#[cfg(test)]
mod tests {
    use dardo_http::testing::{Answer, StubServer};

    use super::*;
    use crate::testing::env;

    const MODELS: &str = r#"{"object": "list", "data": [{"id": "m"}]}"#;

    /// What is found where nothing else is than this answer.
    async fn found(vendor: &str, answer: Option<Answer>, vars: &[(&str, &str)]) -> (Found, StubServer) {
        let server = StubServer::start(answer);
        let name = format!("DARDO_{}_BASE_URL", vendor.to_uppercase());
        let at = server.url("/v1");
        let config = Config {
            env: env(&[vars, &[(&name, &at)]].concat()),
            ..Config::default()
        };
        (look(find(vendor).unwrap(), &config, &Http::new()).await, server)
    }

    fn model(id: &str, sees: Option<bool>) -> Offered {
        Offered { id: id.into(), sees }
    }

    #[tokio::test]
    async fn one_that_lists_a_model_can_think() {
        let ok = |body: &str| Some(Answer::ok(body));
        for (answer, models, can_think) in [
            (ok(MODELS), Ok(vec![model("m", None)]), true),
            (ok(r#"[{"id": "m"}]"#), Ok(vec![model("m", None)]), true),
            (ok(r#"{"data": []}"#), Ok(vec![]), false),
            (ok(r#"{"data": null}"#), Ok(vec![]), false),
            (ok("<html>not a model server</html>"), Err(NoList::Other), false),
            (ok(r#"{"object": "list"}"#), Err(NoList::Other), false),
            (
                Some(Answer::status(503, "Service Unavailable")),
                Err(NoList::Status(503)),
                false,
            ),
            // A network in between.
            (
                Some(Answer::status(403, "proxy denied")),
                Err(NoList::Status(403)),
                false,
            ),
            (None, Err(NoList::Nobody), false),
        ] {
            for vendor in ["ollama", "lmstudio", "vllm"] {
                let (found, server) = found(vendor, answer.clone(), &[]).await;
                assert_eq!(found.models, models);
                assert_eq!(
                    (found.address.clone(), found.can_think()),
                    (server.url("/v1"), can_think)
                );
                assert!(server.requests().iter().all(|r| r.path == "/v1/models"));
            }
        }
    }

    #[tokio::test]
    async fn an_address_that_is_not_safe_is_not_asked() {
        let config = Config {
            env: env(&[("DARDO_VLLM_BASE_URL", "http://far.example/v1")]),
            ..Config::default()
        };
        let found = look(find("vllm").unwrap(), &config, &Http::new()).await;
        let Err(NoList::Address(why)) = found.models else {
            panic!("{found:?}")
        };
        assert!(why.contains("uses cleartext http://"), "{why}");
    }

    #[tokio::test]
    async fn a_key_goes_to_its_own_server_only() {
        let keys = [("OLLAMA_API_KEY", "k-ollama"), ("OPENAI_API_KEY", "k-openai")];
        for (vendor, sent) in [("ollama", Some("Bearer k-ollama")), ("vllm", None)] {
            let (_, server) = found(vendor, Some(Answer::ok(MODELS)), &keys).await;
            assert_eq!(server.requests()[0].header("authorization"), sent, "{vendor}");
        }
    }

    /// In the way of each: the header of the key, and the page of all of them.
    #[tokio::test]
    async fn a_service_is_asked_as_it_wants_to_be() {
        let keys = [("ANTHROPIC_API_KEY", "k-a"), ("GEMINI_API_KEY", "k-g")];
        let answer = |body: &str| Some(Answer::ok(body));
        let claude = r#"{"data": [{"id": "claude-x", "capabilities": {"image_input": {"supported": true}}}]}"#;
        let (claude, server) = found("anthropic", answer(claude), &keys).await;
        assert_eq!(claude.models, Ok(vec![model("claude-x", Some(true))]));
        let asked = &server.requests()[0];
        assert_eq!(asked.path, "/v1/models?limit=1000");
        assert_eq!(asked.header("x-api-key"), Some("k-a"));
        assert!(asked.header("anthropic-version").is_some());
        let gemini = r#"{"models": [{"name": "models/gemini-x"}]}"#;
        let (gemini, server) = found("gemini", answer(gemini), &keys).await;
        assert_eq!(gemini.models, Ok(vec![model("gemini-x", None)]));
        let asked = &server.requests()[0];
        assert_eq!(asked.path, "/v1/models?pageSize=1000");
        assert_eq!(asked.header("x-goog-api-key"), Some("k-g"));
    }

    #[tokio::test]
    async fn a_key_that_they_refuse_is_told_from_everything_else() {
        for (code, said, refused) in [
            (401, r#"{"error": {"message": "Unauthorized"}}"#, true),
            (400, r#"{"error": "Incorrect API key provided"}"#, true),
            (403, r#"{"error": "Country not supported"}"#, false),
            (404, "", false),
        ] {
            let (found, _) = found("xai", Some(Answer::status(code, said)), &[("XAI_API_KEY", "k")]).await;
            assert_eq!(matches!(found.models, Err(NoList::Key(_))), refused, "{code} {said}");
        }
    }

    #[test]
    fn whether_a_model_sees_is_written_in_many_ways() {
        for (said, sees) in [
            (r#"{"capabilities": {"vision": true}}"#, Some(true)),
            (r#"{"supports_image_in": false}"#, Some(false)),
            (
                r#"{"architecture": {"input_modalities": ["text", "image"]}}"#,
                Some(true),
            ),
            (r#"{"input_modalities": ["text"]}"#, Some(false)),
            (r#"{"object": "model"}"#, None),
        ] {
            assert_eq!(super::sees(&serde_json::from_str(said).unwrap()), sees, "{said}");
        }
    }
}

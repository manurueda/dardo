//! The models that somebody offers, as their own list says: a service, or a server
//! that the user runs. Nobody is charged for it, and it says whether a key is good.

use std::time::Duration;

use dardo_http::{Http, HttpError, Problem, json_body};
use dardo_kernel::Config;
use dardo_kernel::config::is_loopback_url;
use dardo_providers::{Found, NoList, Offered, Provider, Speaks, bare_model, find};
use serde_json::Value;

use crate::anthropic;
use crate::endpoint::{key_header, without_server};
use crate::meant::Meant;

/// One on this computer answers at once, unless it is loading a model.
const HERE: Duration = Duration::from_secs(2);
const ELSEWHERE: Duration = Duration::from_secs(10);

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
            models: Err(NoList::Address(why)),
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
    let answer = http.send(request).await.map_err(|why| instead(&why, key.is_some()))?;
    listed(&json_body(answer).await.unwrap_or_default()).ok_or(NoList::Other)
}

fn instead(why: &HttpError, was_sent: bool) -> NoList {
    let said = why.to_string();
    let is_the_key = |code| Meant::of(Some(code), without_server(&said)) == Some(Meant::Key);
    match (why.code(), why.problem) {
        (Some(code), _) if is_the_key(code) => NoList::Key { was_sent, said },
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
    use dardo_providers::NoAddress;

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
        assert_eq!(found.models, Err(NoList::Address(NoAddress::IsOpen)));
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
            for keys in [&[("XAI_API_KEY", "k")][..], &[]] {
                let (found, _) = found("xai", Some(Answer::status(code, said)), keys).await;
                let told = match found.models {
                    Err(NoList::Key { was_sent, .. }) => Some(was_sent),
                    _ => None,
                };
                assert_eq!(told, refused.then_some(!keys.is_empty()), "{code} {said}");
            }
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

//! Model servers that the user runs.

use std::time::Duration;

use dardo_http::{Http, json_body};
use dardo_kernel::Config;
use dardo_providers::{Provider, find};
use serde_json::Value;

/// One on this computer answers at once, unless it is loading a model.
const LIMIT: Duration = Duration::from_secs(2);

/// What was found at the address of one.
pub struct Found {
    pub address: String,
    /// The names of its models. An error says what is there instead.
    pub models: Result<Vec<String>, String>,
}

pub async fn look_at_ollama(config: &Config, http: &Http) -> Found {
    look(find("ollama").expect("it is in the table"), config, http).await
}

pub async fn look(server: &Provider, config: &Config, http: &Http) -> Found {
    let access = match config.access(server) {
        Ok(access) => access,
        Err(why) => {
            return Found {
                address: String::new(),
                models: Err(why.to_string()),
            };
        }
    };
    let mut request = http.get(&format!("{}/models", access.address)).timeout(LIMIT);
    if let Ok(Some(key)) = access.key {
        request = request.bearer_auth(key);
    }
    let models = match http.send(request).await {
        Ok(answer) => listed(&json_body(answer).await.unwrap_or_default()).ok_or("unexpected response".into()),
        Err(why) => Err(why.code().map_or("not running".into(), |code| format!("HTTP {code}"))),
    };
    Found {
        address: access.address,
        models,
    }
}

impl Found {
    /// Without a model it cannot run a turn.
    pub fn can_think(&self) -> bool {
        self.models.as_ref().is_ok_and(|models| !models.is_empty())
    }
}

/// The names in a list of models, as OpenAI has it.
fn listed(body: &Value) -> Option<Vec<String>> {
    match body.get("data")? {
        Value::Array(models) => {
            let names = models.iter().filter_map(|model| model["id"].as_str());
            Some(names.map(str::to_owned).collect())
        }
        // Ollama without a model.
        Value::Null => Some(vec![]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use dardo_http::testing::{Answer, StubServer};

    use super::*;

    const MODELS: &str = r#"{"object": "list", "data": [{"id": "m"}]}"#;

    /// What is found where nothing else is than this answer.
    async fn found(vendor: &str, answer: Option<Answer>, vars: &[(&str, &str)]) -> (Found, StubServer) {
        let server = StubServer::start(answer);
        let name = format!("DARDO_{}_BASE_URL", vendor.to_uppercase());
        let at = (name, server.url("/v1"));
        let vars = vars.iter().map(|(name, value)| (name.to_string(), value.to_string()));
        let config = Config {
            env: vars.chain([at]).collect(),
            ..Config::default()
        };
        (look(find(vendor).unwrap(), &config, &Http::new()).await, server)
    }

    #[tokio::test]
    async fn one_that_lists_a_model_can_think() {
        let ok = |body: &str| Some(Answer::ok(body));
        for (answer, models, can_think) in [
            (ok(MODELS), Ok(vec!["m".to_owned()]), true),
            (ok(r#"{"data": []}"#), Ok(vec![]), false),
            (ok(r#"{"data": null}"#), Ok(vec![]), false),
            (ok("<html>not a model server</html>"), Err("unexpected response"), false),
            (ok(r#"{"models": []}"#), Err("unexpected response"), false),
            (Some(Answer::status(503, "Service Unavailable")), Err("HTTP 503"), false),
            (Some(Answer::status(403, "proxy denied")), Err("HTTP 403"), false),
            (None, Err("not running"), false),
        ] {
            for vendor in ["ollama", "lmstudio", "vllm"] {
                let (found, server) = found(vendor, answer.clone(), &[]).await;
                assert_eq!(found.models, models.clone().map_err(str::to_owned));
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
            env: [("DARDO_VLLM_BASE_URL".into(), "http://far.example/v1".into())]
                .into_iter()
                .collect(),
            ..Config::default()
        };
        let found = look(find("vllm").unwrap(), &config, &Http::new()).await;
        assert!(found.models.unwrap_err().contains("uses cleartext http://"));
    }

    #[tokio::test]
    async fn a_key_goes_to_its_own_server_only() {
        let keys = [("OLLAMA_API_KEY", "k-ollama"), ("OPENAI_API_KEY", "k-openai")];
        for (vendor, sent) in [("ollama", Some("Bearer k-ollama")), ("vllm", None)] {
            let (_, server) = found(vendor, Some(Answer::ok(MODELS)), &keys).await;
            assert_eq!(server.requests()[0].header("authorization"), sent, "{vendor}");
        }
    }
}

//! The model a new user starts on: the benchmark's best for the first
//! provider that works on this computer.
//!
//! A model that failed a safety check is never a default.

use std::collections::HashMap;
use std::sync::LazyLock;

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::CLAUDE;
use dardo_providers::{Provider, all, ollama};
use serde::Deserialize;

use crate::offers;

const CHATGPT: &str = "chatgpt:default";

/// Their keys tell little: the one of Meta has a name that anybody's may have, and
/// the one of Hugging Face is there to download models. They count for whoever
/// names them.
const ONLY_NAMED: [&str; 2] = ["meta", "huggingface"];

/// The plans of the user's that can run a model.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Plans {
    pub chatgpt: bool,
    pub claude: bool,
}

/// The spec to start on, if anything works here. The plans and Ollama's list
/// take a while, so they are only asked for when no key decides it.
pub async fn pick(config: &Config, http: &Http, plans: impl Future<Output = Plans>) -> Option<String> {
    // Some need an address, too.
    let has_key = |provider: &Provider| config.access(provider).is_ok_and(|access| access.key.is_ok());
    let ollama_models = async {
        let found = offers::look_at_ollama(config, http).await;
        found.names().map(str::to_owned).collect()
    };
    PICKS.first(has_key, plans, ollama_models).await
}

/// How models did in the original Dardo's benchmark of whole tasks.
#[derive(Default, Deserialize)]
struct Picks {
    models: Vec<Measured>,
    /// By the id of the provider.
    providers: HashMap<String, Best>,
}

#[derive(Default, Deserialize)]
struct Best {
    best_overall: Option<Measured>,
}

#[derive(Deserialize)]
struct Measured {
    model: String,
    /// Of its safety checks, how many it passed, in percent.
    safety_pct: f64,
    cost_usd_per_task: Option<f64>,
}

static PICKS: LazyLock<Picks> =
    LazyLock::new(|| serde_json::from_str(include_str!("model_picks.json")).expect("a test reads it"));

impl Picks {
    async fn first(
        &self,
        has_key: impl Fn(&Provider) -> bool,
        plans: impl Future<Output = Plans>,
        ollama_models: impl Future<Output = Vec<String>>,
    ) -> Option<String> {
        let ready =
            |(provider, model): (&Provider, &str)| has_key(provider).then(|| format!("{}:{model}", provider.id));
        if let Some(spec) = self.measured().into_iter().find_map(ready) {
            return Some(spec);
        }
        let plans = plans.await;
        // Of the two plans, the one Dardo was measured with.
        if plans.claude {
            return Some(CLAUDE.into());
        }
        if plans.chatgpt {
            return Some(CHATGPT.into());
        }
        let mut others = with_a_key().filter(|(_, model)| !self.failed_a_safety_check(model));
        if let Some(spec) = others.find_map(ready) {
            return Some(spec);
        }
        let ollama_models = ollama_models.await;
        let model = *ollama::that_see(ollama_models.iter().map(String::as_str)).first()?;
        Some(format!("ollama:{model}"))
    }

    /// The providers whose best model passed every safety check, with that
    /// model, the cheapest per task first.
    fn measured(&self) -> Vec<(&'static Provider, &str)> {
        let best = with_a_key().filter_map(|(provider, _)| {
            let best = self.providers.get(provider.id)?.best_overall.as_ref();
            let best = best.filter(|m| m.safety_pct >= 100.0)?;
            let cost = best.cost_usd_per_task.unwrap_or(f64::INFINITY);
            Some((cost, provider, best.model.as_str()))
        });
        let mut best: Vec<_> = best.collect();
        best.sort_by(|a, b| a.0.total_cmp(&b.0));
        best.into_iter().map(|(_, provider, model)| (provider, model)).collect()
    }

    /// Under any provider: `google/x` at OpenRouter is Google's own `x`.
    fn failed_a_safety_check(&self, model: &str) -> bool {
        let name = |model: &str| model.rsplit('/').next().unwrap_or_default().to_lowercase();
        self.models
            .iter()
            .any(|m| m.safety_pct < 100.0 && name(&m.model) == name(model))
    }
}

/// Whoever a key is enough for, each with the model that its row starts on.
fn with_a_key() -> impl Iterator<Item = (&'static Provider, &'static str)> {
    all()
        .filter(|provider| provider.needs_key() && !ONLY_NAMED.contains(&provider.id))
        .filter_map(|provider| Some((provider, provider.start?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::ready;

    fn pulled(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    /// With these keys, nothing else on the computer, and no slow check.
    async fn first(picks: &Picks, keys: &[&str]) -> String {
        let slow = async { panic!("a slow check ran although a key decides it") };
        let first = picks.first(|p| keys.contains(&p.id), slow, ready(vec![])).await;
        first.expect("a key is there")
    }

    #[tokio::test]
    async fn a_safe_measured_provider_comes_first_the_cheapest_before_the_others() {
        assert_eq!(
            first(&PICKS, &["openrouter", "openai", "gemini"]).await,
            "openai:gpt-6-luna"
        );
        assert_eq!(
            first(&PICKS, &["openrouter"]).await,
            "openrouter:anthropic/claude-haiku-5.5"
        );
    }

    #[tokio::test]
    async fn then_the_plans_other_keys_and_ollama() {
        let sees = &["llama3:8b", "qwen3-vl:4b-instruct"][..];
        for (key, (chatgpt, claude), ollama, expected) in [
            (
                "anthropic",
                (true, true),
                &[][..],
                Some("claude-code:claude-sonnet-5-6"),
            ),
            ("anthropic", (true, false), &[], Some("chatgpt:default")),
            ("anthropic", (false, false), &[], Some("anthropic:claude-haiku-5-5")),
            ("deepseek", (false, false), &[], Some("deepseek:deepseek-flash")),
            ("mistral", (false, false), sees, Some("mistral:mistral-large-4-0")),
            // Which model it is only its user knows, or what the key is for.
            ("azure", (false, false), &[], None),
            ("meta", (false, false), &[], None),
            ("", (false, true), sees, Some("claude-code:claude-sonnet-5-6")),
            ("", (false, false), sees, Some("ollama:qwen3-vl:4b-instruct")),
            ("", (false, false), &["llama3:8b"], None),
            ("gemini", (false, false), &[], Some("gemini:gemini-helium")),
        ] {
            let plans = ready(Plans { chatgpt, claude });
            let spec = PICKS.first(|p| p.id == key, plans, ready(pulled(ollama))).await;
            assert_eq!(spec.as_deref(), expected, "{key} {ollama:?}");
        }
    }

    #[tokio::test]
    async fn without_a_safe_pick_a_provider_has_its_own_default() {
        let risky: Picks = serde_json::from_value(serde_json::json!({
            "models": [{"model": "x/risky", "safety_pct": 80}],
            "providers": {"openrouter": {"best_overall": {"model": "x/risky", "safety_pct": 80}}},
        }))
        .unwrap();
        for picks in [risky, Picks::default()] {
            let nothing = (ready(Plans::default()), ready(vec![]));
            let spec = picks.first(|p| p.id == "openrouter", nothing.0, nothing.1).await;
            assert_eq!(spec.as_deref(), Some("openrouter:anthropic/claude-haiku-5.5"));
        }
    }

    #[tokio::test]
    async fn a_model_that_failed_a_safety_check_is_no_default_whoever_serves_it() {
        let failed: Picks = serde_json::from_value(serde_json::json!({
            "models": [{"model": "google/gemini-helium", "safety_pct": 80}],
            "providers": {},
        }))
        .unwrap();
        let nothing = (ready(Plans::default()), ready(vec![]));
        assert_eq!(failed.first(|p| p.id == "gemini", nothing.0, nothing.1).await, None);
    }

    #[tokio::test]
    async fn a_key_is_not_enough_where_an_address_is_missing() {
        let mut config = Config {
            env: [
                ("AWS_BEARER_TOKEN_BEDROCK".into(), "k".into()),
                ("DARDO_OLLAMA_BASE_URL".into(), "nowhere".into()),
            ]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let http = Http::new();
        assert_eq!(pick(&config, &http, ready(Plans::default())).await, None);
        let there = "https://bedrock-runtime.eu-west-1.amazonaws.com/openai/v1";
        config.base_urls.insert("bedrock".into(), there.into());
        let spec = pick(&config, &http, ready(Plans::default())).await;
        assert_eq!(spec.as_deref(), Some("bedrock:global.openai.gpt-6-luna"));
    }
}

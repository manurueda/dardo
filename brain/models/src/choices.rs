//! What there is to choose of whoever thinks: their models, and how much each of them is to think.

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::split_spec;
use dardo_providers::{Choice, Provider, Speaks, find, name_of};

use crate::offers::look;
use crate::{claude_process, codex, efforts};

/// So many are found in a menu as their maker orders them. More of them are in the order of their names.
const AT_A_GLANCE: usize = 12;

/// Of whoever thinks with these settings. The first one does while the user has chosen none, and the one that
/// they have is among them. None: there is nobody to ask, or nobody knows what there is.
pub async fn choices(config: &Config, http: &Http) -> Vec<Choice> {
    let (vendor, model) = split_spec(&config.provider);
    match find(&vendor) {
        Some(provider) => of(provider, model, config, http).await,
        None => vec![],
    }
}

/// Who thinks while they have chosen none, where that is known without asking anybody.
pub(crate) fn usual(provider: &Provider) -> Option<Choice> {
    let start = provider.start?;
    let mut known = match provider.speaks {
        Speaks::ClaudeCode => claude_process::choices(),
        _ => vec![],
    };
    let at = known.iter().position(|choice| choice.id == start);
    Some(at.map_or_else(|| known_of(provider, start), |at| known.swap_remove(at)))
}

async fn of(provider: &'static Provider, model: &str, config: &Config, http: &Http) -> Vec<Choice> {
    let mut all = match provider.speaks {
        // Codex says it for each plan, with the one first that thinks by itself.
        Speaks::Codex => codex::choices(config).await.unwrap_or_default(),
        Speaks::ClaudeCode => claude_process::choices(),
        _ => offered(provider, config, http).await,
    };
    let start = provider.start.filter(|_| provider.speaks != Speaks::Codex);
    if let Some(start) = start {
        let at = all.iter().position(|choice| choice.id == start);
        let first = at.map_or_else(|| known_of(provider, start), |at| all.remove(at));
        all.insert(0, first);
    }
    let is_there = |choice: &Choice| choice.id == model;
    if !model.is_empty() && provider.start != Some(model) && !all.iter().any(is_there) {
        all.push(known_of(provider, model));
    }
    // Nobody could tell two of the same name from each other.
    let names: Vec<_> = all.iter().map(|choice| choice.name.clone()).collect();
    let is_double = |name: &String| names.iter().filter(|other| *other == name).count() > 1;
    for choice in &mut all {
        if is_double(&choice.name) {
            choice.name.clone_from(&choice.id);
        }
    }
    if let Some(usual) = all.first_mut() {
        usual.recommended = provider.recommended().any(|best| best.model == usual.id);
    }
    all
}

/// Those that take pictures, or may, as their list says it.
async fn offered(provider: &'static Provider, config: &Config, http: &Http) -> Vec<Choice> {
    let found = look(provider, config, http).await;
    let said = |id: &str| {
        let all = found.models.iter().flatten();
        all.filter(|one| one.id == id)
            .flat_map(|one| one.efforts.clone())
            .collect()
    };
    let that_see = found.that_see(provider).into_iter();
    let mut all: Vec<_> = that_see.map(|id| service(provider, id, said(id))).collect();
    if all.len() > AT_A_GLANCE {
        all.sort_by_cached_key(|choice| choice.name.to_lowercase());
    }
    all
}

/// What is known of it without its list.
fn known_of(provider: &Provider, id: &str) -> Choice {
    service(provider, id, vec![])
}

/// `said`: how much it can be asked to think, by the list that it is in. The page of its maker counts more.
fn service(provider: &Provider, id: &str, said: Vec<String>) -> Choice {
    let (efforts, effort) = match efforts::of(provider, id) {
        Some((efforts, usual)) => (efforts.into_iter().map(String::from).collect(), Some(usual.to_owned())),
        None => {
            let usual = efforts::by_itself(&said).cloned();
            (said, usual)
        }
    };
    Choice {
        id: id.into(),
        name: name_of(id),
        efforts,
        effort,
        recommended: false,
    }
}

#[cfg(test)]
mod tests {
    use dardo_http::testing::{Answer, StubServer};
    use serde_json::json;

    use super::*;
    use crate::testing::settings;

    /// Whether anybody listens or not: the row is there for them before the list is.
    #[tokio::test]
    async fn the_one_that_thinks_by_itself_is_first_with_its_efforts() {
        let list = json!({"data": [{"id": "gpt-6.3-astra"}, {"id": "gpt-6-luna"}, {"id": "text-embedding-4"}]});
        for (answer, others) in [(Answer::ok(list.to_string()), 1), (Answer::status(500, ""), 0)] {
            let server = StubServer::start([answer]);
            let mut config = settings("openai", server.url("/v1"), &[("OPENAI_API_KEY", "k")]);
            config.provider = "openai:gpt-6-luna".into();
            let all = choices(&config, &Http::new()).await;
            let first = &all[0];
            assert_eq!(
                (first.id.as_str(), first.recommended, all.len()),
                ("gpt-6-luna", true, 1 + others)
            );
            assert_eq!(first.effort.as_deref(), Some("medium"));
            assert!(all.iter().all(|choice| choice.takes("max")), "{all:?}");
        }
    }

    /// The free one of ChatGPT has no Terra, and how good a newer one is nobody knows yet.
    #[cfg(unix)]
    #[tokio::test(flavor = "local")]
    async fn a_plan_has_one_that_is_recommended_and_that_one_is_the_first() {
        use crate::testing::Stub;
        for (plan, first, is_recommended) in [
            (
                &["gpt-6.3-astra", "gpt-6-luna", "gpt-6.1-terra"][..],
                "gpt-6.1-terra",
                true,
            ),
            (&["gpt-5.6-luna", "gpt-6-luna"], "gpt-6-luna", true),
            (&["gpt-6-luna", "gpt-6.2-terra"], "gpt-6.2-terra", false),
        ] {
            let stub = Stub::codex("");
            let models: Vec<_> = plan.iter().map(|id| json!({"model": id})).collect();
            stub.set(&format!("models='{}'", json!({"result": {"data": models}})));
            let env = stub.env();
            let config = Config {
                provider: "chatgpt:gpt-6-luna".into(),
                data_dir: env.home().join("data"),
                env,
                ..Config::default()
            };
            let all = choices(&config, &Http::new()).await;
            let labels: Vec<_> = all.iter().map(|choice| choice.recommended).collect();
            assert_eq!((&*all[0].id, labels[0]), (first, is_recommended));
            assert!(!labels[1..].contains(&true), "{all:?}");
        }
    }

    /// Of a model that they pass on they say how much it can think, and of another one nothing.
    #[tokio::test]
    async fn a_list_that_says_how_much_each_can_think_is_heard() {
        let one = |id: &str, reasoning: serde_json::Value| json!({"id": id, "architecture": {"input_modalities": ["text", "image"]}, "reasoning": reasoning});
        let list = json!({"data": [
            one("a/always", json!({"mandatory": true, "supported_efforts": ["max", "high", "low"]})),
            one("a/both", json!({"mandatory": false, "supported_efforts": ["high", "minimal", "none"]})),
            one("a/unsaid", json!({"mandatory": false, "supported_efforts": null})),
            one("a/never", json!(null)),
        ]});
        let server = StubServer::start([Answer::ok(list.to_string())]);
        let mut config = settings("openrouter", server.url("/v1"), &[("OPENROUTER_API_KEY", "k")]);
        config.provider = "openrouter:a/both".into();
        let all = choices(&config, &Http::new()).await;
        let found = |id: &str| {
            let one = all.iter().find(|choice| choice.id == id).expect(id);
            (one.efforts.join(" "), one.effort.clone().unwrap_or_default())
        };
        assert_eq!(found("a/always"), ("low high max".into(), "low".into()));
        assert_eq!(found("a/both"), ("none minimal high".into(), "none".into()));
        for id in ["a/unsaid", "a/never"] {
            assert_eq!(found(id), Default::default(), "{id}");
        }
    }
}

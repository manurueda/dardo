//! From a `vendor:model` in the settings to its adapter.

use std::rc::Rc;

use dardo_http::Http;
use dardo_kernel::config::{ConfigError, split_spec};
use dardo_kernel::model::{Space, System};
use dardo_kernel::{Config, Conversation, Model};
use dardo_language::ENGLISH;
use dardo_providers::{BARRED, Speaks, all, find};
use dardo_text::text::quoted;

use crate::anthropic::Anthropic;
use crate::claude_code::ClaudeCodeModel;
use crate::claude_process::{ClaudeCode, KeptClaude};
use crate::codex::{self, ChatGpt};
use crate::computer_use::ComputerUse;
use crate::fake::Fake;
use crate::gemini::Gemini;
use crate::manners::Manners;
use crate::openai_compatible::OpenAiCompatible;
use crate::openai_responses::OpenAiResponses;
use crate::talk::Talk;
use crate::thinking::ways;

/// The one that plays a script. It is nobody's.
const FAKE: &str = "fake";
/// Turns of one Claude Code process: it keeps every screenshot it was sent.
const TURNS: u32 = 24;
/// It does as many goals as with more thought, and begins sooner
/// (BENCHMARKS.md).
const EFFORT: &str = "low";

/// A service without its key is made all the same: its first request says
/// which key is missing, and nothing is sent.
pub fn make(spec: &str, config: &Config, http: &Http) -> Result<Rc<dyn Model>, ConfigError> {
    let (vendor, model) = split_spec(spec);
    if vendor == FAKE {
        return Ok(Rc::new(Fake::new(model, &config.env)?));
    }
    let provider = find(&vendor).ok_or_else(|| unknown(&vendor))?;
    // Only a program knows which one it takes by itself.
    if model.is_empty() && !provider.is_a_plan() {
        let such_as = provider.start.unwrap_or("<model>");
        let why = format!("provider spec {} needs a model, e.g. {vendor}:{such_as}", quoted(spec));
        return Err(ConfigError::new(why));
    }
    let access = || config.access(provider);
    let ways = |address: &str| ways(provider, address, model, config);
    Ok(match provider.speaks {
        Speaks::ClaudeCode => Rc::new(ClaudeCodeModel::new(model, &config.env)),
        Speaks::Codex => {
            let codex = codex::find(&config.env, &config.codex_bin);
            let folder = config.data_dir.join("chatgpt-workdir");
            Rc::new(ChatGpt::new(model, &config.codex_effort, codex, folder))
        }
        Speaks::Chat(chat) => {
            let access = access()?;
            let manners = Manners::chat(&chat, ways(&access.address));
            Rc::new(OpenAiCompatible::new(http, provider, &chat, manners, model, access))
        }
        Speaks::Responses => {
            let access = access()?;
            let manners = Manners::new(ways(&access.address));
            Rc::new(OpenAiResponses::new(http, provider, manners, model, access))
        }
        Speaks::Messages => {
            let access = access()?;
            let manners = Manners::new(ways(&access.address));
            Rc::new(Anthropic::new(http, provider, manners, model, access))
        }
        Speaks::Gemini => Rc::new(Gemini::new(http, provider, model, access()?)),
        Speaks::GeminiComputer => Rc::new(ComputerUse::new(http, provider, model, access()?)),
    })
}

/// A conversation with the model of a spec. `None`: this one is asked anew each time,
/// or nobody can make it, and then [`make`] says why.
pub fn conversation(spec: &str, config: &Config, http: &Http, system: System) -> Option<Box<dyn Conversation>> {
    let (vendor, model) = split_spec(spec);
    let provider = find(&vendor)?;
    Some(match provider.speaks {
        Speaks::ClaudeCode => {
            let claude = ClaudeCode::new(&config.env);
            let system = move || system(Space::Pixels);
            Box::new(KeptClaude::new(claude, model, Some(EFFORT), system, TURNS))
        }
        // It writes no lines.
        Speaks::GeminiComputer => return None,
        _ => {
            let model = make(spec, config, http).ok()?;
            let space = config.coordinate_space.or(model.space());
            // What a server of theirs has read, it still knows when the words come.
            Box::new(Talk::new(model, space, provider.is_their_own(), system))
        }
    })
}

/// Whoever has a plan that Dardo may not use reads why, and not that nobody
/// knows it.
pub fn unknown(vendor: &str) -> ConfigError {
    ConfigError::new(match BARRED.iter().find(|plan| plan.ids.contains(&vendor)) {
        Some(plan) => format!("{} To take that one: dardo use {}", plan.told(ENGLISH), plan.instead),
        None => {
            let mut known: Vec<&str> = all().map(|provider| provider.id).chain([FAKE]).collect();
            known.sort_unstable();
            format!(
                "unknown provider vendor {}; known: {}",
                quoted(vendor),
                known.join(", ")
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{env, events, reply_to, sent};
    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::StreamTiming;
    use dardo_kernel::config::{Ollama, Think};
    use dardo_kernel::model::Space;
    use dardo_providers::At;
    use serde_json::{Value, json};

    fn error(spec: &str) -> String {
        make(spec, &Config::default(), &Http::new())
            .err()
            .expect(spec)
            .to_string()
    }

    /// With an address for those that have none until somebody says it.
    fn anywhere() -> Config {
        let mut config = Config::default();
        for provider in all() {
            if let At::Theirs(like) = provider.at {
                let address = like.replace(['<', '>'], "");
                config.base_urls.insert(provider.id.into(), address);
            }
        }
        config
    }

    #[test]
    fn everybody_is_made_and_named() {
        for provider in all() {
            for vendor in [provider.id].iter().chain(provider.also) {
                let model = make(&format!("{vendor}:m"), &anywhere(), &Http::new()).unwrap();
                assert_eq!(model.name(), format!("{}:m", provider.id));
                let on_grid = matches!(provider.id, "gemini" | "vertex" | "deepseek" | "meta");
                let space = if on_grid { Space::Norm1000 } else { Space::Pixels };
                assert_eq!(model.space(), space, "{vendor}");
            }
        }
    }

    #[test]
    fn some_need_no_model() {
        for (spec, name) in [
            ("fake", "fake:scripted"),
            ("chatgpt:", "chatgpt:default"),
            ("codex", "chatgpt:default"),
            ("claude-code:", "claude-code:claude-sonnet-5-6"),
            (" OpenRouter : x/y:free ", "openrouter:x/y:free"),
        ] {
            assert_eq!(make(spec, &Config::default(), &Http::new()).unwrap().name(), name);
        }
        for (spec, why) in [
            ("grok:", "provider spec 'grok:' needs a model, e.g. grok:grok-4.7"),
            ("vllm", "provider spec 'vllm' needs a model, e.g. vllm:<model>"),
        ] {
            assert_eq!(error(spec), why);
        }
    }

    #[test]
    fn whoever_writes_lines_can_hold_a_conversation() {
        let talk = |spec: &str| conversation(spec, &anywhere(), &Http::new(), Box::new(|_| "SYS".into()));
        for provider in all() {
            let spec = format!("{}:m", provider.id);
            let Some(talk) = talk(&spec) else {
                assert!(matches!(provider.speaks, Speaks::GeminiComputer), "{spec}");
                continue;
            };
            let model = make(&spec, &anywhere(), &Http::new()).unwrap();
            assert_eq!((talk.name(), talk.space()), (&*spec, model.space()));
            let is_free = provider.is_their_own() || provider.id == "claude-code";
            assert_eq!(talk.reads_ahead(), is_free, "{spec}");
        }
        for spec in ["fake:demo", "acme:m", "openai", "openai-realtime:m"] {
            assert!(talk(spec).is_none(), "{spec}");
        }
    }

    #[test]
    fn a_vendor_nobody_knows_is_an_error_of_the_settings() {
        for spec in ["nonsense", ":", ":gpt", "open router:gpt", "gemini-live:x"] {
            let error = error(spec);
            let vendor = spec.split(':').next().unwrap();
            assert!(
                error.starts_with(&format!(
                    "unknown provider vendor '{vendor}'; known: alibaba, anthropic, "
                )),
                "{error}"
            );
        }
    }

    #[test]
    fn a_plan_that_may_not_be_used_says_why_and_what_may() {
        assert_eq!(
            error("glm-coding-plan:glm-5.3"),
            "Z.ai allows GLM Coding Plan only in programming tools, and Dardo is none. Dardo does work with a key of \
             GLM. To take that one: dardo use zai"
        );
    }

    #[tokio::test]
    async fn an_address_or_a_key_that_is_not_usable_sends_nothing() {
        let away = env(&[("DARDO_OPENROUTER_BASE_URL", "http://example.com/v1")]);
        let config = Config {
            env: away,
            ..Config::default()
        };
        assert!(make("openrouter:m", &config, &Http::new()).is_err());

        let server = StubServer::start([Answer::ok("")]);
        for provider in all().filter(|provider| provider.needs_key()) {
            let key = provider.key.unwrap();
            // A model for computers is where the others are.
            let places = [provider.id, "gemini"].map(|id| (id.to_owned(), server.url("/v1")));
            let mut config = Config {
                base_urls: places.into(),
                ..Config::default()
            };
            // The second one as `[keys]` in the settings names it.
            for variable in [key.variables[0], "MY_KEY"] {
                config.key_envs.get_mut(key.id).unwrap().insert(0, variable.into());
                let model = make(&format!("{}:m", provider.id), &config, &Http::new()).unwrap();
                let error = reply_to(&*model, "go", &[], &StreamTiming::start()).await.unwrap_err();
                let why = format!("no {} API key (dardo key {}, or set {variable})", key.of, key.id);
                assert_eq!(error.to_string(), why);
            }
        }
        assert!(server.requests().is_empty());
    }

    #[cfg(unix)]
    #[tokio::test(flavor = "local")]
    async fn codex_works_in_the_data_folder_with_the_effort_of_the_settings() {
        let stub = crate::testing::Stub::codex("chat 'wait 1'; finish");
        let config = Config {
            env: stub.env(),
            data_dir: stub.env().home().join("data"),
            codex_effort: "high".into(),
            ..Config::default()
        };
        let model = make("chatgpt:m", &config, &Http::new()).unwrap();
        reply_to(&*model, "go", &[], &StreamTiming::start()).await.unwrap();
        assert!(stub.seen("folder")[0].ends_with("/data/chatgpt-workdir"));
        let asked = stub.messages().pop().unwrap();
        assert_eq!(
            (&asked["method"], &asked["params"]["effort"]),
            (&json!("turn/start"), &json!("high"))
        );
    }

    /// The bodies and the keys `vendor` was sent for each of `settings`.
    async fn asked(vendor: &str, vars: &[(&str, &str)], settings: Vec<Config>) -> Vec<(Value, Option<String>)> {
        let reply = || events(&[json!({"choices": [{"delta": {"content": "wait 1\n"}}]})]);
        let server = StubServer::start(settings.iter().map(|_| reply()));
        let count = settings.len();
        for mut config in settings {
            config.base_urls.insert(vendor.into(), server.url("/v1"));
            config.env = env(vars);
            let model = make(&format!("{vendor}:m"), &config, &Http::new()).unwrap();
            reply_to(&*model, "go", &[], &StreamTiming::start()).await.unwrap();
        }
        let keys = server
            .requests()
            .iter()
            .map(|r| r.header("authorization").map(str::to_owned))
            .collect::<Vec<_>>();
        assert_eq!(keys.len(), count);
        sent(&server).into_iter().zip(keys).collect()
    }

    #[tokio::test]
    async fn a_server_of_the_users_gets_its_own_key_or_the_common_one() {
        let vars = [("OPENAI_COMPATIBLE_API_KEY", "common"), ("OLLAMA_API_KEY", "own")];
        for (vendor, key) in [
            ("openai-compatible", Some("Bearer common")),
            ("lmstudio", Some("Bearer common")),
            ("vllm", Some("Bearer common")),
            ("ollama", Some("Bearer own")),
        ] {
            assert_eq!(
                asked(vendor, &vars, vec![Config::default()]).await[0].1.as_deref(),
                key,
                "{vendor}"
            );
        }
        // A key meant for another server never goes to Ollama.
        assert_eq!(asked("ollama", &vars[..1], vec![Config::default()]).await[0].1, None);
    }

    #[tokio::test]
    async fn the_settings_decide_how_much_such_a_server_thinks() {
        let effort = || Config {
            reasoning_effort: " low ".into(),
            ..Config::default()
        };
        let thinks = |think| Config {
            ollama: Ollama { think },
            ..effort()
        };
        let some = Think::Models(vec!["m".into()]);
        let ollama = vec![Config::default(), effort(), thinks(Think::All(true)), thinks(some)];
        let efforts: Vec<Value> = asked("ollama", &[], ollama)
            .await
            .iter()
            .map(|(b, _)| json!([b["reasoning_effort"], b["think"]]))
            .collect();
        assert_eq!(
            efforts,
            [
                json!(["none", false]),
                json!(["none", false]),
                json!(["low", null]),
                json!(["low", null])
            ]
        );
        let other = asked("vllm", &[], vec![Config::default(), effort()]).await;
        assert_eq!(
            (&other[0].0["reasoning_effort"], &other[1].0["reasoning_effort"]),
            (&json!("none"), &json!("low"))
        );
    }
}

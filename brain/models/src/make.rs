//! From a `vendor:model` in the settings to its adapter.

use std::rc::Rc;

use dardo_http::Http;
use dardo_kernel::config::{ConfigError, is_loopback_url, split_spec};
use dardo_kernel::model::{Space, System};
use dardo_kernel::redact::looks_like_a_key;
use dardo_kernel::{Config, Conversation, Model};
use dardo_language::ENGLISH;
use dardo_providers::ollama::in_its_cloud;
use dardo_providers::{BARRED, Provider, Speaks, find, near};
use dardo_text::text::quoted;

use crate::anthropic::Anthropic;
use crate::claude_code::ClaudeCodeModel;
use crate::claude_process::{ClaudeCode, EFFORT, KeptClaude};
use crate::codex::{ChatGpt, KeptChatGpt};
use crate::computer_use::ComputerUse;
use crate::efforts::needs_minutes;
use crate::fake::Fake;
use crate::followed;
use crate::gemini::Gemini;
use crate::manners::Manners;
use crate::ollama::{self, Ollama};
use crate::openai_compatible::OpenAiCompatible;
use crate::openai_responses::OpenAiResponses;
use crate::talk::{Talk, Terms};
use crate::thinking::ways;

/// The one that plays a script. It is nobody's.
const FAKE: &str = "fake";
/// Turns of one Claude Code process, or of one thread of Codex: it keeps every
/// screenshot it was sent.
const TURNS: u32 = 24;

/// A service without its key is made all the same: its first request says
/// which key is missing, and nothing is sent.
pub fn make(spec: &str, config: &Config, http: &Http) -> Result<Rc<dyn Model>, ConfigError> {
    let (vendor, model) = split_spec(spec);
    if vendor == FAKE {
        return Ok(Rc::new(Fake::new(model, &config.env)?));
    }
    let (provider, model) = row(spec)?;
    made(provider, model, config, http)
}

/// Whose model a spec names, and which.
fn row(spec: &str) -> Result<(&'static Provider, &str), ConfigError> {
    let (vendor, model) = split_spec(spec);
    let provider = find(&vendor).ok_or_else(|| unknown(&vendor))?;
    // Only a program knows which one it takes by itself.
    if model.is_empty() && !provider.is_a_plan() {
        let such_as = provider.start.unwrap_or("<model>");
        let why = format!("provider spec {} needs a model, e.g. {vendor}:{such_as}", quoted(spec));
        return Err(ConfigError::new(why));
    }
    Ok((provider, model))
}

/// [`make`] for a row of the table, or for one that a test changed.
pub(crate) fn made(
    provider: &Provider,
    model: &str,
    config: &Config,
    http: &Http,
) -> Result<Rc<dyn Model>, ConfigError> {
    let access = || config.access(provider);
    let manners = || Manners::new(provider, model, ways(provider, config));
    let is_slow = !provider.is_a_plan() && config.effort_of(provider).is_some_and(needs_minutes);
    let http = if is_slow { &http.patient() } else { http };
    Ok(match provider.speaks {
        Speaks::ClaudeCode => {
            let effort = config.effort_of(provider);
            Rc::new(ClaudeCodeModel::new(model, effort, ClaudeCode::of(config)))
        }
        Speaks::Codex => Rc::new(ChatGpt::new(model, config)),
        Speaks::Chat(chat) => {
            let access = access()?;
            // Whatever they call it.
            if provider.is_their_own() && ollama::is_at(&access.address) {
                return Ok(Rc::new(Ollama::new(http, provider, model, access, config)));
            }
            Rc::new(OpenAiCompatible::new(http, provider, &chat, manners(), model, access))
        }
        Speaks::Responses => Rc::new(OpenAiResponses::new(http, provider, manners(), model, access()?)),
        Speaks::Messages => Rc::new(Anthropic::new(http, provider, manners(), model, access()?)),
        Speaks::Gemini => {
            let effort = config.effort_of(provider);
            Rc::new(Gemini::new(http, provider, model, access()?, effort))
        }
        Speaks::GeminiComputer => Rc::new(ComputerUse::new(http, provider, model, access()?)),
        Speaks::Ollama => Rc::new(Ollama::new(http, provider, model, access()?, config)),
    })
}

/// A conversation with the model of a spec. `None`: this one is asked anew each time,
/// or nobody can make it, and then [`make`] says why.
/// It goes on with whatever the user chooses for that meanwhile.
pub fn conversation(spec: &str, config: &Config, http: &Http, system: System) -> Option<Box<dyn Conversation>> {
    let (http, system) = (http.clone(), Rc::new(system));
    followed::conversation(spec, config, move |spec, config| {
        let (provider, model) = row(spec).ok()?;
        let system = system.clone();
        talk_with(provider, model, config, &http, Box::new(move |space| system(space)))
    })
}

/// [`conversation`] for a row of the table, or for one that a test changed.
pub(crate) fn talk_with(
    provider: &Provider,
    model: &str,
    config: &Config,
    http: &Http,
    system: System,
) -> Option<Box<dyn Conversation>> {
    if !provider.can_talk() {
        return None;
    }
    Some(match provider.speaks {
        Speaks::ClaudeCode => {
            let claude = ClaudeCode::of(config);
            let effort = config.effort_of(provider).unwrap_or(EFFORT);
            let system = move || system(Space::Pixels);
            Box::new(KeptClaude::new(claude, model, Some(effort), system, TURNS))
        }
        Speaks::Codex => {
            let codex = ChatGpt::new(model, config);
            let space = config.coordinate_space.or(codex.space());
            Box::new(KeptChatGpt::new(codex, space, system, TURNS))
        }
        _ => {
            let terms = Terms {
                is_theirs: provider.is_their_own(),
                is_free: runs_at_theirs(provider, model, config),
                // The usual one is only for the planner, which writes a step at a time.
                limit: config.named.contains("max_tokens").then_some(config.max_tokens),
            };
            let model = made(provider, model, config, http).ok()?;
            let space = config.coordinate_space.or(model.space());
            Box::new(Talk::new(model, space, terms, system))
        }
    })
}

/// Whether the model itself is on a computer of the user's. One of their servers may hand on
/// what it gets, to a service that is paid for each question.
fn runs_at_theirs(provider: &Provider, model: &str, config: &Config) -> bool {
    let is_here = config.base_url(provider.place()).is_ok_and(|url| is_loopback_url(&url));
    // One takes that for any service on the web that is not in the table.
    let may_be_a_service = provider.id == "openai-compatible" && !is_here;
    provider.is_their_own() && !provider.passes_on && !in_its_cloud(model) && !may_be_a_service
}

/// Somebody typed a key where a name belongs. It is not said again.
pub(crate) fn that_is_a_key(whose: &str) -> ConfigError {
    ConfigError::new(format!(
        "that looks like a key and not like a model. To give Dardo a key: dardo key {whose}"
    ))
}

/// Whoever has a plan that Dardo may not use reads why, and not that nobody
/// knows it.
pub fn unknown(vendor: &str) -> ConfigError {
    if looks_like_a_key(vendor) {
        return that_is_a_key("NAME");
    }
    ConfigError::new(match BARRED.iter().find(|plan| plan.ids.contains(&vendor)) {
        // It ends with an address, which stays alone at the end of its line.
        Some(plan) => format!("{}\nTo take that one: dardo use {}", plan.told(ENGLISH), plan.instead),
        None => {
            let near = near(vendor).join(", ");
            let near = if near.is_empty() {
                near
            } else {
                format!("; near it: {near}")
            };
            format!(
                "unknown provider vendor {}{near} (dardo models lists them all)",
                quoted(vendor)
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manners::ROOM;
    use crate::testing::{env, events, lines, reply_to, sent};
    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::StreamTiming;
    use dardo_kernel::config::Sources;
    use dardo_kernel::model::Space;
    use dardo_providers::{At, all};
    use futures_util::TryStreamExt;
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
                let on_grid = match provider.speaks {
                    Speaks::Chat(chat) => chat.on_grid,
                    speaks => speaks == Speaks::Gemini,
                };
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
            // LiteLLM hands on to whoever is paid.
            let is_free = provider.is_their_own() && provider.id != "litellm" || provider.id == "claude-code";
            assert_eq!(talk.reads_ahead(), is_free, "{spec}");
        }
        for spec in ["fake:demo", "acme:m", "openai", "openai-realtime:m"] {
            assert!(talk(spec).is_none(), "{spec}");
        }
    }

    /// Elsewhere each question about the screen would be paid twice.
    #[test]
    fn only_who_runs_at_the_users_sees_the_screen_before_they_have_finished() {
        let (here, web) = ("http://127.0.0.1:9999/v1", "https://models.example/v1");
        for (spec, address, reads_ahead) in [
            ("vllm:m", here, true),
            // The user has it on another computer.
            ("vllm:m", web, true),
            ("ollama:qwen3-vl:4b", here, true),
            ("ollama:gemma4:cloud", here, false),
            ("litellm:m", here, false),
            ("openai-compatible:m", here, true),
            ("openai-compatible:gemma4:cloud", here, false),
            ("openai-compatible:m", web, false),
            ("groq:m", web, false),
        ] {
            let config = Config {
                base_urls: [(split_spec(spec).0, address.to_owned())].into(),
                ..Config::default()
            };
            let talk = conversation(spec, &config, &Http::new(), Box::new(|_| "SYS".into())).unwrap();
            assert_eq!(talk.reads_ahead(), reads_ahead, "{spec} at {address}");
        }
    }

    /// With settings that say this, and what the server was asked for two questions.
    async fn asked_twice(spec: &str, settings: &str, answers: Vec<Answer>) -> Vec<Value> {
        let (server, home) = (StubServer::start(answers), tempfile::tempdir().unwrap());
        let file = home.path().join("config.toml");
        let place = find(&split_spec(spec).0).unwrap().place();
        let address = server.url("/v1");
        std::fs::write(&file, format!("{settings}\nbase_urls.{place} = '{address}'")).unwrap();
        let config = Config::load(Sources {
            env: env(&[("OPENAI_API_KEY", "k")]),
            file: Some(file),
            ..Sources::default()
        });
        let mut talk = conversation(spec, &config.unwrap(), &Http::new(), Box::new(|_| "SYS".into())).unwrap();
        for _ in 0..2 {
            talk.ready().await.unwrap();
            let timing = StreamTiming::start();
            let said: Vec<String> = talk.ask("go", &[], &timing).try_collect().await.unwrap();
            assert_eq!(said, ["ok"]);
        }
        sent(&server)
    }

    /// Whoever set one to pay little has it in Live, too.
    #[tokio::test]
    async fn a_limit_that_the_user_set_counts_in_a_conversation() {
        for (settings, most) in [("max_tokens = 300", 300), ("max_turns = 4", 4096)] {
            let ok = || {
                events(&[
                    json!({"type": "response.output_text.delta", "delta": "ok"}),
                    json!({"type": "response.completed", "response": {}}),
                ])
            };
            for asked in asked_twice("openai:m", settings, vec![ok(), ok()]).await {
                // Beside what it thinks.
                assert_eq!(asked["max_output_tokens"], most + ROOM, "{settings}");
            }
        }
    }

    /// It would read gigabytes from the disk for nobody whenever the computer starts.
    #[tokio::test]
    async fn ollama_loads_a_model_once_somebody_has_asked_it_something() {
        let ok = || lines(&[json!({"message": {"content": "ok"}, "done": true, "done_reason": "stop"})]);
        let loaded = Answer::ok(json!({"done": true, "done_reason": "load"}).to_string());
        let asked = asked_twice("ollama:m", "", vec![ok(), loaded, ok()]).await;
        let said: Vec<_> = asked
            .iter()
            .map(|body| body["messages"].as_array().unwrap().len())
            .collect();
        // The question, then nothing but the name of the model, and then the next question.
        assert_eq!(said, [2, 0, 4]);
    }

    #[test]
    fn a_vendor_nobody_knows_is_an_error_of_the_settings() {
        for (spec, vendor, near) in [
            ("nonsense", "nonsense", ""),
            (":", "", ""),
            (":gpt", "", ""),
            ("open router:gpt", "open router", "; near it: openrouter"),
            ("gemini-live:x", "gemini-live", "; near it: gemini"),
            (
                "llama",
                "llama",
                "; near it: llama-cpp, llama-swap, llamafile, ollama, ollama-cloud",
            ),
        ] {
            let said = format!("unknown provider vendor '{vendor}'{near} (dardo models lists them all)");
            assert_eq!(error(spec), said);
        }
    }

    /// After "dardo key", or "dardo use".
    #[test]
    fn a_key_in_the_place_of_a_name_is_not_said_again() {
        let error = error(&"a1B2".repeat(8));
        assert_eq!(
            error,
            "that looks like a key and not like a model. To give Dardo a key: dardo key NAME"
        );
    }

    /// Nothing else is on the line behind the address, so one can press or copy it.
    #[test]
    fn a_plan_that_may_not_be_used_says_why_and_what_may() {
        assert_eq!(
            error("glm-coding-plan:glm-5.3"),
            "Z.ai allows GLM Coding Plan only in programming tools, and Dardo is none. Dardo does work with a key of \
             GLM. What Z.ai says: https://docs.z.ai/legal-agreement/subscription-terms\nTo take that one: dardo use zai"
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
            for variable in [key.variables.first().copied(), Some("MY_KEY")] {
                if let Some(name) = variable {
                    config.key_envs.get_mut(key.id).unwrap().insert(0, name.into());
                }
                let model = make(&format!("{}:m", provider.id), &config, &Http::new()).unwrap();
                let error = reply_to(&*model, "go", &[], &StreamTiming::start()).await.unwrap_err();
                let or_set = variable.map(|name| format!(", or set {name}")).unwrap_or_default();
                let why = format!("no {} API key (dardo key {}{or_set})", key.of, key.id);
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

    /// In their language, with the model that was asked and where they take another one.
    #[cfg(unix)]
    #[tokio::test]
    async fn both_ways_to_claude_code_say_why_it_does_not_think() {
        use crate::testing::Stub;
        use dardo_language::Written;
        use dardo_providers::Where;

        let spanish = Written::of("es").unwrap().texts();
        for (said, told) in [
            (
                "Not logged in · Please run /login",
                "Nadie ha iniciado sesión en Claude Code. Escribe «claude auth login» en un terminal e inicia sesión.",
            ),
            (
                "Model m not found",
                "Claude Code no tiene el modelo «m», o no para ti. Elige otro en los ajustes, en General. El modelo ha \
                 fallado: Claude Code error: Model m not found",
            ),
        ] {
            let stub = Stub::claude(&format!("start; fail '\"result\":\"{said}\"'"));
            let config = Config {
                env: stub.env(),
                choose_in: Where::Settings("dardo"),
                ..Config::default()
            };
            let (spec, http, timing) = ("claude-code:m", Http::new(), StreamTiming::start());
            let step = make(spec, &config, &http).unwrap();
            let planned = reply_to(&*step, "go", &[], &timing).await;
            let mut talk = conversation(spec, &config, &http, Box::new(|_| "SYS".into())).unwrap();
            talk.ready().await.unwrap();
            let answered: Result<Vec<String>, _> = talk.ask("go", &[], &timing).try_collect().await;
            for error in [planned.unwrap_err(), answered.unwrap_err()] {
                assert_eq!(error.told(spanish), told);
            }
        }
    }

    /// The bodies and the keys `vendor` was sent for each of `settings`.
    async fn asked(vendor: &str, vars: &[(&str, &str)], settings: Vec<Config>) -> Vec<(Value, Option<String>)> {
        let reply = || match vendor {
            "ollama" => lines(&[json!({"message": {"content": "wait 1\n"}, "done": true})]),
            _ => events(&[json!({"choices": [{"delta": {"content": "wait 1\n"}}]})]),
        };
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
        let effort = Config {
            reasoning_effort: " low ".into(),
            ..Config::default()
        };
        let asked = asked("vllm", &[], vec![Config::default(), effort]).await;
        let efforts: Vec<_> = asked.iter().map(|(body, _)| &body["reasoning_effort"]).collect();
        assert_eq!(efforts, ["none", "low"]);
    }
}

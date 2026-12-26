//! Somebody else thinks from now on. They are asked for a word first, and of whoever
//! does not answer nothing is kept.

use std::time::Duration;

use dardo_http::Http;
use dardo_kernel::config::{Env, user_file};
use dardo_kernel::job::off_thread;
use dardo_kernel::{Config, Model};
use dardo_providers::{Is, NotOpen, Offer, Pick, Provider, Trouble, Where};
use tokio::time::timeout;

use crate::accounts;
use crate::choose::{Chosen, choose_from, moves};
use crate::make::make;
use crate::offers::look;
use crate::ping::ping;

/// A server of the user's may have to read a large model from its disk first.
const PATIENCE: Duration = Duration::from_secs(180);

/// The key goes into the safe place of the system, and who it is into the settings file
/// of the user.
pub async fn take(pick: &Pick, config: &Config, http: &Http) -> Result<(), Trouble> {
    let (provider, of) = (pick.provider, pick.provider.name);
    let mut settings = with_key(pick, config)?;
    let chosen = choose_from(provider, &pick.model, pick.address(), &mut settings, http).await?;
    if provider.is_a_plan() {
        let is = Is::Plan(accounts::check(&settings).await.sign_in(provider));
        if let Some(trouble) = (Offer { provider, is }).trouble(settings.choose_in) {
            return Err(trouble);
        }
    }
    if let Some(missing) = settings.missing_key(&chosen.spec) {
        return Err(missing.trouble(settings.choose_in));
    }
    let model = make(&chosen.spec, &settings, http).map_err(|why| Trouble::Odd {
        of,
        said: why.to_string(),
    })?;
    answers(of, &*model).await?;
    let key = provider.key_name().zip(pick.key()?);
    let key = key.map(|(name, key)| (name, key.to_owned()));
    let env = config.env.clone();
    let kept = off_thread(move || keep(&chosen, key, &env)).await;
    kept.map_err(|why| Trouble::NotKept { of, why })
}

async fn answers(of: &'static str, model: &dyn Model) -> Result<(), Trouble> {
    match timeout(PATIENCE, ping(model)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(why)) => {
            let said = why.to_string();
            Err(why.trouble.unwrap_or(Trouble::Odd { of, said }))
        }
        Err(_) => Err(Trouble::Slow {
            of,
            minutes: PATIENCE.as_secs() / 60,
        }),
    }
}

/// The one that is saved for them. An error is why it does not go.
pub fn forget_key(provider: &Provider, env: &Env) -> Result<(), String> {
    match provider.key_name().zip(env.vault()) {
        Some((name, vault)) => vault.forget(name).map_err(|why| why.to_string()),
        None => Ok(()),
    }
}

/// The models that they have for Dardo, asked with what the user typed of them so far.
/// None: they have no list, so the user writes the name of one.
pub async fn models_of(pick: &Pick, config: &Config, http: &Http) -> Result<Vec<String>, Trouble> {
    let provider = pick.provider;
    if provider.is_a_plan() {
        return Ok(vec![]);
    }
    let mut settings = with_key(pick, config)?;
    if let Some(address) = pick.address() {
        moves(provider, address, &mut settings);
    }
    let found = look(provider, &settings, http).await;
    match found.trouble(provider, settings.choose_in) {
        Some(trouble) => Err(trouble),
        None => Ok(found.that_see(provider).into_iter().map(String::from).collect()),
    }
}

/// The settings with the key that was typed. Otherwise with those that are saved now:
/// there may be one more than when the settings were read. Whatever is missing is missing
/// where the user is.
fn with_key(pick: &Pick, config: &Config) -> Result<Config, Trouble> {
    let settings = match pick.provider.key_name().zip(pick.key()?) {
        Some((name, key)) => config.with_key(name, key),
        None => config.with_keys_of_now(),
    };
    Ok(Config {
        choose_in: Where::Here,
        ..settings
    })
}

/// The key first: whoever reads the settings after that has it.
fn keep(chosen: &Chosen, key: Option<(&str, String)>, env: &Env) -> Result<(), NotOpen> {
    if let Some((name, key)) = key {
        let vault = env.vault().expect("the program brings the one of the system");
        vault.save(name, &key)?;
    }
    let written = chosen.write(&user_file(env));
    written.map_err(|why| NotOpen::Says(why.to_string()))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::config::Sources;
    use dardo_kernel::keyless::leave_out;
    use dardo_kernel::testing::{MemoryVault, Reply, ScriptedModel};
    use dardo_kernel::vault::Vault;
    use dardo_providers::{At, NoAddress, find};
    use serde_json::json;
    use tempfile::TempDir;

    use super::*;
    #[cfg(unix)]
    use crate::testing::script;
    use crate::testing::{env, events};

    /// Somebody new, with these keys in the safe place of their computer.
    struct User {
        home: TempDir,
        vault: Arc<MemoryVault>,
        config: Config,
    }

    impl User {
        fn with(keys: &[(&str, &str)]) -> User {
            User::of(MemoryVault::with(keys))
        }

        fn of(vault: MemoryVault) -> User {
            let home = tempfile::tempdir().unwrap();
            let vault = Arc::new(vault);
            let place = home.path().to_str().unwrap();
            let env = env(&[("HOME", place), ("USERPROFILE", place)]).with_vault(vault.clone());
            let config = Config {
                env,
                ..Config::default()
            };
            User { home, vault, config }
        }

        /// By hand, into their settings file.
        fn wrote(&self, text: &str) {
            let file = user_file(&self.config.env);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }

        async fn takes(&self, pick: &Pick) -> Result<(), Trouble> {
            take(pick, &self.config, &Http::new()).await
        }

        /// What their settings say then, and the keys that they have.
        fn has(&self) -> (String, Vec<(String, String)>) {
            let file = fs::read_to_string(self.home.path().join(".config/dardo/config.toml"));
            (file.unwrap_or_default(), self.vault.keys().into_iter().collect())
        }
    }

    fn pick(id: &str, model: &str, address: &str, key: &str) -> Pick {
        Pick {
            provider: find(id).unwrap(),
            model: model.into(),
            address: address.into(),
            key: key.into(),
        }
    }

    fn ok() -> Answer {
        events(&[json!({"choices": [{"delta": {"content": "ok"}}]})])
    }

    fn one(name: &str, key: &str) -> Vec<(String, String)> {
        vec![(name.into(), key.into())]
    }

    /// The lines of whoever does all of it.
    fn both(spec: &str) -> String {
        format!("provider = \"{spec}\"\nlive_provider = \"{spec}\"\n")
    }

    /// The settings that the app runs with, from their file. `chosen`: whom an older version
    /// of it wrote down.
    fn as_in_the_app(env: &Env, chosen: Option<&str>) -> Config {
        let sources = Sources {
            env: env.clone(),
            app_provider: chosen.map(String::from),
            ..Sources::default()
        };
        let mut config = Config::load(sources).unwrap();
        leave_out(&mut config);
        config
    }

    #[tokio::test]
    async fn whoever_answers_is_kept_with_the_key_that_was_typed() {
        let server = StubServer::start([ok()]);
        let at = server.url("/v1");
        let user = User::with(&[]);
        let vllm = pick("vllm", "my/model", &at, " k-typed\n");
        assert_eq!(user.takes(&vllm).await, Ok(()));
        let asked = &server.requests()[0];
        assert_eq!(asked.header("authorization"), Some("Bearer k-typed"));
        let file = format!("base_urls.vllm = \"{at}\"\n{}", both("vllm:my/model"));
        assert_eq!(user.has(), (file, one("vllm", "k-typed")));
    }

    #[tokio::test]
    async fn a_key_that_they_saved_a_moment_ago_counts() {
        let server = StubServer::start([ok()]);
        let mut user = User::with(&[]);
        user.config.base_urls.insert("groq".into(), server.url("/v1"));
        assert_eq!(user.config.api_key("groq"), None, "nobody had one");
        user.vault.save("groq", "k-saved").unwrap();
        assert_eq!(user.takes(&pick("groq", "m", "", "")).await, Ok(()));
        assert_eq!(server.requests()[0].header("authorization"), Some("Bearer k-saved"));
        assert_eq!(user.has().0, both("groq:m"));
    }

    /// The app has no key for whom they want for Live, and so another one runs it for now.
    #[tokio::test]
    async fn a_line_of_theirs_stays_whoever_runs_in_its_place() {
        let server = StubServer::start([ok()]);
        let mut user = User::with(&[]);
        user.wrote("live_provider = \"gemini-live:x\"\n");
        user.config = as_in_the_app(&user.config.env, None);
        assert_eq!(user.config.live_provider, "claude-code:claude-sonnet-5-6");
        let vllm = pick("vllm", "m", &server.url("/v1"), "");
        assert_eq!(user.takes(&vllm).await, Ok(()));
        let file = user.has().0;
        assert!(
            file.ends_with("provider = \"vllm:m\"\nlive_provider = \"gemini-live:x\"\n"),
            "{file}"
        );
    }

    /// An older version of the app wrote down whom they chose there, and that one runs.
    #[cfg(unix)]
    #[tokio::test]
    async fn whoever_goes_back_to_claude_has_nobody_else_for_live() {
        let is_signed_in = json!({"loggedIn": true});
        let delta = json!({"type": "text_delta", "text": "ok"});
        let says_ok = [
            json!({"type": "system", "subtype": "init", "tools": [], "mcp_servers": []}),
            json!({"type": "stream_event", "event": {"type": "content_block_delta", "delta": delta}}),
            json!({"type": "stream_event", "event": {"type": "message_stop"}}),
            json!({"type": "result", "is_error": false, "result": "ok"}),
        ];
        let says_ok = says_ok.map(|line| format!("echo '{line}'")).join("\n");
        let body = format!("[ \"$1\" = auth ] && echo '{is_signed_in}' && exit\nwhile read -r _; do\n{says_ok}\ndone");
        let mut user = User::with(&[]);
        let claude = script(&user.home.path().join("bin"), "claude", &body);
        let env = env(&[
            ("HOME", user.home.path().to_str().unwrap()),
            ("DARDO_CLAUDE_BIN", claude.to_str().unwrap()),
            ("DARDO_CODEX_BIN", "/nowhere/codex"),
        ]);
        user.wrote(&both("openai:gpt-6-luna"));
        user.config = as_in_the_app(&env, Some("claude-code:claude-opus-5-6"));
        assert_eq!(user.config.live_provider, "claude-code:claude-opus-5-6");
        assert_eq!(user.takes(&pick("claude-code", "", "", "")).await, Ok(()));
        assert_eq!(user.has().0, both("claude-code:claude-sonnet-5-6"));
    }

    /// The first question leaves no room for a word to one that thinks unless told otherwise.
    #[tokio::test]
    async fn one_that_began_to_think_has_answered() {
        for (why, taken) in [
            ("length", Ok(())),
            (
                "stop",
                Err(Trouble::NoWords {
                    of: "Vercel AI Gateway",
                }),
            ),
        ] {
            let thinks = json!({"choices": [{"delta": {"content": "", "reasoning": "The picture is"}}]});
            let ends = json!({"choices": [{"delta": {}, "finish_reason": why}]});
            let server = StubServer::start([events(&[thinks, ends])]);
            let mut user = User::with(&[("vercel", "k")]);
            user.config.base_urls.insert("vercel".into(), server.url("/v1"));
            let file = if taken.is_ok() { both("vercel:m") } else { String::new() };
            assert_eq!(user.takes(&pick("vercel", "m", "", "")).await, taken, "{why}");
            assert_eq!(user.has().0, file, "{why}");
        }
    }

    #[tokio::test]
    async fn of_whoever_does_not_answer_nothing_is_kept() {
        let refusal = |code, said: &str| Some(Answer::status(code, json!({"error": {"message": said}}).to_string()));
        let groq = find("groq").unwrap();
        let blind = Trouble::Blind {
            id: "groq",
            model: "m".into(),
            choose_in: Where::Here,
        };
        for (answer, trouble) in [
            (refusal(401, "Invalid API Key"), groq.bad_key()),
            (refusal(402, "Insufficient credits"), Trouble::NoMoney { of: "Groq" }),
            (refusal(400, "this model does not support image input"), blind),
            (Some(events(&[])), Trouble::NoWords { of: "Groq" }),
        ] {
            let server = StubServer::start(answer);
            let mut user = User::with(&[("groq", "k-before")]);
            user.config.base_urls.insert("groq".into(), server.url("/v1"));
            assert_eq!(user.takes(&pick("groq", "m", "", "k-typed")).await, Err(trouble));
            assert_eq!(user.has(), (String::new(), one("groq", "k-before")));
        }
    }

    #[tokio::test]
    async fn whoever_answers_and_cannot_be_kept_says_what_is_in_the_way() {
        let takes = async |user: &User, key: &str| {
            let server = StubServer::start([ok()]);
            match user.takes(&pick("vllm", "m", &server.url("/v1"), key)).await {
                Err(Trouble::NotKept { of: "vLLM", why }) => why,
                other => panic!("{other:?}"),
            }
        };
        let waits = User::of(MemoryVault::default().closed(NotOpen::NoAnswer));
        assert_eq!(takes(&waits, "k-typed").await, NotOpen::NoAnswer);
        assert_eq!(waits.has(), (String::new(), vec![]), "nor do their settings name them");
        // Nobody can write into a folder.
        let user = User::with(&[]);
        fs::create_dir_all(user_file(&user.config.env)).unwrap();
        let why = takes(&user, "").await.to_string();
        assert!(
            why.starts_with("cannot read ") && why.contains("config.toml: "),
            "{why}"
        );
    }

    #[tokio::test]
    async fn what_is_missing_is_said_before_anybody_is_asked() {
        let mut user = User::with(&[]);
        let nowhere = [
            ("DARDO_CLAUDE_BIN", "/nowhere/claude"),
            ("DARDO_CODEX_BIN", "/nowhere/codex"),
        ];
        user.config.env = env(&nowhere);
        let [openai, azure, vllm, codex] = ["openai", "azure", "vllm", "chatgpt"].map(|id| find(id).unwrap());
        let At::Program(program) = codex.at else {
            panic!("it is a plan")
        };
        let no_address = |provider: &Provider, why| provider.no_address(why, Where::Here);
        for (pick, trouble) in [
            (pick("openai", "", "", ""), openai.no_key(Where::Here)),
            (pick("openai", "", "", "sk a"), Trouble::IsNoKey),
            (pick("azure", "m", "", "k"), no_address(azure, NoAddress::Unknown)),
            (
                pick("vllm", "m", "http://far.example/v1", "k"),
                no_address(vllm, NoAddress::IsOpen),
            ),
            (pick("chatgpt", "", "", ""), Trouble::NoProgram(program)),
        ] {
            assert_eq!(user.takes(&pick).await, Err(trouble));
        }
        assert_eq!(user.has(), (String::new(), vec![]));
    }

    #[test]
    fn a_key_goes_by_the_name_that_it_was_saved_under() {
        let user = User::with(&[("gemini", "k-google"), ("vllm", "k-vllm")]);
        for id in ["gemini-computer-use", "claude-code"] {
            assert_eq!(forget_key(find(id).unwrap(), &user.config.env), Ok(()));
        }
        assert_eq!(user.has().1, one("vllm", "k-vllm"));
    }

    #[tokio::test]
    async fn the_models_of_one_are_there_before_it_is_taken() {
        let list = || Answer::ok(json!({"data": [{"id": "a"}, {"id": "b"}]}).to_string());
        let server = StubServer::start([list(), list()]);
        let (at, user) = (server.url("/v1"), User::with(&[]));
        let typed = pick("vllm", "", &format!("{at}/models"), "k-typed");
        let models = async |pick: &Pick| models_of(pick, &user.config, &Http::new()).await;
        let both = ["a", "b"].map(String::from).to_vec();
        assert_eq!(models(&typed).await, Ok(both.clone()));
        assert_eq!(server.requests()[0].header("authorization"), Some("Bearer k-typed"));
        // Only the user knows which.
        let which = Trouble::WhichModel {
            of: "vLLM",
            models: both,
        };
        assert_eq!(user.takes(&typed).await, Err(which));
        assert_eq!(user.has(), (String::new(), vec![]));
        let nowhere = find("azure").unwrap().no_address(NoAddress::Unknown, Where::Here);
        assert_eq!(models(&pick("azure", "", "", "k")).await, Err(nowhere));
        assert_eq!(models(&pick("claude-code", "", "", "")).await, Ok(vec![]));
    }

    #[tokio::test]
    async fn a_service_without_a_list_is_none_to_worry_about() {
        for (answer, models) in [
            (Answer::status(404, "404 page not found"), Ok(vec![])),
            (
                Answer::status(401, r#"{"error": {"message": "Invalid API Key"}}"#),
                Err(find("groq").unwrap().bad_key()),
            ),
        ] {
            let server = StubServer::start([answer]);
            let mut user = User::with(&[]);
            user.config.base_urls.insert("groq".into(), server.url("/v1"));
            let typed = pick("groq", "", "", "k-typed");
            assert_eq!(models_of(&typed, &user.config, &Http::new()).await, models);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn nobody_waits_for_ever() {
        let after = |before_first| {
            ScriptedModel::new([Reply {
                before_first,
                ..Reply::from("ok")
            }])
        };
        let of = "vLLM";
        assert_eq!(answers(of, &*after(PATIENCE - Duration::from_secs(1))).await, Ok(()));
        let slow = Trouble::Slow { of, minutes: 3 };
        assert_eq!(answers(of, &*after(PATIENCE + Duration::from_secs(1))).await, Err(slow));
    }
}

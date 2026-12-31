//! Somebody else thinks from now on. They are asked for a word first, and of whoever
//! does not answer nothing is kept.

use std::path::Path;
use std::time::Duration;

use dardo_http::Http;
use dardo_kernel::config::{Env, Refused, split_spec, user_file};
use dardo_kernel::job::off_thread;
use dardo_kernel::model::Cause;
use dardo_kernel::{Config, Model, ModelError};
use dardo_providers::{Is, NotOpen, Offer, Pick, Provider, Trouble, Where, find};
use tokio::time::timeout;

use crate::accounts;
use crate::choose::{Chosen, choose_from, moves};
use crate::followed::refused;
use crate::make::make;
use crate::meant::Meant;
use crate::offers::look;
use crate::ping::ping;

/// A server of the user's may have to read a large model from its disk first.
const PATIENCE: Duration = Duration::from_secs(180);
/// And so many of those that it has are asked, one after another.
const TRIES: usize = 3;

/// The key goes into the safe place of the system, and who it is into the settings file
/// of the user.
pub async fn take(pick: &Pick, config: &Config, http: &Http) -> Result<(), Trouble> {
    let file = user_file(&config.env);
    let taken = take_into(&file, pick, config, http).await;
    let Err(Trouble::WhichModel { of, models }) = &taken else {
        return taken.map(drop);
    };
    // A page of the web, or another program: it answers, and has no list. In a terminal they write the name of one.
    if models.is_empty() && pick.provider.is_their_own() {
        let settings = with_typed(pick, config)?;
        let address = settings.address_of(pick.provider).unwrap_or_default();
        return Err(Trouble::BadAddress { of, address });
    }
    // They see then which one that is, and may choose another.
    let mut why = None;
    for model in models.iter().take(TRIES) {
        let one = Pick {
            model: model.clone(),
            ..pick.clone()
        };
        match take_into(&file, &one, config, http).await {
            Ok(_) => return Ok(()),
            Err(trouble) if is_no_use(&trouble) => why = why.or(Some(trouble)),
            Err(trouble) => return Err(trouble),
        }
    }
    why.map_or(taken.map(drop), Err)
}

/// The same with another file for who it is. It says who thinks from now on, also in the place of a model of
/// theirs that was refused: that one stays in the file.
pub async fn take_into(file: &Path, pick: &Pick, config: &Config, http: &Http) -> Result<Chosen, Trouble> {
    let (provider, of) = (pick.provider, pick.provider.name);
    let mut settings = here(with_typed(pick, config)?);
    let mut chosen = choose_from(provider, &pick.model, pick.address(), &mut settings, http).await?;
    if provider.is_a_plan() {
        let is = Is::Plan(accounts::check(&settings).await.sign_in(provider));
        if let Some(trouble) = (Offer { provider, is }).trouble(settings.choose_in) {
            return Err(trouble);
        }
    }
    if let Some(missing) = settings.missing_key(&chosen.spec) {
        return Err(missing.trouble(settings.choose_in));
    }
    let asked = async |spec: &str| {
        let model = make(spec, &settings, http).map_err(|why| ModelError::other(why.to_string()))?;
        answers(provider, &*model, settings.choose_in).await
    };
    let mut thinks = chosen.spec.clone();
    let mut lacks = settings.models.get(provider.id).and_then(|theirs| {
        // They press the key of whoever thinks in its place already.
        settings.chosen.in_place_of(&thinks, provider.id, theirs)
    });
    if let Err(why) = asked(&thinks).await {
        // The one that they had of it the last time. One that they name now has to answer itself.
        let refused = refused(&thinks, &settings, &why).filter(|_| pick.model.is_empty());
        let refused = refused.ok_or_else(|| in_the_way(provider, &why))?;
        thinks = format!("{}:{}", refused.of, refused.instead.id);
        asked(&thinks).await.map_err(|why| in_the_way(provider, &why))?;
        lacks = Some(refused);
    }
    // As long as anybody has theirs it may be there tomorrow.
    match &lacks {
        Some(Refused {
            is_gone: false,
            of,
            model,
            ..
        }) => chosen.spec = format!("{of}:{model}"),
        _ => chosen.spec.clone_from(&thinks),
    }
    let (file, pick, now) = (file.to_owned(), pick.clone(), settings.chosen.clone());
    let kept = off_thread(move || keep(&chosen, &pick, &file, &settings).map(|()| chosen)).await;
    let chosen = kept.map_err(|why| Trouble::NotKept { of, why })?;
    // Only now: the app writes into that file, too, when it hears that a model is gone.
    match lacks {
        Some(refused) => now.gives_way(refused),
        None => now.answers(provider.id, split_spec(&thinks).1),
    }
    Ok(Chosen { spec: thinks, ..chosen })
}

/// Whether anything of the user's may go to the address of `pick`. Nobody is asked there.
pub fn check_address(pick: &Pick, config: &Config) -> Result<(), Trouble> {
    let mut settings = config.clone();
    if let Some(address) = pick.address() {
        moves(pick.provider, address, &mut settings);
    }
    let there = settings.address_of(pick.provider);
    there
        .map(drop)
        .map_err(|why| pick.provider.no_address(why, Where::Here))
}

async fn answers(provider: &Provider, model: &dyn Model, choose_in: Where) -> Result<(), ModelError> {
    match timeout(PATIENCE, ping(model, choose_in)).await {
        Ok(said) => said.map(drop),
        Err(slow) => Err(ModelError::other(slow.to_string()).means(Trouble::Slow {
            of: provider.name,
            minutes: PATIENCE.as_secs() / 60,
        })),
    }
}

/// Why it gave no word, for the user.
fn in_the_way(provider: &Provider, why: &ModelError) -> Trouble {
    // Whoever runs it can mend what its words say. It would never have been less busy.
    let has_failed = provider.is_their_own() && matches!(why.cause, Cause::Status { code: 500, .. });
    let trouble = why.trouble();
    let trouble = trouble.filter(|trouble| !(has_failed && matches!(trouble, Trouble::Busy { .. })));
    trouble.cloned().unwrap_or_else(|| Trouble::Odd {
        of: provider.name,
        said: why.to_string(),
    })
}

/// Why a server of the user's gives no word as Dardo needs it. `None`: it does, or it is no server of theirs.
pub async fn why_no_word(spec: &str, config: &Config, http: &Http) -> Option<Trouble> {
    let (id, name) = split_spec(spec);
    let provider = find(&id).filter(|provider| provider.is_their_own())?;
    let model = make(spec, config, http).ok()?;
    let why = in_the_way(provider, &answers(provider, &*model, config.choose_in).await.err()?);
    // Not everybody says that it has no model: TextGen only hangs up.
    let has_none = matches!(why, Trouble::Odd { .. })
        && look(provider, config, http)
            .await
            .models
            .is_ok_and(|models| models.is_empty());
    Some(if has_none {
        Meant::Model.trouble(provider, name, config.choose_in)
    } else {
        why
    })
}

/// It answers, and with nothing that Dardo could go by. One that is not there or has too much to do may be right later.
pub fn is_no_use(why: &Trouble) -> bool {
    matches!(
        why,
        Trouble::Odd { .. } | Trouble::Blind { .. } | Trouble::NoRoom { .. } | Trouble::NoWords { .. }
    )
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
    let settings = here(with_typed(pick, config)?);
    let found = look(provider, &settings, http).await;
    match found.trouble(provider, settings.choose_in) {
        Some(trouble) => Err(trouble),
        None => Ok(found.that_see(provider).into_iter().map(String::from).collect()),
    }
}

/// The settings with the address and the key that were typed. Otherwise with the keys that
/// are saved now: there may be one more than when the settings were read.
pub fn with_typed(pick: &Pick, config: &Config) -> Result<Config, Trouble> {
    let mut settings = config.with_keys_of_now();
    if let Some(address) = pick.address() {
        moves(pick.provider, address, &mut settings);
    }
    Ok(match pick.provider.key_name().zip(pick.key()?) {
        Some((name, key)) => settings.with_key(name, pick.provider.place(), key),
        None => settings,
    })
}

/// Whatever is missing is missing where the user is.
fn here(config: Config) -> Config {
    Config {
        choose_in: Where::Here,
        ..config
    }
}

/// The key first: whoever reads the settings after that has it. `settings`: with the
/// address that it is for.
fn keep(chosen: &Chosen, pick: &Pick, file: &Path, settings: &Config) -> Result<(), NotOpen> {
    let key = pick.key().ok().flatten();
    if let Some((name, key)) = pick.provider.key_name().zip(key) {
        settings.save_key(name, pick.provider.place(), key)?;
    }
    let written = chosen.write(file);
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
    use crate::choices::usual;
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

    /// Which any server takes for a word, and one of the user's for having seen it.
    fn yellow() -> Answer {
        events(&[json!({"choices": [{"delta": {"content": "yellow"}}]})])
    }

    fn one(name: &str, key: &str) -> Vec<(String, String)> {
        vec![(name.into(), key.into())]
    }

    /// As a key lies there that was given for the address of this one.
    fn for_it(key: &str, server: &StubServer) -> String {
        format!("{key} {}", server.url("/v1"))
    }

    /// The lines of whoever does all of it, and which model of theirs that is.
    fn both(spec: &str) -> String {
        let (of, model) = spec.split_once(':').unwrap();
        format!("provider = \"{spec}\"\nlive_provider = \"{spec}\"\nmodels.{of} = \"{model}\"\n")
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
        let server = StubServer::start([yellow()]);
        let at = server.url("/v1");
        let user = User::with(&[]);
        let vllm = pick("vllm", "my/model", &at, " k-typed\n");
        assert_eq!(user.takes(&vllm).await, Ok(()));
        let asked = &server.requests()[0];
        assert_eq!(asked.header("authorization"), Some("Bearer k-typed"));
        let file = format!("base_urls.vllm = \"{at}\"\n{}", both("vllm:my/model"));
        assert_eq!(user.has(), (file, one("vllm", &for_it("k-typed", &server))));
    }

    #[tokio::test]
    async fn a_key_that_they_saved_a_moment_ago_counts() {
        let server = StubServer::start([yellow()]);
        let mut user = User::with(&[]);
        user.config.base_urls.insert("groq".into(), server.url("/v1"));
        assert_eq!(user.config.api_key("groq"), None, "nobody had one");
        user.vault.save("groq", &for_it("k-saved", &server)).unwrap();
        assert_eq!(user.takes(&pick("groq", "m", "", "")).await, Ok(()));
        assert_eq!(server.requests()[0].header("authorization"), Some("Bearer k-saved"));
        assert_eq!(user.has().0, both("groq:m"));
    }

    /// Whoever runs the new one could read it.
    #[tokio::test]
    async fn a_key_goes_to_no_other_address_than_the_one_it_was_given_for() {
        let [before, after] = [(); 2].map(|()| StubServer::start([yellow(), yellow()]));
        let its_own = for_it("k-before", &before);
        let mut user = User::with(&[("openai-compatible", &its_own), ("groq", "k-groq")]);
        let kept = user.has().1;
        let place = |server: &StubServer| ("openai-compatible".to_owned(), server.url("/v1"));
        user.config.base_urls.extend([place(&before)]);
        let taken = |address: &str| pick("openai-compatible", "m", address, "");
        let key_sent = |server: &StubServer, at: usize| server.requests()[at].header("authorization").map(String::from);

        let there = format!("{}/chat/completions", before.url("/v1"));
        assert_eq!(user.takes(&taken(&there)).await, Ok(()));
        assert_eq!(user.takes(&taken("")).await, Ok(()));
        for at in [0, 1] {
            assert_eq!(key_sent(&before, at).as_deref(), Some("Bearer k-before"));
        }

        assert_eq!(user.takes(&taken(&after.url("/v1"))).await, Ok(()));
        // Somebody wrote it into the file.
        user.config.base_urls.extend([place(&after)]);
        assert_eq!(user.takes(&taken("")).await, Ok(()));
        for at in [0, 1] {
            assert_eq!(key_sent(&after, at), None);
        }

        // A service cannot do without one.
        user.config.base_urls.insert("groq".into(), after.url("/v1"));
        let groq = user.takes(&pick("groq", "m", "", "")).await;
        assert_eq!(groq, Err(find("groq").unwrap().no_key(Where::Here)));
        assert_eq!(after.requests().len(), 2, "nobody was asked");
        assert_eq!(user.has().1, kept, "for whoever goes back");
    }

    #[test]
    fn what_can_be_no_address_is_known_before_anybody_is_asked() {
        let config = Config::default();
        for (address, why) in [
            ("https://far.example/v1", None),
            ("http://localhost:9/v1", None),
            ("http://127.0.0.1:9", None),
            ("http://far.example/v1", Some(NoAddress::IsOpen)),
            ("http://192.168.1.20:8000/v1", Some(NoAddress::IsOpen)),
            ("far.example/v1", None),
            ("far example", Some(NoAddress::IsNone)),
            ("https://far.example/v1?key=k", Some(NoAddress::HasPassword)),
        ] {
            let theirs = pick("openai-compatible", "", address, "");
            let trouble = why.map(|why| theirs.provider.no_address(why, Where::Here));
            assert_eq!(check_address(&theirs, &config).err(), trouble, "{address}");
        }
    }

    #[tokio::test]
    async fn the_settings_may_be_in_another_file() {
        let server = StubServer::start([yellow()]);
        let user = User::with(&[]);
        let file = user.home.path().join("mine.toml");
        let vllm = pick("vllm", "m", &server.url("/v1"), "");
        let chosen = take_into(&file, &vllm, &user.config, &Http::new()).await.unwrap();
        assert_eq!(chosen.spec, "vllm:m");
        assert!(fs::read_to_string(file).unwrap().ends_with(&both("vllm:m")));
        assert_eq!(user.has().0, "");
    }

    /// The app has no key for whom they want for Live, and so another one runs it for now.
    #[tokio::test]
    async fn a_line_of_theirs_stays_whoever_runs_in_its_place() {
        let server = StubServer::start([yellow()]);
        let mut user = User::with(&[]);
        user.wrote("live_provider = \"gemini-live:x\"\n");
        user.config = as_in_the_app(&user.config.env, None);
        assert_eq!(user.config.live_provider, "claude-code:claude-sonnet-5-6");
        let vllm = pick("vllm", "m", &server.url("/v1"), "");
        assert_eq!(user.takes(&vllm).await, Ok(()));
        let file = user.has().0;
        assert!(file.contains("\nprovider = \"vllm:m\"\n"), "{file}");
        assert!(file.ends_with("\nlive_provider = \"gemini-live:x\"\n"), "{file}");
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
        user.wrote("provider = \"openai:gpt-6-luna\"\nlive_provider = \"openai:gpt-6-luna\"\n");
        user.config = as_in_the_app(&env, Some("claude-code:claude-opus-5-6"));
        assert_eq!(user.config.live_provider, "claude-code:claude-opus-5-6");
        assert_eq!(user.takes(&pick("claude-code", "", "", "")).await, Ok(()));
        // The one of Claude's that they chose there.
        let opus = "claude-code:claude-opus-5-6";
        let lines = [
            "models.claude-code = \"claude-opus-5-6\"\n",
            "provider = ",
            "live_provider = ",
        ];
        let [model, thinks, talks] = lines;
        assert_eq!(user.has().0, format!("{model}{thinks}\"{opus}\"\n{talks}\"{opus}\"\n"));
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
            let mut user = User::with(&[("vercel", &for_it("k", &server))]);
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
            let server = StubServer::start([yellow()]);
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
        // In a terminal they say which.
        let which = Trouble::WhichModel {
            of: "vLLM",
            models: both,
        };
        let file = user_file(&user.config.env);
        let taken = take_into(&file, &typed, &user.config, &Http::new()).await;
        assert_eq!(taken, Err(which));
        assert_eq!(user.has(), (String::new(), vec![]));
        let nowhere = find("azure").unwrap().no_address(NoAddress::Unknown, Where::Here);
        assert_eq!(models(&pick("azure", "", "", "k")).await, Err(nowhere));
        assert_eq!(models(&pick("claude-code", "", "", "")).await, Ok(vec![]));
    }

    /// In a window they see then which one that is, and may choose another.
    #[tokio::test]
    async fn of_several_on_a_server_the_first_that_sees_is_taken() {
        let list = || Answer::ok(json!({"data": [{"id": "blind"}, {"id": "sees"}]}).to_string());
        let black = || events(&[json!({"choices": [{"delta": {"content": "black"}}]})]);
        let server = StubServer::start([list(), black(), yellow()]);
        let user = User::with(&[]);
        assert_eq!(user.takes(&pick("vllm", "", &server.url("/v1"), "")).await, Ok(()));
        assert!(user.has().0.ends_with(&both("vllm:sees")), "{}", user.has().0);
        // Of none that does they hear what is wrong with the first.
        let server = StubServer::start([list(), black(), black()]);
        let user = User::with(&[]);
        let blind = Trouble::Blind {
            id: "vllm",
            model: "blind".into(),
            choose_in: Where::Here,
        };
        assert_eq!(user.takes(&pick("vllm", "", &server.url("/v1"), "")).await, Err(blind));
        assert_eq!(user.has().0, "");
    }

    #[tokio::test]
    async fn whoever_answers_without_a_list_is_at_no_address_of_a_model() {
        let server = StubServer::start([Answer::ok("<html>Ada's page</html>")]);
        let user = User::with(&[]);
        let theirs = pick("openai-compatible", "", &server.url("/v1"), "");
        let taken = user.takes(&theirs).await;
        assert!(matches!(taken, Err(Trouble::BadAddress { .. })), "{taken:?}");
    }

    /// Somebody who had `m` of Groq the last time.
    fn back(server: &StubServer) -> User {
        let mut user = User::with(&[("groq", &for_it("k", server))]);
        user.config.base_urls.insert("groq".into(), server.url("/v1"));
        user.config.models.insert("groq".into(), "m".into());
        user.wrote("models.groq = 'm'\n");
        user
    }

    /// Another one thinks as long as theirs is refused, and theirs stays in their file.
    #[tokio::test]
    async fn whoever_comes_back_has_the_model_that_they_had() {
        let refused = || Answer::status(404, r#"{"error": {"message": "The model `m` does not exist"}}"#);
        let start = format!("groq:{}", find("groq").unwrap().start.unwrap());
        for (answers, thinks) in [(vec![yellow()], "groq:m"), (vec![refused(), yellow()], &*start)] {
            let server = StubServer::start(answers);
            let user = back(&server);
            let file = user_file(&user.config.env);
            let chosen = take_into(&file, &pick("groq", "", "", ""), &user.config, &Http::new()).await;
            assert_eq!(chosen.unwrap().spec, thinks);
            let file = user.has().0;
            assert!(file.starts_with("provider = \"groq:m\"\n"), "{file}");
            assert!(file.ends_with("models.groq = \"m\"\n"), "{file}");
            // The brain that begins now does not ask that one again.
            let begins = Config {
                provider: "groq:m".into(),
                ..user.config.clone()
            };
            assert_eq!(begins.now().provider, thinks);
        }
    }

    /// They press the key of whoever thinks in the place of their model, to see whether that one still can.
    #[tokio::test]
    async fn a_press_on_a_key_chooses_no_other_model() {
        let groq = find("groq").unwrap();
        let instead = usual(groq).unwrap();
        for is_gone in [false, true] {
            let server = StubServer::start([yellow()]);
            let user = back(&server);
            let left = match is_gone {
                false => {
                    user.config.chosen.refuse("groq", "m", &instead);
                    "m"
                }
                true => {
                    user.config.chosen.gone("groq", "m", &instead);
                    ""
                }
            };
            assert_eq!(user.takes(&pick("groq", &instead.id, "", "")).await, Ok(()));
            let file = user.has().0;
            assert!(file.ends_with(&format!("models.groq = \"{left}\"\n")), "{file}");
        }
    }

    /// With another key, or another plan, they have it.
    #[tokio::test]
    async fn a_refused_model_that_says_a_word_thinks_again() {
        let server = StubServer::start([yellow()]);
        let user = back(&server);
        let chosen = &user.config.chosen;
        chosen.refuse("groq", "m", &usual(find("groq").unwrap()).unwrap());
        assert_eq!(user.takes(&pick("groq", "", "", "k-typed")).await, Ok(()));
        assert_eq!(chosen.instead_of("groq", "m"), None);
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
        let vllm = find("vllm").unwrap();
        let says = async |before_first| {
            let said = answers(vllm, &*after(before_first), Where::Here).await;
            said.map_err(|why| in_the_way(vllm, &why))
        };
        assert_eq!(says(PATIENCE - Duration::from_secs(1)).await, Ok(()));
        let slow = Trouble::Slow {
            of: vllm.name,
            minutes: 3,
        };
        assert_eq!(says(PATIENCE + Duration::from_secs(1)).await, Err(slow));
    }
}

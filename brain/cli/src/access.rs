//! Whether what the settings name can run on this computer now.

use std::fmt::Display;
use std::future::ready;

use dardo_http::Http;
use dardo_kernel::config::{MissingKey, key_vendor, split_spec};
use dardo_kernel::{Config, egress};
use dardo_models::accounts::{self, Plan, Report};
use dardo_models::first_model;
use dardo_models::offers::look;
use dardo_providers::{At, Found, NoList, Provider, Speaks, Start, Trouble, Where};
use dardo_speech::{HOW_TO_GET_ONE, MODELS, ServerState, Store, WhisperServer, find};

use crate::doctor::app::App;
use crate::key::{left_behind, stays, whose};

/// For whoever just installed Dardo.
const NO_OTHER: &str = "No other model is ready either. dardo models tells who can think for Dardo (README: Models). \
                        One key for many models: dardo key openrouter, then dardo use openrouter. A model on this \
                        computer: start Ollama (ollama serve) with one that takes images, then dardo use ollama. A \
                        plan you have: install Claude Code and run claude once, then dardo use claude-code, or \
                        get the ChatGPT app (chatgpt.com/download) and sign in there, then dardo use chatgpt.";
const THE_APP: &str =
    "Using the app instead? It needs no key: it gets Claude Code for you and works on your Claude plan.";

/// Whoever has the app needs neither a key nor another model.
const ON_ITS_FIRST_PAGE: &str = "Or click the button for it on the first page of Dardo.app.";

/// There is an app only for the Mac.
fn no_other() -> String {
    match cfg!(target_os = "macos") {
        true => format!("{NO_OTHER} {THE_APP}"),
        false => NO_OTHER.into(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Access {
    /// What was found.
    pub state: String,
    /// What stops it and what to do, to be read after its name. `None`: there is
    /// nothing to do.
    pub problem: Option<String>,
    /// It cannot run yet: its speech model comes by itself, or somebody fetches it.
    pub is_coming: bool,
}

impl Access {
    pub fn ready(state: impl Into<String>) -> Access {
        Access {
            state: state.into(),
            problem: None,
            is_coming: false,
        }
    }

    pub fn coming(state: impl Into<String>) -> Access {
        Access {
            is_coming: true,
            ..Access::ready(state)
        }
    }

    pub fn stopped(state: impl Into<String>, problem: impl Into<String>) -> Access {
        let problem = Some(problem.into());
        Access {
            problem,
            ..Access::ready(state)
        }
    }

    fn wrong(why: impl Display) -> Access {
        Access::stopped(why.to_string(), format!("cannot run: {why}."))
    }

    fn or(mut self, instead: &str) -> Access {
        self.problem = self.problem.map(|problem| format!("{problem} {instead}"));
        self
    }

    /// Sentences to know, whether it can run or not. A state ends without its stop.
    fn and(self, more: &str) -> Access {
        match self.problem {
            Some(_) => self.or(more),
            None => Access::ready(format!("{}. {}", self.state, more.trim_end_matches('.'))),
        }
    }
}

impl From<&Plan> for Access {
    fn from(plan: &Plan) -> Access {
        Access {
            problem: plan.fix.as_ref().map(|fix| format!("cannot run. {fix}")),
            ..Access::ready(&plan.state)
        }
    }
}

/// One model, whichever the settings name. The programs of the plans are asked only
/// for one of theirs.
pub async fn access_to(spec: &str, config: &Config, http: &Http) -> Access {
    if let Err(why) = dardo_models::make(spec, config, http) {
        return Access::wrong(why);
    }
    let provider = dardo_providers::find(&split_spec(spec).0);
    let accounts = match provider.is_some_and(Provider::is_a_plan) {
        true => accounts::check(config).await,
        false => Report::default(),
    };
    let computer = Computer {
        config,
        http,
        accounts: &accounts,
        app: None,
        in_a_terminal: false,
    };
    computer.model(spec).await
}

/// This computer, seen with the settings of the user.
pub struct Computer<'a> {
    pub config: &'a Config,
    pub http: &'a Http,
    /// Of the programs the user signed in to.
    pub accounts: &'a Report,
    /// It fetches its speech model by itself: a second one would come beside it.
    pub app: Option<&'a App>,
    /// Dardo runs in a terminal here, and fetches its speech model when it starts.
    pub in_a_terminal: bool,
}

impl Computer<'_> {
    pub async fn planner(&self) -> Access {
        let spec = &self.config.provider;
        let access = match dardo_models::make(spec, self.config, self.http) {
            Ok(_) => self.model(spec).await,
            Err(why) => Access::wrong(why),
        };
        if access.problem.is_none() {
            return access;
        }
        if split_spec(spec).0 == "claude-code" && self.app.is_some_and(App::brings_claude) {
            return access.or(ON_ITS_FIRST_PAGE);
        }
        let other = first_model::pick(self.config, self.http, ready(self.accounts.plans())).await;
        // It goes by whose keys are there, and the system may keep one to itself.
        match other.filter(|spec| self.config.missing_key(spec).is_none()) {
            Some(spec) => access.or(&format!("Or use a model that is ready: dardo use {spec}")),
            None => access.or(&no_other()),
        }
    }

    pub async fn decider(&self) -> Access {
        let spec = &self.config.decider;
        let model = |spec: &str| dardo_models::make(spec, self.config, self.http);
        if let Err(why) = dardo_decide::make(spec, self.config, self.http, model) {
            return Access::wrong(why);
        }
        match split_spec(spec) {
            (kind, model) if kind == "structured" => self.model(model).await,
            _ => self.model(spec).await,
        }
    }

    /// Push to talk, which uses a speech model on this computer when the one in
    /// the settings cannot listen. It sends no sound.
    pub async fn speech(&self) -> Access {
        let config = self.config;
        let named = self.named_speech().await;
        let listens = named.problem.is_none() && !named.is_coming && split_spec(&config.stt).0 != "off";
        match Store::new(&config.env).ready(&[&config.local_stt], &config.stt) {
            Some(model) if !listens => {
                let (state, model) = (named.state, model.spec);
                Access::ready(format!("{state}; {model} on this computer listens instead"))
            }
            _ => named,
        }
    }

    async fn named_speech(&self) -> Access {
        let (config, spec) = (self.config, &self.config.stt);
        if let Err(why) = dardo_speech::make(spec, config, self.http) {
            return Access::wrong(why);
        }
        let (vendor, model) = split_spec(spec);
        let store = Store::new(&config.env);
        let on_this_computer = find(&format!("{vendor}:{model}"));
        if on_this_computer.is_ok()
            && let Err(why) = dardo_speech::can_run()
        {
            return Access::stopped("cannot run", format!("cannot run. {why}"));
        }
        match (&vendor[..], on_this_computer) {
            ("off", _) => Access::ready("typing works and no recording goes anywhere"),
            ("whisper-local", _) => self.whisper_server(model).await,
            (_, Ok(model)) if store.has(model) => Access::ready("downloaded"),
            (_, Ok(model)) if store.is_coming(model) => Access::coming("on its way"),
            // It gives one up that comes broken each time, and says that itself.
            (_, Ok(_)) if self.app.is_some_and(App::has_a_problem) => Access::coming("not here yet"),
            (_, Ok(_)) if self.has_app() => Access::coming("not here yet: Dardo.app fetches it by itself"),
            (_, Ok(_)) if self.in_a_terminal => Access::coming("comes when Dardo starts"),
            (_, Ok(model)) => {
                let how = format!("{HOW_TO_GET_ONE} {}", model.spec);
                Access::stopped("not downloaded", format!("is not downloaded. {how}."))
            }
            _ => self.key(spec).or(&format!(
                "Or keep the voice on this computer with a speech model. {HOW_TO_GET_ONE}."
            )),
        }
    }

    pub async fn live(&self) -> Access {
        let (config, spec) = (self.config, &self.config.live_provider);
        if egress::is_off(spec) {
            return Access::ready("nobody runs it");
        }
        let gets_words = egress::gets_words(spec);
        let store = Store::new(&config.env);
        let mut access = self.model(spec).await;
        if !gets_words && egress::voice_stays_local(config) {
            let stt = &config.stt;
            access = Access::wrong(format!(
                "{stt} keeps your voice on this computer, so only a model that reads can run Live, such as {}",
                config.provider
            ));
        } else if gets_words && access.problem.is_none() && store.ready(&[], "").is_none() {
            let needs = format!("needs a speech model on this computer. {HOW_TO_GET_ONE}.");
            let is_coming = MODELS.iter().any(|model| store.is_coming(model));
            access = match dardo_speech::can_run() {
                Ok(()) if is_coming => Access::coming("its speech model is on its way"),
                Ok(()) if self.has_app() => Access::coming("its speech model is not here yet"),
                Ok(()) if self.in_a_terminal => Access::coming("its speech model comes when Dardo starts"),
                _ => Access::stopped("no speech model is on this computer", needs),
            };
        }
        // Without one of their own they get the one that plans, which is a
        // problem of its own already.
        access.problem = access.problem.filter(|_| config.named.contains("live_provider"));
        access
    }

    fn has_app(&self) -> bool {
        self.app.is_some_and(App::is_here)
    }

    /// A model that plans, answers small questions or talks.
    pub async fn model(&self, spec: &str) -> Access {
        let (vendor, model) = split_spec(spec);
        let Some(provider) = dardo_providers::find(&vendor) else {
            return self.key(spec);
        };
        match (provider.at, provider.speaks) {
            (At::Own { start, .. }, _) => {
                let found = look(provider, self.config, self.http).await;
                let access = server(provider, start, model, &found);
                match self.without_its_key(provider, &found) {
                    Some(why) => access.and(&why),
                    None => access,
                }
            }
            (_, Speaks::Codex) => Access::from(&self.accounts.chatgpt),
            (_, Speaks::ClaudeCode) => Access::from(&self.accounts.claude),
            _ => self.key(spec),
        }
    }

    /// That the saved key does not go to a server of the user's. It may do without one.
    fn without_its_key(&self, server: &Provider, found: &Found) -> Option<String> {
        let stays = left_behind(server, self.config)?;
        // Then they read already how to give it one.
        if matches!(found.models, Err(NoList::Key { .. })) {
            return Some(stays);
        }
        let or_set = whose(server.id, self.config).ok()?.or_set(self.config);
        let id = server.id;
        Some(format!("{stays} If this one needs a key, type dardo key {id}{or_set}."))
    }

    fn key(&self, spec: &str) -> Access {
        let Some(vendor) = key_vendor(spec) else {
            return Access::ready("needs no key");
        };
        let config = self.config;
        match (config.missing_key(spec), config.key_place(&vendor)) {
            (None, Some(place)) => Access::ready(format!("key found in {place}")),
            (Some(MissingKey { kept: Some(why), .. }), Some(place)) => Access::stopped(
                format!("key kept in {place}"),
                format!("needs its key, and {place} does not hand it out: {why}"),
            ),
            (Some(MissingKey { is_for: Some(its), .. }), Some(place)) => {
                let there = config.key_goes_to(spec).unwrap_or_default();
                self.no_key(&vendor).or(&stays(place, &its, &there))
            }
            // One may have a place, and be gone from there when it is read.
            _ => self.no_key(&vendor),
        }
    }

    fn no_key(&self, vendor: &str) -> Access {
        let Some(names) = self.config.key_envs.get(vendor) else {
            return Access::stopped(
                format!("key missing (the {vendor} key)"),
                format!("needs the {vendor} key, and Dardo knows nobody of that name."),
            );
        };
        // The first is the usual one, and some have none.
        let (or_set, called) = match names.first() {
            Some(name) => (
                format!(", or set {name} in your environment"),
                format!(" ({})", names.join(" | ")),
            ),
            None => (String::new(), String::new()),
        };
        let mut problem = format!("needs a key. Type dardo key {vendor}{or_set}.");
        if let Some(why) = self.config.no_saved_keys() {
            problem += &format!(" Nobody can see whether you saved one: {why}");
        }
        Access::stopped(format!("key missing{called}"), problem)
    }

    async fn whisper_server(&self, model: &str) -> Access {
        let url = self.config.base_url_unchecked("whisper-local");
        let state = match WhisperServer::new(self.http, &url, model, "") {
            Ok(server) => server.look().await,
            Err(why) => return Access::wrong(why),
        };
        let state = match state {
            ServerState::Answers => return Access::ready(format!("answers at {url}")),
            ServerState::AnswersWith(code) => {
                return Access::ready(format!("answers at {url} (HTTP {code} to a plain request)"));
            }
            ServerState::Redirects => format!("redirects elsewhere ({url})"),
            ServerState::NotRunning => format!("not running ({url})"),
        };
        let start = "whisper-server --host 127.0.0.1 --port 8178 --inference-path /v1/audio/transcriptions -l auto -m \
                     <model.bin>";
        Access::stopped(
            state,
            format!("runs on a Whisper server of yours, but none answers at {url}. Start one: {start}"),
        )
    }
}

/// A server that the user runs, by what was found there.
fn server(server: &Provider, start: Start, model: &str, found: &Found) -> Access {
    let (id, name, address) = (server.id, server.name, &found.address);
    let named = found.models.iter().flatten().find(|one| is_it(&one.id, model));
    let is_missing = named.is_none() && !model.is_empty();
    let state = match &found.models {
        Ok(models) if found.can_think() && is_missing => {
            // Some answer to any name, so that is nothing to fix.
            format!(
                "reachable at {address} ({}, none is called {model})",
                so_many(models.len())
            )
        }
        Ok(models) => format!("reachable at {address} ({})", so_many(models.len())),
        Err(why) => format!("{why} ({address})"),
    };
    let problem = match &found.models {
        Ok(_) if named.is_some_and(|one| one.sees == Some(false)) => {
            let blind = "takes no pictures, and Dardo has to show it the screen.";
            format!("{blind} {}", one_that_sees(server, found))
        }
        // It answers to no name that it does not list.
        Ok(_) if id == "ollama" && is_missing => format!(
            "runs on {name}, which has no model called {model}. Type ollama pull {model} to get it, or dardo models {id} \
             to see those that are there."
        ),
        Ok(_) if found.can_think() => return Access::ready(state),
        Ok(_) => format!(
            "runs on {name}, which has no model at {address}. {}",
            one_that_sees(server, found)
        ),
        Err(NoList::Address(why)) => return Access::wrong(why),
        Err(NoList::Key { .. }) => {
            format!("runs on {name}, which wants a key, or another one than it got. Type dardo key {id}.")
        }
        Err(NoList::Status(404 | 405) | NoList::Other) => format!(
            "runs on {name}, but what answers at {address} has no list of models. Most addresses end in /v1. If yours \
             is right, dardo doctor --ping says whether it works all the same."
        ),
        Err(NoList::Status(503)) => {
            format!("runs on {name}, which is busy, or still reads its model. Try again in a minute.")
        }
        Err(NoList::Nobody | NoList::Closed { .. } | NoList::Status(_)) => {
            let start = match start {
                Start::Command(command) => format!(" ({command})"),
                Start::InItsWindow | Start::Unknown => String::new(),
            };
            format!("runs on {name}, which is not serving any model at {address}. Start it{start} and load a model.")
        }
    };
    Access::stopped(state, problem)
}

pub fn so_many(models: usize) -> String {
    match models {
        0 => "no model".into(),
        1 => "1 model".into(),
        many => format!("{many} models"),
    }
}

/// Ollama writes the usual version of a model behind its name, and takes capitals for small letters.
fn is_it(name: &str, model: &str) -> bool {
    let usual = name.strip_suffix(":latest").unwrap_or(name);
    [name, usual].iter().any(|name| name.eq_ignore_ascii_case(model))
}

/// Whom they can take there, or how they get one.
fn one_that_sees(server: &Provider, found: &Found) -> String {
    match (&found.that_see(server)[..], found.trouble(server, Where::Here)) {
        ([one, ..], _) => format!("One that does is there: dardo use {}:{one}.", server.id),
        (_, Some(Trouble::AllBlind { get: Some(command), .. })) => {
            format!("To get one that takes pictures, type {command}.")
        }
        _ => "Load one that takes pictures.".into(),
    }
}

#[cfg(test)]
pub mod testing {
    use dardo_kernel::Account;
    use dardo_providers::SignIn;

    use super::*;

    /// The user is signed in to these programs, or has to do it first.
    pub fn accounts(chatgpt: bool, claude: bool) -> Report {
        let plan = |name: &str, works: bool| Plan {
            state: format!(
                "{name} at /bin/x, {}",
                if works { "signed in" } else { "not signed in" }
            ),
            fix: (!works).then(|| format!("{name}: not signed in. Sign in.")),
            sign_in: if works { SignIn::Yes } else { SignIn::No },
            // Nothing that the doctor says has it.
            account: Account::new("ana@example.com", "Example"),
        };
        Report {
            programs: ["one", "two"].map(str::to_owned),
            chatgpt: plan("Codex CLI", chatgpt),
            claude: plan("Claude Code", claude),
        }
    }

    /// Settings with nothing else around them than these variables.
    pub fn config(vars: &[(&str, &str)]) -> Config {
        let vars = [&[("HOME", "/nowhere")], vars].concat();
        Config {
            env: vars
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            ..Config::default()
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "speech-models")]
    use std::fs::{self, File};
    use std::sync::Arc;

    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::testing::MemoryVault;
    use dardo_kernel::vault::Vault;

    use super::testing::{accounts, config};
    use super::*;
    use crate::doctor::app::testing::app;

    const MODELS: &str = r#"{"object": "list", "data": [{"id": "m"}]}"#;

    /// What is found with these settings, where the user is signed in to Codex
    /// or Claude Code or not.
    async fn found(config: Config, signed_in: (bool, bool), look: impl AsyncFn(Computer<'_>) -> Access) -> Access {
        let (http, accounts) = (Http::new(), accounts(signed_in.0, signed_in.1));
        let computer = Computer {
            config: &config,
            http: &http,
            accounts: &accounts,
            app: None,
            in_a_terminal: false,
        };
        look(computer).await
    }

    async fn planner(spec: &str, vars: &[(&str, &str)], signed_in: (bool, bool)) -> Access {
        let mut config = config(vars);
        config.provider = spec.into();
        found(config, signed_in, async |computer| computer.planner().await).await
    }

    async fn speech(stt: &str, vars: &[(&str, &str)]) -> Access {
        let mut config = config(vars);
        config.stt = stt.into();
        found(config, (false, false), async |computer| computer.speech().await).await
    }

    /// Both are how the words begin. No problem is an empty one.
    fn check(access: &Access, state: &str, problem: &str) {
        assert!(access.state.starts_with(state), "{access:?}");
        assert_eq!(access.problem.is_some(), !problem.is_empty(), "{access:?}");
        let words = access.problem.as_deref().unwrap_or_default();
        assert!(words.starts_with(problem), "{access:?}");
    }

    #[tokio::test]
    async fn a_model_says_what_it_needs() {
        let vars = [("OPENAI_API_KEY", "sk-never-shown"), ("GOOGLE_API_KEY", "x")];
        for (spec, state, problem) in [
            ("openai:gpt-6-luna", "key found in $OPENAI_API_KEY", ""),
            ("google:gemini-x", "key found in $GOOGLE_API_KEY", ""),
            (
                "claude:claude-x",
                "key missing (ANTHROPIC_API_KEY | CLAUDE_API_KEY)",
                "needs a key. Type dardo key anthropic, or set ANTHROPIC_API_KEY in your environment. Or use a model \
                 that is ready: dardo use openai:gpt-6-luna",
            ),
            ("chatgpt:", "Codex CLI at /bin/x, signed in", ""),
            (
                "claude-code:",
                "Claude Code at /bin/x, not signed in",
                "cannot run. Claude Code: not signed in. Sign in. Or use ",
            ),
            ("fake:demo", "needs no key", ""),
            (
                "nonsense",
                "unknown provider vendor 'nonsense' (dardo models lists them all)",
                "cannot run: unknown provider vendor 'nonsense' (dardo models lists them all).",
            ),
        ] {
            check(&planner(spec, &vars, (true, false)).await, state, problem);
        }
    }

    #[tokio::test]
    async fn a_key_may_be_where_the_user_saved_it() {
        let saved = || MemoryVault::with(&[("groq", "gsk-never-shown")]);
        let is_locked = "needs its key, and the test's memory does not hand it out: It is locked.";
        let nobody_knows = "needs a key. Type dardo key xai, or set XAI_API_KEY in your environment. Nobody can see \
                            whether you saved one: There is no keyring here. ";
        for (spec, vault, state, problem) in [
            ("groq:m", saved(), "key found in the test's memory", ""),
            (
                "groq:m",
                saved().locked("It is locked."),
                "key kept in the test's memory",
                is_locked,
            ),
            (
                "xai:m",
                MemoryVault::missing(),
                "key missing (XAI_API_KEY | GROK_API_KEY)",
                nobody_knows,
            ),
        ] {
            let mut config = config(&[]);
            config.env = config.env.with_vault(Arc::new(vault));
            config.provider = spec.into();
            let access = found(config, (false, false), async |computer| computer.planner().await).await;
            check(&access, state, problem);
        }
    }

    /// Whoever runs what is there could read it.
    #[tokio::test]
    async fn a_key_that_was_given_for_another_address_is_not_ready() {
        let server = |answer| StubServer::start([answer]);
        let keys = [
            ("groq", "gsk-never-shown"),
            ("vllm", "k-never-shown https://a.example/v1"),
        ];
        let how = "type dardo key vllm, or set OPENAI_COMPATIBLE_API_KEY in your environment";
        let stays = "The key in the test's memory is for https://a.example/v1, and does not go to URL.";
        for (spec, place, server, state, problem) in [
            (
                "groq:m",
                "groq",
                server(Answer::ok(MODELS)),
                "key missing (GROQ_API_KEY)".to_owned(),
                "needs a key. Type dardo key groq, or set GROQ_API_KEY in your environment. The key in the test's \
                 memory is for https://api.groq.com/openai/v1, and does not go to URL."
                    .to_owned(),
            ),
            (
                "vllm:m",
                "vllm",
                server(Answer::ok(MODELS)),
                format!("reachable at URL (1 model). {stays} If this one needs a key, {how}"),
                String::new(),
            ),
            (
                "vllm:m",
                "vllm",
                server(Answer::status(401, "{}")),
                "asks for a key (URL)".to_owned(),
                format!("runs on vLLM, which wants a key, or another one than it got. Type dardo key vllm. {stays}"),
            ),
        ] {
            let mut config = config(&[]);
            config.env = config.env.with_vault(Arc::new(MemoryVault::with(&keys)));
            config.base_urls.insert(place.into(), server.url("/v1"));
            let look = async |computer: Computer<'_>| computer.model(spec).await;
            let access = found(config, (false, false), look).await;
            assert!(
                server
                    .requests()
                    .iter()
                    .all(|request| request.header("authorization").is_none())
            );
            let there = |said: String| said.replace("URL", &server.url("/v1"));
            assert_eq!(access.problem.unwrap_or_default(), there(problem));
            assert_eq!(access.state, there(state));
        }
    }

    /// Who else could think is known by the names of the saved keys alone.
    #[tokio::test]
    async fn whose_key_the_system_keeps_to_itself_is_not_ready_either() {
        for (is_locked, end) in [
            (
                false,
                "Or use a model that is ready: dardo use groq:qwen/qwen3.8-27b".to_owned(),
            ),
            (true, no_other()),
        ] {
            let saved = MemoryVault::with(&[("groq", "gsk-never-shown")]);
            let vault = if is_locked {
                saved.locked("It is locked.")
            } else {
                saved
            };
            let mut config = config(&[]);
            config.env = config.env.with_vault(Arc::new(vault));
            config.provider = "mistral:m".into();
            let access = found(config, (false, false), async |computer| computer.planner().await).await;
            let problem = access.problem.unwrap();
            assert!(
                problem.starts_with("needs a key. ") && problem.ends_with(&end),
                "{problem}"
            );
        }
    }

    #[tokio::test]
    async fn a_key_that_is_gone_from_there_is_missing() {
        let vault = Arc::new(MemoryVault::with(&[("groq", "gsk-never-shown")]));
        let mut config = config(&[]);
        config.env = config.env.with_vault(vault.clone());
        assert!(config.key_place("groq").is_some());
        vault.forget("groq").unwrap();
        let access = found(config, (false, false), async |computer| computer.model("groq:m").await).await;
        let problem = "needs a key. Type dardo key groq, or set GROQ_API_KEY in your environment.";
        assert_eq!(access, Access::stopped("key missing (GROQ_API_KEY)", problem));
    }

    #[tokio::test]
    async fn a_key_without_a_variable_is_told_without_one() {
        let look = async |computer: Computer<'_>| computer.model("llmgateway:m").await;
        // The one of their company, for a gateway of its own.
        let of_somebody_else = config(&[("LLM_GATEWAY_API_KEY", "k-never-shown")]);
        let access = found(of_somebody_else, (false, false), look).await;
        let problem = "needs a key. Type dardo key llmgateway.";
        assert_eq!(access, Access::stopped("key missing", problem));
        let mut named = config(&[("LLM_GATEWAY_API_KEY", "k-never-shown")]);
        // As `[keys] llmgateway = "LLM_GATEWAY_API_KEY"` does.
        let names = named.key_envs.get_mut("llmgateway").unwrap();
        names.push("LLM_GATEWAY_API_KEY".into());
        let access = found(named, (false, false), look).await;
        assert_eq!(access, Access::ready("key found in $LLM_GATEWAY_API_KEY"));
    }

    #[tokio::test]
    async fn a_server_of_the_users_has_to_list_a_model() {
        let is_away = "which is not serving any model at URL. Start it (vllm serve <model> --host 127.0.0.1) and load a \
                       model.";
        for (answer, said, lacks) in [
            (Some(Answer::ok(MODELS)), "reachable at URL (1 model)", ""),
            (
                Some(Answer::ok(r#"{"data": []}"#)),
                "reachable at URL (no model)",
                "which has no model at URL. To get one that takes pictures, type vllm serve <model> --host 127.0.0.1.",
            ),
            (None, "not running (URL)", is_away),
        ] {
            let server = StubServer::start(answer);
            let url = server.url("/v1");
            let vars = [("OPENAI_API_KEY", "x"), ("DARDO_VLLM_BASE_URL", &url)];
            let access = planner("vllm:m", &vars, (false, false)).await;
            let problem = match lacks {
                "" => String::new(),
                _ => format!("runs on vLLM, {lacks} Or use a model that is ready: dardo use openai:gpt-6-luna"),
            };
            check(&access, &said.replace("URL", &url), &problem.replace("URL", &url));
        }
    }

    #[tokio::test]
    async fn one_of_ollama_is_ready_when_it_is_there_and_takes_pictures() {
        let blind = r#"{"name": "blind:1b", "capabilities": ["completion"]}"#;
        let sees = r#"{"name": "sees:latest", "capabilities": ["completion", "vision"]}"#;
        let cannot = "takes no pictures, and Dardo has to show it the screen.";
        let get = "To get one that takes pictures, type ollama pull qwen3-vl:4b-instruct.";
        for (has, spec, problem) in [
            (vec![blind, sees], "ollama:sees", String::new()),
            // Ollama takes it so, too.
            (vec![blind, sees], "ollama:Sees:latest", String::new()),
            (
                vec![blind, sees],
                "ollama:blind:1b",
                format!("{cannot} One that does is there: dardo use ollama:sees:latest."),
            ),
            (vec![blind], "ollama:blind:1b", format!("{cannot} {get}")),
            (
                vec![blind, sees],
                "ollama:sees:9b",
                "runs on Ollama, which has no model called sees:9b. Type ollama pull sees:9b to get it, or dardo \
                 models ollama to see those that are there."
                    .to_owned(),
            ),
            (
                vec![],
                "ollama:",
                format!("runs on Ollama, which has no model at URL. {get}"),
            ),
        ] {
            let server = StubServer::start([Answer::ok(format!(r#"{{"models": [{}]}}"#, has.join(", ")))]);
            let url = server.url("/v1");
            let look = async |computer: Computer<'_>| computer.model(spec).await;
            let access = found(config(&[("DARDO_OLLAMA_BASE_URL", &url)]), (false, false), look).await;
            assert_eq!(
                access.problem.unwrap_or_default(),
                problem.replace("URL", &url),
                "{spec}"
            );
        }
    }

    #[tokio::test]
    async fn a_server_that_answers_otherwise_says_what_that_means() {
        for (answer, state, problem) in [
            (
                Answer::ok(r#"{"data": [{"id": "other"}, {"id": "more"}]}"#),
                "reachable at URL (2 models, none is called m)",
                "",
            ),
            (
                Answer::ok(r#"{"data": [{"id": "m:latest"}]}"#),
                "reachable at URL (1 model)",
                "",
            ),
            (
                Answer::status(401, "no"),
                "asks for a key (URL)",
                "runs on vLLM, which wants a key, or another one than it got. Type dardo key vllm.",
            ),
            (
                Answer::status(404, "404 page not found"),
                "HTTP 404 (URL)",
                "runs on vLLM, but what answers at URL has no list of models. Most addresses end in /v1. ",
            ),
            (
                Answer::status(503, "Loading model"),
                "HTTP 503 (URL)",
                "runs on vLLM, which is busy, or still reads its model. Try again in a minute.",
            ),
            (
                Answer::ok("<html>"),
                "unexpected response (URL)",
                "runs on vLLM, but what answers at URL has no list of models.",
            ),
        ] {
            let server = StubServer::start([answer]);
            let url = server.url("/v1");
            let access = planner("vllm:m", &[("DARDO_VLLM_BASE_URL", &url)], (true, true)).await;
            check(&access, &state.replace("URL", &url), &problem.replace("URL", &url));
        }
    }

    #[tokio::test]
    async fn another_model_to_plan_with_is_one_that_works_here() {
        let ollama = StubServer::start([Answer::ok(r#"{"data": [{"id": "llama3:8b"}, {"id": "qwen3-vl:4b"}]}"#)]);
        let (nobody, ollama) = (StubServer::start([]).url("/v1"), ollama.url("/v1"));
        let ready = "Or use a model that is ready: dardo use ";
        for (key, at, signed_in, another) in [
            ("OPENAI_API_KEY", &nobody, (true, true), "openai:gpt-6-luna"),
            ("NO_KEY", &nobody, (true, true), "claude-code:claude-sonnet-5-6"),
            ("NO_KEY", &nobody, (true, false), "chatgpt:default"),
            ("NO_KEY", &ollama, (false, false), "ollama:qwen3-vl:4b"),
            ("NO_KEY", &nobody, (false, false), ""),
        ] {
            let vars = [(key, "x"), ("DARDO_OLLAMA_BASE_URL", at)];
            let problem = planner("deepseek:x", &vars, signed_in).await.problem.unwrap();
            let end = match another {
                "" => no_other(),
                spec => format!("{ready}{spec}"),
            };
            assert!(problem.ends_with(&end), "{problem}");
        }
        assert_eq!(no_other().contains("the app"), cfg!(target_os = "macos"));
    }

    #[tokio::test]
    async fn the_safety_checker_may_be_any_model() {
        for (spec, state) in [
            ("local", "needs no key"),
            ("openai:gpt-6-luna", "key missing (OPENAI_API_KEY)"),
            ("gemini-decision", "key missing (GEMINI_API_KEY | GOOGLE_API_KEY)"),
            ("structured:openrouter:x/y", "key missing (OPENROUTER_API_KEY)"),
            ("structured:chatgpt:", "Codex CLI at /bin/x, signed in"),
            ("nonsense", "unknown decider 'nonsense'; known: "),
        ] {
            let mut config = config(&[]);
            config.decider = spec.into();
            let access = found(config, (true, false), async |computer| computer.decider().await).await;
            assert!(access.state.starts_with(state), "{spec}: {access:?}");
        }
    }

    #[tokio::test]
    async fn push_to_talk_says_what_it_needs() {
        let away = ("DARDO_WHISPER_LOCAL_BASE_URL", "http://192.168.1.20:8178/v1");
        let no_key = format!(
            "needs a key. Type dardo key gemini, or set GEMINI_API_KEY in your environment. Or keep the voice on this \
             computer with a speech model. {HOW_TO_GET_ONE}."
        );
        for (stt, state, problem) in [
            ("openai:x", "key found in $OPENAI_API_KEY", ""),
            ("gemini:", "key missing (GEMINI_API_KEY | GOOGLE_API_KEY)", &no_key),
            // Without their engine there is no model, by whatever name.
            #[cfg(feature = "speech-models")]
            (
                "Parakeet:v3",
                "not downloaded",
                "is not downloaded. Run: dardo speech-model install parakeet:v3.",
            ),
            #[cfg(feature = "speech-models")]
            (
                "whisper:turbo",
                "Dardo does not run whisper:turbo",
                "cannot run: Dardo does not run whisper:turbo",
            ),
            ("off", "typing works and no recording goes anywhere", ""),
            ("fake:open safari", "needs no key", ""),
            (
                "nonsense",
                "unknown STT 'nonsense'",
                "cannot run: unknown STT 'nonsense'.",
            ),
            (
                "whisper-local",
                "local speech-to-text must listen on 127.0.0.1",
                "cannot run: local speech-to-text must listen on 127.0.0.1 (this computer only), got host \
                 '192.168.1.20'.",
            ),
        ] {
            check(&speech(stt, &[("OPENAI_API_KEY", "x"), away]).await, state, problem);
        }
    }

    /// The app fetches it while its first page is open, and an agent that
    /// installs Dardo asks what is missing at that moment.
    #[cfg(feature = "speech-models")]
    #[tokio::test]
    async fn a_speech_model_that_somebody_fetches_is_on_its_way() {
        let models = tempfile::tempdir().unwrap();
        let begun = models.path().join(".cohere-transcribe-2.0-nano-onnx.part-x1");
        fs::create_dir(&begun).unwrap();
        let lock = File::create(begun.join("lock")).unwrap();
        lock.try_lock().unwrap();
        let mut config = config(&[("DARDO_MODELS_DIR", models.path().to_str().unwrap())]);
        (config.stt, config.live_provider) = ("cohere:transcribe-2-nano".into(), "claude-code:".into());
        config.named.insert("live_provider".into());
        let both = async |in_a_terminal| {
            let (http, accounts) = (Http::new(), accounts(false, true));
            let computer = Computer {
                config: &config,
                http: &http,
                accounts: &accounts,
                app: None,
                in_a_terminal,
            };
            [computer.speech().await, computer.live().await]
        };
        let on_its_way = ["on its way", "its speech model is on its way"].map(Access::coming);
        assert_eq!([both(false).await, both(true).await], [on_its_way.clone(), on_its_way]);
        // Whoever fetched it ended before the model was here.
        drop(lock);
        for access in both(false).await {
            assert!(access.problem.is_some() && !access.is_coming, "{access:?}");
        }
        // In a terminal Dardo fetches it itself.
        let comes = ["comes when Dardo starts", "its speech model comes when Dardo starts"];
        assert_eq!(both(true).await, comes.map(Access::coming));
    }

    /// It fetches one as soon as they have clicked Allow, and an agent that is told to do it begins a second download
    /// beside that.
    #[cfg(feature = "speech-models")]
    #[tokio::test]
    async fn with_the_app_nobody_fetches_a_speech_model_by_hand() {
        let app = app(|_| {});
        let mut config = config(&[]);
        config.named.insert("live_provider".into());
        let look = async |computer: Computer<'_>| {
            let computer = Computer {
                app: Some(&app),
                ..computer
            };
            for access in [computer.speech().await, computer.live().await] {
                assert!(access.is_coming && access.problem.is_none(), "{access:?}");
            }
            computer.speech().await
        };
        let speech = found(config, (false, true), look).await;
        assert_eq!(speech.state, "not here yet: Dardo.app fetches it by itself");
    }

    #[cfg(feature = "speech-models")]
    #[tokio::test]
    async fn what_the_app_has_given_up_it_does_not_fetch_by_itself() {
        let app = app(|check| check.problem = Some("The speech model did not come.".into()));
        let look = async |computer: Computer<'_>| {
            let app = Some(&app);
            Computer { app, ..computer }.speech().await
        };
        let speech = found(config(&[]), (false, true), look).await;
        assert_eq!(speech, Access::coming("not here yet"));
    }

    #[tokio::test]
    async fn with_the_app_claude_code_is_a_click_away_and_no_key_is_needed() {
        let signed_out = "cannot run. Claude Code: not signed in. Sign in. ";
        for (model, end) in [
            ("claude-code:claude-sonnet-5-6", ON_ITS_FIRST_PAGE),
            // Its first page has no such button.
            (
                "openai:gpt-6-luna",
                "Or use a model that is ready: dardo use openai:gpt-6-luna",
            ),
        ] {
            let app = app(|check| check.model = model.into());
            let look = async |computer: Computer<'_>| {
                let computer = Computer {
                    app: Some(&app),
                    ..computer
                };
                computer.planner().await
            };
            let planner = found(config(&[("OPENAI_API_KEY", "x")]), (false, false), look).await;
            assert_eq!(planner.problem, Some(format!("{signed_out}{end}")));
        }
    }

    #[tokio::test]
    async fn a_whisper_server_here_only_has_to_answer() {
        let not_found = || Answer::status(404, "");
        let elsewhere = Answer::status(302, "").header("location", "http://example.org/");
        let nobody = "runs on a Whisper server of yours, but none answers at URL. Start one: whisper-server ";
        for (answers, state, problem) in [
            (vec![Answer::ok("{}")], "answers at URL", ""),
            (
                vec![not_found(), not_found()],
                "answers at URL (HTTP 404 to a plain request)",
                "",
            ),
            (vec![elsewhere], "redirects elsewhere (URL)", nobody),
            (vec![], "not running (URL)", nobody),
        ] {
            let server = StubServer::start(answers);
            let url = server.url("/v1");
            let access = speech("whisper-local", &[("DARDO_WHISPER_LOCAL_BASE_URL", &url)]).await;
            check(&access, &state.replace("URL", &url), &problem.replace("URL", &url));
        }
    }

    #[tokio::test]
    async fn live_sends_no_voice_that_has_to_stay_here() {
        let here = "cohere:transcribe-2-nano";
        let no_model = format!("needs a speech model on this computer. {HOW_TO_GET_ONE}.");
        for (live, stt, signed_in, state, problem) in [
            ("off", here, true, "nobody runs it", ""),
            ("gemini-live:x", "openai:x", true, "key found in $GEMINI_API_KEY", ""),
            (
                "realtime:x",
                "openai:x",
                true,
                "key missing (OPENAI_API_KEY)",
                "needs a key. Type dardo key openai, or set OPENAI_API_KEY in your environment.",
            ),
            (
                "nonsense:x",
                "openai:x",
                true,
                "key missing (the nonsense key)",
                "needs the nonsense key",
            ),
            (
                "gemini-live:x",
                here,
                true,
                "cohere:transcribe-2-nano keeps your voice on this computer",
                "cannot run: cohere:transcribe-2-nano keeps your voice on this computer, so only a model that reads \
                 can run Live, such as claude-code:claude-sonnet-5-6.",
            ),
            ("gemini:x", here, true, "no speech model is on this computer", &no_model),
            (
                "claude-code:",
                here,
                true,
                "no speech model is on this computer",
                &no_model,
            ),
            (
                "claude-code:",
                here,
                false,
                "Claude Code at /bin/x, not signed in",
                "cannot run. Claude Code: not signed in.",
            ),
        ] {
            let vars = [("GEMINI_API_KEY", "x")];
            let mut config = config(&vars);
            (config.live_provider, config.stt) = (live.into(), stt.into());
            let look = async |computer: Computer<'_>| computer.live().await;
            // Only what the user picked is a problem.
            config.named.insert("stt".into());
            check(&found(config.clone(), (false, signed_in), look).await, state, "");
            config.named.insert("live_provider".into());
            check(&found(config, (false, signed_in), look).await, state, problem);
        }
    }
}

//! `dardo use`: who thinks and talks from now on, by name or by a question. It goes into
//! the user's own settings, and they read who gets their screen now, and what is still
//! missing.

use std::io::{self, IsTerminal, Write};

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::{Env, split_spec};
use dardo_kernel::egress::{Job, is_local, is_off, is_the_same_model, stays_here};
use dardo_kernel::recipient::recipients;
use dardo_language::ENGLISH;
use dardo_models::choices::choices;
use dardo_models::choose::{Chosen, Unclear, choose, keep as keep_choice};
use dardo_models::offers::look;
use dardo_models::take::{check_address, is_no_use, why_no_word, with_typed};
use dardo_providers::{Kept, NoList, Pick, Provider, Trouble, Wanted, Where, find, key_in};

use crate::access::{Access, access_to};
use crate::args::{USE_TAKES, Use};
use crate::given::Settings;
use crate::key::{keep, left_behind, whose};
use crate::question::{self, ASKS_IT, ITS_KEY, Person};
use crate::{Failure, hidden, runtime, tell};

/// There is an app only for the Mac.
pub const OF_THE_APP: &str = "Dardo.app goes by this too when it starts, unless you chose a model there.";
/// So many of the models that there are.
const SUCH_AS: usize = 5;
const NOTHING_CHANGED: &str = "Nothing has changed.";
/// In billions of numbers. Two were tried, of 2 and of 4: they do what is typed, in small steps.
const SMALL: f64 = 4.0;
const SMALL_IS_FOR: &str = "A model of this size is for orders that you type, one step at a time, and not for the \
                            voice. Look yourself whether it did what it says.";

pub fn run(args: Use, env: Env) -> Result<(), Failure> {
    let lines = match &args.spec {
        Some(spec) if io::stdin().is_terminal() => {
            runtime::between_questions(chosen(spec, &args, env, Some(&mut Shell)))??
        }
        Some(spec) => runtime::run(chosen(spec, &args, env, None))?.transpose()?.flatten(),
        None => from_a_list(&args.settings, &env)?,
    };
    let Some(lines) = lines else {
        return Ok(());
    };
    lines.into_iter().for_each(tell);
    if cfg!(target_os = "macos") {
        tell(OF_THE_APP);
    }
    Ok(())
}

/// `person`: somebody at a terminal, if one is there. `None`: they left, and all is as it
/// was.
async fn chosen(
    spec: &str,
    args: &Use,
    env: Env,
    mut person: Option<&mut dyn Person>,
) -> Result<Option<Vec<String>>, Failure> {
    let http = Http::new();
    let mut config = args.settings.clone().load(env.clone())?;
    let mut pick = None;
    if let Some(provider) = find(&split_spec(spec).0) {
        let asked = person.as_mut().map(|person| &mut **person as &mut dyn Person);
        let Some(theirs) = with_its_key(provider, args.at.as_deref(), &config, asked)? else {
            return Ok(None);
        };
        config = with_typed(&theirs, &config).map_err(|why| Failure::Usage(why.to_string()))?;
        pick = Some(theirs);
    }
    let chosen = choose(spec, args.at.as_deref(), &mut config, &http).await;
    let chosen = chosen.map_err(|unclear| said_why(spec, unclear, args, &config))?;
    if pick.as_ref().is_some_and(|pick| pick.provider.is_their_own())
        && let Some(person) = person
    {
        person.tell(ASKS_IT);
    }
    let no_word = why_no_word(&chosen.spec, &config, &http).await;
    if let Some(trouble) = no_word.as_ref().filter(|trouble| is_no_use(trouble)) {
        let said = trouble.to_string();
        // The words of a server end as they like.
        let stop = if said.ends_with(['.', '!', '?']) { "" } else { "." };
        return Err(Failure::Usage(format!("{said}{stop} {NOTHING_CHANGED}")));
    }
    let wanted = match &args.effort {
        Some(effort) => Some(with_effort(effort, &chosen.spec, &config, &http).await?),
        None => None,
    };
    // The key first: whoever reads the settings after that has it.
    if let Some(pick) = pick {
        keep_its_key(&pick, &config).await?;
    }
    let file = args.settings.of_the_user(&env);
    chosen.write(&file)?;

    let mut config = args.settings.clone().load(env)?;
    if let Some((provider, kept)) = wanted {
        config.choose(provider, &kept);
        keep_choice(&kept, provider, &config, &file)?;
    }
    let access = access_to(&chosen.spec, &config, &http).await;
    Ok(Some(said(&chosen, &config, &access, no_word.as_ref())))
}

/// Who thinks from now on, and how much, for the settings. The error says how much that one can be asked to.
async fn with_effort(
    effort: &str,
    spec: &str,
    config: &Config,
    http: &Http,
) -> Result<(&'static Provider, Kept), Failure> {
    let (vendor, model) = split_spec(spec);
    let provider = find(&vendor).ok_or_else(|| Failure::Usage(NOTHING_CHANGED.into()))?;
    let config = Config {
        provider: spec.into(),
        ..config.clone()
    };
    let all = choices(&config, http).await;
    let effort = effort.trim().to_lowercase();
    let is = all.iter().find(|choice| choice.id == model).or(all.first());
    // Nobody can list what a server of theirs takes, and it says no by itself.
    if !provider.is_their_own() && !is.is_some_and(|is| is.takes(&effort)) {
        let there_are = is.map(|is| is.efforts.join(", ")).unwrap_or_default();
        let why = match there_are.is_empty() {
            true => format!("Nobody says how much {spec} can be asked to think. Leave out --effort."),
            false => format!("--effort takes one of these for {spec}: {there_are}."),
        };
        return Err(Failure::Usage(format!("{why} {NOTHING_CHANGED}")));
    }
    let wanted = Wanted {
        provider,
        model: is.map_or(model, |is| &is.id).to_string(),
        effort: Some(effort),
        is_effort_alone: false,
    };
    Ok((provider, wanted.kept(&all)))
}

/// Whoever they named, at the address that they typed. If the key that is saved was given
/// for another one, somebody at a terminal is asked for the one of this. `None`: they left.
fn with_its_key(
    provider: &'static Provider,
    at: Option<&str>,
    config: &Config,
    person: Option<&mut dyn Person>,
) -> Result<Option<Pick>, Failure> {
    let mut pick = Pick {
        address: at.unwrap_or_default().into(),
        ..Pick::of(provider)
    };
    // Whoever chooses says what is wrong with an address.
    if check_address(&pick, config).is_err() {
        return Ok(Some(pick));
    }
    let there = with_typed(&pick, config).ok();
    let stays = there.and_then(|there| left_behind(provider, &there));
    if let (Some(stays), Some(person)) = (stays, person) {
        person.tell(&stays);
        let Some(typed) = person.ask_unseen(ITS_KEY)? else {
            person.tell(NOTHING_CHANGED);
            return Ok(None);
        };
        let key = key_in(&typed).map_err(|why| Failure::Usage(format!("{why} {NOTHING_CHANGED}")))?;
        pick.key = key.unwrap_or_default().into();
    }
    Ok(Some(pick))
}

/// What they typed of it, for the address that `config` has.
async fn keep_its_key(pick: &Pick, config: &Config) -> Result<(), Failure> {
    if pick.key.is_empty() {
        return Ok(());
    }
    let whose = whose(pick.provider.id, config).map_err(Failure::Usage)?;
    keep(&whose, &pick.key, config).await.map(drop)
}

/// Whoever thinks may be at another address by now than the one that their key was saved
/// for: people write into their settings. Then they are asked for the key of this one.
/// `false`: they left.
pub fn ask_for_its_key(settings: &Settings, env: &Env, person: &mut dyn Person) -> Result<bool, Failure> {
    let config = settings.clone().load(env.clone())?;
    let provider = find(&split_spec(&config.provider).0);
    let Some((provider, address)) = provider.and_then(|it| Some((it, config.address_of(it).ok()?))) else {
        return Ok(true);
    };
    if !runtime::between_questions(misses_its_key(provider, &config))? {
        return Ok(true);
    }
    person.tell(&format!("{} is at {address} now, and it needs a key.", config.provider));
    let kept = match with_its_key(provider, None, &config, Some(&mut *person)) {
        Ok(None) => return Ok(false),
        Ok(Some(pick)) => runtime::between_questions(keep_its_key(&pick, &config))?,
        Err(why) => Err(why),
    };
    // Whoever thinks says it again, and what they can type then.
    if let Err(why) = kept {
        person.tell(&why.to_string());
    }
    Ok(true)
}

/// A server of the user's may do without the one that stays behind.
async fn misses_its_key(provider: &Provider, config: &Config) -> bool {
    let asks_for_one = async || {
        let found = look(provider, config, &Http::new()).await;
        matches!(found.models, Err(NoList::Key { .. }))
    };
    config.key_is_for(provider).is_some() && (provider.needs_key() || asks_for_one().await)
}

/// Somebody who gave no name is asked. What the question does not tell of who it is now,
/// if they took somebody.
fn from_a_list(settings: &Settings, env: &Env) -> Result<Option<Vec<String>>, Failure> {
    if !io::stdin().is_terminal() {
        return Err(Failure::Usage(USE_TAKES.into()));
    }
    let asked = ask(settings, env, &mut Shell)?;
    Ok(asked.map(|(spec, config)| {
        let gets_it = [who_gets_it(&spec, &config)];
        gets_it.into_iter().chain(who_else_talks(&spec, &config)).collect()
    }))
}

/// Whoever it is from now on, and the settings with that. `None`: they left.
pub fn ask(settings: &Settings, env: &Env, person: &mut dyn Person) -> Result<Option<(String, Config)>, Failure> {
    let answer = runtime::between_questions(question::answer(settings, env, person))?;
    let Some(chosen) = answer? else {
        person.tell(NOTHING_CHANGED);
        return Ok(None);
    };
    let config = settings.clone().load(env.clone())?;
    let lines = [thinks_now(&chosen.spec)].into_iter().chain(but(&chosen.spec));
    let lines = lines.chain(what_counts_first(&chosen, &config));
    lines.for_each(|line| person.tell(&line));
    Ok(Some((chosen.spec, config)))
}

/// Whoever typed the command, in their terminal.
struct Shell;

impl Person for Shell {
    fn tell(&mut self, words: &str) {
        tell(words);
    }

    fn ask(&mut self, question: &str) -> Option<String> {
        let _ = write!(io::stderr(), "{question} ");
        let mut line = String::new();
        let read = io::stdin().read_line(&mut line).ok()?;
        (read > 0).then_some(line)
    }

    fn ask_unseen(&mut self, question: &str) -> io::Result<Option<String>> {
        hidden::line(question)
    }
}

/// `spec`: as they wrote it. `config`: with the address that they typed.
fn said_why(spec: &str, unclear: Unclear, args: &Use, config: &Config) -> Failure {
    let vendor = split_spec(spec).0;
    let provider = find(&vendor);
    Failure::Usage(match (unclear, provider) {
        (Unclear::Wrong(why), _) => why.to_string(),
        (Unclear::Not(Trouble::NoKey { .. }), Some(provider)) if args.at.is_some() => no_key_there(provider, config),
        (Unclear::Not(Trouble::WhichModel { models, .. }), _) => {
            let id = provider.map_or(&*vendor, |provider| provider.id);
            let such_as = match &models[..models.len().min(SUCH_AS)] {
                [] => String::new(),
                some => format!(", such as {}", some.join(", ")),
            };
            format!("which model? Write it behind the name: dardo use {id}:MODEL{such_as}")
        }
        (Unclear::Not(trouble), _) => trouble.to_string(),
    })
}

/// Of an address that was only typed: `dardo key` would give the key to the one that is in
/// the settings.
fn no_key_there(provider: &Provider, config: &Config) -> String {
    let needs = provider.no_key(Where::Here);
    let stays = left_behind(provider, config).map(|stays| format!(" {stays}"));
    let or_set = whose(provider.id, config).map(|whose| whose.or_set(config));
    format!(
        "{needs}{} Type dardo use alone, which asks for its address, its key and its model{}.",
        stays.unwrap_or_default(),
        or_set.unwrap_or_default()
    )
}

/// `no_word`: why they gave none, if they were asked for one.
fn said(chosen: &Chosen, config: &Config, access: &Access, no_word: Option<&Trouble>) -> Vec<String> {
    let spec = &chosen.spec;
    let state = match (&access.problem, no_word) {
        (Some(problem), _) => format!("It {problem}"),
        (None, Some(trouble)) => trouble.to_string(),
        (None, None) => format!("It is ready: {}.", access.state),
    };
    let mut lines = vec![thinks_now(spec), who_gets_it(spec, config), state];
    let of = find(&split_spec(spec).0);
    let effort = of.and_then(|of| config.effort_of(of));
    lines.extend(effort.map(|effort| format!("You asked for this effort: {effort}.")));
    lines.extend(but(spec));
    lines.extend(who_else_talks(spec, config));
    lines.extend(what_counts_first(chosen, config));
    lines
}

fn thinks_now(spec: &str) -> String {
    format!("From now on {spec} thinks for Dardo.")
}

fn who_gets_it(spec: &str, config: &Config) -> String {
    match &recipients([spec, &config.live_provider], config)[..] {
        [] => "What you say and your screen stay on this computer.".into(),
        who => {
            let gets = format!("What you say and your screen go to {}.", who.join(", "));
            // It looks as if it stayed here, and it may be a proxy or the end of a tunnel.
            let may_go_on = is_local(Job::Planner, spec, config) && !stays_here(Job::Planner, spec, config);
            match may_go_on {
                true => gets + " Dardo cannot know what the program there does with them.",
                false => gets,
            }
        }
    }
}

/// What whoever takes them should know, if it is out of the ordinary.
fn but(spec: &str) -> impl Iterator<Item = String> {
    let (vendor, model) = split_spec(spec);
    let is_so = find(&vendor).and_then(|provider| provider.but(ENGLISH));
    let is_small = is_small(model).then(|| SMALL_IS_FOR.into());
    is_so.into_iter().chain(is_small)
}

/// By its name: `qwen3-vl:4b-instruct`, `Qwen/Qwen3-VL-4B`, `gemma3n:e4b`. Of many nobody can say.
fn is_small(model: &str) -> bool {
    let size = |part: &str| {
        let number = part.strip_suffix(['b', 'B'])?;
        number.trim_start_matches(['e', 'E']).parse::<f64>().ok()
    };
    let first = model.split([':', '-', '_', '/']).find_map(size);
    first.is_some_and(|billions| billions <= SMALL)
}

/// `config`: the settings with whom they chose. Something else may count more.
fn what_counts_first(chosen: &Chosen, config: &Config) -> Vec<String> {
    let mut lines = vec![];
    if config.provider != chosen.spec {
        lines.push(format!(
            "But DARDO_PROVIDER or an option names {}, and that counts first.",
            config.provider
        ));
    }
    let is_elsewhere = |(place, address): &(&str, String)| config.base_url_unchecked(place) != *address;
    if chosen.address.as_ref().is_some_and(is_elsewhere) {
        lines.push("But a variable of your environment names another address, and that counts first.".into());
    }
    lines
}

/// That Live stays as it was, and why, where they chose somebody for that alone, or nobody.
fn who_else_talks(spec: &str, config: &Config) -> Option<String> {
    let live = &config.live_provider;
    if !config.named.contains("live_provider") || is_the_same_model(live, spec) {
        return None;
    }
    let who = match is_off(live) {
        true => "off".into(),
        false => format!("with {live}"),
    };
    Some(format!("Live stays {who}: your settings say so (live_provider)."))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use std::path::PathBuf;
    use std::sync::Arc;

    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::config::user_file;
    use dardo_kernel::testing::MemoryVault;
    use tempfile::TempDir;

    use super::*;
    use crate::access::testing::config;
    use crate::question::testing::Typist;

    const OWN: &str = "openai-compatible:m";

    /// What the user reads, and what their file says then.
    async fn used(spec: &str, at: Option<&str>, vars: &[(&str, &str)]) -> (Result<Vec<String>, Failure>, String) {
        used_with("", spec, at, vars).await
    }

    /// The same of somebody whose file says this already.
    async fn used_with(
        file: &str,
        spec: &str,
        at: Option<&str>,
        vars: &[(&str, &str)],
    ) -> (Result<Vec<String>, Failure>, String) {
        let home = tempfile::tempdir().unwrap();
        let home = ("HOME", home.path().to_str().unwrap());
        let env = config(&[&[home], vars].concat()).env;
        let place = user_file(&env);
        if !file.is_empty() {
            fs::create_dir_all(place.parent().unwrap()).unwrap();
            fs::write(&place, file).unwrap();
        }
        let args = Use {
            spec: Some(spec.into()),
            at: at.map(str::to_owned),
            effort: None,
            settings: Settings::default(),
        };
        let said = chosen(spec, &args, env, None).await;
        let said = said.map(|lines| lines.expect("nobody was asked anything"));
        (said, fs::read_to_string(place).unwrap_or_default())
    }

    /// Somebody who has a server and a saved key.
    struct User {
        _home: TempDir,
        file: PathBuf,
        vault: Arc<MemoryVault>,
        env: Env,
    }

    impl User {
        /// `spec` thinks for them, at this address.
        fn with(spec: &str, address: &str, key: &str) -> User {
            let whose = split_spec(spec).0;
            let home = tempfile::tempdir().unwrap();
            let vault = Arc::new(MemoryVault::with(&[(&*whose, key)]));
            let place = home.path().to_str().unwrap();
            let env = config(&[("HOME", place), ("USERPROFILE", place)]).env;
            let user = User {
                file: user_file(&env),
                env: env.with_vault(vault.clone()),
                vault,
                _home: home,
            };
            fs::create_dir_all(user.file.parent().unwrap()).unwrap();
            let says = format!("provider = \"{spec}\"\nbase_urls.{whose} = \"{address}\"\n");
            fs::write(&user.file, says).unwrap();
            user
        }

        /// `types`: what they type to a question, if a terminal is there.
        async fn uses(&self, spec: &str, at: Option<&str>, types: Option<&mut Typist>) -> Result<Vec<String>, Failure> {
            let args = Use {
                spec: Some(spec.into()),
                at: at.map(str::to_owned),
                effort: None,
                settings: Settings::default(),
            };
            let person = types.map(|typist| typist as &mut dyn Person);
            let said = chosen(spec, &args, self.env.clone(), person).await;
            said.map(|lines| lines.unwrap_or_default())
        }

        /// What is kept: the settings, and the key.
        fn has(&self) -> (String, String) {
            let key = self.vault.keys().into_values().collect();
            (fs::read_to_string(&self.file).unwrap(), key)
        }
    }

    /// The keys that a server got, request after request.
    fn keys_at(server: &StubServer) -> Vec<Option<String>> {
        let requests = server.requests();
        let keys = requests
            .iter()
            .map(|request| request.header("authorization").map(String::from));
        keys.collect()
    }

    /// The lines of whoever does all of it.
    fn both(spec: &str) -> String {
        format!("provider = \"{spec}\"\nlive_provider = \"{spec}\"\n")
    }

    fn models(ids: &[&str]) -> StubServer {
        // It is asked which it has, for a word, and then whether it is ready.
        StubServer::start([Answer::models(ids), Answer::words("Yellow"), Answer::models(ids)])
    }

    /// Of one whose model they name, so often: a word, and whether it is ready.
    fn named(times: usize) -> StubServer {
        let answers = [Answer::words("Yellow"), Answer::models(&["m"])];
        StubServer::start((0..times).flat_map(|_| answers.clone()))
    }

    /// The same row that the app has under the keys, for whoever has no app.
    #[tokio::test]
    async fn how_much_it_is_to_think_is_said_behind_the_name() {
        let home = tempfile::tempdir().unwrap();
        let env = config(&[("HOME", home.path().to_str().unwrap()), ("OPENAI_API_KEY", "k")]).env;
        let place = user_file(&env);
        let uses = async |spec: &str, effort: &str| {
            let args = Use {
                spec: Some(spec.into()),
                at: None,
                effort: Some(effort.into()),
                settings: Settings::default(),
            };
            let said = chosen(spec, &args, env.clone(), None).await;
            let file = fs::read_to_string(&place).unwrap_or_default();
            (said.map(|lines| lines.expect("nobody was asked anything")), file)
        };
        let (said, file) = uses("openai", "wild").await;
        let there_are = "--effort takes one of these for openai:gpt-6-luna: low, medium, high, xhigh, max.";
        let why = format!("{there_are} Nothing has changed.");
        assert_eq!((said, file), (Err(Failure::Usage(why)), String::new()));

        let (said, file) = uses("openai", " High ").await;
        assert_eq!(said.unwrap()[3], "You asked for this effort: high.");
        assert!(file.contains("efforts.openai = \"high\""), "{file}");
        // What Dardo asks for by itself is nothing chosen.
        let (said, file) = uses("openai", "medium").await;
        assert!(!said.unwrap().concat().contains("effort"), "{file}");
        assert!(!file.contains("high"), "{file}");
    }

    #[tokio::test]
    async fn who_is_chosen_is_written_down_and_the_user_reads_what_that_means() {
        let (said, file) = used("openai", None, &[]).await;
        assert_eq!(
            said.unwrap(),
            [
                "From now on openai:gpt-6-luna thinks for Dardo.",
                "What you say and your screen go to OpenAI.",
                "It needs a key. Type dardo key openai, or set OPENAI_API_KEY in your environment.",
            ]
        );
        // Nobody named a model, so they get whichever is recommended, also when that is another one some day.
        let lines = "provider = \"openai\"\nlive_provider = \"openai:default\"\n";
        assert_eq!(file, lines);
        // There is no variable that says whose key it has.
        let (said, _) = used("llmgateway", None, &[]).await;
        assert_eq!(said.unwrap()[2], "It needs a key. Type dardo key llmgateway.");
        let (said, file) = used("Grok:grok-x", None, &[("XAI_API_KEY", "k")]).await;
        assert_eq!(said.unwrap()[2], "It is ready: key found in $XAI_API_KEY.");
        assert_eq!(file, both("xai:grok-x") + "models.xai = \"grok-x\"\n");
        let (said, _) = used("groq:m", None, &[("GROQ_API_KEY", "k")]).await;
        assert_eq!(
            said.unwrap()[3..],
            ["Groq charges for the whole conversation again at every step."]
        );
    }

    #[tokio::test]
    async fn a_server_of_the_users_is_used_with_the_model_that_it_has() {
        let server = models(&["my/model"]);
        let address = server.url("/v1");
        let (said, file) = used("vllm", Some(&format!("{address}/chat/completions")), &[]).await;
        assert_eq!(
            said.unwrap(),
            [
                "From now on vllm:my/model thinks for Dardo.".to_owned(),
                "What you say and your screen stay on this computer.".into(),
                format!("It is ready: reachable at {address} (1 model)."),
            ]
        );
        assert_eq!(
            file,
            format!(
                "base_urls.vllm = \"{address}\"\n{}models.vllm = \"my/model\"\n",
                both("vllm:my/model")
            )
        );
    }

    #[tokio::test]
    async fn who_takes_a_small_model_reads_what_it_is_good_for() {
        let server = models(&["qwen3-vl-4b"]);
        let (said, _) = used("lmstudio", Some(&server.url("/v1")), &[]).await;
        assert_eq!(said.unwrap().last().unwrap(), SMALL_IS_FOR);
        for (model, expected) in [
            ("qwen3-vl:4b-instruct", true),
            ("qwen3-vl:2b", true),
            ("Qwen/Qwen3-VL-4B-Instruct", true),
            ("smolvlm2-2.2b-instruct", true),
            ("gemma3n:e4b", true),
            ("google/gemma-3-12b", false),
            // The second one is how much of it is at work at a time.
            ("qwen3-vl:30b-a3b", false),
            ("Qwen3-VL-30B-3B", false),
            ("my-own:latest", false),
            ("gpt-6-luna", false),
            ("", false),
        ] {
            assert_eq!(is_small(model), expected, "{model}");
        }
    }

    #[tokio::test]
    async fn whoever_runs_live_apart_stays_and_is_named() {
        let gets = |who: &str| format!("What you say and your screen go to {who}.");
        let plans = "provider = \"openai\"\n";
        for (live, who, stays) in [
            ("off", "OpenAI", "off"),
            // They get the voice.
            ("openai-realtime:x", "OpenAI", "with openai-realtime:x"),
            ("gemini-live:x", "OpenAI, Google", "with gemini-live:x"),
            ("claude-code:m", "OpenAI, Anthropic", "with claude-code:m"),
        ] {
            let line = format!("live_provider = \"{live}\"\n");
            let (said, file) = used_with(&line, "openai", None, &[("OPENAI_API_KEY", "k")]).await;
            let said = said.unwrap();
            assert_eq!(said[1], gets(who));
            let stays = format!("Live stays {stays}: your settings say so (live_provider).");
            assert_eq!((said.len(), &said[3]), (4, &stays));
            assert_eq!(file, format!("{plans}{line}"));
        }
    }

    /// Nobody else is left on a key that costs money.
    #[tokio::test]
    async fn whoever_goes_back_to_claude_code_talks_with_it_too() {
        let nowhere = [("DARDO_CLAUDE_BIN", "/nowhere"), ("DARDO_CODEX_BIN", "/nowhere")];
        let (said, file) = used_with(&both("openai:gpt-6-luna"), "claude-code", None, &nowhere).await;
        let said = said.unwrap();
        assert_eq!(said[1], "What you say and your screen go to Anthropic.");
        assert!(!said.concat().contains("Live stays"), "{said:?}");
        assert_eq!(file, both("claude-code"));
    }

    /// Whoever runs the new one could read it.
    #[tokio::test]
    async fn a_saved_key_stays_with_the_address_that_it_was_given_for() {
        let [before, after] = [1, 2].map(named);
        let [a, b] = [&before, &after].map(|server| server.url("/v1"));
        let user = User::with(OWN, &a, &format!("k-before {a}"));

        // No terminal is there: a script does not wait.
        let said = user.uses(OWN, Some(&b), None).await.unwrap();
        assert_eq!(keys_at(&after), [None, None]);
        assert_eq!(
            said[1],
            "What you say and your screen go to the OpenAI-compatible server at 127.0.0.1. Dardo cannot know what the \
             program there does with them."
        );
        assert_eq!(
            said[2],
            format!(
                "It is ready: reachable at {b} (1 model). The key in the test's memory is for {a}, and does not go to \
                 {b}. If this one needs a key, type dardo key openai-compatible, or set OPENAI_COMPATIBLE_API_KEY in \
                 your environment."
            )
        );
        // As somebody writes it into the file by hand.
        assert!(user.has().0.contains(&b));
        user.uses(OWN, None, None).await.unwrap();
        assert_eq!(keys_at(&after), [const { None }; 4]);

        assert_eq!(user.has().1, format!("k-before {a}"), "for whoever goes back");
        user.uses(OWN, Some(&a), None).await.unwrap();
        assert_eq!(keys_at(&before), vec![Some("Bearer k-before".to_owned()); 2]);
    }

    #[tokio::test]
    async fn at_a_terminal_they_are_asked_for_the_key_of_the_new_address() {
        let a = "https://a.example/v1";
        let its_own = format!("k-before {a}");
        for (typed, sent, kept) in [
            (
                "k-after-1234",
                Some("Bearer k-after-1234".to_owned()),
                "k-after-1234 URL",
            ),
            ("", None, &its_own),
        ] {
            // The second time their file says it already.
            for is_typed in [true, false] {
                let list = || Answer::models(&["m"]);
                // The key is tried before it is saved.
                let after = StubServer::start([Answer::words("Yellow"), list(), list()]);
                let b = after.url("/v1");
                let stays = format!("The key in the test's memory is for {a}, and does not go to {b}.");
                let user = User::with(OWN, if is_typed { a } else { &b }, &its_own);
                let at = is_typed.then_some(&*b);
                let mut typist = Typist::new(&[typed]);
                let said = user.uses(OWN, at, Some(&mut typist)).await.unwrap();
                assert_eq!(typist.saw, [stays, format!("(unseen) {ITS_KEY}"), ASKS_IT.into()]);
                let got = keys_at(&after);
                assert!(!got.is_empty() && got.iter().all(|key| *key == sent), "{got:?}");
                let (file, key) = user.has();
                assert_eq!(key, kept.replace("URL", &b));
                assert!(file.contains(&b), "{file}");
                assert!(!format!("{said:?}{file}").contains("k-after"), "{said:?} {file}");
            }
        }
    }

    #[tokio::test]
    async fn a_key_that_the_new_one_refuses_changes_nothing() {
        let a = "https://a.example/v1";
        let after = StubServer::start([(); 2].map(|()| Answer::status(401, r#"{"error": "k-after-1234 is no key"}"#)));
        let user = User::with(OWN, a, &format!("k-before {a}"));
        let has = user.has();
        for (types, why) in [
            (
                &["k-after-1234"][..],
                "OpenAI-compatible does not take this key, so it is not saved (",
            ),
            (&["two words"], "That is no key: "),
        ] {
            let mut typist = Typist::new(types);
            let said = user
                .uses("openai-compatible:m", Some(&after.url("/v1")), Some(&mut typist))
                .await;
            let said = said.unwrap_err().to_string();
            assert!(said.starts_with(why) && !said.contains("1234"), "{said}");
            assert_eq!(user.has(), has);
        }
        // They gave up.
        let mut typist = Typist::default();
        let said = user
            .uses("openai-compatible:m", Some(&after.url("/v1")), Some(&mut typist))
            .await;
        assert_eq!((said, user.has()), (Ok(vec![]), has));
        assert_eq!(typist.saw.last().unwrap(), "Nothing has changed.");
        assert_eq!(after.requests().len(), 2, "of the first one");
    }

    /// As at the first start. Whoever is not there, or wants another key, may be right later.
    #[tokio::test]
    async fn a_server_that_answers_and_is_of_no_use_is_not_taken() {
        let user = User::with("groq:m", "https://api.groq.com/openai/v1", "gsk-saved");
        let before = user.has();
        for (says, why) in [
            ("Yellow, I think.\n</think>\n\nYellow", "only </think> at the end"),
            ("Blue", "takes no pictures"),
            ("", "answered without a word"),
        ] {
            for spec in ["vllm", "vllm:m"] {
                let word = || Answer::words(says);
                let (named, unnamed) = (vec![word()], vec![Answer::models(&["m"]), word()]);
                let server = StubServer::start(if spec == "vllm" { unnamed } else { named });
                let said = user.uses(spec, Some(&server.url("/v1")), None).await;
                let said = said.unwrap_err().to_string();
                assert!(said.contains(why) && said.ends_with(NOTHING_CHANGED), "{spec}: {said}");
                assert_eq!(user.has(), before, "{spec}: {said}");
            }
        }
        let nobody = StubServer::start([]).url("/v1");
        let said = user.uses("vllm:m", Some(&nobody), None).await.unwrap();
        assert_eq!(said[0], "From now on vllm:m thinks for Dardo.");
        assert!(user.has().0.contains(&nobody), "{:?}", user.has().0);
    }

    /// Another minute helps nobody there: what does stands in its words. LocalAI lacks the program that runs a model.
    #[tokio::test]
    async fn a_problem_of_their_own_server_is_said_in_its_words() {
        let body = r#"{"error":{"code":500,"message":"failed to load model: backend not found: llama-cpp","type":""}}"#;
        let server = StubServer::start([Answer::status(500, body)]);
        let (said, file) = used("localai:m", Some(&server.url("/v1")), &[]).await;
        let says = "LocalAI did not answer as it should: HTTP 500 from 127.0.0.1: failed to load model: backend not \
                    found: llama-cpp (500). Nothing has changed.";
        assert_eq!((said.unwrap_err().to_string().as_str(), file.as_str()), (says, ""));
    }

    /// They read what can be done about it, in the words of whoever says why nobody can think.
    #[tokio::test]
    async fn whoever_does_not_answer_yet_is_taken_and_not_called_ready() {
        let busy = "vLLM is busy, or has a problem of its own. Try again in a minute.";
        let not_there = "vLLM has no model “m”, or has not loaded it. To see which there are, type “dardo models vllm” \
                         in a terminal.";
        for (status, body, says) in [
            // llama.cpp reads its model.
            (
                503,
                r#"{"error":{"message":"Loading model","type":"unavailable_error","code":503}}"#,
                busy,
            ),
            (
                404,
                r#"{"error":{"message":"Model 'm' not found. Available models: x","code":null}}"#,
                not_there,
            ),
        ] {
            let server = StubServer::start([Answer::status(status, body), Answer::models(&["m"])]);
            let (said, file) = used("vllm:m", Some(&server.url("/v1")), &[]).await;
            assert_eq!(said.unwrap()[2], says);
            assert!(file.contains("vllm:m"), "{file}");
        }
    }

    /// TextGen takes the question all the same, and hangs up without a word.
    #[tokio::test]
    async fn whoever_hangs_up_because_it_has_no_model_is_said_to_have_none() {
        let none = || Answer::models(&[]);
        let server = StubServer::start([Answer::ok("").breaks_off(), none(), none()]);
        let (said, file) = used("textgen:m", Some(&server.url("/v1")), &[]).await;
        let state = said.unwrap()[2].clone();
        assert!(
            state.starts_with("It runs on TextGen, which has no model at "),
            "{state}"
        );
        assert!(file.contains("textgen:m"), "{file}");
    }

    fn wants_one() -> Answer {
        Answer::status(401, r#"{"error": "a key is missing"}"#)
    }

    /// Somebody wrote another address into the file, and starts the program.
    #[test]
    fn whoever_starts_dardo_is_asked_for_the_key_that_the_new_address_wants() {
        let has = || Answer::models(&["m"]);
        let after = || Some("Bearer k-after".to_owned());
        for (spec, answers, types, is_there, got, kept) in [
            (
                OWN,
                vec![wants_one(), has()],
                &["k-after"][..],
                true,
                vec![None, after()],
                "k-after URL",
            ),
            // They read why, and the first task says it, too.
            (
                OWN,
                vec![wants_one(), wants_one()],
                &["k-after"],
                true,
                vec![None, after()],
                "k-before",
            ),
            (OWN, vec![wants_one()], &[""], true, vec![None], "k-before"),
            (OWN, vec![wants_one()], &[], false, vec![None], "k-before"),
            // A service answers nobody without one.
            ("groq:m", vec![has()], &["k-after"], true, vec![after()], "k-after URL"),
        ] {
            let server = StubServer::start(answers);
            let there = server.url("/v1");
            let user = User::with(spec, &there, "k-before");
            let file = user.has().0;
            let mut typist = Typist::new(types);
            let asked = ask_for_its_key(&Settings::default(), &user.env, &mut typist);
            assert_eq!(asked, Ok(is_there), "{:?}", typist.saw);
            let begins = format!("{spec} is at {there} now, and it needs a key.");
            assert_eq!(typist.saw[0], begins);
            assert_eq!(keys_at(&server), got);
            assert_eq!(user.has(), (file, kept.replace("URL", &there)));
        }
    }

    #[test]
    fn whoever_starts_dardo_is_not_asked_where_no_key_is_missed() {
        let server = StubServer::start([Answer::models(&["m"])]);
        let there = server.url("/v1");
        for (spec, address, key, got) in [
            // It answers without one.
            (OWN, &*there, "k-before", vec![None]),
            // Nobody has to look at whoever has theirs.
            (OWN, &there, &format!("k-before {there}"), vec![]),
            ("groq:m", "https://api.groq.com/openai/v1", "k-before", vec![]),
            // A task says it.
            (OWN, "http://a.example/v1", "k-before", vec![]),
        ] {
            let before = keys_at(&server).len();
            let user = User::with(spec, address, key);
            let mut typist = Typist::default();
            assert_eq!(ask_for_its_key(&Settings::default(), &user.env, &mut typist), Ok(true));
            assert_eq!(
                (&*typist.saw, &keys_at(&server)[before..]),
                (&[][..], &*got),
                "{address}"
            );
        }
    }

    /// The one of a company goes to no stranger who says that they pass it on.
    #[tokio::test]
    async fn a_service_at_another_address_needs_a_key_of_its_own() {
        let proxy = models(&["m"]);
        let at = proxy.url("/v1");
        let user = User::with("groq:m", "https://api.groq.com/openai/v1", "gsk-saved");
        let said = user.uses("groq:m", Some(&at), None).await.unwrap();
        assert_eq!(
            said[1..],
            [
                "What you say and your screen go to 127.0.0.1 in the place of Groq.".to_owned(),
                format!(
                    "It needs a key. Type dardo key groq, or set GROQ_API_KEY in your environment. The key in the \
                     test's memory is for https://api.groq.com/openai/v1, and does not go to {at}."
                ),
                "Groq charges for the whole conversation again at every step.".to_owned(),
            ]
        );
        assert_eq!(keys_at(&proxy), []);

        let mut typist = Typist::new(&["gsk-typed"]);
        let said = user.uses("groq:m", Some(&at), Some(&mut typist)).await.unwrap();
        assert_eq!(said[2], "It is ready: key found in the test's memory.");
        assert_eq!(keys_at(&proxy), [Some("Bearer gsk-typed".to_owned())]);
        assert_eq!(user.has().1, format!("gsk-typed {at}"));
    }

    /// `dardo key` would give it to the address that is in the settings.
    #[tokio::test]
    async fn whoever_lacks_the_key_of_an_address_that_is_nowhere_yet_reads_another_way() {
        let a = "https://a.example/v1";
        let after = StubServer::start([wants_one()]);
        let user = User::with(OWN, a, &format!("k-before {a}"));
        let has = user.has();
        let why = format!(
            "OpenAI-compatible needs a key. The key in the test's memory is for {a}, and does not go to {}. Type dardo \
             use alone, which asks for its address, its key and its model, or set OPENAI_COMPATIBLE_API_KEY in your \
             environment.",
            after.url("/v1")
        );
        let said = user.uses("openai-compatible", Some(&after.url("/v1")), None).await;
        assert_eq!((said, user.has()), (Err(Failure::Usage(why)), has));
        assert_eq!(keys_at(&after), [None]);
    }

    /// One answers with clicks, and whoever talks in its place gets something, too.
    #[tokio::test]
    async fn one_that_cannot_talk_does_the_rest() {
        let (said, file) = used("gemini-computer-use:x", None, &[("GEMINI_API_KEY", "k")]).await;
        let lines = "provider = \"gemini-computer-use:x\"\nmodels.gemini-computer-use = \"x\"\n";
        assert_eq!(file, lines);
        let said = said.unwrap();
        assert_eq!(said[1], "What you say and your screen go to Google, Anthropic.");
        assert_eq!(said.len(), 3, "their settings say nothing of Live: {said:?}");
    }

    #[tokio::test]
    async fn a_key_in_the_place_of_a_model_is_neither_kept_nor_said() {
        for (vendor, key) in [
            ("mistral", "a1B2".repeat(8)),
            ("groq", format!("gsk_{}", "a1B2".repeat(10))),
            ("scaleway", "123e4567-e89b-12d3-a456-426614174000".into()),
        ] {
            let (said, file) = used_with("# mine\n", &format!("{vendor}:{key}"), None, &[]).await;
            let why = format!("that looks like a key and not like a model. To give Dardo a key: dardo key {vendor}");
            assert_eq!(said, Err(Failure::Usage(why)));
            assert_eq!(file, "# mine\n");
        }
    }

    #[tokio::test]
    async fn where_only_the_user_can_choose_nothing_is_written() {
        let several = models(&["a", "b", "c", "d", "e", "f"]).url("/v1");
        let nobody = StubServer::start([]).url("/v1");
        let away = format!("LM Studio does not answer at {nobody}. Is it running? Start its server in LM Studio.");
        for (spec, at, why) in [
            (
                "lmstudio",
                &several,
                "which model? Write it behind the name: dardo use lmstudio:MODEL, such as a, b, c, d, e",
            ),
            ("lmstudio", &nobody, &away),
            ("claude-code", &nobody, "Claude Code is at no address"),
        ] {
            let (said, file) = used(spec, Some(at), &[]).await;
            assert_eq!(said, Err(Failure::Usage(why.into())));
            assert_eq!(file, "", "{spec}");
        }
    }

    #[tokio::test]
    async fn what_counts_before_the_file_is_told() {
        let vars = [
            ("DARDO_PROVIDER", "mistral:m"),
            ("DARDO_VLLM_BASE_URL", "http://localhost:9/v1"),
        ];
        let (said, _) = used("vllm:m", Some("http://localhost:7/v1"), &vars).await;
        let said = said.unwrap();
        assert_eq!(
            said[3..],
            [
                "But DARDO_PROVIDER or an option names mistral:m, and that counts first.",
                "But a variable of your environment names another address, and that counts first.",
            ]
        );
    }
}

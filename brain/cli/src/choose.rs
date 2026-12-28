//! `dardo use`: who thinks and talks from now on, by name or by a question. It goes into
//! the user's own settings, and they read who gets their screen now, and what is still
//! missing.

use std::io::{self, IsTerminal, Write};

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::{Env, split_spec};
use dardo_kernel::egress::{is_off, is_the_same_model};
use dardo_kernel::recipient::recipients;
use dardo_language::ENGLISH;
use dardo_models::choose::{Chosen, Unclear, choose};
use dardo_providers::{Trouble, find};

use crate::access::{Access, access_to};
use crate::args::{USE_TAKES, Use};
use crate::given::Settings;
use crate::question::{self, Person};
use crate::{Failure, hidden, runtime, tell};

/// There is an app only for the Mac.
pub const OF_THE_APP: &str = "Dardo.app goes by this too when it starts, unless you chose a model there.";
/// So many of the models that there are.
const SUCH_AS: usize = 5;

pub fn run(args: Use, env: Env) -> Result<(), Failure> {
    let lines = match &args.spec {
        Some(spec) => runtime::run(chosen(spec, &args, env))?.transpose()?,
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

async fn chosen(spec: &str, args: &Use, env: Env) -> Result<Vec<String>, Failure> {
    let http = Http::new();
    let mut config = args.settings.clone().load(env.clone())?;
    let chosen = choose(spec, args.at.as_deref(), &mut config, &http).await;
    let chosen = chosen.map_err(|unclear| said_why(spec, unclear))?;
    chosen.write(&args.settings.of_the_user(&env))?;

    let config = args.settings.clone().load(env)?;
    let access = access_to(&chosen.spec, &config, &http).await;
    Ok(said(&chosen, &config, &access))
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
        person.tell("Nothing has changed.");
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

/// `spec`: as they wrote it.
fn said_why(spec: &str, unclear: Unclear) -> Failure {
    Failure::Usage(match unclear {
        Unclear::Wrong(why) => why.to_string(),
        Unclear::Not(Trouble::WhichModel { models, .. }) => {
            let vendor = split_spec(spec).0;
            let id = find(&vendor).map_or(&*vendor, |provider| provider.id);
            let such_as = match &models[..models.len().min(SUCH_AS)] {
                [] => String::new(),
                some => format!(", such as {}", some.join(", ")),
            };
            format!("which model? Write it behind the name: dardo use {id}:MODEL{such_as}")
        }
        Unclear::Not(trouble) => trouble.to_string(),
    })
}

fn said(chosen: &Chosen, config: &Config, access: &Access) -> Vec<String> {
    let spec = &chosen.spec;
    let state = match &access.problem {
        Some(problem) => format!("It {problem}"),
        None => format!("It is ready: {}.", access.state),
    };
    let mut lines = vec![thinks_now(spec), who_gets_it(spec, config), state];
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
        who => format!("What you say and your screen go to {}.", who.join(", ")),
    }
}

/// What whoever takes them should know, if it is out of the ordinary.
fn but(spec: &str) -> Option<String> {
    find(&split_spec(spec).0)?.but(ENGLISH)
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

    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::config::user_file;

    use super::*;
    use crate::access::testing::config;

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
            settings: Settings::default(),
        };
        let said = chosen(spec, &args, env).await;
        (said, fs::read_to_string(place).unwrap_or_default())
    }

    /// The lines of whoever does all of it.
    fn both(spec: &str) -> String {
        format!("provider = \"{spec}\"\nlive_provider = \"{spec}\"\n")
    }

    fn models(ids: &[&str]) -> StubServer {
        let list: Vec<_> = ids.iter().map(|id| serde_json::json!({ "id": id })).collect();
        // It is asked which it has, and then whether it is ready.
        let answer = Answer::ok(serde_json::json!({ "data": list }).to_string());
        StubServer::start([answer.clone(), answer])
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
        assert_eq!(file, both("openai:gpt-6-luna"));
        // There is no variable that says whose key it has.
        let (said, _) = used("llmgateway", None, &[]).await;
        assert_eq!(said.unwrap()[2], "It needs a key. Type dardo key llmgateway.");
        let (said, file) = used("Grok:grok-x", None, &[("XAI_API_KEY", "k")]).await;
        assert_eq!(said.unwrap()[2], "It is ready: key found in $XAI_API_KEY.");
        assert_eq!(file, both("xai:grok-x"));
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
            format!("base_urls.vllm = \"{address}\"\n{}", both("vllm:my/model"))
        );
    }

    #[tokio::test]
    async fn whoever_runs_live_apart_stays_and_is_named() {
        let gets = |who: &str| format!("What you say and your screen go to {who}.");
        let plans = "provider = \"openai:gpt-6-luna\"\n";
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
        assert_eq!(file, both("claude-code:claude-sonnet-5-6"));
    }

    /// One answers with clicks, and whoever talks in its place gets something, too.
    #[tokio::test]
    async fn one_that_cannot_talk_does_the_rest() {
        let (said, file) = used("gemini-computer-use:x", None, &[("GEMINI_API_KEY", "k")]).await;
        assert_eq!(file, "provider = \"gemini-computer-use:x\"\n");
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

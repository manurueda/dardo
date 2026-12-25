//! `dardo use`: who thinks from now on. It goes into the user's own settings, and
//! they read who gets their screen now, and what is still missing.

use std::path::PathBuf;

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::{Env, Written, base_of, split_spec, user_file, write_settings};
use dardo_kernel::recipient::recipients;
use dardo_models::first_model::models_that_see;
use dardo_models::make;
use dardo_models::offers::{Found, NoList, look};
use dardo_providers::{At, Provider, find};

use crate::access::{Access, access_to};
use crate::args::Use;
use crate::{Failure, runtime, tell};

/// So many are named where the user has to pick one.
const SOME: usize = 5;

/// There is an app only for the Mac.
pub const OF_THE_APP: &str = "Dardo.app goes by this too when it starts, unless you chose a model there.";

pub fn run(args: Use, env: Env) -> Result<(), Failure> {
    let Some(lines) = runtime::run(chosen(args, env))? else {
        return Ok(());
    };
    lines?.into_iter().for_each(tell);
    if cfg!(target_os = "macos") {
        tell(OF_THE_APP);
    }
    Ok(())
}

async fn chosen(args: Use, env: Env) -> Result<Vec<String>, Failure> {
    let http = Http::new();
    let mut config = args.settings.clone().load(env.clone())?;
    let (vendor, model) = split_spec(&args.spec);
    let provider = find(&vendor);
    let address = args.at.as_deref().map(base_of);
    if let Some(address) = address {
        let provider = provider.filter(|provider| provider.at != At::Program);
        let provider = provider.ok_or_else(|| Failure::Usage(format!("{vendor} is at no address")))?;
        config.base_urls.insert(provider.place().into(), address.into());
    }
    let spec = match provider {
        Some(provider) if model.is_empty() => first_of(provider, &config, &http).await?,
        Some(provider) => format!("{}:{model}", provider.id),
        None => args.spec,
    };
    // Nobody knows them, or nothing may go to that address.
    make(&spec, &config, &http)?;

    let place = provider.map(Provider::place);
    let address = address.map(|value| Written {
        name: "base_urls",
        of: place,
        value,
    });
    let thinks = Written {
        name: "provider",
        of: None,
        value: &spec,
    };
    let file = args
        .settings
        .file
        .as_ref()
        .map_or_else(|| user_file(&env), PathBuf::from);
    write_settings(&file, &address.iter().cloned().chain([thinks]).collect::<Vec<_>>())?;

    let config = args.settings.load(env)?;
    let mut lines = said(&spec, &config, &access_to(&spec, &config, &http).await);
    if config.provider != spec {
        lines.push(format!(
            "But DARDO_PROVIDER or an option names {}, and that counts first.",
            config.provider
        ));
    }
    if let (Some(address), Some(place)) = (address, place)
        && config.base_url_unchecked(place) != address.value
    {
        lines.push("But a variable of your environment names another address, and that counts first.".into());
    }
    Ok(lines)
}

/// Its model to start with. Of a server of the user's, one that it has.
async fn first_of(provider: &Provider, config: &Config, http: &Http) -> Result<String, Failure> {
    let id = provider.id;
    if let Some(start) = provider.start {
        return Ok(format!("{id}:{start}"));
    }
    let found = look(provider, config, http).await;
    if let Err(NoList::Address(why)) = found.models {
        return Err(Failure::Usage(why));
    }
    let names = that_see(id, &found);
    match &names[..] {
        [only] if provider.is_their_own() => Ok(format!("{id}:{only}")),
        [first, ..] if id == "ollama" => Ok(format!("{id}:{first}")),
        names => {
            let such_as = match names {
                [] => String::new(),
                names => format!(", such as {}", names[..names.len().min(SOME)].join(", ")),
            };
            let which = format!("which model? Write it behind the name: dardo use {id}:MODEL{such_as}");
            Err(Failure::Usage(which))
        }
    }
}

/// Of Ollama's one knows it by their names.
fn that_see<'a>(id: &str, found: &'a Found) -> Vec<&'a str> {
    if id == "ollama" {
        return models_that_see(found.names());
    }
    let models = found.models.iter().flatten();
    let see = models.filter(|model| model.sees != Some(false));
    see.map(|model| &*model.id).collect()
}

fn said(spec: &str, config: &Config, access: &Access) -> Vec<String> {
    let gets_it = match &recipients([spec], config)[..] {
        [] => "What you say and your screen stay on this computer.".into(),
        who => format!("What you say and your screen go to {}.", who.join(", ")),
    };
    let state = match &access.problem {
        Some(problem) => format!("It {problem}"),
        None => format!("It is ready: {}.", access.state),
    };
    vec![format!("From now on {spec} thinks for Dardo."), gets_it, state]
}

#[cfg(test)]
mod tests {
    use std::fs;

    use dardo_http::testing::{Answer, StubServer};

    use super::*;
    use crate::access::testing::config;
    use crate::given::Settings;

    /// What the user reads, and what their file says then.
    async fn used(spec: &str, at: Option<&str>, vars: &[(&str, &str)]) -> (Result<Vec<String>, Failure>, String) {
        let home = tempfile::tempdir().unwrap();
        let home = ("HOME", home.path().to_str().unwrap());
        let env = config(&[&[home], vars].concat()).env;
        let args = Use {
            spec: spec.into(),
            at: at.map(str::to_owned),
            settings: Settings::default(),
        };
        let said = chosen(args, env.clone()).await;
        (said, fs::read_to_string(user_file(&env)).unwrap_or_default())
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
        assert_eq!(file, "provider = \"openai:gpt-6-luna\"\n");
        let (said, file) = used("Grok:grok-x", None, &[("XAI_API_KEY", "k")]).await;
        assert_eq!(said.unwrap()[2], "It is ready: key found in $XAI_API_KEY.");
        assert_eq!(file, "provider = \"xai:grok-x\"\n");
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
            format!("provider = \"vllm:my/model\"\nbase_urls.vllm = \"{address}\"\n")
        );
    }

    #[tokio::test]
    async fn where_only_the_user_can_choose_nothing_is_written() {
        let several = models(&["a", "b"]).url("/v1");
        let nobody = StubServer::start([]).url("/v1");
        for (spec, at, why) in [
            (
                "lmstudio",
                Some(&*several),
                "which model? Write it behind the name: dardo use lmstudio:MODEL, such as a, b",
            ),
            (
                "lmstudio",
                Some(&*nobody),
                "which model? Write it behind the name: dardo use lmstudio:MODEL",
            ),
            ("azure", None, "Microsoft Foundry needs an address, such as "),
            (
                "vllm:m",
                Some("http://far.example/v1"),
                "base URL for \"vllm\" uses cleartext http://",
            ),
            ("claude-code", Some(&*nobody), "claude-code is at no address"),
            ("nobody", None, "unknown provider vendor 'nobody'; known: "),
            ("supergrok", None, "Dardo cannot use SuperGrok and X Premium: "),
        ] {
            let (said, file) = used(spec, at, &[]).await;
            let Err(Failure::Usage(said)) = said else {
                panic!("{spec}")
            };
            assert!(said.starts_with(why), "{said}");
            assert_eq!(file, "", "{spec}");
        }
    }

    #[tokio::test]
    async fn ollama_starts_with_a_model_that_sees() {
        let url = models(&["llama3:8b", "qwen3-vl:4b"]).url("/v1");
        let (_, file) = used("ollama", None, &[("DARDO_OLLAMA_BASE_URL", &url)]).await;
        assert_eq!(file, "provider = \"ollama:qwen3-vl:4b\"\n");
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

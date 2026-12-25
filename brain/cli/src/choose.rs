//! `dardo use`: who thinks from now on. It goes into the user's own settings, and
//! they read who gets their screen now, and what is still missing.

use std::path::PathBuf;

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::{Env, Written, user_file, write_settings};
use dardo_kernel::recipient::recipients;
use dardo_models::choose::{Chosen, Unclear, choose};

use crate::access::{Access, access_to};
use crate::args::Use;
use crate::{Failure, runtime, tell};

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
    let chosen = choose(&args.spec, args.at.as_deref(), &mut config, &http).await;
    let Chosen { spec, address } = chosen.map_err(said_why)?;

    let address = address.as_ref();
    let mut settings = vec![Written {
        name: "provider",
        of: None,
        value: &spec,
    }];
    settings.extend(address.map(|(place, value)| Written {
        name: "base_urls",
        of: Some(place),
        value,
    }));
    let file = args.settings.file.as_ref();
    let file = file.map_or_else(|| user_file(&env), PathBuf::from);
    write_settings(&file, &settings)?;

    let config = args.settings.load(env)?;
    let mut lines = said(&spec, &config, &access_to(&spec, &config, &http).await);
    if config.provider != spec {
        lines.push(format!(
            "But DARDO_PROVIDER or an option names {}, and that counts first.",
            config.provider
        ));
    }
    if address.is_some_and(|(place, address)| config.base_url_unchecked(place) != *address) {
        lines.push("But a variable of your environment names another address, and that counts first.".into());
    }
    Ok(lines)
}

fn said_why(unclear: Unclear) -> Failure {
    Failure::Usage(match unclear {
        Unclear::Wrong(why) => why.to_string(),
        Unclear::Which { vendor, models } => {
            let such_as = match &models[..] {
                [] => String::new(),
                models => format!(", such as {}", models.join(", ")),
            };
            format!("which model? Write it behind the name: dardo use {vendor}:MODEL{such_as}")
        }
    })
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
            format!("base_urls.vllm = \"{address}\"\nprovider = \"vllm:my/model\"\n")
        );
    }

    #[tokio::test]
    async fn where_only_the_user_can_choose_nothing_is_written() {
        let several = models(&["a", "b"]).url("/v1");
        let nobody = StubServer::start([]).url("/v1");
        for (spec, at, why) in [
            (
                "lmstudio",
                &several,
                "which model? Write it behind the name: dardo use lmstudio:MODEL, such as a, b",
            ),
            (
                "lmstudio",
                &nobody,
                "which model? Write it behind the name: dardo use lmstudio:MODEL",
            ),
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

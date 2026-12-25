//! `dardo models`: who can think for Dardo, and what each one still needs.

use std::future::ready;

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::split_spec;
use dardo_models::offers::Found;
use dardo_models::survey::{Is, Offer, Survey, survey};
use dardo_providers::find;

use crate::access::so_many;
use crate::choose::OF_THE_APP;
use crate::given::name_a_model;
use crate::{Failure, runtime, tell};

pub fn run(config: Config) -> Result<(), Failure> {
    let Some(lines) = runtime::run(found(config))? else {
        return Ok(());
    };
    lines.into_iter().for_each(tell);
    if cfg!(target_os = "macos") {
        tell(OF_THE_APP);
    }
    Ok(())
}

async fn found(mut config: Config) -> Vec<String> {
    let http = Http::new();
    let Survey { accounts, offers } = survey(&config, &http).await;
    // The app and `dardo serve` start with Claude Code, whatever is there.
    if !cfg!(target_os = "macos") {
        name_a_model(&mut config, &http, ready(accounts.plans())).await;
    }
    lines(&config, &offers)
}

fn lines(config: &Config, offers: &[Offer]) -> Vec<String> {
    let thinks = find(&split_spec(&config.provider).0);
    let line = |offer: &Offer| {
        let provider = offer.provider;
        let mark = if thinks == Some(provider) { '*' } else { ' ' };
        format!("{mark} {:<20} {:<24} {}", provider.id, provider.name, state(&offer.is))
    };
    let mut lines = vec![];
    // In this order they are in the table.
    let mut group = "";
    for offer in offers {
        let title = title(&offer.is);
        if title != group {
            lines.push(title.to_owned());
            group = title;
        }
        lines.push(line(offer));
    }
    lines.push(format!("\n* thinks for Dardo now: {}", config.provider));
    if let Some(why) = config.no_saved_keys() {
        lines.push(format!("Nobody can see whether you saved a key: {why}"));
    }
    lines.push("Take another one:  dardo use NAME".into());
    lines.push("Save its key:      dardo key NAME".into());
    lines.push("See its models:    dardo models NAME".into());
    lines
}

fn title(is: &Is) -> &'static str {
    match is {
        Is::Plan(_) => "With a plan that you have:",
        Is::Service { .. } => "With a key:",
        Is::Server(_) => "On a computer of yours:",
    }
}

fn state(is: &Is) -> String {
    match is {
        Is::Plan(sign_in) => sign_in.words().into(),
        Is::Service { key, has_address } => {
            let key = key.as_ref().map_or("no key".into(), |place| format!("key in {place}"));
            let address = if *has_address { "" } else { ", no address" };
            format!("{key}{address}")
        }
        Is::Server(Found { models, .. }) => match models {
            Ok(models) => so_many(models.len()),
            Err(why) => why.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use dardo_http::testing::{Answer, StubServer};
    use dardo_providers::all;

    use super::*;
    use crate::access::testing::config;

    /// Without any program of a plan, and with one server.
    #[tokio::test]
    async fn everybody_is_there_with_what_they_need() {
        let mut config = config(&[
            ("XAI_API_KEY", "xai-never-shown"),
            ("AZURE_OPENAI_API_KEY", "k-never-shown"),
            ("DARDO_CLAUDE_BIN", "/nowhere/claude"),
            ("DARDO_CODEX_BIN", "/nowhere/codex"),
        ]);
        config.provider = "grok:grok-x".into();
        for server in all().filter(|provider| provider.is_their_own()) {
            let nobody = StubServer::start([]).url("/v1");
            config.base_urls.insert(server.id.into(), nobody);
        }
        let ollama = StubServer::start([Answer::ok(r#"{"data": [{"id": "a"}, {"id": "b"}]}"#)]);
        config.base_urls.insert("ollama".into(), ollama.url("/v1"));
        let offers = survey(&config, &Http::new()).await.offers;
        let lines = lines(&config, &offers);
        let row = |id: &str| {
            let is_it = |line: &&String| line.split_whitespace().any(|word| word == id);
            let row = lines.iter().find(is_it).unwrap_or_else(|| panic!("{id}"));
            row.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        for (id, expected) in [
            ("claude-code", "claude-code Claude Code not found"),
            ("chatgpt", "chatgpt ChatGPT not found"),
            ("xai", "* xai Grok key in $XAI_API_KEY"),
            ("openai", "openai OpenAI no key"),
            (
                "azure",
                "azure Microsoft Foundry key in $AZURE_OPENAI_API_KEY, no address",
            ),
            ("cloudflare", "cloudflare Cloudflare Workers AI no key, no address"),
            ("ollama", "ollama Ollama 2 models"),
            ("vllm", "vllm vLLM not running"),
        ] {
            assert_eq!(row(id), expected);
        }
        let titles = lines.iter().filter(|line| line.ends_with(':')).count();
        assert_eq!(titles, 3, "each group is together");
        let all = lines.join("\n");
        assert!(all.contains("\n* thinks for Dardo now: grok:grok-x\n"), "{all}");
        assert!(!all.contains("never-shown"));
    }
}

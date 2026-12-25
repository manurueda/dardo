//! `dardo models`: who can think for Dardo, and what each one still needs.

use std::future::ready;

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::split_spec;
use dardo_models::accounts::{Report, check};
use dardo_models::offers::{Found, look};
use dardo_providers::{At, Provider, Speaks, all, find};
use futures_util::future::{join, join_all};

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
    let servers = all().filter(|provider| provider.is_their_own());
    let servers = join_all(servers.map(async |server| (server.id, look(server, &config, &http).await)));
    let (accounts, servers) = join(check(&config), servers).await;
    // The app and `dardo serve` start with Claude Code, whatever is there.
    if !cfg!(target_os = "macos") {
        name_a_model(&mut config, &http, ready(accounts.plans())).await;
    }
    lines(&config, &accounts, &servers)
}

fn lines(config: &Config, accounts: &Report, servers: &[(&str, Found)]) -> Vec<String> {
    let thinks = find(&split_spec(&config.provider).0);
    let line = |provider: &'static Provider, state: String| {
        let mark = if thinks == Some(provider) { '*' } else { ' ' };
        format!("{mark} {:<20} {:<24} {state}", provider.id, provider.name)
    };
    let mut lines = vec!["With a plan that you have:".to_owned()];
    let plans = all().filter(|provider| provider.at == At::Program);
    lines.extend(plans.map(|provider| line(provider, of_a_plan(provider, accounts))));
    lines.push("With a key:".into());
    let services = all().filter(|provider| provider.needs_key());
    lines.extend(services.map(|provider| line(provider, of_a_service(provider, config))));
    lines.push("On a computer of yours:".into());
    let servers = servers.iter().filter_map(|(id, found)| Some((find(id)?, found)));
    lines.extend(servers.map(|(provider, found)| line(provider, of_a_server(found))));
    lines.push(format!("\n* thinks for Dardo now: {}", config.provider));
    if let Some(why) = config.no_saved_keys() {
        lines.push(format!("Nobody can see whether you saved a key: {why}"));
    }
    lines.push("Take another one:  dardo use NAME".into());
    lines.push("Save its key:      dardo key NAME".into());
    lines.push("See its models:    dardo models NAME".into());
    lines
}

fn of_a_plan(provider: &Provider, accounts: &Report) -> String {
    let plan = match provider.speaks {
        Speaks::ClaudeCode => &accounts.claude,
        _ => &accounts.chatgpt,
    };
    plan.sign_in.words().into()
}

fn of_a_service(provider: &Provider, config: &Config) -> String {
    let key = match config.place_of_key(provider) {
        Some(place) => format!("key in {place}"),
        None => "no key".into(),
    };
    match config.address_of(provider) {
        Ok(_) => key,
        Err(_) => format!("{key}, no address"),
    }
}

fn of_a_server(found: &Found) -> String {
    match &found.models {
        Ok(models) => so_many(models.len()),
        Err(why) => why.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use dardo_models::offers::{NoList, Offered};

    use super::*;
    use crate::access::testing::{accounts, config};

    fn offered(ids: &[&str]) -> Found {
        let model = |id: &&str| Offered {
            id: id.to_string(),
            sees: None,
        };
        Found {
            address: String::new(),
            models: Ok(ids.iter().map(model).collect()),
        }
    }

    #[test]
    fn everybody_is_there_with_what_they_need() {
        let mut config = config(&[
            ("XAI_API_KEY", "xai-never-shown"),
            ("AZURE_OPENAI_API_KEY", "k-never-shown"),
        ]);
        config.provider = "grok:grok-x".into();
        let away = Found {
            address: String::new(),
            models: Err(NoList::Nobody),
        };
        let servers = [("ollama", offered(&["a", "b"])), ("vllm", away)];
        let lines = lines(&config, &accounts(false, true), &servers);
        let row = |id: &str| {
            let is_it = |line: &&String| line.split_whitespace().any(|word| word == id);
            let row = lines.iter().find(is_it).unwrap_or_else(|| panic!("{id}"));
            row.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        for (id, expected) in [
            ("claude-code", "claude-code Claude Code signed in"),
            ("chatgpt", "chatgpt ChatGPT not signed in"),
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
        let all = lines.join("\n");
        assert!(all.contains("\n* thinks for Dardo now: grok:grok-x\n"), "{all}");
        assert!(!all.contains("never-shown"));
    }

    #[test]
    fn whoever_has_a_row_is_in_one_of_the_three() {
        for provider in all() {
            let groups = [
                provider.at == At::Program,
                provider.needs_key(),
                provider.is_their_own(),
            ];
            assert_eq!(groups.iter().filter(|is_in| **is_in).count(), 1, "{}", provider.id);
        }
    }
}

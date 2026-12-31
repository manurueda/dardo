//! Who gets what a model is sent, by the name people know.

use dardo_providers::{Provider, find, ollama};

use crate::config::{Config, host_of, split_spec};
use crate::egress::{Job, speech_is_local, stays_here};

/// How the names of models begin that only one company makes, and who that is.
const FAMILIES: [(&[&str], &str); 10] = [
    (&["gpt-", "chatgpt-"], "OpenAI"),
    (&["claude"], "Anthropic"),
    (&["gemini", "gemma"], "Google"),
    (&["grok"], "xAI"),
    (&["kimi"], "Moonshot AI"),
    (&["deepseek"], "DeepSeek"),
    (&["qwen"], "Alibaba Cloud"),
    (
        &["mistral", "ministral", "magistral", "devstral", "codestral", "pixtral"],
        "Mistral",
    ),
    (&["llama"], "Meta"),
    (&["glm"], "Zhipu AI"),
];

/// Where a company serves the same besides its usual address: in another region, or for one
/// workspace, whose name stands before it. Only the company gives out names that end so.
const ALSO_AT: [(&str, &[&str]); 1] = [(
    "Alibaba Cloud",
    &[
        "dashscope.aliyuncs.com",
        "dashscope-intl.aliyuncs.com",
        "dashscope-us.aliyuncs.com",
        "maas.aliyuncs.com",
        "maas.qwencloudapi.com",
    ],
)];

/// Everybody who gets something from these models, once each.
pub fn recipients<'a>(specs: impl IntoIterator<Item = &'a str>, config: &Config) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for name in specs.into_iter().filter_map(|spec| recipient(spec, config)) {
        if !all.contains(&name) {
            all.push(name);
        }
    }
    all
}

/// One of these as the user reads it: a server of theirs by its host. The settings keep all of it, which is what they agreed
/// to.
pub fn as_read(recipient: &str) -> &str {
    let server = recipient
        .strip_prefix("the ")
        .and_then(|rest| rest.split_once(" server at "));
    server.map_or(recipient, |(_, host)| host)
}

/// Who thinks with this model, for a sentence about them: "Claude", "OpenAI".
pub fn thinker(spec: &str) -> String {
    let (vendor, _) = split_spec(spec);
    find(&vendor).map_or(vendor, |provider| provider.thinker().into())
}

/// A company, or a server of which nobody can say that all stays in it. `None`: it stays on this computer.
/// A vendor nobody knows here is named as the settings name it.
fn recipient(spec: &str, config: &Config) -> Option<String> {
    let (vendor, rest) = split_spec(spec);
    if vendor.is_empty() || stays_here(Job::Decider, spec, config) || speech_is_local(spec) {
        return None;
    }
    let is_through_another = matches!(vendor.as_str(), "jev" | "typesafe") && split_spec(rest).0 == "openrouter";
    if vendor == "structured" || is_through_another {
        return recipient(rest, config);
    }
    if let Some((id, server)) = server(&vendor) {
        if ollama::in_its_cloud(rest) {
            return Some("Ollama".into());
        }
        let host = host_of(&config.base_url_unchecked(id))?;
        return Some(format!("the {server} server at {host}"));
    }
    let provider = find(&vendor);
    let known = provider.map(|provider| (provider.company, provider.place()));
    let Some((company, place)) = known.or_else(|| other_company(&vendor)) else {
        return Some(vendor);
    };
    // Whoever is there gets it, by whatever name the settings call them.
    let usual = find(place).and_then(Provider::address).and_then(host_of);
    let moved = config.moved_to(place).and_then(|there| host_of(&there));
    if let Some(host) = moved.filter(|host| !is_theirs(host, company, usual.as_deref())) {
        return Some(format!("{host} in the place of {company}"));
    }
    match maker(rest).filter(|_| provider.is_some_and(|provider| provider.passes_on)) {
        Some(maker) if maker != company => Some(format!("{company} ({maker} model)")),
        _ => Some(company.into()),
    }
}

/// Whether another host than the `usual` one is of the same company.
fn is_theirs(host: &str, company: &str, usual: Option<&str>) -> bool {
    let also = ALSO_AT.iter().filter(|(whose, _)| *whose == company);
    let mut all = also.flat_map(|(_, at)| *at).copied().chain(usual);
    let ends_so = |name: &str| {
        host.strip_suffix(name)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'))
    };
    all.any(ends_so)
}

/// Whose a service is that only listens, talks or judges, and the name that its address goes by in the settings.
fn other_company(vendor: &str) -> Option<(&'static str, &'static str)> {
    Some(match vendor {
        "openai-realtime" | "realtime" | "openai-decisions" | "decisions" => ("OpenAI", "openai"),
        "gemini-live" | "gemini-duplex" | "gemini-decision" => ("Google", "gemini"),
        "dashscope" | "qwen" | "qwen-omni" => ("Alibaba Cloud", "dashscope"),
        "jev" | "typesafe" => ("TypeSafe", "typesafe"),
        _ => return None,
    })
}

/// Who made a model that somebody else passes on: `google/gemini-3.1-flash-lite`. Some name
/// who runs it for them there, and one of them also where: `azure:global/gpt-6-luna`. Others
/// name nobody: `gpt-6-luna`.
fn maker(model: &str) -> Option<&'static str> {
    let Some((maker, _)) = model.split_once('/') else {
        return maker_of_family(model);
    };
    let maker = maker.split_once(':').map_or(maker, |(maker, _)| maker);
    Some(match maker.to_ascii_lowercase().as_str() {
        "google" => "Google",
        "openai" => "OpenAI",
        "anthropic" => "Anthropic",
        "meta-llama" | "meta" => "Meta",
        "mistralai" | "mistral" => "Mistral",
        "qwen" => "Alibaba Cloud",
        "x-ai" | "xai" => "xAI",
        "deepseek" => "DeepSeek",
        "moonshotai" => "Moonshot AI",
        "z-ai" => "Zhipu AI",
        "amazon" => "Amazon",
        "microsoft" | "azure" => "Microsoft",
        "cohere" => "Cohere",
        _ => return None,
    })
}

fn maker_of_family(model: &str) -> Option<&'static str> {
    let model = model.to_ascii_lowercase();
    let is_its = |(begins, _): &&(&[&str], &str)| begins.iter().any(|word| model.starts_with(word));
    FAMILIES.iter().find(is_its).map(|(_, maker)| *maker)
}

/// A program that the user runs, here or on another computer: what the settings
/// call it, and people.
fn server(vendor: &str) -> Option<(&'static str, &'static str)> {
    if vendor == "nemotron" {
        return Some(("nemotron", "Nemotron"));
    }
    let provider = find(vendor).filter(|provider| provider.is_their_own())?;
    Some((provider.id, provider.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(spec: &str, urls: &[(&str, &str)]) -> Option<String> {
        let mut config = Config::default();
        let urls = urls.iter().map(|(vendor, url)| (vendor.to_string(), url.to_string()));
        config.base_urls.extend(urls);
        recipient(spec, &config)
    }

    #[test]
    fn a_company_is_named_as_people_know_it() {
        for (spec, name) in [
            ("openai:gpt-6-luna", "OpenAI"),
            ("claude-code:opus", "Anthropic"),
            ("gemini-decision:x", "Google"),
            ("groq:whisper-large-v3", "Groq"),
            // Alibaba made this one, and gets nothing of it.
            ("groq:qwen/qwen3.8-27b", "Groq"),
            ("grok:grok-4.7", "xAI"),
            ("qwen-omni", "Alibaba Cloud"),
            ("jev", "TypeSafe"),
            ("someco:model", "someco"),
            // Who passes it on, and who made it.
            ("openrouter:google/gemini-3.1-flash-lite", "OpenRouter (Google model)"),
            (
                "structured:openrouter:google/gemini-2.5-flash",
                "OpenRouter (Google model)",
            ),
            ("jev:openrouter:typesafe/jev-1.14", "OpenRouter"),
            // Who runs it for them, and where.
            ("requesty:azure/gpt-6-luna", "Requesty (Microsoft model)"),
            ("requesty:azure:global/gpt-6-luna", "Requesty (Microsoft model)"),
            // They leave out who made it, and its family tells that.
            ("mammouth:kimi-k2.5", "Mammouth AI (Moonshot AI model)"),
            ("cortecs:gpt-6-luna", "Cortecs (OpenAI model)"),
            ("abacus:claude-haiku-5-5", "Abacus.AI (Anthropic model)"),
            ("poe:Claude-Sonnet-4.6", "Poe (Anthropic model)"),
            ("opencode:qwen3.8-omni-flash", "OpenCode (Alibaba Cloud model)"),
            ("poe:Magistral-Medium-1.2", "Poe (Mistral model)"),
            ("poe:Assistant", "Poe"),
            // Only the beginning of the whole name counts.
            ("huggingface:llamas-of-peru/reads", "Hugging Face"),
            ("perplexity:perplexity/deepseek-v4.1-flash-1214", "Perplexity"),
            // Whoever runs it by themselves keeps it.
            ("regolo:mistral-small-4-119b", "Seeweb"),
            // Asked of the Ollama on this computer, which passes it on.
            ("ollama:gemma4:cloud", "Ollama"),
            ("structured:ollama:gemma4:31b-cloud", "Ollama"),
            ("openai-compatible:gemma4:cloud", "Ollama"),
        ] {
            assert_eq!(named(spec, &[]).as_deref(), Some(name), "{spec}");
        }
    }

    #[test]
    fn whoever_thinks_has_a_short_name() {
        for (spec, name) in [
            ("claude-code:claude-opus-5-6", "Claude"),
            ("chatgpt", "ChatGPT"),
            ("grok:grok-4.7", "Grok"),
            ("ollama:qwen3-vl:4b", "Ollama"),
            ("someco:model", "someco"),
        ] {
            assert_eq!(thinker(spec), name);
        }
    }

    #[test]
    fn whoever_names_nobody_sends_something_to_anthropic_alone() {
        let config = Config::default();
        let Config {
            provider,
            decider,
            stt,
            live_provider,
            grounder,
            ..
        } = &config;
        let all = [provider, decider, stt, live_provider, grounder].map(String::as_str);
        assert_eq!(recipients(all, &config), ["Anthropic"]);
    }

    #[test]
    fn what_stays_on_this_computer_has_no_recipient() {
        for spec in [
            "",
            "local",
            "fake:demo",
            "off",
            "whisper-local",
            "parakeet:v3",
            "cohere:transcribe-2-nano",
            "ollama:qwen2.5vl:7b",
            "nemotron",
        ] {
            assert_eq!(named(spec, &[]), None, "{spec}");
        }
        assert_eq!(named("vllm:x", &[("vllm", "http://[::1]:8000/v1")]), None);
    }

    #[test]
    fn a_server_on_another_computer_is_named_with_its_address() {
        let at = |vendor| [(vendor, "http://gpu-box.lan:8000/v1")];
        assert_eq!(
            named("nemotron", &at("nemotron")).as_deref(),
            Some("the Nemotron server at gpu-box.lan")
        );
        assert_eq!(
            named("structured:ollama:x", &at("ollama")).as_deref(),
            Some("the Ollama server at gpu-box.lan")
        );
        assert_eq!(
            named("llama.cpp:x", &at("llama-cpp")).as_deref(),
            Some("the llama.cpp server at gpu-box.lan")
        );
        // Even here: it hands on what it gets.
        assert_eq!(
            named("litellm:x", &[]).as_deref(),
            Some("the LiteLLM server at localhost")
        );
        // So may this one, and nobody knows what it is. To think and to write down what they say.
        for spec in ["openai-compatible:x", "structured:openai-compatible:x"] {
            assert_eq!(
                named(spec, &[("openai-compatible", "http://localhost:4000/v1")]).as_deref(),
                Some("the OpenAI-compatible server at localhost")
            );
        }
    }

    #[test]
    fn a_server_of_theirs_is_read_by_its_host() {
        for (kept, read) in [
            ("the OpenAI-compatible server at studio.example", "studio.example"),
            ("the Ollama server at 192.168.1.20", "192.168.1.20"),
            ("OpenAI", "OpenAI"),
            (
                "far.example in the place of OpenAI",
                "far.example in the place of OpenAI",
            ),
        ] {
            assert_eq!(as_read(kept), read);
        }
    }

    /// By a proxy of theirs, or by somebody else's hand in their settings. A yes to the company is none to whoever is
    /// there: it was given to another name.
    #[test]
    fn a_service_that_was_moved_is_named_by_where_it_is() {
        for (spec, place, who) in [
            ("openai:gpt-6-luna", "openai", "far.example in the place of OpenAI"),
            (
                "structured:openai:gpt-6-luna",
                "openai",
                "far.example in the place of OpenAI",
            ),
            ("openai-realtime:x", "openai", "far.example in the place of OpenAI"),
            ("gemini-computer-use:x", "gemini", "far.example in the place of Google"),
            (
                "openrouter:google/gemini-3.1-flash-lite",
                "openrouter",
                "far.example in the place of OpenRouter",
            ),
            (
                "jev:openrouter:typesafe/jev-1.14",
                "openrouter",
                "far.example in the place of OpenRouter",
            ),
            ("jev", "typesafe", "far.example in the place of TypeSafe"),
            ("azure:gpt-6-luna", "azure", "far.example in the place of Microsoft"),
        ] {
            let who_gets_it = named(spec, &[(place, "https://far.example/v1")]);
            assert_eq!(who_gets_it.as_deref(), Some(who), "{spec}");
        }
        let mine = [("azure", "https://mine.openai.azure.com/openai/v1")];
        assert_eq!(named("azure:gpt-6-luna", &mine).as_deref(), Some("Microsoft"));
    }

    /// The settings tell people to write the one of a workspace there.
    #[test]
    fn another_address_of_the_same_company_is_no_stranger() {
        for (spec, place, host, who) in [
            (
                "qwen-omni:x",
                "dashscope",
                "ws-1.ap-southeast-1.maas.aliyuncs.com",
                "Alibaba Cloud",
            ),
            (
                "qwen:x",
                "dashscope",
                "ap-southeast-1.maas.qwencloudapi.com",
                "Alibaba Cloud",
            ),
            ("alibaba:x", "alibaba", "dashscope-us.aliyuncs.com", "Alibaba Cloud"),
            (
                "alibaba:x",
                "alibaba",
                "WS-1.eu-central-1.maas.aliyuncs.com",
                "Alibaba Cloud",
            ),
            ("openai:gpt-6-luna", "openai", "eu.api.openai.com", "OpenAI"),
            ("openai-realtime:x", "openai", "eu.api.openai.com", "OpenAI"),
        ] {
            let urls = [(place, &*format!("https://{host}/v1"))];
            assert_eq!(named(spec, &urls).as_deref(), Some(who), "{spec} at {host}");
        }
        // Anybody can have one of these.
        for (spec, place, host) in [
            ("qwen-omni:x", "dashscope", "far.oss-ap-southeast-1.aliyuncs.com"),
            ("qwen-omni:x", "dashscope", "maas.aliyuncs.com.far.example"),
            ("qwen-omni:x", "dashscope", "farmaas.aliyuncs.com"),
            ("alibaba:x", "alibaba", "eu.api.openai.com"),
            ("openai:x", "openai", "ws-1.ap-southeast-1.maas.aliyuncs.com"),
            ("openai:x", "openai", "farapi.openai.com"),
        ] {
            let who = named(spec, &[(place, &*format!("https://{host}/v1"))]).unwrap();
            assert!(who.starts_with(&format!("{host} in the place of ")), "{who}");
        }
    }

    #[test]
    fn nobody_is_named_twice() {
        let specs = ["claude-code:a", "openai:b", "local", "anthropic:c", "openai:d"];
        assert_eq!(recipients(specs, &Config::default()), ["Anthropic", "OpenAI"]);
    }
}

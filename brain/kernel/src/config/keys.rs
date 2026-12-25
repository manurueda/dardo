//! Whose key a model needs, and which variable holds it.

use std::collections::BTreeMap;
use std::fmt;

use dardo_providers::{Key, all, find, split_spec};

use super::Config;

/// Keys of services that only judge or only talk: what the settings call one,
/// whose it is, and its variable.
const OTHERS: [(&str, &str, &str); 2] = [
    ("typesafe", "TypeSafe", "TYPESAFE_API_KEY"),
    // For Live with a Qwen.
    ("dashscope", "Qwen Cloud", "DASHSCOPE_API_KEY"),
];

/// Which variables hold each key, tried in order.
pub(super) fn usual_variables() -> BTreeMap<String, Vec<String>> {
    let owned = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
    let providers = keys().map(|key| (key.id.to_owned(), owned(key.variables)));
    let others = OTHERS
        .iter()
        .map(|(id, _, variable)| (id.to_string(), owned(&[variable])));
    providers.chain(others).collect()
}

fn keys() -> impl Iterator<Item = Key> {
    all().filter_map(|provider| provider.key)
}

/// A key that a service needs and nobody set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingKey {
    /// Whose it is, as people write it.
    pub of: String,
    /// The variable that is read first. `None`: the settings name none for it.
    pub variable: Option<String>,
}

impl fmt::Display for MissingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no {} API key", self.of)?;
        match &self.variable {
            Some(variable) => write!(f, " (set {variable})"),
            None => Ok(()),
        }
    }
}

impl Config {
    /// The key of a vendor, or which one is missing. Nobody else says whose it is
    /// or where it goes: `[keys]` in the settings can name another variable.
    pub fn key_of(&self, vendor: &str) -> Result<&str, MissingKey> {
        self.api_key(vendor).ok_or_else(|| MissingKey {
            of: owner(vendor).into(),
            variable: self.key_envs.get(vendor).and_then(|names| names.first()).cloned(),
        })
    }

    pub fn api_key(&self, vendor: &str) -> Option<&str> {
        self.api_key_source(vendor).and_then(|name| self.env.get(name))
    }

    /// The variable that supplies the key, never its value.
    pub fn api_key_source(&self, vendor: &str) -> Option<&str> {
        self.key_envs
            .get(vendor)?
            .iter()
            .map(String::as_str)
            .find(|name| self.env.get(name).is_some())
    }

    /// The key that `spec` needs and nobody set.
    pub fn missing_key(&self, spec: &str) -> Option<MissingKey> {
        self.key_of(&key_vendor(spec)?).err()
    }

    /// Every variable that may hold a key: its value is scrubbed from messages.
    pub fn key_names(&self) -> impl Iterator<Item = &str> {
        self.key_envs.values().flatten().map(String::as_str)
    }
}

/// Whose key it is, as people write it. That is not always the company: Google
/// calls its own a Gemini key.
fn owner(vendor: &str) -> &str {
    let provider = keys().find(|key| key.id == vendor).map(|key| key.of);
    let other = || OTHERS.iter().find(|(id, ..)| *id == vendor).map(|(_, of, _)| *of);
    provider.or_else(other).unwrap_or(vendor)
}

/// The vendor whose key `spec` needs. `None`: it needs no key, because it runs
/// on this computer, its own program is signed in, or it is no model at all.
pub fn key_vendor(spec: &str) -> Option<String> {
    let (vendor, rest) = split_spec(spec);
    if let Some(provider) = find(&vendor) {
        let key = provider.key.filter(|_| provider.needs_key());
        return key.map(|key| key.id.into());
    }
    let key = match vendor.as_str() {
        "local" | "heuristic" | "none" | "fake" | "off" => return None,
        "parakeet" | "canary" | "whisper" | "cohere" | "nemotron" | "whisper-local" => return None,
        "structured" => return key_vendor(rest),
        "jev" | "typesafe" if rest.starts_with("openrouter:") => "openrouter",
        "jev" => "typesafe",
        "openai-realtime" | "realtime" | "openai-decisions" | "decisions" => "openai",
        "gemini-live" | "gemini-duplex" | "gemini-decision" => "gemini",
        "qwen" | "qwen-omni" => "dashscope",
        _ => return Some(vendor),
    };
    Some(key.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_key_names_the_variable_that_is_read_first() {
        let mut config = Config::default();
        for (vendor, usual) in [
            ("openai", "no OpenAI API key (set OPENAI_API_KEY)"),
            ("gemini", "no Gemini API key (set GEMINI_API_KEY)"),
            ("vercel", "no Vercel AI Gateway API key (set AI_GATEWAY_API_KEY)"),
            ("dashscope", "no Qwen Cloud API key (set DASHSCOPE_API_KEY)"),
            ("moonshot", "no Kimi API key (set MOONSHOT_API_KEY)"),
            // The settings name no variable for it, so there is none to set.
            ("someco", "no someco API key"),
        ] {
            assert_eq!(config.key_of(vendor).unwrap_err().to_string(), usual);
        }
        // As `[keys] openai = "MY_KEY"` does.
        config.key_envs.get_mut("openai").unwrap().insert(0, "MY_KEY".into());
        let missing = config.missing_key("openai-responses:x").unwrap();
        assert_eq!(missing.to_string(), "no OpenAI API key (set MY_KEY)");
        config.env = [("OPENAI_API_KEY".to_owned(), "usual".to_owned())]
            .into_iter()
            .collect();
        assert_eq!(config.key_of("openai"), Ok("usual"), "the other one still counts");
        assert_eq!(config.missing_key("openai-responses:x"), None);
    }

    /// "no Gemini API key" and never "no gemini API key".
    #[test]
    fn every_key_is_somebodys() {
        for vendor in usual_variables().keys() {
            assert_ne!(owner(vendor), vendor);
        }
    }

    #[test]
    fn a_spec_names_the_key_it_reads() {
        for (spec, vendor) in [
            ("openai-responses:gpt-5.4-mini", Some("openai")),
            ("structured:openai-responses:gpt-5.4-mini", Some("openai")),
            ("structured:ollama:qwen3-vl", None),
            ("Claude:claude-haiku-5-5", Some("anthropic")),
            ("gemini-live:gemini-live-1", Some("gemini")),
            ("jev:small", Some("typesafe")),
            ("jev:openrouter:some/model", Some("openrouter")),
            ("openrouter:x/y", Some("openrouter")),
            ("groq:whisper-large", Some("groq")),
            ("grok:grok-4.7", Some("xai")),
            ("stepfun-plan:x", Some("stepfun")),
            ("qwen:x", Some("dashscope")),
            // Its key and its address both come from the settings.
            ("someco:x", Some("someco")),
            ("llama.cpp:x", None),
            ("codex", None),
            ("cohere:transcribe-2-nano", None),
            ("claude-code:", None),
            ("fake:demo", None),
        ] {
            assert_eq!(key_vendor(spec).as_deref(), vendor, "{spec}");
        }
    }
}

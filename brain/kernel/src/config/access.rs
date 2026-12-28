//! How one gets to a provider: its address and its key, as the settings have them.

use std::fmt;

use dardo_providers::{At, Provider, Where, find, split_spec};

use super::{Config, ConfigError, KeyPlace, MissingKey};
use crate::limits::LimitsNow;

/// The key of any server of the user's that has none of its own.
const COMMON_KEY: &str = "openai-compatible";

pub struct Access<'a> {
    /// Checked: keys and screenshots go there.
    pub address: String,
    /// `Ok(None)`: it may do without one.
    pub key: Result<Option<&'a str>, MissingKey>,
    /// Where the user changes that.
    pub choose_in: Where,
    /// Whoever asks there says here when they have no more.
    pub limits: LimitsNow,
}

/// No key gets into a log this way.
impl fmt::Debug for Access<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let has_key = matches!(self.key, Ok(Some(_)));
        write!(f, "Access({:?}, a key: {has_key})", self.address)
    }
}

impl Config {
    pub fn access(&self, provider: &Provider) -> Result<Access<'_>, ConfigError> {
        let address = self.base_url(provider.place())?;
        if !address.is_empty() {
            return Ok(Access {
                address,
                key: self.key_for(provider),
                choose_in: self.choose_in,
                limits: self.limits.clone(),
            });
        }
        let like = match provider.at {
            At::Theirs(like) => format!(", such as {like}"),
            _ => String::new(),
        };
        let Provider { id, name, .. } = provider;
        let why = format!("{name} needs an address{like}: dardo use {id}:MODEL --at ADDRESS");
        Err(ConfigError::new(why))
    }

    /// Where its key is. Nobody asks the user anything for it.
    pub fn place_of_key(&self, provider: &Provider) -> Option<KeyPlace<'_>> {
        self.key_place(self.name_of_key(provider)?)
    }

    /// The address that their saved key is for, if the settings have another one for them and
    /// no other key goes there in its place. The one of another server never was theirs.
    pub fn key_is_for(&self, provider: &Provider) -> Option<Box<str>> {
        let own = self.key_at(provider.key_name()?, provider.place());
        let is_for = own.err()?.is_for;
        is_for.filter(|_| !matches!(self.key_for(provider), Ok(Some(_))))
    }

    /// The key that goes along when nobody asked for this one, and Dardo only looks who is
    /// there. At a port of this computer that may be anybody: a program that the user is
    /// writing, or one of somebody else who works on it. So a server gets the key that is its
    /// own. The common one, mostly that of a company's server, goes only to whom they named.
    pub fn key_for_a_look(&self, provider: &Provider) -> Option<&str> {
        let is_its_own = self.name_of_key(provider)? != COMMON_KEY;
        if !is_its_own && !self.names(provider) {
            return None;
        }
        self.access(provider).ok()?.key.ok().flatten()
    }

    /// As who thinks or talks, or by an address that is not the one of the table.
    fn names(&self, provider: &Provider) -> bool {
        let is_it = |spec: &String| find(&split_spec(spec).0).is_some_and(|named| named.id == provider.id);
        let address = self.base_url_unchecked(provider.place());
        [&self.provider, &self.live_provider].into_iter().any(is_it) || provider.address() != Some(&*address)
    }

    /// One server gets a key that the others do not: by `[keys] vllm = "MY_KEY"`, or
    /// because the user gave it for this one.
    fn name_of_key(&self, provider: &Provider) -> Option<&'static str> {
        let key = provider.key?;
        let own = self.key_envs.contains_key(provider.id) || self.key_place(provider.id).is_some();
        Some(if own { provider.id } else { key.id })
    }

    fn key_for(&self, provider: &Provider) -> Result<Option<&str>, MissingKey> {
        let (Some(name), Some(common)) = (self.name_of_key(provider), provider.key) else {
            return Ok(None);
        };
        let mut key = self.key_at(name, provider.place());
        if matches!(&key, Err(missing) if missing.is_for.is_some()) {
            key = self.key_at(common.id, provider.place());
        }
        match key {
            Ok(key) => Ok(Some(key)),
            // There may be none, or one for another address, but not one that is kept from us.
            Err(missing) if !provider.needs_key() && missing.kept.is_none() => Ok(None),
            Err(missing) => Err(missing),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dardo_providers::all;

    use super::super::Env;
    use super::*;
    use crate::testing::MemoryVault;

    fn with(vars: &[(&str, &str)]) -> Config {
        let vars = vars.iter().map(|(name, value)| (name.to_string(), value.to_string()));
        Config {
            env: vars.collect(),
            ..Config::default()
        }
    }

    #[test]
    fn everybody_with_an_address_is_there_without_a_setting() {
        let config = Config::default();
        for provider in all().filter(|provider| !provider.is_a_plan()) {
            match (provider.at, config.access(provider)) {
                (At::Theirs(like), access) => {
                    let why = access.unwrap_err().to_string();
                    let how = format!(", such as {like}: dardo use {}:MODEL --at ADDRESS", provider.id);
                    assert!(why.ends_with(&how), "{why}");
                }
                (_, access) => {
                    let access = access.unwrap();
                    assert!(access.address.starts_with("http"), "{}", provider.id);
                    assert_eq!(access.key.is_err(), provider.needs_key(), "{}", provider.id);
                }
            }
        }
    }

    #[test]
    fn one_that_is_elsewhere_is_called_there_with_its_key() {
        let config = with(&[
            ("DARDO_AZURE_BASE_URL", "https://mine.openai.azure.com/openai/v1/"),
            ("AZURE_OPENAI_API_KEY", "k-azure"),
        ]);
        let access = config.access(find("azure").unwrap()).unwrap();
        assert_eq!(
            (&*access.address, access.key),
            ("https://mine.openai.azure.com/openai/v1", Ok(Some("k-azure")))
        );
    }

    #[test]
    fn a_key_is_shown_to_nobody() {
        let config = with(&[("GROQ_API_KEY", "gsk-never-shown")]);
        let shown = |id| format!("{:?}", config.access(find(id).unwrap()).unwrap());
        assert_eq!(
            [shown("groq"), shown("mistral")],
            [
                r#"Access("https://api.groq.com/openai/v1", a key: true)"#,
                r#"Access("https://api.mistral.ai/v1", a key: false)"#,
            ]
        );
    }

    #[test]
    fn what_uses_a_computer_is_where_gemini_is() {
        let config = with(&[
            ("DARDO_GEMINI_BASE_URL", "https://proxy.example/v1beta"),
            ("GEMINI_API_KEY", "g"),
        ]);
        let access = config.access(find("gemini-computer-use").unwrap()).unwrap();
        assert_eq!(
            (&*access.address, access.key),
            ("https://proxy.example/v1beta", Ok(Some("g")))
        );
    }

    #[test]
    fn a_key_that_was_saved_for_one_server_is_for_that_one() {
        let vault = MemoryVault::with(&[("vllm", "k-vllm"), ("openai-compatible", "k-common")]);
        let config = Config {
            env: Env::default().with_vault(Arc::new(vault)),
            ..Config::default()
        };
        for (id, key) in [
            ("vllm", Some("k-vllm")),
            ("openai-compatible", Some("k-common")),
            // At another port, so it is another program.
            ("lmstudio", None),
            ("ollama", None),
        ] {
            assert_eq!(config.access(find(id).unwrap()).unwrap().key, Ok(key), "{id}");
            assert_eq!(config.key_is_for(find(id).unwrap()), None, "{id}");
        }
        for (id, is_there) in [
            ("vllm", true),
            ("lmstudio", true),
            ("ollama", false),
            ("chatgpt", false),
        ] {
            assert_eq!(config.place_of_key(find(id).unwrap()).is_some(), is_there, "{id}");
        }
    }

    /// They read that they can set that variable.
    #[test]
    fn the_key_of_all_their_servers_goes_where_the_own_one_does_not() {
        let vault = MemoryVault::with(&[("vllm", "k-vllm https://a.example/v1")]);
        let common = [("OPENAI_COMPATIBLE_API_KEY".to_owned(), "k-common".to_owned())];
        let mut config = Config {
            env: common.into_iter().collect::<Env>().with_vault(Arc::new(vault)),
            ..Config::default()
        };
        let vllm = find("vllm").unwrap();
        for (address, key) in [("https://a.example/v1", "k-vllm"), ("https://b.example/v1", "k-common")] {
            config.base_urls.insert("vllm".into(), address.into());
            assert_eq!(config.access(vllm).unwrap().key, Ok(Some(key)), "{address}");
            assert_eq!(config.key_is_for(vllm), None, "{address}");
        }
    }

    /// A server that needs none answers without it. A service says that it lacks one.
    #[test]
    fn whoever_is_somewhere_else_gets_no_saved_key() {
        let [a, b] = ["https://a.example/v1", "https://b.example/v1"];
        let common = format!("k-common {a}");
        let vault = MemoryVault::with(&[("openai-compatible", &common), ("groq", "k-groq")]);
        let mut config = Config {
            env: Env::default().with_vault(Arc::new(vault)),
            ..Config::default()
        };
        let [vllm, groq] = ["vllm", "groq"].map(|id| find(id).unwrap());
        config
            .base_urls
            .extend(["vllm", "groq"].map(|place| (place.into(), b.into())));
        assert_eq!(config.access(vllm).unwrap().key, Ok(None));
        assert_eq!(config.key_for_a_look(vllm), None);
        assert_eq!(config.key_is_for(vllm), None, "it was never theirs");
        assert!(config.access(groq).unwrap().key.is_err());
        assert_eq!(config.key_is_for(groq).as_deref(), groq.address());

        let theirs = find("openai-compatible").unwrap();
        assert_eq!(config.key_is_for(theirs).as_deref(), Some(a));
        assert_eq!(config.access(theirs).unwrap().key, Ok(None));
        config
            .base_urls
            .extend(["vllm", theirs.id].map(|place| (place.into(), a.into())));
        for server in [vllm, theirs] {
            assert_eq!(config.access(server).unwrap().key, Ok(Some("k-common")));
            assert_eq!(config.key_is_for(server), None);
        }
    }

    #[test]
    fn a_server_of_the_users_gets_its_own_key_or_the_common_one() {
        let mut config = with(&[("OPENAI_COMPATIBLE_API_KEY", "common"), ("MY_VLLM", "own")]);
        // As `[keys] vllm = "MY_VLLM"` does.
        config.key_envs.insert("vllm".into(), vec!["MY_VLLM".into()]);
        for (id, key) in [
            ("openai-compatible", Some("common")),
            ("lmstudio", Some("common")),
            ("vllm", Some("own")),
            // A key meant for another server never goes to Ollama.
            ("ollama", None),
        ] {
            assert_eq!(config.access(find(id).unwrap()).unwrap().key, Ok(key), "{id}");
        }
    }

    /// Whoever is asked for by name gets it all the same.
    #[test]
    fn a_look_around_takes_the_common_key_only_to_whom_the_user_named() {
        let mut config = with(&[
            ("OPENAI_COMPATIBLE_API_KEY", "common"),
            ("OLLAMA_API_KEY", "of-ollama"),
            ("MY_SGLANG", "own"),
            ("DARDO_LMSTUDIO_BASE_URL", "http://localhost:9999/v1"),
        ]);
        // As `[keys] sglang = "MY_SGLANG"` does.
        config.key_envs.insert("sglang".into(), vec!["MY_SGLANG".into()]);
        config
            .base_urls
            .insert("litellm".into(), "https://proxy.example/v1".into());
        for (plans, talks, id, key) in [
            ("openai:m", "off", "vllm", None),
            ("openai:m", "off", "openai-compatible", None),
            ("openai:m", "off", "ollama", Some("of-ollama")),
            ("openai:m", "off", "sglang", Some("own")),
            // They think or talk.
            ("vllm:m", "off", "vllm", Some("common")),
            ("vllm:m", "off", "omlx", None),
            ("openai:m", "llama.cpp:m", "llama-cpp", Some("common")),
            // The user said where these are.
            ("openai:m", "off", "litellm", Some("common")),
            ("openai:m", "off", "lmstudio", Some("common")),
        ] {
            (config.provider, config.live_provider) = (plans.into(), talks.into());
            let provider = find(id).unwrap();
            assert_eq!(config.key_for_a_look(provider), key, "{plans} {talks} {id}");
            let by_name = config.access(provider).unwrap().key;
            assert_eq!(by_name, Ok(key.or(Some("common"))), "{id}");
        }
    }

    /// The system may ask the user something for each of them.
    #[test]
    fn a_look_around_reads_no_key_that_does_not_go_along() {
        let vault = MemoryVault::with(&[("vllm", "k-vllm"), ("openai-compatible", "k-common")]);
        let vault = Arc::new(vault);
        let config = Config {
            env: Env::default().with_vault(vault.clone()),
            ..Config::default()
        };
        for (id, key) in [("lmstudio", None), ("vllm", Some("k-vllm"))] {
            assert_eq!(config.key_for_a_look(find(id).unwrap()), key, "{id}");
        }
        assert_eq!(vault.asked(), ["names", "vllm"]);
    }
}

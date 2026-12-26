//! How one gets to a provider: its address and its key, as the settings have them.

use std::fmt;

use dardo_providers::{At, Provider, Where};

use super::{Config, ConfigError, KeyPlace, MissingKey};

pub struct Access<'a> {
    /// Checked: keys and screenshots go there.
    pub address: String,
    /// `Ok(None)`: it may do without one.
    pub key: Result<Option<&'a str>, MissingKey>,
    /// Where the user changes that.
    pub choose_in: Where,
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

    /// One server gets a key that the others do not: by `[keys] vllm = "MY_KEY"`, or
    /// because the user gave it for this one.
    fn name_of_key(&self, provider: &Provider) -> Option<&'static str> {
        let key = provider.key?;
        let own = self.key_envs.contains_key(provider.id) || self.key_place(provider.id).is_some();
        Some(if own { provider.id } else { key.id })
    }

    fn key_for(&self, provider: &Provider) -> Result<Option<&str>, MissingKey> {
        let Some(name) = self.name_of_key(provider) else {
            return Ok(None);
        };
        match self.key_of(name) {
            Ok(key) => Ok(Some(key)),
            // There may be none, but not one that is kept from us.
            Err(missing) if !provider.needs_key() && missing.kept.is_none() => Ok(None),
            Err(missing) => Err(missing),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dardo_providers::{all, find};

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
        for (id, key) in [("vllm", "k-vllm"), ("lmstudio", "k-common")] {
            assert_eq!(config.access(find(id).unwrap()).unwrap().key, Ok(Some(key)), "{id}");
        }
        assert_eq!(config.access(find("ollama").unwrap()).unwrap().key, Ok(None));
        for (id, is_there) in [
            ("vllm", true),
            ("lmstudio", true),
            ("ollama", false),
            ("chatgpt", false),
        ] {
            assert_eq!(config.place_of_key(find(id).unwrap()).is_some(), is_there, "{id}");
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
}

//! How one gets to a provider: its address and its key, as the settings have them.

use dardo_providers::{At, Provider};

use super::{Config, ConfigError, MissingKey};

#[derive(Debug)]
pub struct Access<'a> {
    /// Checked: keys and screenshots go there.
    pub address: String,
    /// `Ok(None)`: it may do without one.
    pub key: Result<Option<&'a str>, MissingKey>,
}

impl Config {
    pub fn access(&self, provider: &Provider) -> Result<Access<'_>, ConfigError> {
        let place = match provider.at {
            At::With(other) => other,
            _ => provider.id,
        };
        let address = self.base_url(place)?;
        if address.is_empty() {
            let like = match provider.at {
                At::Theirs(like) => format!(", such as {like}"),
                _ => String::new(),
            };
            let name = provider.name;
            let why = format!("{name} needs an address: set base_urls.{place}{like}");
            return Err(ConfigError::new(why));
        }
        Ok(Access {
            address,
            key: self.key_for(provider),
        })
    }

    fn key_for(&self, provider: &Provider) -> Result<Option<&str>, MissingKey> {
        let Some(key) = provider.key else { return Ok(None) };
        // One server gets a key that the others do not: by `[keys] vllm = "MY_KEY"`, or
        // because the user gave it for this one.
        let own = self.key_envs.contains_key(provider.id) || self.key_place(provider.id).is_some();
        let name = if own { provider.id } else { key.id };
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
        for provider in all().filter(|provider| provider.at != At::Program) {
            match (provider.at, config.access(provider)) {
                (At::Theirs(like), access) => {
                    let why = access.unwrap_err().to_string();
                    assert!(
                        why.ends_with(&format!("set base_urls.{}, such as {like}", provider.id)),
                        "{why}"
                    );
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

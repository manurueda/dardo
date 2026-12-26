//! The keys that the user gave Dardo, in the safe place of their system: never in a
//! file of ours. A variable of the environment counts before them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, OnceLock};

use crate::redact;

/// The safe place itself. A key lies there under the name of whose it is, and only
/// Dardo's own are looked at. The system may ask the user something, and a call takes
/// until they answered. An error is a sentence for them.
pub trait Vault: Send + Sync {
    /// As in "it is in your Keychain".
    fn name(&self) -> &'static str;
    /// Whose keys are there. Nobody is asked anything for it.
    fn names(&self) -> Result<BTreeSet<String>, String>;
    fn key(&self, name: &str) -> Result<String, String>;
    fn save(&self, name: &str, key: &str) -> Result<(), String>;
    fn forget(&self, name: &str) -> Result<(), String>;
}

/// What was read there. Whoever needs no key waits for nobody, and of several only
/// the one that is needed is read.
#[derive(Clone, Default)]
pub struct SavedKeys(Arc<OnceLock<Result<Keys, String>>>);

type Keys = BTreeMap<String, OnceLock<Result<String, String>>>;

impl SavedKeys {
    /// As if this one was there, and no other.
    pub(crate) fn only(name: &str, key: &str) -> SavedKeys {
        redact::remember([key.to_owned()]);
        let keys = BTreeMap::from([(name.to_owned(), OnceLock::from(Ok(key.to_owned())))]);
        SavedKeys(Arc::new(OnceLock::from(Ok(keys))))
    }

    /// Whose there are, or why nobody can say it.
    pub(crate) fn names(&self, vault: &dyn Vault) -> Result<impl Iterator<Item = &str>, &str> {
        self.all(vault).map(|keys| keys.keys().map(String::as_str))
    }

    /// `None`: there is none of that name.
    pub(crate) fn key(&self, vault: &dyn Vault, name: &str) -> Option<Result<&str, &str>> {
        let read = || {
            let key = vault.key(name)?;
            // Before anybody can say it in an error.
            redact::remember([key.clone()]);
            Ok(key)
        };
        let key = self.all(vault).ok()?.get(name)?.get_or_init(read);
        Some(key.as_deref().map_err(String::as_str))
    }

    fn all(&self, vault: &dyn Vault) -> Result<&Keys, &str> {
        let look = || {
            let names = vault.names()?;
            Ok(names.into_iter().map(|name| (name, OnceLock::new())).collect())
        };
        self.0.get_or_init(look).as_ref().map_err(String::as_str)
    }
}

/// No key gets into a log this way.
impl fmt::Debug for SavedKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SavedKeys")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::MemoryVault;

    #[test]
    fn a_key_is_read_when_it_is_needed_and_once() {
        let vault = MemoryVault::with(&[("openai", "k-openai-1"), ("groq", "k-groq-1")]);
        let saved = SavedKeys::default();
        assert_eq!(vault.asked(), Vec::<String>::new());
        assert_eq!(saved.key(&vault, "openai"), Some(Ok("k-openai-1")));
        assert_eq!(saved.clone().key(&vault, "openai"), Some(Ok("k-openai-1")));
        assert_eq!(saved.key(&vault, "mistral"), None);
        assert_eq!(vault.asked(), ["names", "openai"]);
        let names: Vec<_> = saved.names(&vault).unwrap().collect();
        assert_eq!(names, ["groq", "openai"]);
    }

    #[test]
    fn a_key_that_was_read_is_scrubbed_from_every_text() {
        let vault = MemoryVault::with(&[("openai", "a key without any shape")]);
        let _ = SavedKeys::default().key(&vault, "openai");
        assert_eq!(redact::redact("got: a key without any shape!"), "got: [redacted]!");
    }

    #[test]
    fn a_place_that_gives_nothing_says_why() {
        let vault = MemoryVault::with(&[("openai", "k-openai-2")]).locked("It is locked.");
        let saved = SavedKeys::default();
        assert_eq!(saved.names(&vault).map(Iterator::count), Ok(1));
        assert_eq!(saved.key(&vault, "openai"), Some(Err("It is locked.")));
    }
}

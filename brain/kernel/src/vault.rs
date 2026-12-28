//! The keys that the user gave Dardo, in the safe place of their system: never in a
//! file of ours. A variable of the environment counts before them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, OnceLock};

use dardo_providers::NotOpen;

use crate::redact;

/// The safe place itself. A key lies there under the name of whose it is, and only
/// Dardo's own are looked at. The system may ask the user something, and a call takes
/// until they answered.
pub trait Vault: Send + Sync {
    /// As in "it is in your Keychain".
    fn name(&self) -> &'static str;
    /// Whose keys are there. Nobody is asked anything for it.
    fn names(&self) -> Result<BTreeSet<String>, NotOpen>;
    /// `None`: there is none of that name, or what lies there is no text.
    fn key(&self, name: &str) -> Result<Option<String>, NotOpen>;
    fn save(&self, name: &str, key: &str) -> Result<(), NotOpen>;
    fn forget(&self, name: &str) -> Result<(), NotOpen>;
}

/// A key as it lies there: with the address behind it that it was given for.
pub(crate) struct Saved {
    pub key: String,
    /// `None`: the one where everybody has whose it is.
    pub address: Option<String>,
}

impl Saved {
    fn read(text: String) -> Saved {
        match text.rsplit_once(' ') {
            Some((key, address)) if address.starts_with("http") => Saved {
                key: key.into(),
                address: Some(address.into()),
            },
            _ => Saved {
                key: text,
                address: None,
            },
        }
    }

    /// As [`Saved::read`] takes it.
    pub fn written(self) -> String {
        match self.address {
            Some(address) => format!("{} {address}", self.key),
            None => self.key,
        }
    }
}

/// What was read there. Whoever needs no key waits for nobody, and of several only
/// the one that is needed is read.
#[derive(Clone, Default)]
pub struct SavedKeys(Arc<OnceLock<Result<Keys, NotOpen>>>);

type Keys = BTreeMap<String, OnceLock<Result<Option<Saved>, NotOpen>>>;

impl SavedKeys {
    /// As if this one was there, and no other.
    pub(crate) fn only(name: &str, saved: Saved) -> SavedKeys {
        redact::remember([saved.key.clone()]);
        let keys = BTreeMap::from([(name.to_owned(), OnceLock::from(Ok(Some(saved))))]);
        SavedKeys(Arc::new(OnceLock::from(Ok(keys))))
    }

    /// Whose there are, or why nobody can say it.
    pub(crate) fn names(&self, vault: &dyn Vault) -> Result<impl Iterator<Item = &str>, &NotOpen> {
        self.all(vault).map(|keys| keys.keys().map(String::as_str))
    }

    /// `None`: there is none of that name, or not any more.
    pub(crate) fn key(&self, vault: &dyn Vault, name: &str) -> Option<Result<&Saved, &NotOpen>> {
        let read = || {
            let saved = vault.key(name)?.map(Saved::read);
            // Before anybody can say it in an error.
            redact::remember(saved.as_ref().map(|saved| saved.key.clone()));
            Ok(saved)
        };
        let saved = self.all(vault).ok()?.get(name)?.get_or_init(read);
        saved.as_ref().map(Option::as_ref).transpose()
    }

    fn all(&self, vault: &dyn Vault) -> Result<&Keys, &NotOpen> {
        let look = || {
            let names = vault.names()?;
            Ok(names.into_iter().map(|name| (name, OnceLock::new())).collect())
        };
        self.0.get_or_init(look).as_ref()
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

    fn key(saved: &SavedKeys, vault: &MemoryVault, name: &str) -> Option<Result<String, NotOpen>> {
        let read = saved.key(vault, name)?;
        Some(read.map(|saved| saved.key.clone()).map_err(NotOpen::clone))
    }

    #[test]
    fn a_key_is_read_when_it_is_needed_and_once() {
        let vault = MemoryVault::with(&[("openai", "k-openai-1"), ("groq", "k-groq-1")]);
        let saved = SavedKeys::default();
        assert_eq!(vault.asked(), Vec::<String>::new());
        assert_eq!(key(&saved, &vault, "openai"), Some(Ok("k-openai-1".into())));
        assert_eq!(key(&saved.clone(), &vault, "openai"), Some(Ok("k-openai-1".into())));
        assert_eq!(key(&saved, &vault, "mistral"), None);
        assert_eq!(vault.asked(), ["names", "openai"]);
        let names: Vec<_> = saved.names(&vault).unwrap().collect();
        assert_eq!(names, ["groq", "openai"]);
    }

    #[test]
    fn a_key_that_was_read_is_scrubbed_from_every_text() {
        let keys = [
            ("openai", "a key without any shape"),
            ("vllm", "nordicwintertimetable https://a.example/v1"),
        ];
        let (vault, saved) = (MemoryVault::with(&keys), SavedKeys::default());
        for (name, _) in keys {
            let _ = saved.key(&vault, name);
        }
        assert_eq!(redact::redact("got: a key without any shape!"), "got: [redacted]!");
        // Without the address that lies there beside it.
        assert_eq!(redact::redact("got: nordicwintertimetable!"), "got: [redacted]!");
    }

    #[test]
    fn a_key_lies_there_beside_the_address_that_it_is_for() {
        for (text, key, address) in [
            ("k-1 https://a.example/v1", "k-1", Some("https://a.example/v1")),
            ("k-1", "k-1", None),
            ("a key without any shape", "a key without any shape", None),
        ] {
            let saved = Saved::read(text.into());
            assert_eq!((&*saved.key, saved.address.as_deref()), (key, address));
            assert_eq!(saved.written(), text);
        }
    }

    #[test]
    fn a_place_that_gives_nothing_says_why() {
        let vault = MemoryVault::with(&[("openai", "k-openai-2")]).locked("It is locked.");
        let saved = SavedKeys::default();
        assert_eq!(saved.names(&vault).map(Iterator::count), Ok(1));
        let why = NotOpen::Says("It is locked.".into());
        assert_eq!(key(&saved, &vault, "openai"), Some(Err(why)));
    }
}

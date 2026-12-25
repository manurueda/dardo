//! What a user says when they take somebody to think for them, and what they read when
//! nothing comes of it.

use std::fmt;

use crate::Trouble;

#[derive(Clone, PartialEq, Default)]
pub struct Pick {
    /// `vendor:model`, or a vendor alone: then it is the model to start with.
    pub spec: String,
    /// Where they are, if the settings do not know it. As they typed it, like the key.
    pub address: String,
    /// Empty: the one that is there, if there has to be one.
    pub key: String,
}

/// Why whom they took does not think now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NotTaken {
    /// What stands in the way, if they said it.
    pub trouble: Option<Trouble>,
    /// In a sentence or two, with what the user can do.
    pub why: String,
    /// Only the user knows which model it is. These are some that there are.
    pub models: Vec<String>,
}

impl Pick {
    pub fn address(&self) -> Option<&str> {
        Some(self.address.trim()).filter(|address| !address.is_empty())
    }

    /// An error is what is wrong with what they typed.
    pub fn key(&self) -> Result<Option<&str>, &'static str> {
        match self.key.trim() {
            "" => Ok(None),
            _ => key_in(&self.key).map(Some),
        }
    }
}

/// No key gets into a log this way.
impl fmt::Debug for Pick {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Pick { spec, address, key } = self;
        write!(f, "Pick({spec:?}, {address:?}, a key: {})", !key.is_empty())
    }
}

/// The key in what somebody typed: what people copy has spaces around it. An error is
/// why there is none, for a sentence.
pub fn key_in(typed: &str) -> Result<&str, &'static str> {
    let key = typed.trim();
    if key.is_empty() {
        return Err("there was no key");
    }
    if !key.chars().all(|letter| letter.is_ascii_graphic()) {
        return Err("that is no key, for it has a space or a sign that no key has");
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(address: &str, key: &str) -> Pick {
        Pick {
            spec: "openai".into(),
            address: address.into(),
            key: key.into(),
        }
    }

    #[test]
    fn what_is_no_key_is_known_before_anybody_is_asked() {
        assert_eq!(key_in("  sk-abc_1\n"), Ok("sk-abc_1"));
        for word in ["", " \n", "export KEY=sk-abc", "sk-abc\u{1b}[D", "sk-ábc"] {
            assert!(key_in(word).is_err(), "{word:?}");
        }
        assert_eq!(typed("", " sk-abc ").key(), Ok(Some("sk-abc")));
        assert!(typed("", "sk abc").key().is_err());
    }

    #[test]
    fn what_they_leave_empty_they_do_not_say() {
        let nothing = typed(" ", "\n");
        assert_eq!((nothing.address(), nothing.key()), (None, Ok(None)));
        assert_eq!(
            typed(" https://x.example/v1 ", "").address(),
            Some("https://x.example/v1")
        );
    }

    #[test]
    fn a_key_is_shown_to_nobody() {
        let shown = format!("{:?}", typed("", "sk-never-shown"));
        assert_eq!(shown, r#"Pick("openai", "", a key: true)"#);
    }
}

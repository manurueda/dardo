//! How somebody who offers models stands with one user: what is there already, and so
//! what has to come first. Whoever looks (`brain/models`) fills this in.

use std::fmt;

use crate::{Provider, ollama};

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub provider: &'static Provider,
    pub is: Is,
}

/// What is there of one.
#[derive(Debug, Clone, PartialEq)]
pub enum Is {
    /// The program of a plan, and whether the user is signed in to it.
    Plan(SignIn),
    /// Where their key is, as people call that place, and where the service is.
    Service {
        key: Option<String>,
        address: Option<String>,
    },
    /// What answers where a server of theirs should be.
    Server(Found),
}

/// Whether somebody is signed in to a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SignIn {
    Yes,
    WithApiKey,
    No,
    #[default]
    Unknown,
    NoAnswer,
    NotInstalled,
}

/// What was found at the address of one.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub address: String,
    pub models: Result<Vec<Offered>, NoList>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// As it is written after `vendor:`.
    pub id: String,
    /// Whether it takes pictures. `None`: their list does not say it.
    pub sees: Option<bool>,
}

/// What is there instead of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoList {
    /// The settings have no address, or one where nothing may go.
    Address(String),
    Nobody,
    /// They want a key, or another one: what they say of it.
    Key(String),
    /// They say no with this number of HTTP.
    Status(u16),
    Other,
}

/// What has to come before somebody can think.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lacks {
    /// Their program is not on this computer.
    Program,
    /// Nobody is signed in to it.
    SignIn,
    Key,
    /// Only the user knows where theirs is.
    Address,
    /// Nothing answers at the address.
    Server,
    /// They have none that takes pictures.
    Model,
}

impl Offer {
    /// `None`: nothing that one sees from here. Whether a key is good only they know.
    pub fn lacks(&self) -> Option<Lacks> {
        match &self.is {
            Is::Plan(SignIn::NotInstalled) => Some(Lacks::Program),
            Is::Plan(SignIn::No) => Some(Lacks::SignIn),
            // Whoever gave no clear answer may be signed in.
            Is::Plan(_) => None,
            Is::Service { address: None, .. } => Some(Lacks::Address),
            Is::Service { key, .. } => key.is_none().then_some(Lacks::Key),
            Is::Server(found) => match &found.models {
                Ok(_) => found.that_see(self.provider).is_empty().then_some(Lacks::Model),
                Err(NoList::Address(_)) => Some(Lacks::Address),
                Err(NoList::Nobody) => Some(Lacks::Server),
                Err(NoList::Key(_)) => Some(Lacks::Key),
                // Somebody is there, and some have no list.
                Err(NoList::Status(_) | NoList::Other) => None,
            },
        }
    }
}

impl SignIn {
    pub fn words(self) -> &'static str {
        match self {
            SignIn::Yes => "signed in",
            SignIn::WithApiKey => "signed in with an API key (not a ChatGPT plan)",
            SignIn::No => "not signed in",
            SignIn::Unknown | SignIn::NoAnswer => "sign-in state unknown",
            SignIn::NotInstalled => "not found",
        }
    }
}

impl Found {
    /// Without a model it cannot run a turn.
    pub fn can_think(&self) -> bool {
        self.names().next().is_some()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.models.iter().flatten().map(|model| &*model.id)
    }

    /// Those that take pictures, or may.
    pub fn that_see(&self, provider: &Provider) -> Vec<&str> {
        if provider.id == "ollama" {
            return ollama::that_see(self.names());
        }
        let models = self.models.iter().flatten();
        let see = models.filter(|model| model.sees != Some(false));
        see.map(|model| &*model.id).collect()
    }
}

impl fmt::Display for NoList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoList::Address(why) => f.write_str(why),
            NoList::Nobody => f.write_str("not running"),
            NoList::Key(_) => f.write_str("asks for a key"),
            NoList::Status(code) => write!(f, "HTTP {code}"),
            NoList::Other => f.write_str("unexpected response"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find;

    fn lacks(id: &str, is: Is) -> Option<Lacks> {
        let provider = find(id).unwrap();
        Offer { provider, is }.lacks()
    }

    fn server(models: Result<&[(&str, Option<bool>)], NoList>) -> Is {
        let offered = |(id, sees): &(&str, Option<bool>)| Offered {
            id: id.to_string(),
            sees: *sees,
        };
        Is::Server(Found {
            address: "http://localhost:1/v1".into(),
            models: models.map(|models| models.iter().map(offered).collect()),
        })
    }

    #[test]
    fn a_plan_lacks_its_program_or_the_sign_in() {
        for (sign_in, expected) in [
            (SignIn::NotInstalled, Some(Lacks::Program)),
            (SignIn::No, Some(Lacks::SignIn)),
            (SignIn::Yes, None),
            (SignIn::WithApiKey, None),
            (SignIn::Unknown, None),
            (SignIn::NoAnswer, None),
        ] {
            assert_eq!(lacks("chatgpt", Is::Plan(sign_in)), expected);
        }
    }

    #[test]
    fn a_service_lacks_its_address_before_the_key() {
        for (key, address, expected) in [
            (None, None, Some(Lacks::Address)),
            (None, Some("https://x.example"), Some(Lacks::Key)),
            (Some("$KEY"), None, Some(Lacks::Address)),
            (Some("$KEY"), Some("https://x.example"), None),
        ] {
            let (key, address) = (key.map(String::from), address.map(String::from));
            assert_eq!(lacks("azure", Is::Service { key, address }), expected);
        }
    }

    #[test]
    fn a_server_of_theirs_has_to_answer_with_a_model_that_sees() {
        for (id, models, expected) in [
            ("vllm", Err(NoList::Nobody), Some(Lacks::Server)),
            ("vllm", Err(NoList::Key("HTTP 401".into())), Some(Lacks::Key)),
            ("vllm", Err(NoList::Address("no".into())), Some(Lacks::Address)),
            // Somebody is there, and has no list.
            ("vllm", Err(NoList::Status(404)), None),
            ("vllm", Ok(&[][..]), Some(Lacks::Model)),
            ("vllm", Ok(&[("reads", Some(false))]), Some(Lacks::Model)),
            ("vllm", Ok(&[("reads", Some(false)), ("who-knows", None)]), None),
            // Ollama's list says nothing, and their names do.
            ("ollama", Ok(&[("llama3:8b", None)]), Some(Lacks::Model)),
            ("ollama", Ok(&[("llama3:8b", None), ("gemma3:4b", None)]), None),
        ] {
            assert_eq!(lacks(id, server(models.clone())), expected, "{id} {models:?}");
        }
    }
}

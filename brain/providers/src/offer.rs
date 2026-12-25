//! How somebody who offers models stands with one user: what is there already, and so
//! what has to come first. Whoever looks (`brain/models`) fills this in.

use std::fmt;

use dardo_language::Texts;

use crate::ollama;
use crate::provider::{At, Keeps, Provider};
use crate::trouble::{NoAddress, Trouble, Where};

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
        address: Result<String, NoAddress>,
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
    Address(NoAddress),
    Nobody,
    /// They want a key, or another one than they were sent. And what they say of it.
    Key {
        was_sent: bool,
        said: String,
    },
    /// They say no with this number of HTTP.
    Status(u16),
    Other,
}

impl Offer {
    /// What has to come before they can think. `None`: nothing that one sees from here.
    /// Whether a key is good only they know.
    pub fn trouble(&self, choose_in: Where) -> Option<Trouble> {
        let provider = self.provider;
        match (&self.is, provider.at) {
            (Is::Plan(SignIn::NotInstalled), At::Program(program)) => Some(Trouble::NoProgram(program)),
            (Is::Plan(SignIn::No), At::Program(program)) => Some(Trouble::NoSignIn(program)),
            // Whoever gave no clear answer may be signed in.
            (Is::Plan(_), _) => None,
            (Is::Service { address: Err(why), .. }, _) => Some(provider.no_address(*why, choose_in)),
            (Is::Service { key, .. }, _) => key.is_none().then(|| provider.no_key(choose_in)),
            (Is::Server(found), _) => found.trouble(provider, choose_in),
        }
    }
}

impl Provider {
    /// What whoever is about to take them should know. `None`: nothing out of the
    /// ordinary. It is no reason not to.
    pub fn but(&self, texts: &Texts) -> Option<String> {
        (self.keeps == Keeps::Nothing).then(|| texts.unready.charges_again(self.name))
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

    /// Why none of them can think for Dardo, as far as their list says it.
    pub fn trouble(&self, provider: &Provider, choose_in: Where) -> Option<Trouble> {
        match &self.models {
            Ok(_) if !self.that_see(provider).is_empty() => None,
            Ok(_) => Some(Trouble::AllBlind {
                of: provider.name,
                get: (provider.id == "ollama").then(|| format!("ollama pull {}", ollama::START)),
            }),
            Err(NoList::Address(why)) => Some(provider.no_address(*why, choose_in)),
            Err(NoList::Nobody) => Some(provider.away(&self.address)),
            Err(NoList::Key { was_sent: true, .. }) => Some(provider.bad_key()),
            Err(NoList::Key { was_sent: false, .. }) => Some(provider.no_key(choose_in)),
            // Somebody is there, and some have no list.
            Err(NoList::Status(_) | NoList::Other) => None,
        }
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
            NoList::Address(why) => why.fmt(f),
            NoList::Nobody => f.write_str("not running"),
            NoList::Key { .. } => f.write_str("asks for a key"),
            NoList::Status(code) => write!(f, "HTTP {code}"),
            NoList::Other => f.write_str("unexpected response"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find;

    fn trouble(id: &str, is: Is) -> Option<Trouble> {
        let provider = find(id).unwrap();
        Offer { provider, is }.trouble(Where::Here)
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
    fn whoever_reads_all_of_it_again_says_so_before_somebody_takes_them() {
        let spanish = dardo_language::Written::of("es").unwrap().texts();
        for (id, but) in [
            ("groq", Some("Groq cobra la conversación entera otra vez en cada paso.")),
            ("openai", None),
            ("anthropic", None),
            ("ollama", None),
        ] {
            assert_eq!(find(id).unwrap().but(spanish).as_deref(), but, "{id}");
        }
    }

    #[test]
    fn a_plan_lacks_its_program_or_the_sign_in() {
        let At::Program(codex) = find("chatgpt").unwrap().at else {
            panic!("it is a plan")
        };
        for (sign_in, expected) in [
            (SignIn::NotInstalled, Some(Trouble::NoProgram(codex))),
            (SignIn::No, Some(Trouble::NoSignIn(codex))),
            (SignIn::Yes, None),
            (SignIn::WithApiKey, None),
            (SignIn::Unknown, None),
            (SignIn::NoAnswer, None),
        ] {
            assert_eq!(trouble("chatgpt", Is::Plan(sign_in)), expected);
        }
    }

    #[test]
    fn a_service_lacks_its_address_before_the_key() {
        let azure = find("azure").unwrap();
        let unknown = Some(azure.no_address(NoAddress::Unknown, Where::Here));
        let there = || Ok("https://x.example".to_owned());
        for (key, address, expected) in [
            (None, Err(NoAddress::Unknown), unknown.clone()),
            (Some("$KEY"), Err(NoAddress::Unknown), unknown),
            (None, there(), Some(azure.no_key(Where::Here))),
            (Some("$KEY"), there(), None),
        ] {
            let key = key.map(String::from);
            assert_eq!(trouble("azure", Is::Service { key, address }), expected);
        }
    }

    #[test]
    fn a_server_of_theirs_has_to_answer_with_a_model_that_sees() {
        let vllm = find("vllm").unwrap();
        let blind = |of, get| Some(Trouble::AllBlind { of, get });
        let asks = |was_sent| {
            Err(NoList::Key {
                was_sent,
                said: "HTTP 401".into(),
            })
        };
        let get = Some(format!("ollama pull {}", ollama::START));
        for (id, models, expected) in [
            ("vllm", Err(NoList::Nobody), Some(vllm.away("http://localhost:1/v1"))),
            ("vllm", asks(false), Some(vllm.no_key(Where::Here))),
            ("vllm", asks(true), Some(vllm.bad_key())),
            (
                "vllm",
                Err(NoList::Address(NoAddress::IsOpen)),
                Some(vllm.no_address(NoAddress::IsOpen, Where::Here)),
            ),
            // Somebody is there, and has no list.
            ("vllm", Err(NoList::Status(404)), None),
            ("vllm", Ok(&[][..]), blind("vLLM", None)),
            ("vllm", Ok(&[("reads", Some(false))]), blind("vLLM", None)),
            ("vllm", Ok(&[("reads", Some(false)), ("who-knows", None)]), None),
            // Ollama's list says nothing, and their names do.
            ("ollama", Ok(&[("llama3:8b", None)]), blind("Ollama", get)),
            ("ollama", Ok(&[("llama3:8b", None), ("gemma3:4b", None)]), None),
        ] {
            assert_eq!(trouble(id, server(models.clone())), expected, "{id} {models:?}");
        }
    }
}

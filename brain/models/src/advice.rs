//! What the user can do when somebody does not answer as they should, in one or two
//! sentences. What was said of it comes behind.

use dardo_providers::{At, Provider, Trouble};
use dardo_text::text::prefix;

/// So much of the name of a model is shown.
const MAX_MODEL: usize = 80;

/// Who was asked, and for what.
pub struct Asked<'a> {
    pub provider: &'a Provider,
    pub model: &'a str,
    pub address: &'a str,
    pub has_key: bool,
}

/// `wait`: seconds until they answer again, if they said it.
pub fn advice(trouble: Trouble, asked: &Asked, wait: Option<f64>) -> String {
    let Asked { provider, address, .. } = asked;
    let who = match provider.is_their_own() {
        true => format!("The {} server", provider.name),
        false => provider.name.into(),
    };
    let model = format!("“{}”", prefix(asked.model, MAX_MODEL));
    let another = format!(
        "in ~/.config/dardo/config.toml: provider = \"{}:<model>\".",
        provider.id
    );
    match trouble {
        Trouble::Key if asked.has_key => match provider.key.and_then(|key| key.page) {
            Some(page) => format!("{who} does not accept this key. Look at it here: {page}"),
            None => format!("{who} does not accept this key."),
        },
        Trouble::Key => match provider.key.and_then(|key| key.variables.first()) {
            Some(variable) => format!("{who} asks for a key. Put it into {variable}."),
            None => format!("{who} asks for a key."),
        },
        Trouble::Money => {
            format!("Nothing is left to pay {who} with. Top up your account there, or use another model.")
        }
        Trouble::Limit => match wait {
            Some(seconds) => format!("{who} gives you no more for now. Try again in {}.", in_words(seconds)),
            None => format!("{who} gives you no more for now. Try again later, or use another model."),
        },
        Trouble::Model if provider.is_their_own() => {
            format!("{who} has no model {model}. Name one that it has {another}")
        }
        Trouble::Model => format!("{who} has no model {model}, or not for you. Name another one {another}"),
        Trouble::Pictures => {
            format!("{model} takes no pictures, and Dardo has to show it the screen. Name one that does {another}")
        }
        Trouble::Address if address.contains("/v1") => {
            format!("{who} answers at {address}, but not as a model does. Is that address right?")
        }
        Trouble::Address => {
            format!("{who} answers at {address}, but not as a model does. Is /v1 missing at the end?")
        }
        Trouble::Away => match provider.at {
            At::Own { start: Some(start), .. } => {
                format!("{who} does not answer at {address}. Is it running? To start it: {start}")
            }
            _ => format!("{who} does not answer at {address}. Is it running?"),
        },
        Trouble::Busy => format!("{who} is busy or has a problem of its own. Try again in a minute."),
    }
}

fn in_words(seconds: f64) -> String {
    let (count, unit) = match seconds / 60.0 {
        minutes if minutes < 1.5 => (seconds, "second"),
        minutes if minutes < 90.0 => (minutes, "minute"),
        minutes => (minutes / 60.0, "hour"),
    };
    let count = count.ceil().max(1.0);
    let s = if count > 1.0 { "s" } else { "" };
    format!("{count} {unit}{s}")
}

#[cfg(test)]
mod tests {
    use dardo_providers::find;

    use super::*;

    fn said(trouble: Trouble, id: &str, has_key: bool, wait: Option<f64>) -> String {
        let provider = find(id).unwrap();
        let asked = Asked {
            provider,
            model: "m",
            address: provider.address().unwrap(),
            has_key,
        };
        advice(trouble, &asked, wait)
    }

    #[test]
    fn says_what_to_do_and_with_whom() {
        for (said, words) in [
            (
                said(Trouble::Key, "openai", true, None),
                "OpenAI does not accept this key. Look at it here: https://platform.openai.com/api-keys",
            ),
            (
                said(Trouble::Key, "vllm", false, None),
                "The vLLM server asks for a key. Put it into OPENAI_COMPATIBLE_API_KEY.",
            ),
            (
                said(Trouble::Key, "vllm", true, None),
                "The vLLM server does not accept this key.",
            ),
            (
                said(Trouble::Money, "deepseek", true, None),
                "Nothing is left to pay DeepSeek with. Top up your account there, or use another model.",
            ),
            (
                said(Trouble::Limit, "groq", true, Some(61.5)),
                "Groq gives you no more for now. Try again in 62 seconds.",
            ),
            (
                said(Trouble::Model, "lmstudio", false, None),
                "The LM Studio server has no model “m”. Name one that it has in ~/.config/dardo/config.toml: provider = \
                 \"lmstudio:<model>\".",
            ),
            (
                said(Trouble::Address, "litellm", false, None),
                "The LiteLLM server answers at http://localhost:4000, but not as a model does. Is /v1 missing at the \
                 end?",
            ),
        ] {
            assert_eq!(said, words);
        }
        let away = said(Trouble::Away, "ollama", false, None);
        assert!(away.ends_with("Is it running? To start it: ollama serve"), "{away}");
        let hosted = said(Trouble::Model, "mistral", true, None);
        assert!(
            hosted.starts_with("Mistral has no model “m”, or not for you."),
            "{hosted}"
        );
        let blind = said(Trouble::Pictures, "groq", true, None);
        assert!(blind.starts_with("“m” takes no pictures,"), "{blind}");
        let elsewhere = said(Trouble::Address, "vllm", false, None);
        assert!(elsewhere.ends_with("Is that address right?"), "{elsewhere}");
    }

    #[test]
    fn a_wait_is_said_as_people_say_it() {
        for (seconds, words) in [
            (0.2, "1 second"),
            (59.0, "59 seconds"),
            (120.0, "2 minutes"),
            (121.0, "3 minutes"),
            (3600.0, "60 minutes"),
            (18000.0, "5 hours"),
        ] {
            assert_eq!(in_words(seconds), words);
        }
    }
}

//! How little a model is asked to think before it writes: as its provider takes
//! it, or as the user set it for a server of theirs.

use dardo_kernel::Config;
use dardo_kernel::config::is_loopback_url;
use dardo_providers::{Provider, find};
use serde_json::{Map, Value, json};
use url::Url;

const OLLAMA: &str = "ollama";
const OLLAMA_PORT: u16 = 11434;

/// One way to ask for little thinking.
#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    /// Goes on top of the request.
    pub fields: Map<String, Value>,
    /// It thinks all the same.
    pub thinks: bool,
}

impl Way {
    fn new(fields: Value, thinks: bool) -> Way {
        let fields = fields.as_object().cloned().unwrap_or_default();
        Way { fields, thinks }
    }
}

/// What a row of the table has for the top of a request.
pub fn fields(object: &str) -> Map<String, Value> {
    serde_json::from_str(object).expect("a test reads all of them")
}

/// The ways to ask a model of `provider`, which is at `address`: the one that
/// thinks least first. None: nothing is said of it.
pub fn ways(provider: &Provider, address: &str, model: &str, config: &Config) -> Vec<Way> {
    if !provider.is_their_own() {
        return said(provider);
    }
    let ollama = find(OLLAMA).filter(|_| provider.id == OLLAMA || is_at_ollamas(address));
    // It would think for seconds before the first command.
    if let Some(ollama) = ollama.filter(|_| !config.ollama_thinks(model)) {
        return said(ollama);
    }
    let effort = config.reasoning_effort.trim();
    // The only way: what they set is not taken back when the server refuses it.
    if !effort.is_empty() {
        return vec![Way::new(json!({"reasoning_effort": effort}), effort != "none")];
    }
    match ollama {
        // They keep it on.
        Some(_) => vec![Way::new(json!({}), true)],
        None => said(provider),
    }
}

/// As its row has them.
fn said(provider: &Provider) -> Vec<Way> {
    let ways = provider.thinking.iter().map(|way| Way {
        fields: fields(way.fields),
        thinks: way.thinks,
    });
    ways.collect()
}

/// Any server at Ollama's port on this computer is Ollama, whatever they call it.
fn is_at_ollamas(address: &str) -> bool {
    let port = Url::parse(address).ok().and_then(|url| url.port());
    is_loopback_url(address) && port == Some(OLLAMA_PORT)
}

#[cfg(test)]
mod tests {
    use dardo_kernel::config::{Ollama, Think};
    use dardo_providers::all;

    use super::*;

    const HERE: &str = "http://127.0.0.1:8000/v1";

    #[test]
    fn what_the_table_says_of_everybody_can_be_read() {
        let mut read = 0;
        for provider in all() {
            for (way, row) in said(provider).iter().zip(provider.thinking) {
                let fields: Value = serde_json::from_str(row.fields).expect(provider.id);
                assert_eq!(Value::Object(way.fields.clone()), fields, "{}", provider.id);
                read += 1;
            }
        }
        assert!(read > 50, "{read}");
    }

    #[test]
    fn the_settings_decide_for_a_server_of_the_users() {
        let with = |effort: &str, think| Config {
            reasoning_effort: effort.into(),
            ollama: Ollama { think },
            ..Config::default()
        };
        let (off, on) = (Think::All(false), Think::All(true));
        let some = Think::Models(vec!["m".into()]);
        let (none, low) = (json!({"reasoning_effort": "none"}), json!({"reasoning_effort": "low"}));
        let ollamas = json!({"reasoning_effort": "none", "think": false});
        for (id, config, expected) in [
            ("ollama", with("", off.clone()), vec![(ollamas.clone(), false)]),
            ("ollama", with("high", off.clone()), vec![(ollamas, false)]),
            ("ollama", with("", on), vec![(json!({}), true)]),
            ("ollama", with(" low ", some), vec![(low.clone(), true)]),
            (
                "vllm",
                with("", off.clone()),
                vec![(none.clone(), false), (json!({}), true)],
            ),
            ("vllm", with("none", off.clone()), vec![(none, false)]),
            ("lmstudio", with("", off.clone()), vec![]),
            ("lmstudio", with("low", off.clone()), vec![(low.clone(), true)]),
            // Whoever is no server of theirs goes by its row.
            ("mistral", with("high", off), vec![(low, true), (json!({}), true)]),
        ] {
            let ways = ways(find(id).unwrap(), HERE, "m", &config).into_iter();
            let found: Vec<_> = ways.map(|way| (Value::Object(way.fields), way.thinks)).collect();
            assert_eq!(found, expected, "{id} {:?}", config.reasoning_effort);
        }
    }

    #[test]
    fn ollama_is_known_by_its_name_or_its_port_on_this_computer() {
        let is_ollama = |id: &str, address: &str| {
            let ways = ways(find(id).unwrap(), address, "m", &Config::default());
            ways.iter().any(|way| way.fields.contains_key("think"))
        };
        for (id, address, expected) in [
            ("ollama", "http://192.168.1.4:11434/v1", true),
            ("openai-compatible", "http://127.0.0.1:11434/v1", true),
            ("openai-compatible", "http://localhost:11434/v1", true),
            ("openai-compatible", HERE, false),
            ("lmstudio", "http://localhost:1234/v1", false),
            ("openai-compatible", "https://example.com:11434/v1", false),
            // Nobody else is at that port of this computer but for a test.
            ("groq", "http://127.0.0.1:11434/v1", false),
        ] {
            assert_eq!(is_ollama(id, address), expected, "{id} {address}");
        }
    }
}

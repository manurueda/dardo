//! How little a model is asked to think before it writes: as its provider takes
//! it, or as the user set it for a server of theirs.

use std::iter::once;

use dardo_kernel::Config;
use dardo_providers::{Provider, Speaks};
use serde_json::{Map, Value, json};

use crate::efforts::{NONE, room};
use crate::manners::ROOM;

/// One way to ask for little thinking.
#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    /// Goes on top of the request.
    pub fields: Map<String, Value>,
    /// It thinks all the same.
    pub thinks: bool,
    /// So much more than its answer needs, in tokens.
    pub room: u32,
}

/// What a row of the table has for the top of a request.
pub fn fields(object: &str) -> Map<String, Value> {
    serde_json::from_str(object).expect("a test reads all of them")
}

/// The ways to ask a model of `provider`: the one that thinks least first, unless the user has chosen how much it is
/// to think. None: nothing is said of it.
pub fn ways(provider: &Provider, config: &Config) -> Vec<Way> {
    let Some(effort) = config.effort_of(provider) else {
        return said(provider);
    };
    let is_theirs = provider.is_their_own();
    let thinks = effort != NONE;
    let chosen = Way {
        fields: asked(provider, effort),
        thinks,
        // On a computer of theirs a conversation may have no more room than this.
        room: if is_theirs && thinks { ROOM } else { room(effort) },
    };
    match is_theirs {
        // The only way: what they set is not taken back when the server refuses it.
        true => vec![chosen],
        false => once(chosen).chain(said(provider)).collect(),
    }
}

/// An effort as this one wants to hear it: a service in the words that its row has for little.
fn asked(provider: &Provider, effort: &str) -> Map<String, Value> {
    let of_its_row = if provider.is_their_own() {
        vec![]
    } else {
        said(provider)
    };
    if let Some(not_at_all) = of_its_row.iter().find(|way| effort == NONE && !way.thinks) {
        return not_at_all.fields.clone();
    }
    for mut way in of_its_row {
        if let Some(said) = effort_in(&mut way.fields) {
            *said = effort.into();
            return way.fields;
        }
    }
    let asked = match provider.speaks {
        Speaks::Messages => json!({"output_config": {"effort": effort}}),
        Speaks::Responses => json!({"reasoning": {"effort": effort}}),
        _ => json!({"reasoning_effort": effort}),
    };
    match asked {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}

/// Where these say it, if they do.
fn effort_in(fields: &mut Map<String, Value>) -> Option<&mut Value> {
    let places = ["reasoning_effort", "reasoning", "output_config"];
    let place = places.into_iter().find(|name| fields.contains_key(*name))?;
    match fields.get_mut(place)? {
        Value::Object(inside) => inside.get_mut("effort"),
        whole => Some(whole),
    }
}

/// As its row has them.
fn said(provider: &Provider) -> Vec<Way> {
    let ways = provider.thinking.iter().map(|way| Way {
        fields: fields(way.fields),
        thinks: way.thinks,
        room: if way.thinks { ROOM } else { 0 },
    });
    ways.collect()
}

#[cfg(test)]
mod tests {
    use dardo_providers::{all, find};

    use super::*;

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
        let (none, low) = (json!({"reasoning_effort": "none"}), json!({"reasoning_effort": "low"}));
        for (id, effort, expected) in [
            ("vllm", "", vec![(none.clone(), false), (json!({}), true)]),
            ("vllm", "none", vec![(none.clone(), false)]),
            // It may think, whatever one says to it.
            ("lmstudio", "", vec![(none.clone(), true), (json!({}), true)]),
            ("openai-compatible", "", vec![(none, true), (json!({}), true)]),
            ("mlx-vlm", "", vec![]),
            ("lmstudio", " low ", vec![(low.clone(), true)]),
            // Whoever is no server of theirs goes by its row.
            ("mistral", "high", vec![(low, true), (json!({}), true)]),
        ] {
            let config = Config {
                reasoning_effort: effort.into(),
                ..Config::default()
            };
            let ways = ways(find(id).unwrap(), &config).into_iter();
            let found: Vec<_> = ways.map(|way| (Value::Object(way.fields), way.thinks)).collect();
            assert_eq!(found, expected, "{id} {effort}");
        }
    }

    /// They set it for each question to that server, and choose in the window for whoever thinks.
    #[test]
    fn a_small_job_goes_by_the_settings_of_a_server_of_the_users() {
        let mut config = Config {
            reasoning_effort: "low".into(),
            is_quick: true,
            ..Config::default()
        };
        let vllm = find("vllm").unwrap();
        for chosen in ["", "high"] {
            config.efforts.insert("vllm".into(), chosen.into());
            let first = Value::Object(ways(vllm, &config)[0].fields.clone());
            assert_eq!(first, json!({"reasoning_effort": "low"}), "{chosen}");
        }
    }

    /// The rest of its row stays behind that, for whoever refuses it.
    #[test]
    fn what_they_chose_is_asked_in_the_words_of_each() {
        for (id, effort, expected) in [
            ("openai", "high", json!({"reasoning": {"effort": "high"}})),
            ("xai", "xhigh", json!({"reasoning": {"effort": "xhigh"}})),
            ("anthropic", "max", json!({"output_config": {"effort": "max"}})),
            ("anthropic", NONE, json!({"thinking": {"type": "disabled"}})),
            (
                "openrouter",
                "medium",
                json!({"reasoning": {"effort": "medium", "exclude": true}}),
            ),
            ("openrouter", NONE, json!({"reasoning": {"enabled": false}})),
        ] {
            let provider = find(id).unwrap();
            let mut config = Config::default();
            config.efforts.insert(id.into(), effort.into());
            let ways = ways(provider, &config);
            let first = ways.first().unwrap();
            assert_eq!(Value::Object(first.fields.clone()), expected, "{id}");
            assert_eq!((first.thinks, first.room), (effort != NONE, room(effort)), "{id}");
            assert_eq!(ways[1..], said(provider), "{id}");
        }
    }
}

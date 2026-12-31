//! Everybody, a row for each. What a row says comes from the pages of whom it
//! is about, as they were on 25 December 2026.

mod hosts;
mod makers;
mod own;
mod plans;

pub use self::plans::CHATGPT;
use crate::provider::{Ask, At, Chat, Keeps, Key, Picture, Provider, Speaks, Thinking};

/// Everybody: first the plans that people have, then those with a key, then the
/// servers that they run.
pub fn all() -> impl Iterator<Item = &'static Provider> {
    [plans::PLANS, makers::MAKERS, hosts::HOSTS, own::OWN]
        .into_iter()
        .flatten()
}

/// The one that is written so before a model.
pub fn find(id: &str) -> Option<&'static Provider> {
    all().find(|provider| provider.id == id || provider.also.contains(&id))
}

/// What most rows say.
const ROW: Provider = Provider {
    id: "",
    also: &[],
    name: "",
    company: "",
    passes_on: false,
    at: At::Web(""),
    key: None,
    speaks: Speaks::Chat(CHAT),
    thinking: &[],
    keeps: Keeps::Unasked,
    start: None,
    switch_on: None,
    by_plan: false,
    list: None,
    signs: &[],
};

/// Chat Completions as most take them.
const CHAT: Chat = Chat {
    temperature: true,
    usage: true,
    longest: "max_tokens",
    picture: Picture::Object,
    on_grid: false,
    header: None,
};

/// Not at all, or else as it thinks by itself.
const NONE: &[Thinking] = &[off(r#"{"reasoning_effort": "none"}"#), BY_ITSELF];
/// It cannot be off.
const LOW: &[Thinking] = &[low(r#"{"reasoning_effort": "low"}"#), BY_ITSELF];
const NOT_ENABLED: &[Thinking] = &[off(r#"{"enable_thinking": false}"#), BY_ITSELF];
/// `NONE`, of whoever may not heed it: then it thinks, and needs the room for that.
const NONE_IF_HEEDED: &[Thinking] = &[low(r#"{"reasoning_effort": "none"}"#), BY_ITSELF];
/// The same as `NOT_ENABLED`, said to the template of the model.
const TEMPLATE: &[Thinking] = &[
    off(r#"{"chat_template_kwargs": {"enable_thinking": false}}"#),
    BY_ITSELF,
];
/// Whether its models think is not said.
const PERHAPS: &[Thinking] = &[BY_ITSELF];

const BY_ITSELF: Thinking = low("{}");

/// platform.claude.com/docs/en/build-with-claude/prompt-caching
const CLAUDE_KEEPS: Keeps = asked(r#"{"cache_control": {"type": "ephemeral"}}"#, "claude");
/// Requests with the same word go to the same server, and only that one still knows
/// what came before. One word will do: every user has a key of their own.
const KEEPS_BY_NAME: Keeps = asked(r#"{"prompt_cache_key": "dardo"}"#, "");

/// For a key whose own pages call it by nobody's name, such as `LLM_GATEWAY_API_KEY`. Many a
/// company calls the key of its own gateway so, and that one is not to go to a stranger.
const SAYS_NOBODY: &[&str] = &[];

const fn off(fields: &'static str) -> Thinking {
    Thinking { fields, thinks: false }
}

const fn low(fields: &'static str) -> Thinking {
    Thinking { fields, thinks: true }
}

/// For the models with `of` in their name.
const fn asked(fields: &'static str, of: &'static str) -> Keeps {
    Keeps::Asked(Ask { fields, of })
}

const fn key(
    id: &'static str,
    of: &'static str,
    variables: &'static [&'static str],
    page: &'static str,
) -> Option<Key> {
    Some(Key {
        id,
        of,
        variables,
        header: None,
        page: Some(page),
    })
}

/// A key that goes in a header of its own.
const fn key_in(
    header: &'static str,
    id: &'static str,
    of: &'static str,
    variables: &'static [&'static str],
    page: &'static str,
) -> Option<Key> {
    Some(Key {
        id,
        of,
        variables,
        header: Some(header),
        page: Some(page),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap, HashSet};

    use super::*;
    use crate::{BARRED, Program, Start};

    #[test]
    fn nobody_is_there_twice() {
        let barred = BARRED.iter().flat_map(|plan| plan.ids);
        let names = all().flat_map(|provider| [provider.id].iter().chain(provider.also).copied().collect::<Vec<_>>());
        let mut seen = HashSet::new();
        for name in names.chain(barred.copied()) {
            assert!(seen.insert(name), "{name} is there twice");
        }
    }

    /// It becomes a part of the name of a variable, such as `DARDO_LLAMA_CPP_BASE_URL`.
    #[test]
    fn an_id_is_letters_digits_and_hyphens() {
        for Provider { id, .. } in all() {
            let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            assert!(!id.is_empty() && id.chars().all(is_plain), "{id:?}");
        }
    }

    #[test]
    fn everybody_is_found_by_each_of_their_names() {
        for provider in all() {
            for name in [provider.id].iter().chain(provider.also) {
                assert_eq!(find(name), Some(provider));
            }
        }
        assert_eq!(find("claude").map(|provider| provider.id), Some("anthropic"));
        // The key of Mistral is what the plan of Vibe pays for.
        assert_eq!(find("vibe").map(|provider| provider.id), Some("mistral"));
        assert_eq!(find("nobody"), None);
    }

    /// The pictures and the words of the user are told by these names.
    #[test]
    fn whoever_gets_something_has_a_name() {
        for provider in all() {
            assert!(!provider.name.is_empty(), "{}", provider.id);
            assert_eq!(provider.company.is_empty(), provider.is_their_own(), "{}", provider.id);
        }
    }

    #[test]
    fn a_company_is_known_at_its_host_whatever_part_of_that_is_the_users() {
        for (id, host, is_its) in [
            ("openai", "api.openai.com", true),
            ("openai", "api.openai.com.far.example", false),
            ("azure", "mine.openai.azure.com", true),
            ("azure", "openai.azure.com", false),
            ("azure", "far.example.openai.azure.com", false),
            ("azure", "mine.openai.azure.com.far.example", false),
            ("bedrock", "bedrock-runtime.eu-west-1.amazonaws.com", true),
            ("bedrock", "far.eu-west-1.amazonaws.com", false),
            ("cloudflare", "api.cloudflare.com", true),
            ("vllm", "localhost", false),
        ] {
            assert_eq!(find(id).unwrap().is_at(host), is_its, "{id} at {host}");
        }
    }

    #[test]
    fn every_address_is_safe_and_can_be_put_before_a_path() {
        for provider in all() {
            let address = match provider.at {
                At::Web(address) => address,
                At::Theirs(address) => {
                    let part = address.split(['<', '>']).nth(1).expect(provider.id);
                    assert!(!part.is_empty() && address.matches('<').count() == 1, "{}", provider.id);
                    address
                }
                At::With(other) => {
                    let other = find(other).expect(provider.id);
                    assert!(
                        other.address().is_some() && other.key == provider.key,
                        "{}",
                        provider.id
                    );
                    continue;
                }
                At::Own { address, .. } => {
                    assert!(
                        address.starts_with("http://localhost:") || address.starts_with("http://127.0.0.1:"),
                        "{address}"
                    );
                    continue;
                }
                At::Program(Program { name, page, sign_in }) => {
                    assert_eq!(provider.key, None, "{}", provider.id);
                    let has_a_command = sign_in.is_some_and(|command| !command.is_empty());
                    assert!(!name.is_empty() && has_a_command && page.starts_with("https://"));
                    continue;
                }
            };
            assert!(address.starts_with("https://") && !address.ends_with('/'), "{address}");
            assert!(provider.needs_key(), "{}", provider.id);
        }
    }

    /// A key that one name of the settings stands for is the same key everywhere.
    #[test]
    fn a_key_says_where_it_is_read_and_made() {
        let mut keys: HashMap<&str, Key> = HashMap::new();
        for provider in all() {
            let Some(key) = provider.key else { continue };
            assert_eq!(*keys.entry(key.id).or_insert(key), key, "{}", provider.id);
            let is_variable = |name: &&str| {
                name.chars()
                    .all(|c| c.is_ascii_uppercase() || "0123456789_".contains(c))
            };
            assert!(key.variables.iter().all(is_variable), "{}", key.id);
            match key.page {
                Some(page) => assert!(page.starts_with("https://"), "{}", key.id),
                None => assert!(provider.is_their_own(), "{}", key.id),
            }
        }
    }

    /// Otherwise it may be the key of somebody else, who has it there for a program of theirs.
    /// Dardo would say that it has one, and send it to a stranger.
    #[test]
    fn a_variable_says_whose_key_it_has() {
        // Nobody is known by these.
        let of_many = [
            "ai",
            "api",
            "cloud",
            "gateway",
            "inference",
            "inferencenet",
            "llm",
            "llmgateway",
            "ml",
            "net",
        ];
        let known = [
            ("AI_GATEWAY_API_KEY", "The tools of Vercel read it by this name."),
            ("ARK_API_KEY", "Ark is what ByteDance calls its service, here ModelArk."),
            (
                "DASHSCOPE_API_KEY",
                "DashScope is what Alibaba calls the service of Qwen.",
            ),
            ("HAI_API_KEY", "It is the H of H Company and its AI."),
            ("SCW_SECRET_KEY", "The tools of Scaleway write their name so."),
        ];
        let words = |name: &str| {
            let words = name.to_lowercase();
            let words = words.split(|c: char| !c.is_ascii_alphanumeric());
            let words = words.filter(|word| word.len() > 1 && !of_many.contains(word));
            words.map(str::to_owned).collect::<Vec<_>>()
        };
        let says_nobody = |key: &Key| {
            let rows = all().filter(|provider| provider.key.is_some_and(|other| other.id == key.id));
            let names = rows.flat_map(|row| [&[row.id, row.name, row.company], row.also].concat());
            let words: HashSet<String> = names.flat_map(words).collect();
            let is_silent = |variable: &&&str| {
                let plain = variable.to_lowercase().replace('_', "");
                !words.iter().any(|word| plain.contains(&**word))
            };
            key.variables.iter().filter(is_silent).copied().collect::<Vec<_>>()
        };
        let silent: BTreeSet<&str> = all()
            .filter_map(|provider| provider.key)
            .flat_map(|key| says_nobody(&key))
            .collect();
        assert_eq!(silent, BTreeSet::from(known.map(|(variable, _why)| variable)));
    }

    #[test]
    fn whoever_has_a_key_or_a_plan_has_a_model_to_start_with() {
        // Only the user knows what they called theirs, or which one they were given.
        let unknown: Vec<&str> = all()
            .filter(|provider| !provider.is_their_own() && provider.start.is_none())
            .map(|provider| provider.id)
            .collect();
        assert_eq!(unknown, ["azure"]);
    }

    /// What Dardo tells people to type, to have it running.
    fn starts(id: &str) -> &'static str {
        match find(id).unwrap().at {
            At::Own {
                start: Start::Command(command),
                ..
            } => command,
            _ => panic!("{id}"),
        }
    }

    /// With no word about it they give a model all that it was made for. For one of 262,144
    /// tokens that took the 16 GB of a machine of GitHub's, and it ended there.
    #[test]
    fn whoever_would_take_all_the_memory_is_started_with_the_room_that_dardo_needs() {
        for id in ["llama-cpp", "llamafile"] {
            assert!(starts(id).ends_with(" -c 20480"), "{}", starts(id));
        }
    }

    /// Few computers with Linux have Docker Desktop, and `docker desktop` is no command without it.
    #[test]
    fn docker_is_started_as_it_can_be_on_this_computer() {
        let has_desktop = cfg!(not(target_os = "linux"));
        assert_eq!(starts("docker").starts_with("docker desktop "), has_desktop);
    }

    /// By themselves these answer everybody on the network, and ask nobody for a key.
    #[test]
    fn whoever_would_answer_the_whole_network_is_started_for_this_computer() {
        for id in ["vllm", "litellm", "localai", "mlx-vlm", "mlx-serve"] {
            assert!(starts(id).contains(" 127.0.0.1"), "{}", starts(id));
        }
    }

    fn is_one_object(fields: &str) -> bool {
        let nested = fields.chars().fold((0, true), |(open, whole), c| match c {
            '{' => (open + 1, whole),
            '}' => (open - 1, whole && open > 0),
            _ => (open, whole),
        });
        nested == (0, true) && fields.starts_with('{') && fields.ends_with('}')
    }

    #[test]
    fn each_way_to_think_less_is_one_json_object_and_no_two_are_alike() {
        for provider in all() {
            let ways = provider.thinking;
            for (i, way) in ways.iter().enumerate() {
                let fields = way.fields;
                assert!(is_one_object(fields), "{fields}");
                assert!(
                    ways[..i].iter().all(|other| other.fields != fields),
                    "{}: {fields}",
                    provider.id
                );
            }
        }
    }

    #[test]
    fn what_asks_for_a_cache_is_one_json_object() {
        for provider in all() {
            if let Keeps::Asked(ask) = provider.keeps {
                assert!(is_one_object(ask.fields) && ask.fields != "{}", "{}", provider.id);
                assert_eq!(ask.of, ask.of.to_lowercase());
            }
        }
    }

    #[test]
    fn a_plan_that_may_not_be_used_has_something_instead() {
        for plan in BARRED {
            let instead = find(plan.instead).expect(plan.instead);
            assert!(instead.needs_key(), "{:?}", plan.plans);
        }
    }
}

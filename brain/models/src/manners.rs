//! How a service takes a request. No two take quite the same, and of a server of
//! the user's nobody knows. What it refuses is asked another way or left out, and
//! from then on.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::LazyLock;

use async_stream::try_stream;
use dardo_kernel::model::Cause;
use dardo_kernel::{ModelError, Turn};
use dardo_providers::{Keeps, Provider, Speaks};
use futures_util::Stream;
use regex::Regex;
use serde_json::{Map, Value};

use crate::endpoint::without_server;
use crate::meant::Meant;
use crate::prompt::images;
use crate::thinking::{Way, fields};

/// What a model may spend on thinking on top of the turn's own tokens. It
/// counts against the longest reply: without it a short turn can spend everything
/// thinking and return no command. Billed only when used.
pub const ROOM: u32 = 2048;

/// The two names that services have for the longest reply.
const LONGEST: &str = "max_tokens";
const LONGEST_NOW: &str = "max_completion_tokens";

thread_local! {
    /// Of servers that nobody knows, by address and model: the way in which each answered since this program started. A task
    /// makes its model anew, and would ask in vain once more, picture and all.
    static ANSWERED: RefCell<HashMap<(String, String), usize>> = RefCell::default();
}

pub struct Manners {
    /// To ask for little thinking. None: nothing is said of it.
    ways: Vec<Way>,
    /// Any server at all: nobody knows whether it takes the first of these, nor in which words it refuses.
    is_unknown: bool,
    /// Asks it to keep what it read. Nothing: nobody has to.
    keeps: Map<String, Value>,
    takes: Cell<Takes>,
    /// The address and the model of one that nobody knows.
    place: Option<(String, String)>,
}

/// What it takes, as far as anybody knows.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Takes {
    /// The first of the ways that it did not refuse.
    way: usize,
    temperature: bool,
    usage: bool,
    longest: &'static str,
    keeps: bool,
    /// So many in one request, at most.
    pictures: usize,
}

/// One request, in the manner of a service.
pub struct Manner {
    /// Goes on top of it: to think little, and to keep what it reads.
    pub fields: Map<String, Value>,
    /// It may be told one.
    pub temperature: bool,
    /// It may be asked how much the reply used.
    pub usage: bool,
    /// Its name for `max_tokens`.
    pub longest: &'static str,
    pub max_tokens: u32,
    /// It takes so many, and the older ones stay here.
    pub pictures: usize,
}

impl Manners {
    /// Of a model of `provider`, which can be asked for little thinking in these `ways`.
    pub fn new(provider: &Provider, model: &str, ways: Vec<Way>) -> Manners {
        // Only Chat Completions is not the same everywhere.
        let (temperature, usage, longest) = match provider.speaks {
            Speaks::Chat(chat) => (chat.temperature, chat.usage, chat.longest),
            _ => (false, false, LONGEST_NOW),
        };
        let takes = Takes {
            way: 0,
            temperature,
            usage,
            longest,
            keeps: true,
            pictures: usize::MAX,
        };
        let keeps = match provider.keeps {
            Keeps::Asked(ask) if model.to_lowercase().contains(ask.of) => fields(ask.fields),
            _ => Map::new(),
        };
        Manners {
            ways,
            is_unknown: provider.id == "openai-compatible",
            keeps,
            takes: takes.into(),
            place: None,
        }
    }

    /// Whoever is there is asked as they answered before.
    pub fn at(mut self, place: (String, String)) -> Manners {
        self.place = Some(place).filter(|_| self.is_unknown);
        let known = |place| ANSWERED.with_borrow(|known| known.get(place).copied());
        // What the settings say by now may be the only way.
        if let Some(way) = self.place.as_ref().and_then(known).filter(|way| *way < self.ways.len()) {
            self.takes.get_mut().way = way;
        }
        self
    }

    fn answers(&self, takes: Takes) {
        if let Some(place) = &self.place {
            ANSWERED.with_borrow_mut(|known| known.insert(place.clone(), takes.way));
        }
    }

    /// `request` asks the model for this turn once, in the manner that it is given.
    pub fn ask<'a, S>(
        &'a self,
        turn: Turn<'a>,
        request: impl Fn(Manner) -> S + 'a,
    ) -> impl Stream<Item = Result<String, ModelError>> + 'a
    where
        S: Stream<Item = Result<String, ModelError>> + 'a,
    {
        try_stream! {
            let pictures = images(turn.messages).count();
            let mut has_text = false;
            loop {
                let takes = self.takes.get();
                turn.timing.left_out.set(pictures > takes.pictures);
                let mut instead = None;
                for await piece in request(self.manner(takes, turn.max_tokens)) {
                    match piece {
                        Err(e) => {
                            // Nothing is said twice.
                            instead = self.after(takes, pictures, &e).filter(|_| !has_text);
                            if instead.is_none() {
                                Err(e)?;
                            }
                        }
                        Ok(text) => {
                            if !has_text {
                                self.answers(takes);
                            }
                            has_text = true;
                            yield text;
                        }
                    }
                }
                let Some(instead) = instead else { break };
                self.takes.set(instead);
            }
        }
    }

    fn manner(&self, takes: Takes, max_tokens: u32) -> Manner {
        let way = self.ways.get(takes.way);
        let room = if way.is_some_and(|way| way.thinks) { ROOM } else { 0 };
        let mut fields = way.map(|way| way.fields.clone()).unwrap_or_default();
        if takes.keeps {
            fields.extend(self.keeps.clone());
        }
        Manner {
            fields,
            temperature: takes.temperature,
            usage: takes.usage,
            longest: takes.longest,
            max_tokens: max_tokens + room,
            pictures: takes.pictures,
        }
    }

    /// What is left to try after an error. `None`: it is about something else.
    /// Each step takes something away, so there is an end to it. `pictures`: so many
    /// are in the conversation.
    fn after(&self, takes: Takes, pictures: usize, e: &ModelError) -> Option<Takes> {
        let Cause::Status { code, .. } = e.cause else {
            return None;
        };
        let said = e.to_string().to_lowercase();
        // One that takes none at all cannot be used, and that stands.
        let fewer = 1..pictures.min(takes.pictures);
        if let Some(pictures) = most_pictures(code, without_server(&said)).filter(|most| fewer.contains(most)) {
            return Some(Takes { pictures, ..takes });
        }
        if !matches!(code, 400 | 422) {
            return None;
        }
        let names = |words: &[&str]| words.iter().any(|word| said.contains(word));
        let has = |fields: &Map<String, Value>| fields.keys().any(|field| said.contains(&field.to_lowercase()));
        if takes.temperature && names(&["temperature"]) {
            return Some(Takes {
                temperature: false,
                ..takes
            });
        }
        if takes.usage && names(&["stream_options", "include_usage"]) {
            return Some(Takes { usage: false, ..takes });
        }
        if takes.longest == LONGEST && names(&[LONGEST_NOW]) {
            return Some(Takes {
                longest: LONGEST_NOW,
                ..takes
            });
        }
        if takes.keeps && has(&self.keeps) {
            return Some(Takes { keeps: false, ..takes });
        }
        // OpenAI names the value and not the field: "Unsupported value: 'none'". The last one is
        // all that Lyceum says of an effort that a model does not take.
        const ABOUT_THINKING: [&str; 6] = [
            "thinking",
            "reasoning",
            "effort",
            "unsupported value",
            "inference request rejected",
            // The router of vLLM. Of a picture others say the same, with another word.
            "unknown variant `none`",
        ];
        let is_named = names(&ABOUT_THINKING) || has(&self.ways.get(takes.way)?.fields);
        let is_understood = Meant::of(Some(code), without_server(&said)).is_some();
        let about_thinking = is_named || self.is_unknown && !is_understood;
        let way = takes.way + 1;
        (about_thinking && way < self.ways.len()).then_some(Takes { way, ..takes })
    }
}

impl Manner {
    /// What asks to keep all up to where it stands, for who takes that. The instructions
    /// get one, too: they are the same when a conversation begins anew.
    pub fn mark(&self) -> Option<&Value> {
        self.fields.get("cache_control")
    }
}

/// How many pictures one request may have, as a refusal says it in small letters: "at most 1
/// image(s) may be provided in one prompt". `None`: it is about something else.
fn most_pictures(code: u16, said: &str) -> Option<usize> {
    static MOST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:at most|up to|maximum of|more than|only) (\d+|one) (?:image|allowed)").expect("a constant")
    });
    let number = |most: &str| if most == "one" { Some(1) } else { most.parse().ok() };
    match code {
        // One may say how many came, too: that is more.
        400 | 422 if said.contains("image") => MOST.captures_iter(said).filter_map(|most| number(&most[1])).min(),
        // The pictures are what is heavy in it. A gateway in front of a server says no more
        // than that, and a service that counts tokens means those.
        413 if !said.contains("token") => Some(1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use dardo_kernel::Config;
    use dardo_providers::find;
    use serde_json::json;

    use super::*;
    use crate::thinking::ways;

    /// Everything that may be refused, with three ways to think little.
    fn all() -> (Manners, Takes) {
        let ways = ways(find("bedrock").unwrap(), &Config::default());
        let manners = Manners::new(find("openrouter").unwrap(), "anthropic/Claude-x", ways);
        let takes = manners.takes.get();
        let expected = Takes {
            way: 0,
            temperature: true,
            usage: true,
            longest: LONGEST,
            keeps: true,
            pictures: usize::MAX,
        };
        assert_eq!(takes, expected);
        (manners, takes)
    }

    /// Pictures in a conversation.
    const SENT: usize = 3;

    fn refused(said: &str) -> ModelError {
        ModelError::status(400, None, said)
    }

    /// As these services say it.
    #[test]
    fn what_is_refused_is_asked_another_way_or_left_out() {
        let (manners, takes) = all();
        let next = Takes { way: 1, ..takes };
        for (said, instead) in [
            (
                "Unsupported value: 'temperature' does not support 0.2 with this model.",
                Takes {
                    temperature: false,
                    ..takes
                },
            ),
            (
                r#"{"detail":[{"type":"extra_forbidden","loc":["body","stream_options"]}]}"#,
                Takes { usage: false, ..takes },
            ),
            (
                "Unsupported parameter: 'max_tokens' is not supported with this model. Use 'max_completion_tokens' instead.",
                Takes {
                    longest: LONGEST_NOW,
                    ..takes
                },
            ),
            (
                "cache_control: Extra inputs are not permitted",
                Takes { keeps: false, ..takes },
            ),
            (
                "Unsupported value: 'none' is not supported with the 'gpt-x' model.",
                next,
            ),
            ("Reasoning is mandatory for this endpoint and cannot be disabled.", next),
            (
                "The value of the enable_thinking parameter is restricted to True.",
                next,
            ),
            ("Extra inputs are not permitted, field: 'reasoning_effort'", next),
            // Lyceum names nothing, and OVHcloud the field with what it is of.
            ("inference request rejected", next),
            (
                "feature 'reasoning_effort for this model' is not currently supported",
                next,
            ),
            ("unknown variant `none`, expected one of `low`, `medium`, `high`", next),
        ] {
            assert_eq!(manners.after(takes, SENT, &refused(said)), Some(instead), "{said}");
        }
        // It is about the picture, and whoever takes none is another one's to tell.
        let blind = "messages[1]: unknown variant `image_url`, expected `text`";
        assert_eq!(manners.after(takes, SENT, &refused(blind)), None);
    }

    /// As vLLM and others say it, and whoever stands in front of a server.
    #[test]
    fn whoever_takes_fewer_pictures_gets_fewer() {
        let (manners, takes) = all();
        let after = |sent, code, said: &str| {
            let e = ModelError::status(code, None, format!("HTTP {code} from tokens.example: {said}"));
            let instead = manners.after(takes, sent, &e)?;
            assert_eq!(
                instead,
                Takes {
                    pictures: instead.pictures,
                    ..takes
                }
            );
            Some(instead.pictures)
        };
        let at_most_one = "At most 1 image(s) may be provided in one prompt.";
        for (code, said, pictures) in [
            (400, at_most_one, Some(1)),
            (422, "This model supports up to 2 images", Some(2)),
            (400, "A maximum of 2 images may go with a message", Some(2)),
            (400, "This model does not support more than 1 image", Some(1)),
            (400, "Only one image is supported", Some(1)),
            // Meta.
            (
                400,
                "request contains 3 images, exceeding the maximum of 2 allowed per request",
                Some(2),
            ),
            (
                400,
                "You sent more than 2 images. The limit is at most 1 image",
                Some(1),
            ),
            (413, "<h1>413 Request Entity Too Large</h1>", Some(1)),
            // So many went out, so it is about something else.
            (400, "This model supports up to 3 images", None),
            // It takes none.
            (400, "At most 0 image(s) may be provided in one prompt.", None),
            (
                413,
                "Request too large for model `m` on tokens per minute (TPM): Limit 8000, Requested 9211",
                None,
            ),
            (500, at_most_one, None),
        ] {
            assert_eq!(after(SENT, code, said), pictures, "{code} {said}");
        }
        for (code, said) in [(400, at_most_one), (413, "Payload Too Large")] {
            assert_eq!(after(1, code, said), None, "it got one: {code} {said}");
        }
    }

    #[test]
    fn any_other_error_stands() {
        let (manners, takes) = all();
        for e in [
            refused("max_tokens is too large"),
            refused("this model takes no images"),
            ModelError::status(500, None, "reasoning is mandatory"),
            ModelError::status(429, None, "too much reasoning"),
            ModelError::other("temperature"),
        ] {
            assert_eq!(manners.after(takes, SENT, &e), None, "{e}");
        }
    }

    #[test]
    fn there_is_an_end_to_it() {
        let (manners, mut takes) = all();
        let everything = refused(
            "temperature, stream_options, max_completion_tokens, cache_control, reasoning_effort, at most 1 image",
        );
        let mut steps = 0;
        while let Some(instead) = manners.after(takes, SENT, &everything) {
            takes = instead;
            steps += 1;
        }
        assert_eq!(steps, 7);
        let left = Takes {
            way: 2,
            temperature: false,
            usage: false,
            longest: LONGEST_NOW,
            keeps: false,
            pictures: 1,
        };
        assert_eq!(takes, left);
        let without = Manners::new(find("openrouter").unwrap(), "m", vec![]);
        assert_eq!(
            without.after(takes, SENT, &everything),
            None,
            "nothing is said of thinking"
        );
    }

    #[test]
    fn only_who_does_not_keep_it_by_themselves_is_asked_to() {
        let asked = |id: &str, model: &str| {
            let manners = Manners::new(find(id).unwrap(), model, vec![]);
            Value::Object(manners.manner(manners.takes.get(), 1).fields)
        };
        let claude = json!({"cache_control": {"type": "ephemeral"}});
        for (id, model, fields) in [
            ("anthropic", "claude-haiku-5-5", claude.clone()),
            ("openrouter", "anthropic/claude-haiku-5.5", claude),
            ("openrouter", "google/gemini-3.8-flash", json!({})),
            ("mistral", "mistral-large-4-0", json!({"prompt_cache_key": "dardo"})),
            ("openai", "gpt-6-luna", json!({})),
            ("groq", "qwen/qwen3.8-27b", json!({})),
        ] {
            assert_eq!(asked(id, model), fields, "{id}:{model}");
        }
        for provider in dardo_providers::all() {
            let is_asked = asked(provider.id, "claude") != json!({});
            assert_eq!(is_asked, matches!(provider.keeps, Keeps::Asked(_)), "{}", provider.id);
        }
    }
}

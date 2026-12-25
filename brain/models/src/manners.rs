//! How a service takes a request. No two take quite the same, and of a server of
//! the user's nobody knows. What it refuses is asked another way or left out, and
//! from then on.

use std::cell::Cell;

use async_stream::try_stream;
use dardo_kernel::ModelError;
use dardo_kernel::model::Cause;
use dardo_providers::Chat;
use futures_util::Stream;
use serde_json::{Map, Value};

use crate::thinking::Way;

/// What a model may spend on thinking on top of the turn's own tokens. It
/// counts against the longest reply: without it a short turn can spend everything
/// thinking and return no command. Billed only when used.
const ROOM: u32 = 2048;

/// The two names that services have for the longest reply.
const LONGEST: &str = "max_tokens";
const LONGEST_NOW: &str = "max_completion_tokens";

pub struct Manners {
    /// To ask for little thinking. None: nothing is said of it.
    ways: Vec<Way>,
    takes: Cell<Takes>,
}

/// What it takes, as far as anybody knows.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Takes {
    /// The first of the ways that it did not refuse.
    way: usize,
    temperature: bool,
    usage: bool,
    longest: &'static str,
}

/// One request, in the manner of a service.
pub struct Manner<'a> {
    pub thinking: Option<&'a Map<String, Value>>,
    /// It may be told one.
    pub temperature: bool,
    /// It may be asked how much the reply used.
    pub usage: bool,
    /// Its name for `max_tokens`.
    pub longest: &'static str,
    pub max_tokens: u32,
}

impl Manners {
    /// Of a protocol where only the thinking differs.
    pub fn new(ways: Vec<Way>) -> Manners {
        let takes = Takes {
            way: 0,
            temperature: false,
            usage: false,
            longest: LONGEST_NOW,
        };
        Manners {
            ways,
            takes: takes.into(),
        }
    }

    pub fn chat(chat: &Chat, ways: Vec<Way>) -> Manners {
        let takes = Takes {
            way: 0,
            temperature: chat.temperature,
            usage: chat.usage,
            longest: chat.longest,
        };
        Manners {
            ways,
            takes: takes.into(),
        }
    }

    /// `request` asks the model once, in the manner that it is given.
    pub fn ask<'a, S>(
        &'a self,
        max_tokens: u32,
        request: impl Fn(Manner<'a>) -> S + 'a,
    ) -> impl Stream<Item = Result<String, ModelError>> + 'a
    where
        S: Stream<Item = Result<String, ModelError>> + 'a,
    {
        try_stream! {
            let mut has_text = false;
            loop {
                let takes = self.takes.get();
                let mut instead = None;
                for await piece in request(self.manner(takes, max_tokens)) {
                    match piece {
                        Err(e) => {
                            // Nothing is said twice.
                            instead = takes.after(&e, &self.ways).filter(|_| !has_text);
                            if instead.is_none() {
                                Err(e)?;
                            }
                        }
                        Ok(text) => {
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

    fn manner(&self, takes: Takes, max_tokens: u32) -> Manner<'_> {
        let way = self.ways.get(takes.way);
        let room = if way.is_some_and(|way| way.thinks) { ROOM } else { 0 };
        Manner {
            thinking: way.map(|way| &way.fields),
            temperature: takes.temperature,
            usage: takes.usage,
            longest: takes.longest,
            max_tokens: max_tokens + room,
        }
    }
}

impl Takes {
    /// What is left to try after an error. `None`: it is about something else.
    /// Each step takes something away, so there is an end to it.
    fn after(self, e: &ModelError, ways: &[Way]) -> Option<Takes> {
        if !matches!(e.cause, Cause::Status { code: 400 | 422, .. }) {
            return None;
        }
        let said = e.to_string().to_lowercase();
        let names = |words: &[&str]| words.iter().any(|word| said.contains(word));
        if self.temperature && names(&["temperature"]) {
            return Some(Takes {
                temperature: false,
                ..self
            });
        }
        if self.usage && names(&["stream_options", "include_usage"]) {
            return Some(Takes { usage: false, ..self });
        }
        if self.longest == LONGEST && names(&[LONGEST_NOW]) {
            return Some(Takes {
                longest: LONGEST_NOW,
                ..self
            });
        }
        // OpenAI names the value and not the field: "Unsupported value: 'none'".
        let about_thinking = names(&["thinking", "reasoning", "effort", "unsupported value"])
            || ways.get(self.way)?.fields.keys().any(|field| said.contains(field));
        let next = self.way + 1;
        (about_thinking && next < ways.len()).then_some(Takes { way: next, ..self })
    }
}

#[cfg(test)]
mod tests {
    use dardo_kernel::Config;
    use dardo_providers::find;

    use super::*;
    use crate::thinking::ways;

    /// Everything that may be refused, with three ways to think little.
    fn takes() -> (Takes, Vec<Way>) {
        let takes = Takes {
            way: 0,
            temperature: true,
            usage: true,
            longest: LONGEST,
        };
        (takes, ways(find("bedrock").unwrap(), "", "m", &Config::default()))
    }

    fn refused(said: &str) -> ModelError {
        ModelError::status(400, None, said)
    }

    /// As these services say it.
    #[test]
    fn what_is_refused_is_asked_another_way_or_left_out() {
        let (takes, ways) = takes();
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
                "Unsupported value: 'none' is not supported with the 'gpt-x' model.",
                next,
            ),
            ("Reasoning is mandatory for this endpoint and cannot be disabled.", next),
            (
                "The value of the enable_thinking parameter is restricted to True.",
                next,
            ),
            ("Extra inputs are not permitted, field: 'reasoning_effort'", next),
        ] {
            assert_eq!(takes.after(&refused(said), &ways), Some(instead), "{said}");
        }
    }

    #[test]
    fn any_other_error_stands() {
        let (takes, ways) = takes();
        for e in [
            refused("max_tokens is too large"),
            refused("this model takes no images"),
            ModelError::status(500, None, "reasoning is mandatory"),
            ModelError::status(429, None, "too much reasoning"),
            ModelError::other("temperature"),
        ] {
            assert_eq!(takes.after(&e, &ways), None, "{e}");
        }
    }

    #[test]
    fn there_is_an_end_to_it() {
        let (mut takes, ways) = takes();
        let everything = refused("temperature, stream_options, max_completion_tokens, reasoning_effort");
        let mut steps = 0;
        while let Some(instead) = takes.after(&everything, &ways) {
            takes = instead;
            steps += 1;
        }
        assert_eq!(steps, 5);
        let left = Takes {
            way: 2,
            temperature: false,
            usage: false,
            longest: LONGEST_NOW,
        };
        assert_eq!(takes, left);
        assert_eq!(takes.after(&everything, &[]), None, "nothing is said of thinking");
    }
}

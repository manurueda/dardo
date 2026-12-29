//! What goes out, and whatever takes it there.

use futures_util::future::LocalBoxFuture;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::consent::Number;
use crate::lists::Kind;

/// One thing that goes out, as it goes out. Only an [`Event`](crate::Event) and a
/// [`Sentence`](crate::Sentence) make one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Letter(Value);

impl Letter {
    /// As PostHog takes one of several, and as anything of our own could. It makes no profile of
    /// anybody, and does not look up where the computer is. When it happened is not in it: it goes
    /// out a few minutes later at most.
    pub(crate) fn new(kind: Kind, number: Number, says: impl IntoIterator<Item = (&'static str, Value)>) -> Letter {
        let mut properties: Map<String, Value> = [
            ("$process_person_profile".to_owned(), false.into()),
            ("$geoip_disable".to_owned(), true.into()),
        ]
        .into_iter()
        .collect();
        properties.extend(says.into_iter().map(|(name, value)| (name.to_owned(), value)));
        Letter(json!({"event": kind.word(), "distinct_id": number.to_string(), "properties": properties}))
    }

    pub fn as_json(&self) -> &Value {
        &self.0
    }
}

/// Nobody asks it to try again: what does not arrive is gone.
pub trait Letterbox {
    /// All of them in one go. An error is why they did not arrive, in a sentence.
    fn post(&self, letters: Vec<Letter>) -> LocalBoxFuture<'static, Result<(), String>>;
}

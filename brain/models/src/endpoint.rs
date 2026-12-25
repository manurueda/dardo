//! A model behind an address: one POST per turn, the reply as events.

use std::cell::Cell;

use async_stream::try_stream;
use dardo_http::{Http, HttpError, Problem, Request, bearer, error_text};
use dardo_kernel::config::{Access, MissingKey};
use dardo_kernel::model::Cause;
use dardo_kernel::redact::redact_provider_text;
use dardo_kernel::{ModelError, StreamTiming};
use dardo_providers::{Provider, Trouble};
use dardo_text::text::prefix;
use futures_util::{Stream, TryStreamExt};
use serde::Serialize;
use serde_json::Value;

use crate::advice::{Asked, advice};

/// So much of an error in the middle of a reply is shown.
const MAX_ERROR: usize = 200;

pub struct Endpoint {
    http: Http,
    provider: Provider,
    model: String,
    /// The model as the settings name it, `vendor:model`.
    name: String,
    address: String,
    url: String,
    headers: Vec<(&'static str, String)>,
    has_key: bool,
    /// The service needs it, so it is not asked.
    no_key: Option<MissingKey>,
}

impl Endpoint {
    /// `path`: where the protocol asks a model, after the address of whoever
    /// speaks it.
    pub fn new(http: &Http, provider: &Provider, model: &str, access: Access<'_>, path: &str) -> Endpoint {
        let (key, no_key) = match access.key {
            Ok(key) => (key, None),
            Err(missing) => (None, Some(missing)),
        };
        Endpoint {
            http: http.clone(),
            provider: *provider,
            model: model.into(),
            name: format!("{}:{model}", provider.id),
            url: format!("{}{path}", access.address),
            address: access.address,
            headers: key.map(|key| key_header(provider, key)).into_iter().collect(),
            has_key: key.is_some(),
            no_key,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Who answers, as people know them.
    pub fn whose(&self) -> &'static str {
        self.provider.name
    }

    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Endpoint {
        self.headers.push((name, value.into()));
        self
    }

    pub fn events<'a, P: Serialize>(
        &'a self,
        payload: &'a P,
        timing: &'a StreamTiming,
    ) -> impl Stream<Item = Result<Value, ModelError>> + 'a {
        try_stream! {
            if let Some(missing) = &self.no_key {
                Err(ModelError::other(missing.to_string()))?;
            }
            let request = Request { url: &self.url, headers: &self.headers, payload, timeout: None };
            for await event in self.http.events(request, timing) {
                yield event.map_err(|e| self.failed(e))?;
            }
        }
    }

    /// With what is known of it besides its words.
    fn failed(&self, e: HttpError) -> ModelError {
        let trouble = match e.problem {
            Problem::Unreachable if self.provider.is_their_own() => Some(Trouble::Away),
            // A page of a website, or a list of something.
            Problem::Unusable if self.is_where_they_say() => Some(Trouble::Address),
            _ => None,
        };
        let e = ModelError::from(e);
        match trouble {
            Some(trouble) => e.means(trouble),
            None => e,
        }
    }

    /// The user said the address. Where everybody finds somebody, it is right.
    fn is_where_they_say(&self) -> bool {
        self.provider.is_their_own() || self.provider.address() != Some(&*self.address)
    }

    /// A reply whose error says first what the user can do about it, where that is
    /// known. Whatever is asked another way after an error has to be inside.
    pub fn explained<'a, T>(
        &'a self,
        reply: impl Stream<Item = Result<T, ModelError>> + 'a,
    ) -> impl Stream<Item = Result<T, ModelError>> + 'a {
        reply.map_err(move |e| self.explain(e))
    }

    fn explain(&self, e: ModelError) -> ModelError {
        // Which key is missing says it already, and that a reply made no sense to the
        // server is nobody's setting.
        if self.no_key.is_some() || e.unreadable_reply() {
            return e;
        }
        let text = e.to_string();
        let said = without_server(&text);
        let (trouble, wait) = match (e.trouble, e.cause) {
            (Some(trouble), _) => (Some(trouble), None),
            (None, Cause::Status { code, retry_after }) => (Trouble::of(Some(code), said), retry_after),
            (None, Cause::Other) => (Trouble::of(None, said), None),
            (None, Cause::Network | Cause::TimedOut | Cause::Refused) => (None, None),
        };
        let trouble = match trouble {
            None => return e,
            Some(Trouble::Address) if !self.is_where_they_say() => Trouble::Model,
            Some(trouble) => trouble,
        };
        let asked = Asked {
            provider: &self.provider,
            model: &self.model,
            address: &self.address,
            has_key: self.has_key,
        };
        let step = advice(trouble, &asked, wait);
        ModelError::new(e.cause, format!("{step} ({text})")).means(trouble)
    }
}

/// How a key goes to a provider.
pub fn key_header(provider: &Provider, key: &str) -> (&'static str, String) {
    match provider.key.and_then(|key| key.header) {
        Some(own) => (own, key.to_owned()),
        None => ("authorization", bearer(key)),
    }
}

/// What was said in "HTTP 401 from api.example: no key", without the name of the
/// server, which can be any word.
pub fn without_server(error: &str) -> &str {
    error.split_once(": ").map_or(error, |(_, said)| said)
}

/// What a service says of an error in the middle of a reply. It is scrubbed
/// before it is cut, so a key is never left half visible.
pub fn shown(error: &str) -> String {
    prefix(&redact_provider_text(error), MAX_ERROR).to_owned()
}

/// The same of an error that comes as JSON: its message and its code, or all
/// there is when it has none.
pub fn told(error: &Value) -> String {
    prefix(&error_text(error.to_string().as_bytes()), MAX_ERROR).to_owned()
}

/// Keeps a token count when `usage` has one. Some services tell it in parts.
pub fn count(tokens: &Cell<Option<u64>>, usage: &Value, parts: &[&str]) {
    let parts = parts.iter().filter_map(|part| usage[part].as_u64());
    if let Some(all) = parts.reduce(u64::saturating_add) {
        tokens.set(Some(all));
    }
}

#[cfg(test)]
mod tests {
    use dardo_providers::find;

    use super::*;

    /// Everybody finds a service at its own address, so there it is the model.
    #[test]
    fn only_who_said_an_address_hears_that_it_is_wrong() {
        let groq = |address: Option<&str>| {
            let provider = find("groq").unwrap();
            let access = Access {
                address: address.or(provider.address()).unwrap().into(),
                key: Ok(Some("k")),
            };
            Endpoint::new(&Http::new(), provider, "m", access, "/chat/completions")
        };
        let trouble = |address, e: HttpError| {
            let groq = groq(address);
            groq.explain(groq.failed(e)).trouble
        };
        let status = Problem::Status {
            code: 404,
            retry_after: None,
        };
        let gone = || HttpError::new(status, "HTTP 404 from there: 404 page not found");
        let page = || HttpError::new(Problem::Unusable, "there sent no stream events");
        let proxy = Some("https://proxy.example/groq");
        assert_eq!(trouble(None, gone()), Some(Trouble::Model));
        assert_eq!(trouble(proxy, gone()), Some(Trouble::Address));
        assert_eq!(trouble(None, page()), None, "a network in between");
        assert_eq!(trouble(proxy, page()), Some(Trouble::Address));
        let away = HttpError::new(Problem::Unreachable, "there could not be reached");
        assert_eq!(trouble(proxy, away), None, "it may be their connection");
    }

    #[test]
    fn a_key_where_an_error_is_cut_is_not_left_half_visible() {
        let before = "x ".repeat(95);
        let error = format!("{before}q8Zr2Lx9Wm4Tb7Vn3Kc6Yd1 is no key");
        assert_eq!(shown(&error), format!("{before}[redacted]"));
    }
}

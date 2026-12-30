//! What went wrong with a request, in words that are safe to show.

use std::fmt;

use dardo_kernel::model::{Cause, ModelError};
use dardo_kernel::redact::redact_provider_text;
use dardo_kernel::speech::SpeechError;
use serde_json::Value;

/// A provider's error body is shown up to here.
const MAX_ERROR_CHARS: usize = 400;
/// The kinds of an error that most give to everything that comes with a 400.
const SAYS_NOTHING: [&str; 4] = ["error", "invalid_request_error", "bad_request_error", "badrequesterror"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Problem {
    Status {
        code: u16,
        retry_after: Option<f64>,
    },
    TimedOut,
    /// No server answered at the address.
    Unreachable,
    /// The connection broke.
    Network,
    /// The server answered with something that is not what was asked for.
    Unusable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HttpError {
    pub problem: Problem,
    message: String,
    is_silent: bool,
}

impl HttpError {
    pub fn new(problem: Problem, message: impl Into<String>) -> HttpError {
        HttpError {
            problem,
            message: message.into(),
            is_silent: false,
        }
    }

    pub(crate) fn status(host: &str, code: u16, retry_after: Option<f64>, body: &[u8]) -> HttpError {
        let retry_after = retry_after.or_else(|| asks_to_wait(body));
        let message = format!("HTTP {code} from {host}: {}", error_text(body));
        HttpError {
            is_silent: body.trim_ascii().is_empty(),
            ..HttpError::new(Problem::Status { code, retry_after }, message)
        }
    }

    pub(crate) fn transport(host: &str, e: &reqwest::Error) -> HttpError {
        // Where not even a connection came in time, nobody is there who could be slow.
        let (problem, what) = if e.is_connect() {
            (Problem::Unreachable, "could not be reached")
        } else if e.is_timeout() {
            (Problem::TimedOut, "did not answer in time")
        } else {
            (Problem::Network, "closed the connection")
        };
        HttpError::new(problem, format!("{host} {what}"))
    }

    pub fn code(&self) -> Option<u16> {
        match self.problem {
            Problem::Status { code, .. } => Some(code),
            _ => None,
        }
    }

    /// A server answered with only the number of an error, and no word of why.
    pub fn says_nothing(&self) -> bool {
        self.is_silent
    }
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for HttpError {}

impl From<HttpError> for ModelError {
    fn from(e: HttpError) -> ModelError {
        let cause = match e.problem {
            Problem::Status { code, retry_after } => Cause::Status { code, retry_after },
            Problem::TimedOut => Cause::TimedOut,
            Problem::Unreachable | Problem::Network => Cause::Network,
            Problem::Unusable => Cause::Other,
        };
        ModelError::new(cause, e.message)
    }
}

impl From<HttpError> for SpeechError {
    fn from(e: HttpError) -> SpeechError {
        match e.problem {
            Problem::Status { code, .. } => SpeechError::Status(code),
            Problem::TimedOut => SpeechError::TimedOut,
            Problem::Unreachable => SpeechError::Unreachable,
            Problem::Network => SpeechError::Network,
            Problem::Unusable => SpeechError::Other(e.message),
        }
    }
}

/// A number of seconds. What else can stand there, as a date in `Retry-After`, is ignored.
pub(crate) fn seconds(value: &str) -> Option<f64> {
    value.trim().parse().ok().filter(|s: &f64| s.is_finite() && *s >= 0.0)
}

/// Google says it only there: `{"error": {"details": [{"retryDelay": "36s"}]}}`. It names such a wait beside a quota
/// of the day, too, `{"violations": [{"quotaId": "GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}`, and after it
/// they give no more either.
fn asks_to_wait(body: &[u8]) -> Option<f64> {
    let body: Value = serde_json::from_slice(body).ok()?;
    let details = body.get(0).unwrap_or(&body).get("error")?.get("details")?.as_array()?;
    let quotas = details.iter().filter_map(|detail| detail.get("violations")?.as_array());
    let mut names = quotas.flatten().filter_map(|quota| quota.get("quotaId")?.as_str());
    if names.any(|name| name.contains("PerDay")) {
        return Some(f64::INFINITY);
    }
    let wait = details.iter().find_map(|detail| detail.get("retryDelay")?.as_str())?;
    seconds(wait.strip_suffix('s')?)
}

/// Only the message of an error body, with credentials scrubbed. Account ids
/// and other echoed fields are dropped; the error code is kept.
pub fn error_text(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    let text = serde_json::from_str::<Value>(&text)
        .ok()
        .map_or_else(|| text.into_owned(), |v| message_in(&v));
    // Scrubbed before it is cut, so a key is never left half visible.
    redact_provider_text(&text).chars().take(MAX_ERROR_CHARS).collect()
}

fn message_in(body: &Value) -> String {
    // Cloudflare has a list of them.
    let inner = |v: &Value| v.get("error").or(v["errors"].get(0)).unwrap_or(v).clone();
    let mut error = inner(body);
    if let Some(first) = error.get(0).filter(|v| v.is_object()) {
        error = inner(first);
    }
    // OpenRouter says "Provider returned error", and hands on what that one wrote.
    if let Some(raw) = error["metadata"]["raw"].as_str().filter(|raw| !raw.trim().is_empty()) {
        return error_text(raw.as_bytes());
    }
    let filled = |of: &Value, name: &str| {
        let value = of.get(name)?;
        (!value.is_null() && value.as_str() != Some("")).then(|| value.clone())
    };
    let (text, code) = if error.is_object() {
        let text = ["message", "detail", "type", "status"]
            .iter()
            .find_map(|name| filled(&error, name));
        // A word says more than a number, which HTTP has said before.
        let is_word = |v: &Value| v.as_str().is_some_and(|word| word.parse::<f64>().is_err());
        let says = |kind: &Value| is_word(kind) && !SAYS_NOTHING.contains(&&*plain(kind).to_lowercase());
        let code = match filled(&error, "code") {
            Some(code) if is_word(&code) => Some(code),
            code => filled(&error, "type")
                .filter(says)
                .or(code)
                .or_else(|| filled(&error, "status")),
        };
        (text.unwrap_or_else(|| error.to_string().into()), code)
    } else {
        // Grok has both side by side: `{"code": "slow_down", "error": "…"}`.
        (error, filled(body, "code"))
    };
    let text = plain(&text);
    match &code {
        // After the message: "invalid_api_key: Incorrect..." would read as a
        // labelled key and lose a word.
        Some(code) if (code.is_string() || code.is_i64()) && !text.contains(&plain(code)) => {
            format!("{text} ({})", plain(code))
        }
        _ => text,
    }
}

fn plain(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_message_and_the_code_and_drops_the_rest() {
        for (body, text) in [
            (
                r#"{"error": {"message": "quota", "code": "rate_limited", "account": "acct"}}"#,
                "quota (rate_limited)",
            ),
            (
                r#"[{"error": {"message": "model not found", "status": "NOT_FOUND"}}]"#,
                "model not found (NOT_FOUND)",
            ),
            (
                r#"{"error": {"message": "HTTP 404 again", "code": 404}}"#,
                "HTTP 404 again",
            ),
            (r#"{"error": "plain words"}"#, "plain words"),
            (r#"{"code": "slow_down", "error": "too fast"}"#, "too fast (slow_down)"),
            (r#"{"message": "", "type": "overloaded"}"#, "overloaded"),
            // Perplexity has a number for the code, and Kimi none, and the word is in `type`.
            (
                r#"{"error": {"message": "add credits", "type": "insufficient_quota", "code": 401}}"#,
                "add credits (insufficient_quota)",
            ),
            (
                r#"{"error": {"message": "no more", "type": "exceeded_current_quota_error"}}"#,
                "no more (exceeded_current_quota_error)",
            ),
            (
                r#"{"error": {"message": "slow down", "code": 1302}}"#,
                "slow down (1302)",
            ),
            // Most call everything so that comes with a 400.
            (
                r#"{"error": {"message": "bad", "type": "invalid_request_error", "code": null}}"#,
                "bad",
            ),
            (r#"{"type": "error", "message": "bad"}"#, "bad"),
            // Cloudflare.
            (
                r#"{"result": null, "success": false, "errors": [{"code": 3040, "message": "full"}]}"#,
                "full (3040)",
            ),
            // OpenRouter, of whoever is behind it: JSON in a text, or plain words.
            (
                r#"{"error": {"message": "Provider returned error", "code": 400, "metadata": {"raw": "{\"error\": {\"message\": \"too long\", \"code\": \"no_room\"}}"}}}"#,
                "too long (no_room)",
            ),
            (
                r#"{"error": {"message": "Provider returned error", "code": 429, "metadata": {"raw": "slow down"}}}"#,
                "slow down",
            ),
            (
                r#"{"error": {"message": "User not found.", "code": 401, "metadata": {"raw": " "}}}"#,
                "User not found. (401)",
            ),
            ("<html>busy</html>", "<html>busy</html>"),
        ] {
            assert_eq!(error_text(body.as_bytes()), text, "{body}");
        }
    }

    #[test]
    fn scrubs_an_echoed_key_before_cutting() {
        let key = format!("sk-{}", "a1B2".repeat(8));
        let body = format!(
            r#"{{"error": {{"message": "{}Incorrect API key {key}"}}}}"#,
            "x ".repeat(190)
        );
        let text = error_text(body.as_bytes());
        assert!(!text.contains("a1B2") && text.chars().count() <= 400, "{text}");
    }

    #[test]
    fn google_says_in_the_body_how_long_to_wait() {
        let quota = r#"{"@type": "type.googleapis.com/google.rpc.QuotaFailure", "violations": []}"#;
        let info = r#"{"@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": "36.5s"}"#;
        let error = |details: &str| format!(r#"{{"error": {{"message": "quota", "details": {details}}}}}"#);
        let of = |quota: &str| format!(r#"{{"violations": [{{"quotaId": "{quota}"}}]}}"#);
        let both = error(&format!("[{quota}, {info}]"));
        for (body, header, wait) in [
            (both.clone(), None, Some(36.5)),
            // So for whoever asks it as they ask OpenAI.
            (format!("[{both}]"), None, Some(36.5)),
            (both, Some(2.0), Some(2.0)),
            (error(&format!("[{quota}]")), None, None),
            (error(r#"[{"retryDelay": "soon"}]"#), None, None),
            (error(r#""none""#), None, None),
            (
                error(&format!(
                    "[{}, {info}]",
                    of("GenerateRequestsPerMinutePerProjectPerModel-FreeTier")
                )),
                None,
                Some(36.5),
            ),
            (
                error(&format!(
                    "[{}, {info}]",
                    of("GenerateRequestsPerDayPerProjectPerModel-FreeTier")
                )),
                None,
                Some(f64::INFINITY),
            ),
        ] {
            let e = HttpError::status("google.example", 429, header, body.as_bytes());
            let expected = Problem::Status {
                code: 429,
                retry_after: wait,
            };
            assert_eq!(e.problem, expected, "{body}");
        }
    }

    #[test]
    fn a_server_that_gives_no_reason_is_known() {
        let refused = |body: &[u8]| HttpError::status("127.0.0.1", 403, None, body);
        assert!(refused(b"").says_nothing() && refused(b"\r\n").says_nothing());
        assert!(!refused(br#"{"error": "no key"}"#).says_nothing());
        assert!(!HttpError::new(Problem::Network, "127.0.0.1 closed the connection").says_nothing());
    }

    #[test]
    fn each_port_gets_its_own_words() {
        let e = HttpError::status("api.example", 429, Some(2.0), b"{}");
        assert_eq!(ModelError::from(e.clone()).blip_delay(), Some(2.0));
        assert_eq!(SpeechError::from(e), SpeechError::Status(429));
        let e = HttpError::new(Problem::Unreachable, "api.example could not be reached");
        assert_eq!(SpeechError::from(e), SpeechError::Unreachable);
    }
}

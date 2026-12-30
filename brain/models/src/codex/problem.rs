//! What went wrong inside Codex, in plain words.

use std::io;
use std::sync::LazyLock;
use std::time::Duration;

use dardo_kernel::ModelError;
use dardo_kernel::model::Cause;
use dardo_kernel::redact::redact;
use dardo_providers::{CHATGPT, Is, Offer, SignIn, Trouble, Where};
use dardo_text::text::prefix;
use regex::Regex;
use serde_json::Value;

use crate::json::json_in;
use crate::meant::{MAX_MODEL, Meant, is_against_their_rules};

const MAX_ERROR: usize = 300;

// In the words of Codex 0.180, codex-rs/protocol/src/error.rs, and in small letters.

/// No time brings this back, though Codex says of it what it says of a plan that is used
/// up for now.
const MONEY: [&str; 3] = ["out of credits", "spend cap", "check your plan and billing"];
/// The same of a plan that Codex is no part of. Its words say how one gets it.
const NOT_IN_IT: &str = "to use codex with your chatgpt plan";
/// The model does not answer to that. Another question may be all right.
const RULES: [&str; 3] = ["cyberPolicy", "bioPolicy", "misalignmentPolicyViolation"];

/// The model Dardo asked Codex for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Asked<'a> {
    /// And where the user can take another one.
    Model(&'a str, Where),
    /// None, so Codex uses the one in its own settings.
    Nothing,
    /// This request has nothing to do with a model.
    Unknown,
}

/// The program is not there, or nobody is signed in to it.
pub fn not_ready(message: &str, is: SignIn) -> ModelError {
    let offer = Offer {
        provider: &CHATGPT,
        is: Is::Plan(is),
    };
    failed(message, offer.trouble(Where::default()))
}

/// Whoever is said to be signed out may not be: another Codex renews their login just then.
fn failed(message: &str, trouble: Option<Trouble>) -> ModelError {
    let cause = match trouble {
        Some(Trouble::NoSignIn(_)) => Cause::SignedOut,
        _ => Cause::Other,
    };
    let e = ModelError::new(cause, message);
    match trouble {
        Some(trouble) => e.means(trouble),
        None => e,
    }
}

/// It did not even start, or a command of it did not end in time.
pub fn not_started(why: io::Error) -> ModelError {
    ModelError::other(format!("could not start the Codex CLI ({why})"))
}

/// It ended by itself. `when`: in the middle of what, if of anything. `said`: what it wrote
/// about that, if anything, and without a key. `has_begun`: some of an answer had come.
pub fn stopped(when: &str, said: &str, has_begun: bool) -> ModelError {
    let colon = if said.is_empty() { "" } else { ": " };
    let e = ModelError::other(format!("the Codex CLI stopped{when}{colon}{said}"));
    e.means(match said {
        "" => CHATGPT.ended(has_begun),
        _ => Trouble::Odd {
            of: CHATGPT.name,
            said: said.into(),
        },
    })
}

/// It did not say it within `limit`.
pub fn late(message: &str, limit: Duration) -> ModelError {
    ModelError::other(message).means(Trouble::Slow {
        of: CHATGPT.name,
        minutes: limit.as_secs().div_ceil(60),
    })
}

/// It answered, and nobody can go by that. Only these words say why.
pub fn odd(message: &str) -> ModelError {
    let e = ModelError::other(message);
    // As the error has them: without a key.
    let said = e.to_string();
    e.means(Trouble::Odd { of: CHATGPT.name, said })
}

/// Codex often hands on the service's JSON body as its message. The message
/// inside is the readable part. A model that the user's plan does not have
/// gets a next step.
pub fn problem(what: &str, error: &Value, asked: Asked) -> ModelError {
    let raw = error["message"].as_str().filter(|m| !m.is_empty()).unwrap_or("unknown");
    let (text, code) = inner(raw).unwrap_or_else(|| (raw.to_owned(), String::new()));
    let hint = if code == "model_not_found" || is_about_the_model(raw) {
        next_step(asked)
    } else {
        String::new()
    };
    // Scrubbed before it is cut, so a key is never left half visible.
    let message = format!("{what}: {}{hint}", prefix(&redact(&text), MAX_ERROR));
    let kind = &error["codexErrorInfo"];
    let is_refused = kind.as_str().is_some_and(|kind| RULES.contains(&kind));
    if is_refused || is_against_their_rules(&text) {
        return ModelError::refused(Some(&message));
    }
    failed(&message, trouble(kind, raw, asked))
}

/// What stands in the way of the user, if the kind of the error says it, or its words.
fn trouble(kind: &Value, said: &str, asked: Asked) -> Option<Trouble> {
    // Where their service gave a number, it is in there.
    let (name, code) = match kind.as_object().and_then(|kind| kind.iter().next()) {
        Some((name, of)) => (name.as_str(), of["httpStatusCode"].as_u64()),
        None => (kind.as_str().unwrap_or_default(), None),
    };
    let code = code.and_then(|code| u16::try_from(code).ok());
    let (name, words) = (in_words(name), said.to_lowercase());
    if words.contains(NOT_IN_IT) {
        return None;
    }
    let meant = if MONEY.iter().any(|phrase| words.contains(phrase)) {
        Some(Meant::Money)
    } else if name.ends_with("capacity unavailable") {
        Some(Meant::Busy)
    } else {
        Meant::of(None, &name).or_else(|| Meant::of(code, said))
    };
    let (model, choose_in) = match asked {
        Asked::Model(model, choose_in) => (model, choose_in),
        Asked::Nothing | Asked::Unknown => ("", Where::default()),
    };
    match meant {
        // Nobody can say which one that is.
        Some(meant) if meant.is_about_the_model() && model.is_empty() => None,
        Some(meant) => Some(meant.trouble(&CHATGPT, model, choose_in)),
        // The connection broke, and nobody answered it. With a number somebody did.
        None => (kind.is_object() && code.is_none()).then(|| CHATGPT.away("")),
    }
}

/// "usageLimitExceeded" as "usage limit exceeded".
fn in_words(name: &str) -> String {
    let words = name.chars().flat_map(|c| [c.is_uppercase().then_some(' '), Some(c)]);
    words.flatten().collect::<String>().to_lowercase()
}

/// The seconds until a plan gives more: until the last of its windows that are full begins
/// anew. `now`: in the time of Unix, as those are. `None`: Codex does not say it.
pub fn more_in(limits: &Value, now: u64) -> Option<u64> {
    let windows = ["primary", "secondary"].map(|window| &limits[window]);
    let is_full = |window: &&Value| window["usedPercent"].as_f64().is_some_and(|used| used >= 100.0);
    let begin = windows
        .into_iter()
        .filter(is_full)
        .filter_map(|w| w["resetsAt"].as_u64());
    begin.max()?.checked_sub(now)
}

/// The message and the code of the JSON body in `raw`, after any words
/// before it.
fn inner(raw: &str) -> Option<(String, String)> {
    let (before, body) = json_in(raw)?;
    let error = if body["error"].is_object() {
        &body["error"]
    } else {
        &body
    };
    let message = error["message"].as_str().map(str::trim).filter(|m| !m.is_empty())?;
    let before = before.trim_matches([' ', ':']);
    let text = if before.is_empty() {
        message.to_owned()
    } else {
        format!("{before}: {message}")
    };
    Some((text, error["code"].as_str().unwrap_or_default().to_owned()))
}

fn is_about_the_model(raw: &str) -> bool {
    static MODEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new("(?i)model_not_found|model is not supported|model[^.]{0,80}does not exist").expect("a constant")
    });
    MODEL.is_match(raw)
}

fn next_step(asked: Asked) -> String {
    match asked {
        Asked::Model(model, _) => format!(
            " Dardo asked Codex for \"{}\". Set the model to \"default\" so Codex picks one your ChatGPT plan includes.",
            prefix(model, MAX_MODEL)
        ),
        Asked::Nothing => {
            " Dardo asked for no model, so Codex used the model in its own settings (the \"model\" line in \
                           ~/.codex/config.toml). Remove that line or set a model your ChatGPT plan includes."
                .into()
        }
        Asked::Unknown => " Set the model to \"default\", and check the \"model\" line in ~/.codex/config.toml.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn shown(message: Value, asked: Asked) -> String {
        problem("Codex error", &json!({"message": message}), asked).to_string()
    }

    #[test]
    fn a_model_the_plan_does_not_have_says_what_to_do() {
        let message = "The 'gpt-6.1-terra' model is not supported when using Codex with a ChatGPT account.";
        let body = json!({"type": "error", "error": {"message": message, "code": "model_not_found"}}).to_string();
        for (asked, hint) in [
            (Asked::Nothing, "Codex used the model in its own settings"),
            (
                Asked::Model("gpt-6.1-terra", Where::default()),
                "Dardo asked Codex for \"gpt-6.1-terra\". Set the model to \"default\"",
            ),
        ] {
            let text = shown(json!(body), asked);
            assert!(
                text.starts_with(&format!("Codex error: {message} Dardo asked")) && text.contains(hint),
                "{text}"
            );
        }
        // Cut short it is no JSON: the raw text stays, and so does the hint.
        let text = shown(json!(body[..body.len() - 9]), Asked::Unknown);
        assert!(
            text.starts_with("Codex error: {\"error\"") && text.contains("Set the model to \"default\""),
            "{text}"
        );
    }

    #[test]
    fn plain_messages_stay_as_they_are() {
        for (message, expected) in [
            (json!("rate limited"), "Codex error: rate limited"),
            (json!(null), "Codex error: unknown"),
            (
                json!(r#"upstream 400: {"error":{"message":"bad"}}"#),
                "Codex error: upstream 400: bad",
            ),
            (json!(r#"{"detail":1}"#), r#"Codex error: {"detail":1}"#),
        ] {
            assert_eq!(shown(message, Asked::Nothing), expected);
        }
        let long = shown(json!("x".repeat(400)), Asked::Nothing);
        assert_eq!(long, format!("Codex error: {}", "x".repeat(300)));
    }

    #[test]
    fn no_half_of_a_key_is_left_where_its_words_are_cut() {
        let before = "x ".repeat(145);
        let said = shown(json!(format!("{before}sk-test-not-real")), Asked::Nothing);
        assert_eq!(said, format!("Codex error: {before}[redacted]"));
    }

    #[test]
    fn only_an_answer_that_had_begun_can_break_off() {
        let ended = Trouble::Ended {
            of: "Codex CLI",
            command: "codex",
        };
        let odd = Trouble::Odd {
            of: "ChatGPT",
            said: "no room".into(),
        };
        for (said, has_begun, trouble) in [
            ("", true, Trouble::BrokeOff { of: "ChatGPT" }),
            ("", false, ended),
            // Its own words say more than how far it had come.
            ("no room", true, odd.clone()),
            ("no room", false, odd),
        ] {
            let e = stopped(" mid-turn", said, has_begun);
            assert_eq!(e.trouble(), Some(&trouble), "{said}, {has_begun}");
        }
    }

    #[test]
    fn what_stands_in_the_way_is_known_by_its_kind_or_by_its_words() {
        let of = "ChatGPT";
        let no_model = Trouble::NoModel {
            of,
            id: "chatgpt",
            model: "gpt-x".into(),
            choose_in: Where::Here,
        };
        let no_more = Trouble::NoMore { of, wait: None };
        let not_supported = "The 'gpt-x' model is not supported when using Codex with a ChatGPT account.";
        for (kind, said, expected) in [
            (json!("usageLimitExceeded"), "Try again at 3 PM.", Some(no_more.clone())),
            (json!(null), "You've hit your usage limit.", Some(no_more)),
            (json!("unauthorized"), "", Some(CHATGPT.bad_key())),
            (
                json!("organizationSpendLimitExceeded"),
                "",
                Some(Trouble::NoMoney { of }),
            ),
            (
                json!("serverOverloaded"),
                "It is at capacity.",
                Some(Trouble::Busy { of }),
            ),
            (json!("internalServerError"), "", Some(Trouble::Busy { of })),
            (json!("modelNotFound"), "", Some(no_model.clone())),
            (json!("badRequest"), not_supported, Some(no_model)),
            (
                json!({"responseStreamDisconnected": {"httpStatusCode": 503}}),
                "",
                Some(Trouble::Busy { of }),
            ),
            (
                json!({"httpConnectionFailed": {"httpStatusCode": null}}),
                "",
                Some(Trouble::Offline { of: "Codex CLI" }),
            ),
            (json!("other"), "it broke off", None),
        ] {
            let error = json!({"message": said, "codexErrorInfo": kind});
            let asked = Asked::Model("gpt-x", Where::Here);
            let e = problem("Codex error", &error, asked);
            assert_eq!(e.trouble(), expected.as_ref(), "{error}");
            let is_signed_out = expected == Some(CHATGPT.bad_key());
            assert_eq!(e.cause == Cause::SignedOut, is_signed_out, "{error}");
        }
        // The one in their own settings of Codex has no name here.
        let error = json!({"message": not_supported});
        assert_eq!(problem("Codex error", &error, Asked::Nothing).trouble(), None);
    }

    #[test]
    fn there_is_more_when_the_last_full_window_begins_anew() {
        let window = |used: f64, at: u64| json!({"usedPercent": used, "windowDurationMins": 300, "resetsAt": at});
        for (primary, secondary, expected) in [
            (window(100.0, 5_000), window(31.0, 90_000), Some(4_000)),
            (window(100.0, 5_000), window(100.0, 90_000), Some(89_000)),
            (window(99.0, 5_000), json!(null), None),
            (json!({"usedPercent": 100, "resetsAt": null}), json!(null), None),
            (window(100.0, 900), json!(null), None),
        ] {
            let limits = json!({"primary": primary, "secondary": secondary});
            assert_eq!(more_in(&limits, 1_000), expected, "{limits}");
        }
        assert_eq!(more_in(&json!(null), 1_000), None);
    }
}

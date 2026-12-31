//! What went wrong inside Codex. The user chose ChatGPT, so that is what they read of; the
//! words of Codex itself are for the diary.

use std::io;
use std::time::Duration;

use dardo_kernel::ModelError;
use dardo_kernel::model::Cause;
use dardo_kernel::redact::{redact, redact_provider_text};
use dardo_providers::{CHATGPT, Is, Offer, SignIn, Trouble, Where};
use dardo_text::text::prefix;
use serde_json::Value;

use crate::json::json_in;
use crate::meant::{Meant, is_against_their_rules};

const MAX_ERROR: usize = 300;
pub const MAX_LAST_WORDS: usize = 400;

/// For whoever hears that Codex may have more than Dardo's own tool, and is not run.
pub const HAS_TOOLS: &str = "it has tools of its own that Dardo cannot turn off";

// In the words of Codex 0.180 (codex-rs/protocol/src/error.rs, login/src/auth/manager.rs),
// and in small letters.
/// No time brings this back, though Codex says of it what it says of a plan that is used
/// up for now.
const MONEY: &[&str] = &["out of credits", "spend cap", "check your plan and billing"];
const NOT_IN_PLAN: &[&str] = &["to use codex with your chatgpt plan"];
const SIGNED_OUT: &[&str] = &["sign in again", "unauthorized (401)"];
/// The first is what it asks OpenAI before anything else: which of its places answers for
/// this account.
const NO_WAY_THERE: &[&str] = &[
    "workspace routing discovery",
    "failed to refresh token",
    "error sending request",
];
const BROKE_OFF: &[&str] = &["stream disconnected"];
/// For a browser, and from somebody on the way: the network of a hotel or of a company.
const PAGE: &[&str] = &["<!doctype html", "<html"];
/// The file is `~/.codex/config.toml`. The ChatGPT app writes there, too.
const BAD_SETTINGS: &[&str] = &["config.toml", "load configuration", "loading configuration"];
/// The model does not answer to that. Another question may be all right.
const RULES: [&str; 3] = ["cyberPolicy", "bioPolicy", "misalignmentPolicyViolation"];

/// The model that Dardo asked for, and where the user can take another one. `None`: this
/// has nothing to do with it, or Codex took the one in its own settings.
pub type Asked<'a> = Option<(&'a str, Where)>;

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
    let e = ModelError::other(format!("could not start the Codex CLI ({why})"));
    e.means(CHATGPT.ended(false))
}

/// The end of what it wrote: it warns first, and says last why it stops. Cut after it was
/// scrubbed: nobody recognizes half of a key.
pub fn last_words(said: &str) -> String {
    let said = redact_provider_text(said);
    let cut = said.chars().count().saturating_sub(MAX_LAST_WORDS);
    said.chars().skip(cut).collect()
}

/// It ended by itself. `when`: in the middle of what, if of anything. `said`: what it wrote
/// about that, if anything, and without a key. `has_begun`: some of an answer had come.
pub fn stopped(when: &str, said: &str, has_begun: bool) -> ModelError {
    let colon = if said.is_empty() { "" } else { ": " };
    let e = ModelError::other(format!("the Codex CLI stopped{when}{colon}{said}"));
    e.means(match said {
        "" => CHATGPT.ended(has_begun),
        _ if says(said, BAD_SETTINGS) => Trouble::BadSettings { of: CHATGPT.name },
        _ => unknown(said),
    })
}

/// It did not say it within `limit`.
pub fn late(message: &str, limit: Duration) -> ModelError {
    ModelError::other(message).means(Trouble::Slow {
        of: CHATGPT.name,
        minutes: limit.as_secs().div_ceil(60),
    })
}

/// It answered, and nobody can go by that. `message` is for the diary, `said` for the user.
pub fn odd(message: &str, said: &str) -> ModelError {
    ModelError::other(message).means(unknown(said))
}

/// Codex often hands on the service's JSON body as its message. The message inside is the
/// readable part.
pub fn problem(what: &str, error: &Value, asked: Asked) -> ModelError {
    let raw = error["message"].as_str().filter(|m| !m.is_empty()).unwrap_or("unknown");
    let text = inner(raw).unwrap_or_else(|| raw.to_owned());
    // Scrubbed before it is cut, so a key is never left half visible.
    let text = redact(&text);
    let text = prefix(&text, MAX_ERROR);
    let message = format!("{what}: {text}");
    let kind = &error["codexErrorInfo"];
    let is_refused = kind.as_str().is_some_and(|kind| RULES.contains(&kind));
    if is_refused || is_against_their_rules(text) {
        return ModelError::refused(Some(&message));
    }
    failed(
        &message,
        Some(trouble(kind, raw, asked).unwrap_or_else(|| unknown(text))),
    )
}

/// What stands in the way of the user, if the kind of the error says it, or its words.
fn trouble(kind: &Value, said: &str, asked: Asked) -> Option<Trouble> {
    let of = CHATGPT.name;
    if says(said, PAGE) {
        let is_theirs = number(said).is_some_and(|number| number >= 500);
        return Some(if is_theirs {
            Trouble::Busy { of }
        } else {
            CHATGPT.away("")
        });
    }
    if says(said, NOT_IN_PLAN) {
        return Some(Trouble::NotInPlan { of });
    }
    if says(said, BAD_SETTINGS) {
        return Some(Trouble::BadSettings { of });
    }
    if says(said, SIGNED_OUT) {
        return Some(CHATGPT.bad_key());
    }
    if says(said, NO_WAY_THERE) {
        return Some(CHATGPT.away(""));
    }
    if kind.as_str() == Some("other") && says(said, BROKE_OFF) {
        return Some(CHATGPT.ended(true));
    }
    // Where their service gave a number, it is in there.
    let (name, code) = match kind.as_object().and_then(|kind| kind.iter().next()) {
        Some((name, of)) => (name.as_str(), of["httpStatusCode"].as_u64()),
        None => (kind.as_str().unwrap_or_default(), None),
    };
    let code = code.and_then(|code| u16::try_from(code).ok()).or_else(|| number(said));
    let name = in_words(name);
    let meant = if says(said, MONEY) {
        Some(Meant::Money)
    } else if name.ends_with("capacity unavailable") {
        Some(Meant::Busy)
    } else {
        Meant::of(None, &name).or_else(|| Meant::of(code, said))
    };
    let (model, choose_in) = asked.unwrap_or_default();
    match meant {
        // OpenAI has one address for all its models, so none of them is missing there.
        Some(Meant::Address) => Some(Trouble::Busy { of }),
        // Codex has other words for whoever is signed out. This is their company, or their country.
        Some(Meant::Key) if code == Some(403) => None,
        // Nobody can say which one that is.
        Some(meant) if meant.is_about_the_model() && model.is_empty() => None,
        Some(meant) => Some(meant.trouble(&CHATGPT, model, choose_in)),
        None if name == "response stream disconnected" && code.is_none() => Some(CHATGPT.ended(true)),
        // The connection broke, and nobody answered it. With a number somebody did.
        None => (kind.is_object() && code.is_none()).then(|| CHATGPT.away("")),
    }
}

/// An older Codex gives the number of the answer only in its words.
fn number(said: &str) -> Option<u16> {
    let (_, after) = said.split_once("unexpected status ")?;
    after.get(..3)?.parse().ok()
}

fn unknown(said: &str) -> Trouble {
    Trouble::Odd {
        of: CHATGPT.name,
        said: redact(said),
    }
}

fn says(text: &str, any_of: &[&str]) -> bool {
    let text = text.to_lowercase();
    any_of.iter().any(|phrase| text.contains(phrase))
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

/// The message of the JSON body in `raw`, after any words before it.
fn inner(raw: &str) -> Option<String> {
    let (before, body) = json_in(raw)?;
    let error = if body["error"].is_object() {
        &body["error"]
    } else {
        &body
    };
    let message = error["message"].as_str().or(error["detail"].as_str());
    let message = message.map(str::trim).filter(|m| !m.is_empty())?;
    let before = before.trim_matches([' ', ':']);
    Some(if before.is_empty() {
        message.to_owned()
    } else {
        format!("{before}: {message}")
    })
}

#[cfg(test)]
mod tests {
    use dardo_language::{ENGLISH, Written};
    use dardo_providers::{At, Newer};
    use serde_json::json;

    use super::*;

    const ASKED: Asked = Some(("gpt-x", Where::Settings("dardo")));
    const NOT_SUPPORTED: &str = "The 'gpt-x' model is not supported when using Codex with a ChatGPT account.";
    const NO_PLAN: &str = "To use Codex with your ChatGPT plan, upgrade to Plus: https://chatgpt.com/explore/plus.";
    const NO_TOML: &str = "Error: /home/ada/.codex/config.toml:4:11: invalid basic string, expected `\"`";
    const SIGN_IN_AGAIN: &str = "Your access token could not be refreshed because your refresh token was revoked. \
                                 Please log out and sign in again.";

    fn error(kind: Value, said: &str) -> ModelError {
        problem("Codex error", &json!({"message": said, "codexErrorInfo": kind}), ASKED)
    }

    #[test]
    fn a_message_is_the_readable_part_of_its_body() {
        let body = json!({"type": "error", "error": {"message": "No such thing.", "code": "x"}}).to_string();
        let cut = &body[..body.len() - 9];
        for (said, expected) in [
            (json!(body), "No such thing."),
            // Cut short it is no JSON, and stays as it is.
            (json!(cut), cut),
            (json!(r#"{"detail":"No such thing."}"#), "No such thing."),
            (json!(r#"{"detail":1}"#), r#"{"detail":1}"#),
            (
                json!(r#"upstream 400: {"error":{"message":"bad"}}"#),
                "upstream 400: bad",
            ),
            (json!("it broke off"), "it broke off"),
            (json!(null), "unknown"),
            (json!("x".repeat(400)), &"x".repeat(300)),
        ] {
            let e = problem("Codex error", &json!({"message": said}), ASKED);
            assert_eq!(e.to_string(), format!("Codex error: {expected}"));
            let odd = Trouble::Odd {
                of: "ChatGPT",
                said: expected.into(),
            };
            assert_eq!(e.trouble(), Some(&odd));
        }
    }

    #[test]
    fn no_half_of_a_key_is_left_where_its_words_are_cut() {
        let before = "x ".repeat(145);
        let e = error(json!(null), &format!("{before}sk-test-not-real"));
        assert_eq!(e.to_string(), format!("Codex error: {before}[redacted]"));
        let told = e.told(ENGLISH);
        assert!(told.contains("[redacted]") && !told.contains("sk-"), "{told}");
    }

    #[test]
    fn only_an_answer_that_had_begun_can_break_off() {
        let of = "ChatGPT";
        let odd = Trouble::Odd {
            of,
            said: "no room".into(),
        };
        for (said, has_begun, trouble) in [
            ("", true, Trouble::BrokeOff { of }),
            ("", false, Trouble::Closed { of }),
            // Its own words say more than how far it had come.
            ("no room", true, odd.clone()),
            ("no room", false, odd),
            (NO_TOML, false, Trouble::BadSettings { of }),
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
            choose_in: Where::Settings("dardo"),
        };
        let no_more = Trouble::NoMore { of, wait: None };
        let detail = json!({"detail": NOT_SUPPORTED}).to_string();
        let not_found = "unexpected status 404 Not Found: Unknown error, url: https://chatgpt.com/x";
        for (kind, said, expected) in [
            (json!("usageLimitExceeded"), "Try again at 3 PM.", no_more.clone()),
            (json!(null), "You've hit your usage limit.", no_more),
            (json!("usageLimitExceeded"), NO_PLAN, Trouble::NotInPlan { of }),
            (json!("organizationSpendLimitExceeded"), "", Trouble::NoMoney { of }),
            (json!("unauthorized"), "", CHATGPT.bad_key()),
            (json!("other"), SIGN_IN_AGAIN, CHATGPT.bad_key()),
            (json!("serverOverloaded"), "It is at capacity.", Trouble::Busy { of }),
            (json!("internalServerError"), "", Trouble::Busy { of }),
            (json!("modelNotFound"), "", no_model.clone()),
            (json!("badRequest"), NOT_SUPPORTED, no_model.clone()),
            // As the service of OpenAI writes it.
            (json!("other"), &detail, no_model.clone()),
            // That one says it of each model, for as long as something is wrong at OpenAI.
            (
                json!({"httpConnectionFailed": {"httpStatusCode": 404}}),
                not_found,
                Trouble::Busy { of },
            ),
            (json!("other"), not_found, Trouble::Busy { of }),
            (
                json!({"httpConnectionFailed": {"httpStatusCode": 403}}),
                "unexpected status 403 Forbidden: <!DOCTYPE html><html><h1>Sign in again to get a token</h1>",
                Trouble::Offline { of },
            ),
            (
                json!("other"),
                "unexpected status 502 Bad Gateway: <html><h1>502</h1></html>",
                Trouble::Busy { of },
            ),
            (json!(null), "The model gpt-x does not exist", no_model),
            (
                json!({"responseStreamDisconnected": {"httpStatusCode": 503}}),
                "",
                Trouble::Busy { of },
            ),
            (
                json!({"responseStreamDisconnected": {"httpStatusCode": null}}),
                "Reconnecting... 1/5",
                Trouble::BrokeOff { of },
            ),
            (
                json!({"httpConnectionFailed": {"httpStatusCode": null}}),
                "",
                Trouble::Offline { of },
            ),
            (
                json!("other"),
                "stream disconnected before completion: error sending request for url (https://chatgpt.com/)",
                Trouble::Offline { of },
            ),
            (
                json!("other"),
                "stream disconnected before completion: stream closed before response.completed",
                Trouble::BrokeOff { of },
            ),
            // Codex 0.180, at its start and in a turn.
            (
                json!(null),
                "workspace routing discovery failed",
                Trouble::Offline { of },
            ),
            (
                json!("other"),
                "workspace routing discovery unauthorized (401)",
                CHATGPT.bad_key(),
            ),
            (
                json!(null),
                "failed to load configuration: Model provider `nobody` not found",
                Trouble::BadSettings { of },
            ),
        ] {
            let e = error(kind.clone(), said);
            assert_eq!(e.trouble(), Some(&expected), "{kind} {said}");
            let is_signed_out = expected == CHATGPT.bad_key();
            assert_eq!(e.cause == Cause::SignedOut, is_signed_out, "{kind} {said}");
        }
        let no = "unexpected status 403 Forbidden: Your workspace is not authorized to use Codex.";
        let e = error(json!({"httpConnectionFailed": {"httpStatusCode": 403}}), no);
        let odd = Trouble::Odd { of, said: no.into() };
        assert_eq!((e.trouble(), e.cause), (Some(&odd), Cause::Other));
        // The one in their own settings of Codex has no name here.
        let e = problem("Codex error", &json!({"message": NOT_SUPPORTED}), None);
        assert!(matches!(e.trouble(), Some(Trouble::Odd { .. })), "{e}");
    }

    /// All that can come of it, as the window shows it: whoever chose ChatGPT may never have
    /// heard of Codex or of its files.
    #[test]
    fn they_read_of_chatgpt_and_of_what_they_can_do() {
        let At::Program(program) = CHATGPT.at else {
            panic!("a plan has a program");
        };
        let page = program.page;
        let too_old = ModelError::other("x").means(CHATGPT.too_old());
        for (e, english, spanish) in [
            (
                not_ready("x", SignIn::NotInstalled),
                format!("Dardo does not find ChatGPT on this computer. Get it here: {page}"),
                format!("Dardo no encuentra ChatGPT en este ordenador. Consíguelo aquí: {page}"),
            ),
            (
                too_old,
                format!("ChatGPT on this computer is too old for Dardo. Get the new one here: {page}"),
                format!("El ChatGPT de este ordenador es demasiado antiguo para Dardo. Consigue el nuevo aquí: {page}"),
            ),
            (
                not_ready("x", SignIn::No),
                "Nobody is signed in to ChatGPT. Type “codex login” in a terminal and sign in.".into(),
                "Nadie ha iniciado sesión en ChatGPT. Escribe «codex login» en un terminal e inicia sesión.".into(),
            ),
            (
                not_ready("x", SignIn::NoInItsApp),
                "Nobody is signed in to ChatGPT. Open the ChatGPT app and sign in.".into(),
                "Nadie ha iniciado sesión en ChatGPT. Abre la aplicación de ChatGPT e inicia sesión.".into(),
            ),
            (
                stopped("", NO_TOML, false),
                "ChatGPT does not start: its settings on this computer have a mistake. Take another model.".into(),
                "ChatGPT no arranca: sus ajustes en este ordenador tienen un error. Elige otro modelo.".into(),
            ),
            (
                error(json!("usageLimitExceeded"), NO_PLAN),
                "Your ChatGPT plan is too small for Dardo. Take a larger one there, or another model.".into(),
                "Tu plan de ChatGPT se queda corto para Dardo. Elige allí uno mayor, u otro modelo.".into(),
            ),
            (
                error(json!("other"), NOT_SUPPORTED),
                "ChatGPT has no model “gpt-x”, or not for you. Take another one in the settings, under General.".into(),
                "ChatGPT no tiene el modelo «gpt-x», o no para ti. Elige otro en los ajustes, en General.".into(),
            ),
            (
                error(json!("usageLimitExceeded"), "You've hit your usage limit."),
                "ChatGPT gives you no more for now. Try again later, or take another model.".into(),
                "ChatGPT no te da más por ahora. Vuelve a intentarlo más tarde, o elige otro modelo.".into(),
            ),
            (
                error(json!(null), "workspace routing discovery failed"),
                "ChatGPT cannot reach the internet. Check your connection or proxy, then try again.".into(),
                "ChatGPT no llega a internet. Revisa tu conexión o tu proxy, y vuelve a intentarlo.".into(),
            ),
            (
                error(json!("serverOverloaded"), "Selected model is at capacity."),
                "ChatGPT is busy, or has a problem of its own. Try again in a minute.".into(),
                "ChatGPT está ocupado, o tiene un problema propio. Vuelve a intentarlo en un minuto.".into(),
            ),
            (
                late("x", Duration::from_secs(90)),
                "ChatGPT has not said a word in 2 minutes. Try again.".into(),
                "ChatGPT no ha dicho nada en 2 minutos. Inténtalo otra vez.".into(),
            ),
            (
                not_started(io::ErrorKind::NotFound.into()),
                "ChatGPT closed before it said anything. Try again.".into(),
                "ChatGPT se ha cerrado sin decir nada. Inténtalo otra vez.".into(),
            ),
            (
                stopped(" mid-turn", "", true),
                "ChatGPT broke off in the middle of its answer. Try again.".into(),
                "ChatGPT se ha cortado a mitad de su respuesta. Inténtalo otra vez.".into(),
            ),
            (
                odd("x", HAS_TOOLS),
                "ChatGPT did not answer as it should: it has tools of its own that Dardo cannot turn off".into(),
                "ChatGPT no ha contestado como debería: it has tools of its own that Dardo cannot turn off".into(),
            ),
        ] {
            for (texts, expected) in [(ENGLISH, english), (Written::of("es").unwrap().texts(), spanish)] {
                let told = e.told(texts);
                assert_eq!(told, expected);
                assert!(
                    !["Codex", ".toml", "~", "MCP", "`"].iter().any(|no| told.contains(no)),
                    "{told}"
                );
            }
        }
    }

    /// Whoever has it without the app put it there by this name.
    #[test]
    fn who_installed_codex_reads_of_codex() {
        let e = ModelError::other("x").means(Trouble::TooOld {
            of: "Codex",
            newer: Newer::Command("codex update"),
        });
        assert_eq!(
            [ENGLISH, Written::of("es").unwrap().texts()].map(|texts| e.told(texts)),
            [
                "Codex on this computer is too old for Dardo. Type “codex update” in a terminal.",
                "El Codex de este ordenador es demasiado antiguo para Dardo. Escribe «codex update» en un terminal.",
            ]
        );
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

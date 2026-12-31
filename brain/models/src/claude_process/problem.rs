//! What went wrong in Claude Code. It says that in a sentence for whoever sits in front of
//! it, and in no other way, so its words are looked at, once somebody gets the error.

use std::time::Duration;

use dardo_kernel::ModelError;
use dardo_kernel::model::Cause;
use dardo_kernel::redact::redact;
use dardo_providers::{Is, Offer, Provider, SignIn, Trouble, Where, find};
use dardo_text::text::prefix;

use super::limits::now;
use crate::meant::{Meant, is_against_their_rules};

pub const SIGN_IN_HINT: &str = "Run `claude` once in Terminal and sign in with your Claude account.";
const MAX_ERROR: usize = 300;
/// What it says when it is older than what this program asks of it. The second one is of 2.1.90, which has no
/// `xhigh`.
const UNKNOWN: [&str; 2] = ["unknown option", "option '--effort"];

// In the words of Claude Code 2.1.356 and of code.claude.com/docs/en/errors, and in small
// letters. What services say as well is in `meant`.

/// Nobody is signed in, or no longer. Whole phrases: "auth" is in "unknown certificate
/// authority" too, and some networks want a "sign in".
const SIGNED_OUT: [&str; 6] = [
    "sign in again to continue",
    "not logged in",
    "run /login",
    "run `claude auth login`",
    "failed to authenticate: ",
    "failed to authenticate. api error: 401",
];
const BUSY: [&str; 3] = [
    "temporarily limiting requests",
    "request rejected (429)",
    "experiencing high load",
];
const MONEY: [&str; 2] = ["credits ran out", "out of usage credits"];
/// The plan of the user does not have that model.
const MODEL: &str = "is not available with";
const ROOM: &str = "input is too long";
/// It had begun to answer.
const BROKE_OFF: [&str; 3] = ["mid-response", "while thinking", "may be incomplete"];
/// The model does not answer to that. Another question may be all right.
const RULES: [&str; 2] = ["can't help with this", "safeguards flagged"];
/// The model takes no pictures.
const BLIND: &str = "read images";
/// Nobody answered it.
const UNREACHED: [&str; 9] = [
    "unable to connect",
    "connection dropped",
    "connection refused",
    "reach the api server",
    "no internet route",
    "connect through your proxy",
    "request timed out",
    "no response from api",
    "before a response was produced",
];
/// With one of these somebody on the way there stopped it: a network or a proxy that wants a
/// sign-in, or a certificate that nobody knows ("SELF_SIGNED_CERT_IN_CHAIN"). Its words say
/// what helps, and to check the connection would not.
const STOPPED: [&str; 3] = ["cert", "sign in", "proxy authentication"];

/// What its words leave open.
#[derive(Debug, Default)]
pub struct Known {
    /// The model that it is told to ask, and where the user takes another one.
    pub model: String,
    pub choose_in: Where,
    /// Until when nothing is left of the plan, in seconds since 1970. `None`: it has not
    /// said that in this turn.
    pub full_until: Option<f64>,
}

impl Known {
    /// The seconds until there is more.
    fn wait(&self, now: f64) -> Option<u64> {
        let left = self.full_until? - now;
        (left > 0.0).then(|| left.ceil() as u64)
    }
}

/// Its turn failed, and this is what it `said` of that.
pub fn turn_error(said: &str, known: &Known) -> ModelError {
    problem("Claude Code error", said, known)
}

/// Its output ended without an answer. `said`: what it wrote on its error output.
/// `has_begun`: some of an answer had come.
pub fn exit_error(said: &str, known: &Known, has_begun: bool) -> ModelError {
    let what = "Claude Code ended without an answer";
    match said {
        "" => ModelError::other(what).means(row().ended(has_begun)),
        _ => problem(what, too_old(said).as_deref().unwrap_or(said), known),
    }
}

/// With what helps, which nobody would think of. `None`: it is as new as it has to be.
fn too_old(said: &str) -> Option<String> {
    let at = UNKNOWN.iter().find_map(|unknown| said.find(unknown))?;
    let option = said[at..].lines().next()?.trim_end_matches('.');
    Some(format!("{option}. Run `claude update` in Terminal."))
}

/// The log has its own words, and the user reads what they mean.
fn problem(what: &str, said: &str, known: &Known) -> ModelError {
    let words = said.to_lowercase();
    // Scrubbed before it is cut, so a key is never left half visible.
    let scrubbed = redact(said);
    let shown = prefix(&scrubbed, MAX_ERROR);
    if has(&words, &RULES) || is_against_their_rules(said) {
        return ModelError::refused(Some(shown));
    }
    let (cause, message) = match has(&words, &SIGNED_OUT) {
        true => (
            Cause::SignedOut,
            format!("Claude Code is not signed in. {SIGN_IN_HINT}"),
        ),
        false => (Cause::Other, format!("{what}: {shown}")),
    };
    let trouble = trouble(&words, known, now()).unwrap_or_else(|| Trouble::Odd {
        of: row().name,
        said: shown.into(),
    });
    ModelError::new(cause, message).means(trouble)
}

/// It is not on this computer.
pub fn not_found(message: &str) -> ModelError {
    let e = ModelError::other(message);
    let offer = Offer {
        provider: row(),
        is: Is::Plan(SignIn::NotInstalled),
    };
    match offer.trouble(Where::default()) {
        Some(trouble) => e.means(trouble),
        None => e,
    }
}

/// It had begun to answer, and does not go on.
pub fn broke_off() -> Trouble {
    Trouble::BrokeOff { of: row().name }
}

/// It did not come to its end within `limit`. `has_begun`: some of its answer had come.
pub fn late(limit: Duration, has_begun: bool) -> Trouble {
    if has_begun {
        return broke_off();
    }
    Trouble::Slow {
        of: row().name,
        minutes: limit.as_secs() / 60,
    }
}

fn row() -> &'static Provider {
    find("claude-code").expect("it is in the table")
}

/// What these words mean for the user, in small letters. `None`: nobody here knows it, and
/// the words are what helps. `now`: in seconds since 1970.
fn trouble(words: &str, known: &Known, now: f64) -> Option<Trouble> {
    let of = row().name;
    Some(match meant(words) {
        Some(Meant::Limit) => Trouble::NoMore {
            of,
            wait: known.wait(now),
        },
        Some(meant) => meant.trouble(row(), &known.model, known.choose_in),
        None if has(words, &BROKE_OFF) => broke_off(),
        None if has(words, &UNREACHED) && !has(words, &STOPPED) => row().away(""),
        None => return None,
    })
}

/// The same, where it is something that any service could say.
fn meant(words: &str) -> Option<Meant> {
    let both = |one: &str, other: &str| words.contains(one) && words.contains(other);
    if has(words, &SIGNED_OUT) {
        return Some(Meant::Key);
    }
    // Before the words that all share: one of these goes on with "(not your usage limit)".
    if has(words, &BUSY) {
        return Some(Meant::Busy);
    }
    if has(words, &MONEY) {
        return Some(Meant::Money);
    }
    // There is one for a session, for a week and for some models, and one that somebody set for
    // what may be spent in a month. That one is money for all services, and here nothing is empty.
    if both("hit your", "limit") {
        return Some(Meant::Limit);
    }
    if words.contains(BLIND) {
        return Some(Meant::Pictures);
    }
    // They have the model, and this program is too old for it. Its own words say what helps.
    if words.contains("or newer is required") {
        return None;
    }
    if let Some(meant) = Meant::of(None, words) {
        return Some(meant);
    }
    if words.contains(MODEL) || both("model", "not found") {
        return Some(Meant::Model);
    }
    words.contains(ROOM).then_some(Meant::Room)
}

fn has(words: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|phrase| words.contains(phrase))
}

#[cfg(test)]
mod tests {
    use dardo_providers::At;

    use super::*;

    const OF: &str = "Claude Code";

    fn asked() -> Known {
        Known {
            model: "claude-x".into(),
            choose_in: Where::Settings("dardo"),
            full_until: None,
        }
    }

    /// What the log has when a turn ends with these words, and when the program
    /// does, and what stands in the way of the user then.
    fn shown(said: &str) -> ([String; 2], [Option<Trouble>; 2]) {
        let both = [turn_error(said, &asked()), exit_error(said, &asked(), false)];
        (both.clone().map(|e| e.to_string()), both.map(|e| e.trouble().cloned()))
    }

    /// The same words in both, and this is what they mean.
    fn kept(said: &str, trouble: Trouble) -> ([String; 2], [Option<Trouble>; 2]) {
        let what = ["Claude Code error", "Claude Code ended without an answer"];
        (
            what.map(|what| format!("{what}: {said}")),
            [Some(trouble.clone()), Some(trouble)],
        )
    }

    /// In the words of Claude Code 2.1.356, and in older ones.
    #[test]
    fn whoever_is_not_signed_in_hears_what_to_do() {
        let At::Program(program) = row().at else {
            panic!("a plan has a program");
        };
        for said in [
            "Not logged in · Please run /login",
            "Not logged in. Run claude auth login to authenticate.",
            "Login expired · Please run /login",
            "OAuth token revoked · Please run /login",
            "Session expired. Please run /login to sign in again.",
            "Invalid API key · Please run /login",
            "Your sign-in was not accepted. Run `claude auth login` (or /login in a local session), then try again.",
            "Failed to authenticate: OAuth session expired and could not be refreshed",
            "Failed to authenticate. API Error: 401 Invalid authentication credentials",
        ] {
            let what_to_do = format!("Claude Code is not signed in. {SIGN_IN_HINT}");
            let trouble = Some(Trouble::NoSignIn(program));
            let both = ([what_to_do.clone(), what_to_do], [trouble.clone(), trouble]);
            assert_eq!(shown(said), both, "{said}");
            assert_eq!(turn_error(said, &asked()).cause, Cause::SignedOut, "{said}");
        }
    }

    /// To sign in again would not help, and would hide what is wrong.
    #[test]
    fn a_problem_of_another_kind_keeps_its_own_words() {
        for said in [
            "Unable to connect to API: unknown certificate authority",
            "Unable to connect to API: sign in to network or proxy.",
            "HTTP/1.1 407 Proxy Authentication Required",
            "Failed to authenticate. API Error: 403 Forbidden",
            "Failed to refresh OAuth token: another Claude Code process is refreshing it",
            "Failed to refresh OAuth token: can't save to the Keychain. Otherwise, retry, then `claude auth login`",
            // And whatever else nobody here knows.
            "Unable to connect to API (SELF_SIGNED_CERT_IN_CHAIN)",
            "error_during_execution",
        ] {
            let odd = Trouble::Odd {
                of: OF,
                said: said.into(),
            };
            assert_eq!(shown(said), kept(said, odd));
        }
    }

    /// As Claude Code 2.1.358 and 2.1.90 say it.
    #[test]
    fn whoever_has_an_old_one_hears_how_to_get_a_new_one() {
        let no_effort = "unknown option '--effort'";
        let no_such =
            "option '--effort <level>' argument 'xhigh' is invalid. It must be one of: low, medium, high, max";
        for (said, option) in [
            (format!("error: {no_effort}\n(Did you mean --model?)"), no_effort),
            (format!("error: {no_such}\n"), no_such),
        ] {
            let what_to_do = format!("{option}. Run `claude update` in Terminal.");
            let e = exit_error(&said, &asked(), false);
            assert_eq!(
                e.to_string(),
                format!("Claude Code ended without an answer: {what_to_do}")
            );
            let odd = Trouble::Odd {
                of: OF,
                said: what_to_do,
            };
            assert_eq!(e.trouble(), Some(&odd));
        }
    }

    /// In the words of Claude Code 2.1.356 and of its page, or in such words.
    #[test]
    fn its_words_say_what_stands_in_the_way() {
        let (id, model, choose_in) = ("claude-code", "claude-x".to_owned(), Where::Settings("dardo"));
        let no_more = Trouble::NoMore { of: OF, wait: None };
        let no_model = Trouble::NoModel {
            of: OF,
            id,
            model: model.clone(),
            choose_in,
        };
        let no_room = Trouble::NoRoom { id, model, choose_in };
        for (trouble, all) in [
            (
                no_more,
                &[
                    "You've hit your session limit · resets 3:45pm",
                    "You've hit your weekly limit · resets Mon 12:00am",
                    "You've hit your Opus limit · resets 3:45pm",
                    "You have hit your limit",
                    "You've hit your monthly spend limit",
                    "You've hit your org's monthly spend limit",
                    "Usage limit reached · wrapping up",
                    "Claude AI usage limit reached",
                ][..],
            ),
            (
                Trouble::NoMoney { of: OF },
                &[
                    "Credit balance is too low",
                    "Credit balance too low · Add funds: https://platform.claude.com/settings/billing",
                    "Usage credits ran out before the response was finished.",
                    "Out of usage credits · waiting for auto-reload",
                ],
            ),
            (
                Trouble::Busy { of: OF },
                &[
                    "API Error: Repeated 529 Overloaded errors",
                    "API Error: 500 Internal server error",
                    "Opus is experiencing high load",
                    "Server is temporarily limiting requests",
                    "API Error: Server is temporarily limiting requests (not your usage limit)",
                    "Request rejected (429)",
                ],
            ),
            (
                Trouble::Offline { of: OF },
                &[
                    "Unable to connect to API",
                    "Unable to connect to API (ECONNREFUSED)",
                    "Connection refused — is a firewall in the way?",
                    "Can't reach the API server — check your connection",
                    "No internet route — check your connection",
                    "Couldn't connect through your proxy",
                    "Request timed out",
                    "API Error: No response from API",
                    "Connection lost before a response was produced",
                ],
            ),
            (
                broke_off(),
                &[
                    "API Error: Connection lost mid-response. The response above may be incomplete.",
                    "Connection closed while thinking",
                    "Response stalled while thinking",
                ],
            ),
            (
                no_model,
                &[
                    "There's an issue with the selected model (claude-x). It may not exist or you may not have access to it.",
                    "Model claude-x not found",
                    "Claude Opus is not available with the Claude Pro plan",
                ],
            ),
            (
                no_room,
                &["Prompt is too long", "Input is too long for requested model"],
            ),
        ] {
            for said in all {
                assert_eq!(shown(said), kept(said, trouble.clone()));
            }
        }
    }

    /// The system may stop it as it starts, and to ask it again would come to the same.
    #[test]
    fn one_that_ends_without_a_word_has_broken_off_only_when_it_had_begun() {
        let ended = Trouble::Ended {
            of: OF,
            command: "claude",
        };
        for (has_begun, trouble) in [(true, broke_off()), (false, ended)] {
            let e = exit_error("", &asked(), has_begun);
            assert_eq!(e.to_string(), "Claude Code ended without an answer");
            assert_eq!(e.trouble(), Some(&trouble));
        }
    }

    #[test]
    fn no_half_of_a_key_is_left_where_its_words_are_cut() {
        let before = "x ".repeat(145);
        let left = format!("{before}[redacted]");
        let odd = Trouble::Odd {
            of: OF,
            said: left.clone(),
        };
        assert_eq!(shown(&format!("{before}sk-test-not-real")), kept(&left, odd));
    }

    #[test]
    fn there_is_more_when_the_plan_begins_anew() {
        for (full_until, wait) in [
            (Some(8200.0), Some(7200)),
            (Some(1000.2), Some(1)),
            (Some(1000.0), None),
            (None, None),
        ] {
            let known = Known { full_until, ..asked() };
            let no_more = Trouble::NoMore { of: OF, wait };
            assert_eq!(trouble("you've hit your limit", &known, 1000.0), Some(no_more));
        }
    }
}

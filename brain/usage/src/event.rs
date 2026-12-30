//! What happened, as it can be told.

use std::time::Duration;

use dardo_protocol::NotDone;
use dardo_protocol::brain::{End, Order, OrderLine};
use dardo_text::Language;
use dardo_text::tongue::Tongue;
use serde_json::Value;

use crate::consent::Number;
use crate::letter::Letter;
use crate::lists::{Ended, Kind, Model, System};
use crate::version::Version;

/// Of this Dardo and its computer. It goes with everything that is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct About {
    pub version: Version,
    pub system: System,
    /// `None`: there are words in it.
    pub system_version: Option<Version>,
}

/// It is `Copy`, so nothing in it can hold a text of theirs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// It ran on this day.
    Day,
    Request(Request),
}

/// Something that they asked for, and what came of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Request {
    pub ended: Ended,
    /// Of one that failed: the word for its last line that did not run, when there was one.
    pub line: Option<NotDone>,
    /// From when they had said it until something was done for it.
    pub first_action: Option<Duration>,
    pub took: Duration,
    pub steps: u32,
    /// They spoke it in. `None`: nobody knows it.
    pub language: Option<Language>,
    pub model: Model,
}

/// A value that can be told. There is none for a text that is not ours.
enum Told {
    Word(&'static str),
    /// In seconds, to a tenth: how long it took says nothing more of use.
    Time(Duration),
    Count(u32),
    Version(Version),
}

impl Request {
    /// `None`: it was for nobody, or for another program, or goes on in the next one.
    /// `tongue`: what they speak.
    pub fn of(order: &Order, tongue: Tongue, model: Model) -> Option<Request> {
        let ended = match order.ended {
            End::Done => Ended::Done,
            End::Asked => Ended::Asked,
            End::Failed => Ended::Failed,
            End::ByEsc | End::ByVoice | End::ByHand | End::Stopped => Ended::Stopped,
            End::Silent | End::WentOn => return None,
        };
        if order.who.is_some() {
            return None;
        }
        let line = order.did.iter().rev().find_map(not_done);
        let ran = |line: &&OrderLine| line.how == OrderLine::OK || line.how == OrderLine::NOTHING_CHANGED;
        Some(Request {
            ended,
            line: line.filter(|_| ended == Ended::Failed),
            first_action: order.did.iter().find(ran).map(|line| milliseconds(line.after_ms)),
            took: milliseconds(order.took_ms),
            steps: order.did.len().try_into().unwrap_or(u32::MAX),
            language: tongue.speaks(),
            model,
        })
    }
}

/// The word of the app for why a line did not run. What stands behind it can be a name.
fn not_done(line: &OrderLine) -> Option<NotDone> {
    NotDone::of(line.how.strip_prefix("error: ")?)
}

fn milliseconds(count: i64) -> Duration {
    Duration::from_millis(count.try_into().unwrap_or(0))
}

impl Event {
    fn kind(&self) -> Kind {
        match self {
            Event::Day => Kind::Day,
            Event::Request(_) => Kind::Request,
        }
    }

    fn told(&self) -> Vec<(&'static str, Told)> {
        let Event::Request(request) = self else {
            return vec![];
        };
        let language = request.language.map_or("unknown", Language::code);
        let mut told = vec![
            ("ended", Told::Word(request.ended.word())),
            ("took_s", Told::Time(request.took)),
            ("steps", Told::Count(request.steps)),
            ("language", Told::Word(language)),
            ("model", Told::Word(request.model.word())),
        ];
        told.extend(request.line.map(|line| ("line", Told::Word(line.as_str()))));
        told.extend(request.first_action.map(|after| ("first_action_s", Told::Time(after))));
        told
    }

    /// As it goes out.
    pub(crate) fn letter(&self, about: &About, number: Number) -> Letter {
        let told = about.told().into_iter().chain(self.told());
        Letter::new(self.kind(), number, told.map(|(name, told)| (name, told.json())))
    }
}

/// Of nobody. It is made as every other one is.
pub(crate) fn example() -> Letter {
    let about = About {
        version: Version::of("0.6.1").unwrap_or_default(),
        system: System::here(),
        system_version: Version::of("27.0"),
    };
    let request = Request {
        ended: Ended::Done,
        line: None,
        first_action: Some(Duration::from_millis(1200)),
        took: Duration::from_millis(3400),
        steps: 3,
        language: Some(Language::Spanish),
        model: Model::Plan,
    };
    Event::Request(request).letter(&about, Number::EXAMPLE)
}

impl About {
    fn told(&self) -> Vec<(&'static str, Told)> {
        let mut told = vec![
            ("version", Told::Version(self.version)),
            ("system", Told::Word(self.system.word())),
        ];
        told.extend(
            self.system_version
                .map(|version| ("system_version", Told::Version(version))),
        );
        told
    }
}

impl Told {
    fn json(self) -> Value {
        match self {
            Told::Word(word) => word.into(),
            Told::Time(time) => ((time.as_secs_f64() * 10.0).round() / 10.0).into(),
            Told::Count(count) => count.into(),
            Told::Version(version) => version.to_string().into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use dardo_protocol::brain::{Answer, Asks, By, Question};
    use serde_json::json;

    use super::*;

    fn order(ended: End, lines: &[(&str, i64)]) -> Order {
        let line = |(how, after_ms): &(&str, i64)| OrderLine {
            line: "click 4 5".into(),
            wrote: Some("click \"Send to Ada\"".into()),
            on: Some("Send to Ada".into()),
            kind: Some("button".into()),
            app: Some("Mail".into()),
            how: how.to_string(),
            after_ms: *after_ms,
            seen: Some("pictures/ada.jpg".into()),
            asked: vec![Question {
                how: Asks::First,
                rule: "target is button \"Send to Ada\"".into(),
                does: vec!["sends".into()],
                says: "Send it to Ada?".into(),
                answer: Answer::Yes,
                took_ms: 900,
            }],
        };
        Order {
            at: 1.0,
            said: "send it to Ada".into(),
            by: By::Voice,
            who: None,
            app: Some("Mail".into()),
            did: lines.iter().map(line).collect(),
            ended,
            why: Some("Ada has no address".into()),
            took_ms: 3449,
        }
    }

    #[test]
    fn a_request_is_told_without_a_word_of_it() {
        let lines = [
            ("error: no_such_text: Ada", 400),
            ("ok", 1249),
            ("error: stale_target: https://ada.example", 1300),
        ];
        let request = Request::of(&order(End::Failed, &lines), Tongue::SPANISH, Model::Plan).unwrap();
        let about = About {
            version: Version::of("0.6.1").unwrap(),
            system: System::Mac,
            system_version: Version::of("27.0"),
        };
        let number = Number::random().unwrap();
        let letter = Event::Request(request).letter(&about, number);
        let whole = json!({
            "event": "request",
            "distinct_id": number.to_string(),
            "properties": {
                "$process_person_profile": false,
                "$geoip_disable": true,
                "version": "0.6.1",
                "system": "macos",
                "system_version": "27.0.0",
                "ended": "failed",
                "line": "stale_target",
                "first_action_s": 1.2,
                "took_s": 3.4,
                "steps": 3,
                "language": "es",
                "model": "plan",
            },
        });
        assert_eq!(letter.as_json(), &whole);
        // "ada" can stand in a random number.
        let text = letter.as_json().to_string().replace(&number.to_string(), "");
        for theirs in ["Ada", "ada", "Mail", "click", "Send", "/", "http"] {
            assert!(!text.contains(theirs), "{theirs} is in {text}");
        }
    }

    #[test]
    fn it_ended_as_they_would_say() {
        for (ended, told) in [
            (End::Done, Some(Ended::Done)),
            (End::Asked, Some(Ended::Asked)),
            (End::ByEsc, Some(Ended::Stopped)),
            (End::ByVoice, Some(Ended::Stopped)),
            (End::ByHand, Some(Ended::Stopped)),
            (End::Stopped, Some(Ended::Stopped)),
            (End::Silent, None),
            (End::WentOn, None),
        ] {
            let request = Request::of(&order(ended, &[("error: no_tab", 10)]), Tongue::UNKNOWN, Model::Other);
            // Why a line did not run says something of what failed, and of nothing else.
            let told = told.map(|told| (told, None));
            assert_eq!(request.map(|request| (request.ended, request.line)), told, "{ended:?}");
        }
    }

    #[test]
    fn what_another_program_asked_for_is_not_theirs() {
        let mut of_a_program = order(End::Done, &[]);
        of_a_program.who = Some("Claude Code".into());
        assert_eq!(Request::of(&of_a_program, Tongue::UNKNOWN, Model::Other), None);
    }

    #[test]
    fn nothing_was_done_for_some() {
        let request = Request::of(&order(End::Done, &[]), Tongue::UNKNOWN, Model::Other).unwrap();
        assert_eq!((request.first_action, request.steps), (None, 0));
    }
}

//! What accessibility says of Dardo's own windows. Only its main thread can
//! tell: another one would wait for that, with accessibility locked for
//! everybody.

use std::any::Any;
use std::sync::Arc;
use std::time::Duration;

use objc2::MainThreadMarker;

use crate::element::{Answer, Attribute, Element, Facts, Handle, Unanswered};
use crate::main_thread::ask_on_main;
use crate::place::Point;

/// What each window has as its identifier that lies over the screen for the
/// user: with the companion, a question, an answer.
pub const OVERLAY_ID: &str = "dardo.overlay";
/// What an element has that is for the eyes and the ears of the user alone, such as the address of their account.
/// Whoever reads the screen for them, as VoiceOver does, asks us from outside and still gets it.
pub const PRIVATE_ID: &str = "dardo.private";

/// An element of this very process. No press goes to it: one through
/// accessibility counts as the user's. The app says nothing of what lies over the
/// screen, where their Yes and their Stop are, nor of what is private.
pub struct Ours {
    element: Handle,
    /// How long the main thread may be at something else.
    patience: Duration,
}

impl Ours {
    pub fn new(element: Handle, patience: Duration) -> Ours {
        Ours { element, patience }
    }

    /// `None`: it is still to come.
    fn on_main<T: Send + 'static>(&self, call: impl FnOnce(&Handle) -> T + Send + 'static) -> Option<T> {
        if MainThreadMarker::new().is_some() {
            return Some(call(&self.element));
        }
        let element = self.element.clone();
        ask_on_main(self.patience, move |_| call(&element))
    }
}

impl Element for Ours {
    fn pid(&self) -> i32 {
        self.element.pid()
    }

    fn ask(&self, names: &[&str]) -> Vec<Answer<Attribute>> {
        let (wanted, patience) = (
            names.iter().map(|name| name.to_string()).collect::<Vec<_>>(),
            self.patience,
        );
        let answers = self.on_main(move |element| {
            let names: Vec<_> = wanted.iter().map(String::as_str).collect();
            let answers = element.ask(&names).into_iter();
            answers
                .map(|answer| Ok(answer?.and_then(|value| found_in(element, value, patience))))
                .collect()
        });
        answers.unwrap_or_else(|| vec![Err(Unanswered::NoReply); names.len()])
    }

    fn can_set(&self, name: &str) -> bool {
        let name = name.to_string();
        self.on_main(move |element| element.can_set(&name)).unwrap_or_default()
    }

    fn set(&self, name: &str, value: Attribute) -> bool {
        let name = name.to_string();
        // Late is not never.
        self.on_main(move |element| element.set(&name, value)).unwrap_or(true)
    }

    fn actions(&self) -> Vec<String> {
        Vec::new()
    }

    fn perform(&self, _: &str) -> bool {
        false
    }

    fn ask_at(&self, point: Point) -> Answer<Handle> {
        let patience = self.patience;
        let found = self.on_main(move |element| {
            let is_told = |found: &Handle| !is_private(found) && !is_over_the_screen(found);
            let ours = |found| Arc::new(Ours::new(found, patience)) as Handle;
            element.ask_at(point).map(|found| found.filter(is_told).map(ours))
        });
        found.unwrap_or(Err(Unanswered::NoReply))
    }

    fn is(&self, other: &dyn Element) -> bool {
        self.element.is(other)
    }

    /// Whoever compares two of them wants what is in here.
    fn as_any(&self) -> &dyn Any {
        self.element.as_any()
    }
}

/// `None`: there is nothing that anybody may know of.
fn found_in(asked: &Handle, value: Attribute, patience: Duration) -> Option<Attribute> {
    let is_app = || asked.text("AXRole").as_deref() == Some("AXApplication");
    let ours = |found: Handle| Arc::new(Ours::new(found, patience)) as Handle;
    Some(match value {
        Attribute::Element(found) if is_private(&found) || is_app() && is_over_the_screen(&found) => return None,
        Attribute::Element(found) => Attribute::Element(ours(found)),
        Attribute::Elements(mut found) => {
            found.retain(|found| !is_private(found));
            if is_app() {
                found.retain(|found| !is_over_the_screen(found));
            }
            Attribute::Elements(found.into_iter().map(ours).collect())
        }
        value => value,
    })
}

fn is_private(element: &Handle) -> bool {
    element.text("AXIdentifier").as_deref() == Some(PRIVATE_ID)
}

/// Or under a pointer that rests, where AppKit says all of what is cut, also of what is private.
fn is_over_the_screen(element: &Handle) -> bool {
    let is_over = |facts: &Facts| facts.id == OVERLAY_ID || facts.role == "AXHelpTag";
    element.clone().outwards().any(|(_, facts)| is_over(&facts))
}

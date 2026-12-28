//! Whether Dardo has anything left to do, by what it tells its app: what it is doing, what they asked for that is not
//! over, and whether it is through with what they said last. An order has been played once it has not.

use dardo_protocol::brain::{LiveActivity, LiveTranscript, Speaker};
use dardo_protocol::{BrainEvent, Label};

#[derive(Debug, Clone, Default)]
pub struct Busy {
    /// It thinks, or it acts.
    is_at_work: bool,
    /// They began to say something, and it is not through with that.
    talk_is_open: bool,
    /// When they asked for what is not over. By that it is known again.
    orders: Vec<f64>,
}

impl Busy {
    pub fn is(&self) -> bool {
        self.is_at_work || self.talk_is_open || !self.orders.is_empty()
    }

    pub fn hears(&mut self, event: &BrainEvent) {
        match event {
            BrainEvent::Label(news) => {
                let rests = Label::parse(&news.label).is_some_and(Label::is_rest);
                self.is_at_work = !rests || news.thinks == Some(true);
            }
            BrainEvent::LiveActivity(LiveActivity {
                who: Speaker::User,
                active: true,
                ..
            }) => self.talk_is_open = true,
            // It says no word, and that is how it says it.
            BrainEvent::LiveTranscript(LiveTranscript {
                role: Speaker::Agent,
                text,
                ..
            }) if text.is_empty() => self.talk_is_open = false,
            // It comes again when its words change.
            BrainEvent::OrderBegan(order) if !self.orders.contains(&order.at) => self.orders.push(order.at),
            BrainEvent::OrderEnded(order) => self.orders.retain(|at| *at != order.at),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn busy_after(events: &[(&str, Value)]) -> Vec<bool> {
        let mut busy = Busy::default();
        let after = events.iter().map(|(kind, data)| {
            let text = json!({"type": kind, "data": data}).to_string();
            busy.hears(&BrainEvent::parse(&text).unwrap());
            busy.is()
        });
        after.collect()
    }

    #[test]
    fn it_is_through_with_what_they_said_when_it_says_so() {
        let talks = |active| ("live.activity", json!({"who": "user", "active": active}));
        let told = |text: &str| ("live.transcript", json!({"role": "agent", "text": text, "final": true}));
        assert_eq!(
            busy_after(&[talks(false), talks(true), talks(false), told("It is open."), told("")]),
            [false, true, true, true, false]
        );
    }

    #[test]
    fn it_works_while_it_thinks_acts_or_asks() {
        let label = |label: &str, thinks: bool| ("computer.label.updated", json!({"label": label, "thinks": thinks}));
        assert_eq!(
            busy_after(&[
                label("Listening", false),
                label("Listening", true),
                label("Working", false),
                label("Waiting for you", false),
                label("Paused", false),
            ]),
            [false, true, true, true, false]
        );
    }

    #[test]
    fn each_thing_that_they_asked_for_has_to_be_over() {
        let began = |at: f64| ("order.began", json!({"at": at, "said": "go on"}));
        let ended = |at: f64| {
            let order = json!({"at": at, "said": "go on", "by": "voice", "did": [], "ended": "done", "took_ms": 1});
            ("order.ended", order)
        };
        assert_eq!(
            busy_after(&[began(1.5), began(1.5), began(2.5), ended(1.5), ended(2.5), ended(3.5)]),
            [true, true, true, true, false, false]
        );
    }
}

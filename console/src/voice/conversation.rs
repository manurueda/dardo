//! They talk and type as they like, and what they ask for comes one after another,
//! with nobody at the keyboard. They read it all in the terminal.

use std::mem;

use dardo::as_started;
use dardo_protocol::BrainEvent;

use crate::runner::{LOOK_EVERY, Question, Task};
use crate::session::Client;
use crate::terminal::Terminal;

/// So begin the codes of whatever nobody could read of what they said.
const NOT_HEARD: &str = "audio";

#[derive(Default)]
pub struct Conversation {
    task: Task,
    question: Question,
    /// Other words stand below the question by now.
    told: bool,
}

impl Conversation {
    /// Goes on until they type something that answers no question. `None`: nobody will.
    pub fn next(&mut self, client: &mut Client, terminal: &mut dyn Terminal) -> Result<Option<String>, String> {
        loop {
            let event = client.pump(LOOK_EVERY);
            let words = client.words();
            self.task.tells(&words, terminal);
            let event = event?;
            self.told |= !words.is_empty();
            // What they have just said may be the answer, and the brain says so at once.
            let told = event.is_none() && mem::take(&mut self.told);
            self.question.heed(client, terminal, told)?;
            if let Some(words) = event.and_then(|event| self.heed(event)) {
                terminal.tell(&words);
                self.told = true;
            }
            if client.standing().is_some() {
                continue;
            }
            if client.may_have_typed_there() {
                terminal.forget();
                continue;
            }
            match terminal.typed() {
                Some(line) => return Ok(Some(line)),
                None if terminal.is_over() => return Ok(None),
                None => {}
            }
        }
    }

    /// What they read of it, beside the words of the session.
    fn heed(&mut self, event: BrainEvent) -> Option<String> {
        match event {
            // It is of what they have just said, and what is under way goes on without that.
            BrainEvent::Error(error) if error.code.starts_with(NOT_HEARD) => Some(as_started(&error.message)),
            event => {
                let end = self.task.heed(event)?;
                self.task = Task::default();
                end.unwrap_or_else(Some)
            }
        }
    }
}

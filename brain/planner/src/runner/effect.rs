//! What a line that ran means for the run.

use std::rc::Rc;
use std::time::Duration;

use dardo_kernel::Frame;
use dardo_lines::drawing::Shape;
use dardo_lines::{Command, Task, Verb, links};

use super::Runner;
use crate::hands::Ran;
use crate::sight;

impl Runner {
    /// What a line that ran means for the run.
    pub(super) async fn took_effect(&self, cmd: &Command, ran: Ran, frame: &Rc<Frame>) {
        let tasks = &self.parts.tasks;
        match &cmd.verb {
            Verb::Say(words) => self.story.say(words),
            Verb::Draw(drawing) if drawing.shape == Shape::Answer => self.story.say(&drawing.words),
            Verb::Done(words) => {
                // A small model copies that word from how the command is explained to it.
                let is_none = words.is_empty() || words.eq_ignore_ascii_case("summary");
                let summary = if is_none { "done" } else { words };
                self.turned.borrow_mut().done = Some(summary.into());
            }
            Verb::Note(words) => tasks.note(tasks.active().map(|task| task.id), words),
            Verb::Task(change) => self.story.tell(self.change_tasks(change)),
            Verb::Repeat(_) => self.story.tell("nothing goes on by itself from here"),
            Verb::Wait(ms) => self.turned.borrow_mut().waited += Duration::from_millis(*ms),
            // A link names a page, not the browser or mail app that shows it.
            Verb::Open { name, .. } => {
                let app = (!links::is_link(name)).then(|| ran.opened.unwrap_or_else(|| name.clone()));
                self.opened.replace(app);
            }
            // Only the app knows whose it is.
            Verb::Tab(_) => drop(self.opened.replace(ran.opened)),
            Verb::Inspect(area) => {
                self.turned.borrow_mut().inspected = true;
                match sight::zoom(*area, frame).await {
                    Some(zoom) => self.zooms.borrow_mut().push(zoom),
                    None => self.story.tell("inspect failed: region outside the screenshot"),
                }
            }
            _ => {}
        }
    }

    fn change_tasks(&self, change: &Task) -> String {
        let tasks = &self.parts.tasks;
        let (id, known, now) = match change {
            Task::Add(title) => {
                let task = tasks.add(title, false);
                return format!("task #{} added ({})", task.id, task.status.as_str());
            }
            Task::Activate(id) => (id, tasks.activate(*id), "activated"),
            Task::Done(id) => (id, tasks.finish(*id), "done"),
        };
        format!("task #{id} {}", if known { now } else { "not found" })
    }
}

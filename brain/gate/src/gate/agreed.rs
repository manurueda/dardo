//! A yes to a text is one to the Return that belongs to it: the next line, in the same place. Nobody is asked twice about
//! one text, nor waits twice for the rest of one sentence.

use std::collections::BTreeSet;

use dardo_lines::{Command, Element, Verb};

use super::Gate;
use crate::effect::Effect;
use crate::fields::is_plain_line;
use crate::typed_line::is_a_sentence;
use crate::verdict::{Action, Verdict};

/// Where a text stands: the app in front, and the field by its app and its kind. A chat has another name for it as soon as
/// something is written there.
#[derive(Debug, PartialEq)]
pub(super) struct Place {
    in_front: Option<String>,
    app: Option<String>,
    role: Option<String>,
}

impl Gate {
    fn place(&self, on: Option<&Element>) -> Place {
        Place {
            in_front: self.user.app(),
            app: on.and_then(Element::app).map(str::to_owned),
            role: on.map(|on| on.role.clone()),
        }
    }

    /// They said yes to this line, and did not only let it go by.
    pub(super) fn agree_to(&self, cmd: &Command, on: Option<&Element>) {
        if cmd.typed().is_some_and(is_plain_line) {
            self.agreed.replace(Some(self.place(on)));
        }
    }

    /// The line with that known of it: whether it is such a Return, and does no more than to send the text. To write a
    /// command is not to run it, so that asks for itself. Whatever else acts in between ends that yes.
    pub(super) fn behind_a_yes(&self, cmd: &Command, verdict: Verdict) -> Verdict {
        let agreed = cmd.acts().then(|| self.agreed.take()).flatten();
        let held = self.down(&BTreeSet::new());
        let is_its_own = |place: Place| place == self.place(verdict.target.as_deref());
        let is_a_return = || matches!(&cmd.verb, Verb::Press(keys) if keys[..] == ["return"]) && held.is_empty();
        let is_a_text = || match self.is_command(verdict.target.as_deref()) {
            Some(true) => self
                .keyboard
                .run_by(cmd, &held, false)
                .is_some_and(|line| is_a_sentence(&line)),
            _ => true,
        };
        let has_its_yes = agreed.is_some_and(is_its_own) && is_a_return() && is_a_text() && {
            let checked = self.checked_again(cmd, verdict.clone(), &held);
            checked.action == Action::Allow || only_sends(&checked) && !checked.needs_yes
        };
        Verdict { has_its_yes, ..verdict }
    }

    /// That yes is enough for the line.
    pub(super) fn is_agreed(&self, verdict: &Verdict) -> bool {
        verdict.has_its_yes && only_sends(verdict)
    }
}

/// That is known of it, and nothing more.
fn only_sends(verdict: &Verdict) -> bool {
    let does = verdict.does.as_ref();
    does.is_some_and(|does| does.iter().all(|it| *it == Effect::Sends))
}

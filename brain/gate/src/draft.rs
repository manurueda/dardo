//! Words that wait to be sent.
//!
//! "Reply" opens the place to write in, and in some apps the same button sends
//! what is written there. What was typed before tells one from the other: it
//! asks from the first word on, until the user lets that go.
//!
//! What they only dictated stays where it is, with all that is written behind
//! it, until they say something that lets it go.

use dardo_lines::keys::{LINE_BREAKS, copies_the_screen};
use dardo_lines::{Command, Element, Verb};

use crate::dictated::Text;
use crate::effect::Effect;
use crate::fields::takes_answers;
use crate::harmless::answers;
use crate::keys::Held;
use crate::unseen::Stands;
use crate::verdict::Verdict;
use crate::words::sends;

#[derive(Debug, Default)]
pub(crate) struct Draft {
    pub(crate) waits: bool,
    pub(crate) stands: Stands,
    /// The app that it is in, and all of it when the lines typed that.
    pub(crate) words: Option<(String, String)>,
    /// Where they dictated a text that stays.
    dictated: Option<Field>,
    /// The clipboard has a picture of their screen.
    has_the_screen: bool,
    /// The app where that was pasted into what waits.
    shows_it_in: Option<String>,
}

/// By its app and by what that calls it. Without a name nobody knows it.
#[derive(Debug, PartialEq)]
struct Field {
    app: String,
    name: String,
}

impl Field {
    fn of(on: Option<&Element>) -> Field {
        Field {
            app: on.map(|on| on.app.clone()).unwrap_or_default(),
            name: on.map(Element::describe).unwrap_or_default(),
        }
    }
}

impl Draft {
    /// A button that answers, now that something is written. `on`: what the
    /// line acts on, if anybody knows.
    pub(crate) fn check(&self, cmd: &Command, on: Option<&Element>) -> Option<Verdict> {
        let button = on.filter(|on| self.waits && answers(cmd, on))?;
        let why = format!("target is {}, which may send what was typed", button.describe());
        Some(Verdict::confirm(why).doing([Effect::Sends]))
    }

    /// Whether a line that sends would send what they dictated. `text`: what they
    /// say of that now.
    pub(crate) fn stays(&self, cmd: &Command, on: Option<&Element>, held: &Held, text: &Text) -> bool {
        let Some(dictated) = self.dictated.as_ref().filter(|_| !breaks_a_line(cmd, held)) else {
            return false;
        };
        match text {
            Text::GoesOut => false,
            Text::Stays(_) if on.is_none() || dictated.name.is_empty() => true,
            _ if cmd.presses_return() => *dictated == Field::of(on),
            _ => on.is_some_and(|button| button.app == dictated.app),
        }
    }

    /// Whether a line that sends is there for what is written. A button that is
    /// called so can send something else.
    pub(crate) fn goes(&self, cmd: &Command, held: &Held) -> bool {
        (self.waits || cmd.presses_return()) && !breaks_a_line(cmd, held)
    }

    /// Whether a picture of their screen goes out with what is sent there.
    pub(crate) fn shows_the_screen(&self, on: Option<&Element>) -> bool {
        let is_there = |app: &String| on.is_none_or(|on| app.is_empty() || on.app == *app);
        self.shows_it_in.as_ref().is_some_and(is_there)
    }

    /// Follow a line that runs. `sent`: it was to send something, and the user
    /// let it or asked for it.
    pub(crate) fn follow(&mut self, cmd: &Command, on: Option<&Element>, held: &Held, sent: bool, text: &Text) {
        let writes = writes(cmd, held);
        if writes && self.has_the_screen && cmd.typed().is_none() {
            self.shows_it_in = Some(Field::of(on).app);
        } else if writes && !self.waits {
            // Something new. Until then what was sent can still be there, and go once more.
            self.shows_it_in = None;
        }
        self.has_the_screen = copies(cmd, held).unwrap_or(self.has_the_screen);
        if sent {
            (self.waits, self.stands, self.dictated) = (false, Stands::Nothing, None);
        } else if writes && on.is_none_or(takes_answers) {
            let field = Field::of(on);
            let before = match self.waits {
                true => self.words.take().filter(|(app, _)| *app == field.app),
                false => Some((field.app.clone(), String::new())),
            };
            self.words = before
                .zip(held.typed(cmd))
                .map(|((app, words), more)| (app, words + more));
            self.waits = true;
            self.stands = self.stands.max(Stands::into(on));
            self.dictated = match text.is_in(cmd.typed()) {
                true => Some(field),
                // More of it, or something else.
                false => self.dictated.take().filter(|dictated| *dictated == field),
            };
        } else if let Some((_, words)) = &mut self.words {
            // What is typed next can stand on a line of its own.
            words.push('\n');
        }
    }
}

/// The line starts a new one in the text: there is one in what it types, or its
/// Return sends nowhere.
fn breaks_a_line(cmd: &Command, held: &Held) -> bool {
    let keys = held.with_line(cmd);
    let sends_nowhere = keys.contains("shift") || keys.contains("option");
    cmd.typed().is_some_and(|text| !text.ends_with(LINE_BREAKS)) || cmd.presses_return() && sends_nowhere
}

/// Words go somewhere: typed ones, unless the keys held make shortcuts of
/// them, or the clipboard's.
pub(crate) fn writes(cmd: &Command, held: &Held) -> bool {
    match &cmd.verb {
        Verb::Press(keys) => keys.contains(&"v") && (keys.contains(&"cmd") || keys.contains(&"control")),
        _ => held.typed(cmd).is_some(),
    }
}

/// The line puts something into the clipboard. `Some(true)`: a picture of the screen, or of a part of it.
fn copies(cmd: &Command, held: &Held) -> Option<bool> {
    let keys = held.with_line(cmd);
    let of_the_screen = matches!(cmd.verb, Verb::Copy(_)) || copies_the_screen(cmd.keys());
    let of_the_app = keys.contains("cmd") && (keys.contains("c") || keys.contains("x"));
    (of_the_screen || of_the_app).then_some(of_the_screen)
}

/// Return, or a button that sends or answers.
pub(crate) fn may_send(cmd: &Command, on: Option<&Element>) -> bool {
    cmd.presses_return() || on.is_some_and(|on| on.names().into_iter().any(sends))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{element, line, typed};

    fn after(lines: &[(&str, Option<&Element>, bool)]) -> bool {
        let mut draft = Draft::default();
        for (text, on, said_yes) in lines {
            let cmd = line(text);
            let sent = *said_yes && may_send(&cmd, *on);
            draft.follow(&cmd, *on, &Held::default(), sent, &Text::Unsaid);
        }
        draft.waits
    }

    #[test]
    fn what_was_typed_waits_for_a_yes_to_what_sends_it() {
        let message = element("AXTextArea", "Message");
        let [send, delete] = ["Send", "Delete"].map(|name| element("AXButton", name));
        let written = ("type \"Yes\"", Some(&message), false);
        for (then, on, said_yes, waits) in [
            ("click 5 5", &send, true, false),
            ("press return", &message, true, false),
            ("press cmd+return", &message, true, false),
            // It ran and nobody was asked: it may have made a new line.
            ("press return", &message, false, true),
            ("click 5 5", &delete, true, true),
            ("press left", &message, false, true),
        ] {
            assert_eq!(after(&[written, (then, Some(on), said_yes)]), waits, "{then} on {on:?}");
        }
        assert!(!after(&[("click 5 5", Some(&message), false)]));
    }

    /// Where they read that it is a picture of their screen.
    #[test]
    fn a_picture_of_the_screen_is_known_until_it_is_sent() {
        let of = |app: &str| Element {
            app: app.into(),
            ..element("AXTextArea", "Message")
        };
        let (chat, terminal) = (of("com.example.chat"), of("com.example.terminal"));
        let shows = |lines: &[(&str, bool)]| {
            let mut draft = Draft::default();
            for (text, sent) in lines {
                draft.follow(&line(text), Some(&chat), &Held::default(), *sent, &Text::Unsaid);
            }
            [Some(&chat), None, Some(&terminal)].map(|on| draft.shows_the_screen(on))
        };
        let (copies, pastes) = (("press cmd+control+shift+3", false), ("press cmd+v", false));
        let (words, sends) = (("type \"Look\"", false), ("press return", true));
        for (lines, is_there) in [
            (&[copies, pastes][..], true),
            (&[copies, ("press control+v", false), words], true),
            // A part of it.
            (&[("copy 0 0 500 400", false), pastes], true),
            // It is only in the clipboard, or that has something else by now.
            (&[copies, words], false),
            (&[copies, ("press cmd+c", false), pastes], false),
            (&[("press cmd+shift+3", false), pastes], false),
            // It may be in its field still. What they write next has no picture.
            (&[copies, pastes, sends], true),
            (&[copies, pastes, sends, words], false),
            (&[copies, pastes, sends, pastes], true),
        ] {
            assert_eq!(shows(lines), [is_there, is_there, false], "{lines:?}");
        }
    }

    #[test]
    fn a_shortcut_typed_under_a_held_key_writes_nothing() {
        let mut draft = Draft::default();
        draft.follow(&typed("w"), None, &["cmd"].into_iter().collect(), false, &Text::Unsaid);
        assert!(!draft.waits);
        draft.follow(
            &typed("w"),
            None,
            &["shift"].into_iter().collect(),
            false,
            &Text::Unsaid,
        );
        assert!(draft.waits);
    }
}

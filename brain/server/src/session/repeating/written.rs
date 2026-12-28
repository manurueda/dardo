//! What the lines of one turn have typed, as long as nothing since could have changed it or taken the keys elsewhere.

use dardo_lines::{Command, Element, Verb};

#[derive(Debug, Default)]
pub struct Written {
    /// The app and the kind of the field. Empty: nobody says either.
    field: (String, String),
    text: String,
    /// A line holds something down: what it types then are no words.
    holds: bool,
}

impl Written {
    /// This line has run. `on`: what it acted on.
    pub fn follow(&mut self, cmd: &Command, on: Option<&Element>) {
        match cmd.verb {
            Verb::Hold(_) => self.holds = true,
            Verb::Release(_) => self.holds = false,
            _ => {}
        }
        let words = cmd
            .typed()
            .filter(|text| !self.holds && !text.contains(char::is_control));
        if let Some(words) = words {
            let field = field(on);
            if self.field != field {
                *self = Written {
                    field,
                    ..Written::default()
                };
            }
            self.text += words;
        } else if breaks_the_line(cmd) {
            self.text += "\n";
        } else if cmd.acts() && !matches!(cmd.verb, Verb::Scroll { .. } | Verb::Copy(_)) {
            self.text.clear();
        }
    }

    /// What stands there when it is sent from `on`, a field or a button. `None`: nobody knows it.
    pub fn sent_from(&self, on: Option<&Element>, by_return: bool) -> Option<&str> {
        let (app, kind) = field(on);
        let is_there = app == self.field.0 && (!by_return || kind == self.field.1);
        let is_known = on.is_none() || self.field.0.is_empty() || is_there;
        (is_known && !self.holds && !self.text.trim().is_empty()).then_some(&*self.text)
    }
}

fn field(on: Option<&Element>) -> (String, String) {
    on.map(|on| (on.app.clone(), on.role.clone())).unwrap_or_default()
}

/// In a chat, where Return alone sends.
fn breaks_the_line(cmd: &Command) -> bool {
    matches!(cmd.keys(), ["shift" | "option", "return"])
}

#[cfg(test)]
mod tests {
    use dardo_lines::testing::{element, line};

    use super::*;

    /// What Return would send then in the chat, and what the button beside it would.
    fn after(lines: &[&str]) -> (Option<String>, Option<String>) {
        let mut written = Written::default();
        let chat = of("org.example.chat", "AXTextArea");
        for text in lines {
            let (text, on) = match text.strip_prefix("search: ") {
                Some(text) => (text, of("org.example.chat", "AXTextField")),
                None => (*text, chat.clone()),
            };
            written.follow(&line(text), Some(&on));
        }
        let button = of("org.example.chat", "AXButton");
        let sent = |on: &Element, by_return| written.sent_from(Some(on), by_return).map(String::from);
        (sent(&chat, true), sent(&button, false))
    }

    fn of(app: &str, role: &str) -> Element {
        Element {
            app: app.into(),
            ..element(role, "Message")
        }
    }

    #[test]
    fn what_was_typed_into_the_field_is_known() {
        for lines in [
            &["type \"How is it going?\""][..],
            &["type \"How is\"", "wait 200", "type \" it going?\""],
            &["type \"Hello\"", "press enter", "type \"How is it going?\""],
            &[
                "search: type \"Ada\"",
                "press enter",
                "click 5 5",
                "type \"How is it going?\"",
            ],
            // The app has given the keys to the chat by itself.
            &["search: type \"Ada\"", "type \"How is it going?\""],
            &["type \"How is it going?\"", "scroll 5 5 down", "say \"One moment\""],
        ] {
            let known = Some("How is it going?".to_owned());
            assert_eq!(after(lines), (known.clone(), known), "{lines:?}");
        }
        let two = after(&["type \"How\"", "press shift+enter", "type \"is it going?\""]);
        assert_eq!(two.0.as_deref(), Some("How\nis it going?"));
    }

    #[test]
    fn nobody_knows_it_once_anything_else_has_happened() {
        for lines in [
            &[][..],
            &["press cmd+v"],
            &["click 5 5"],
            &["type \"How is it going?\"", "click 90 90"],
            &["type \"How is it going?\"", "press cmd+v"],
            &["type \"How is it going?\"", "press cmd+a"],
            &["type \"How is it going?\"", "press tab"],
            &["type \"How is it going?\"", "press backspace"],
            &["type \"How is it going?\"", "press enter"],
            &["type \"How is it going?\"", "drag 5 5 90 90"],
            &["type \"How is it going?\"", "open \"Chat\""],
            &["type \"How is it going?\"", "choose \"Edit > Paste\""],
            &["hold cmd", "type \"v\""],
        ] {
            assert_eq!(after(lines), (None, None), "{lines:?}");
        }
    }

    #[test]
    fn it_is_sent_only_from_where_it_stands() {
        let mut written = Written::default();
        written.follow(&line("type \"Hello\""), Some(&of("org.example.chat", "AXTextArea")));
        let sent = |app: &str, role: &str, by_return| written.sent_from(Some(&of(app, role)), by_return).is_some();
        assert!(sent("org.example.chat", "AXTextArea", true) && sent("org.example.chat", "AXButton", false));
        assert!(
            !sent("org.example.chat", "AXTextField", true),
            "a search has the keys by now"
        );
        assert!(!sent("org.example.other", "AXTextArea", true) && !sent("org.example.other", "AXButton", false));
        // Where no app says what has the keys, only the picture can tell.
        assert!(written.sent_from(None, true).is_some());
        let mut nowhere = Written::default();
        nowhere.follow(&line("type \"Hello\""), None);
        assert!(nowhere.sent_from(None, true).is_some());
    }
}

//! What is pressed while they still talk: a field to write in, by its number in the list, which gets the caret. All else
//! waits: every button, link, tab, box, menu and switch, whatever it is called, for a name is all that anybody knows of
//! what it does. So does a row: it gets the keys as well, in some lists it opens, and a choice of many is gone after it. And
//! so does a click on a place: what lies there can copy, or take away what is marked, or belong to a window behind.

use std::sync::Arc;

use dardo_lines::Element;
use dardo_text::text::lower;

use crate::fields::{hides, is_called_a_chat, is_text_input, keeps_return, return_may_send, takes_requests};

/// A field of it is the name of a file, and one that is pressed twice is there to be changed.
const FINDER: &str = "com.apple.finder";

/// All of them are fields to write in, and the caret goes there without anybody else hearing of it.
pub(super) fn puts_the_caret(on: &[Arc<Element>]) -> bool {
    // A password is theirs to write.
    let is_one = |on: &Arc<Element>| takes_the_caret(on) && !hides(on) && is_theirs_alone(on);
    !on.is_empty() && on.iter().all(is_one)
}

/// It is a field, and its app says nothing against that. The one of Siri takes requests as well.
pub(super) fn takes_the_caret(field: &Element) -> bool {
    is_text_input(field) && field.takes_text != Some(false) && !field.is_disabled && !takes_requests(field)
}

/// In a chat the caret alone can tell the other side that the message was read, and in a terminal the program in it hears of
/// it.
fn is_theirs_alone(field: &Element) -> bool {
    if field.app().is_some_and(|app| lower(app) == FINDER) {
        return false;
    }
    match keeps_return(field) {
        // Many a chat has no name, or one in a language that no list here has. So it has to be known that a Return sends
        // nothing there.
        true => !return_may_send(field, true),
        // Not what is around it: the subject of a mail stands in a window called "New Message".
        false => !is_called_a_chat(field),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::element;

    const CHROME: &str = "com.google.Chrome";
    const SAFARI: &str = "com.apple.Safari";

    fn of(app: &str, role: &str, title: &str) -> Element {
        Element {
            app: app.into(),
            ..element(role, title)
        }
    }

    fn all(on: &[&Element]) -> Vec<Arc<Element>> {
        on.iter().map(|on| Arc::new((*on).clone())).collect()
    }

    #[test]
    fn a_field_to_write_in_gets_the_caret() {
        let from = || of(SAFARI, "AXTextField", "From");
        for field in [
            from(),
            of(SAFARI, "AXSearchField", "Search"),
            of(SAFARI, "AXComboBox", "To"),
            // Nobody has to know its app for that, nor what is written there.
            of("", "AXTextField", "From"),
            Element {
                value: "Bern".into(),
                ..from()
            },
            // Of many lines, where a Return only begins another one.
            of("com.apple.Notes", "AXTextArea", "Note"),
            of(CHROME, "AXTextArea", "Message Body"),
            Element {
                takes_text: Some(true),
                ..of("com.apple.iWork.Pages", "AXWebArea", "")
            },
        ] {
            assert!(puts_the_caret(&all(&[&field])), "{field:?}");
            assert!(puts_the_caret(&all(&[&field, &from()])), "{field:?}");
        }
        for other in [
            of(SAFARI, "AXButton", "From"),
            of(SAFARI, "AXWebArea", "Timetable"),
            of(SAFARI, "AXSecureTextField", "Password"),
            // Its page shows what is in it.
            of(SAFARI, "AXTextField", "Password"),
            of(SAFARI, "AXTextField", "Card number"),
            of("com.apple.campo", "AXTextField", "Search"),
            // It is the name of a file.
            of("com.apple.finder", "AXTextField", ""),
            // A row is only chosen, and gets the keys all the same.
            of("com.apple.finder", "AXRow", "Bread.pdf"),
            of("com.apple.Notes", "AXCell", "Trains in May"),
            Element {
                takes_text: Some(false),
                ..from()
            },
            Element {
                is_disabled: true,
                ..from()
            },
        ] {
            assert!(!puts_the_caret(&all(&[&other])), "{other:?}");
            assert!(!puts_the_caret(&all(&[&from(), &other])), "{other:?}");
        }
        assert!(!puts_the_caret(&[]));
    }

    #[test]
    fn a_field_of_many_lines_gets_it_only_where_a_return_sends_nothing() {
        for (app, title) in [
            ("net.whatsapp.WhatsApp", "Write a message"),
            // In a language that no list here has, or without a name.
            (CHROME, "Messaggio"),
            ("com.example.chat", ""),
            (CHROME, "Comment"),
            ("com.apple.Notes", "Ask anything"),
            ("com.apple.Terminal", ""),
        ] {
            let field = of(app, "AXTextArea", title);
            assert!(!puts_the_caret(&all(&[&field])), "{field:?}");
        }
    }

    #[test]
    fn a_field_of_one_line_is_a_chat_by_its_own_name() {
        let in_a_window = |window: &str, title: &str| Element {
            dialog: window.into(),
            ..of(CHROME, "AXTextField", title)
        };
        for (field, is_one) in [
            (of("com.apple.MobileSMS", "AXTextField", "iMessage"), true),
            (of(CHROME, "AXTextField", "Write a comment"), true),
            (of(CHROME, "AXTextField", "Escribe un mensaje"), true),
            (of(CHROME, "AXTextField", "Scrivi un messaggio"), true),
            (of(CHROME, "AXTextField", "メッセージを入力"), true),
            (of(CHROME, "AXTextField", "Ask anything"), true),
            (
                Element {
                    id: "chat_input".into(),
                    ..of(CHROME, "AXTextField", "")
                },
                true,
            ),
            // Only the window around it says so, or it is another word.
            (in_a_window("New Message", "Subject"), false),
            (of(CHROME, "AXTextField", "Postcode"), false),
            (of(CHROME, "AXSearchField", "Search posts"), false),
            (of(CHROME, "AXTextField", "Departure terminal"), false),
        ] {
            assert_eq!(!puts_the_caret(&all(&[&field])), is_one, "{field:?}");
        }
    }
}

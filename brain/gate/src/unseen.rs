//! A press on what nobody can name: a button that is only a picture, a page that is still loading, whatever has the keys
//! where no app says so. Nearly always it does nothing of note, and nobody is asked about each. It sends something where
//! something is there to go out, and only that can tell one from the other.

use std::slice;

use dardo_lines::{Command, Element};

use crate::fields::{is_mail, is_place, is_terminal, keeps_return, reads_like_a_chat};
use crate::one_yes::{is_begun, is_send, may_send_unseen, says_what_it_is, takes_a_message};

/// What is written, and could go out by a button.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stands {
    /// Or it is in a terminal: no button runs it.
    #[default]
    Nothing,
    /// In a form, which has one button for all of its fields.
    Text,
    /// For somebody, or nobody knows where it is.
    Message,
}

impl Stands {
    /// Once something is written into this field. `None`: nobody knows it.
    pub(crate) fn into(field: Option<&Element>) -> Stands {
        // A box for many lines need not say who reads it.
        let is_for_nobody = |field: &Element| !is_for_somebody(field) && !keeps_return(field);
        match field {
            Some(field) if is_terminal(field) => Stands::Nothing,
            Some(field) if is_for_nobody(field) => Stands::Text,
            _ => Stands::Message,
        }
    }
}

/// Nobody can say what this line presses. `on`: what its app says of that, if it does.
pub(crate) fn is_unseen(cmd: &Command, on: Option<&Element>) -> bool {
    may_send_unseen(cmd, on) || cmd.presses_return() && !on.is_some_and(says_what_has_the_keys)
}

/// A window or a page says nothing of what gets a key, unless it says whether it takes text.
pub(crate) fn says_what_has_the_keys(on: &Element) -> bool {
    match is_place(on) {
        true => on.takes_text.is_some(),
        false => says_what_it_is(on),
    }
}

/// Whether such a press may send something in the window that shows this. Where they asked for that (`is_wanted`) a
/// message that is open is enough, for a photo needs no words, and so is any text. Else it takes a message that somebody
/// has begun to write: every page has a field.
pub(crate) fn may_go_out(listed: &[Element], is_wanted: bool) -> bool {
    let is_there = |field: &Element| {
        let is_begun = is_begun(slice::from_ref(field));
        match is_wanted {
            true => is_begun || Stands::into(Some(field)) == Stands::Message,
            false => is_begun && is_for_somebody(field),
        }
    };
    let mut fields = listed.iter().filter(|on| takes_a_message(on) && !is_terminal(on));
    let sends = |on: &Element| on.kind() == "button" && !on.is_disabled && is_send(on);
    fields.any(is_there) || is_wanted && listed.iter().any(sends)
}

/// What is written there is for somebody, as the field or what is around it says.
fn is_for_somebody(field: &Element) -> bool {
    reads_like_a_chat(field) || is_mail(field)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{element, line};

    #[test]
    fn what_a_text_waits_for_goes_by_its_field() {
        for (role, name, stands) in [
            ("AXTextArea", "Message to Ana", Stands::Message),
            ("AXTextField", "Write a reply", Stands::Message),
            ("AXTextArea", "", Stands::Message),
            ("AXTextField", "First name", Stands::Text),
            ("AXTextArea", "Terminal 1, zsh", Stands::Nothing),
        ] {
            assert_eq!(Stands::into(Some(&element(role, name))), stands, "{role} {name}");
        }
        assert_eq!(Stands::into(None), Stands::Message);
    }

    #[test]
    fn a_line_is_unseen_when_nothing_says_what_it_presses() {
        let page = |takes_text| Element {
            takes_text,
            ..element("AXWebArea", "Slides")
        };
        for (text, on, is_so) in [
            ("click 5 5", None, true),
            ("double 5 5", Some(element("AXButton", "")), true),
            ("click 5 5", Some(element("AXButton", "Arrow up")), true),
            ("press space", None, true),
            ("press return", None, true),
            ("type \"hello\\n\"", None, true),
            ("press return", Some(page(None)), true),
            ("press return", Some(page(Some(false))), false),
            ("press return", Some(element("AXRow", "Ana")), false),
            ("press return", Some(element("AXTextArea", "")), false),
            ("click 5 5", Some(element("AXButton", "Send")), false),
            ("click 5 5", Some(element("AXLink", "Theatre")), false),
            ("type \"hello\"", None, false),
            ("press delete", None, false),
            ("scroll 5 5 down 3", None, false),
        ] {
            assert_eq!(is_unseen(&line(text), on.as_ref()), is_so, "{text} on {on:?}");
        }
    }

    #[test]
    fn a_window_says_whether_something_could_go_out() {
        let field = |role: &str, name: &str, value: &str| Element {
            value: value.into(),
            ..element(role, name)
        };
        let grey = Element {
            is_disabled: true,
            ..element("AXButton", "Send")
        };
        // Whether it may, once they asked to send something and when they did not.
        for (shown, wanted, unwanted) in [
            (field("AXTextArea", "Message to Ana", "I am late"), true, true),
            (field("AXTextArea", "Message to Ana", ""), true, false),
            (field("AXTextField", "First name", "Ada"), true, false),
            (field("AXTextField", "First name", ""), false, false),
            (field("AXTextField", "Search", "Ada"), false, false),
            (field("AXTextArea", "Terminal 1, zsh", "$ ls"), false, false),
            (field("AXStaticText", "Message", "I am late"), false, false),
            (element("AXButton", "Send"), true, false),
            (element("AXLink", "Send"), false, false),
            (grey, false, false),
        ] {
            let listed = [element("AXLink", "Theatre"), shown];
            let may = [true, false].map(|is_wanted| may_go_out(&listed, is_wanted));
            assert_eq!(may, [wanted, unwanted], "{listed:?}");
        }
        assert!(!may_go_out(&[], true));
    }
}

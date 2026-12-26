//! Where a text may be seen growing while they still dictate it: in a note or a document, and in a mail that is being
//! written. Whoever types that reads the field itself, right before, and takes it back itself, so here only the kind of
//! field counts, and the text. Everything else that is typed waits until they have finished: see [`super::of_line`].

use std::sync::Arc;

use dardo_kernel::redact::holds_a_secret;
use dardo_lines::Element;
use dardo_text::text::{lower, strip};

use super::presses::takes_the_caret;
use super::{Grows, Seen};
use crate::fields::{
    DOCUMENT_APPS, hides, is_address_bar, is_mail_body, is_search, is_terminal, keeps_return, reads_like_a_chat,
    takes_answers,
};

/// Programs for mail, by their ids in small letters. On a page a field can be called like the text of a mail and be a chat,
/// where the other side reads each letter.
const FOR_MAIL: [&str; 2] = ["com.apple.mail", "com.microsoft.outlook"];

/// It has documents, and a box for an assistant beside them that is a field like any other.
const WITH_AN_ASSISTANT: &str = "md.obsidian";

/// What a field is, as far as that says what becomes of a text in it.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// What is in it is for nobody to see.
    Hides,
    Terminal,
    /// Also the address of a browser.
    Search,
    Document,
    /// The text of a mail that is being written.
    Body,
    /// The rest of such a mail, a chat, a form, or a page that others have open.
    Shared,
    /// It is no field, or one of which nobody knows more.
    Unknown,
}

fn kind(field: &Element) -> Kind {
    match () {
        () if hides(field) => Kind::Hides,
        () if is_terminal(field) => Kind::Terminal,
        () if !takes_the_caret(field) => Kind::Unknown,
        () if is_text_of_a_mail(field) => Kind::Body,
        () if is_document(field) => Kind::Document,
        () if is_address_bar(field) || is_search(field) => Kind::Search,
        () if takes_answers(field) => Kind::Shared,
        () => Kind::Unknown,
    }
}

/// A part of a text that appears where they dictate it. It can have lines: in such a field a new one sends nothing. Any
/// other sign that is a key does something: a tab goes on to the next field, and one takes back what stands there.
pub(super) fn grows(text: &str, seen: &Seen) -> bool {
    let is_there = |field: &Arc<Element>| matches!(kind(field), Kind::Document | Kind::Body);
    let begins = seen.held.is_empty() && !seen.on.is_empty() && seen.on.iter().all(is_there);
    let is_written = text.chars().all(|c| c == '\n' || !c.is_control());
    begins && is_written && !calls_somebody(text) && !holds_a_secret(text)
}

/// Where a text may appear bit by bit while they still dictate it. For a developer it says why not.
pub fn may_grow(field: &Element) -> Grows {
    let why_not = match kind(field) {
        Kind::Document | Kind::Body if is_empty(field) => return Grows::Here,
        Kind::Document | Kind::Body => "something stands there",
        Kind::Search => "it searches or goes there while one writes",
        Kind::Shared => "somebody may see it being written",
        Kind::Terminal => "a terminal",
        Kind::Hides => "it hides what is in it",
        Kind::Unknown => "nobody knows what happens there",
    };
    Grows::OutOfSight(why_not)
}

fn is_in(field: &Element, apps: &[&str]) -> bool {
    field.app().is_some_and(|app| apps.contains(&lower(app).as_str()))
}

/// By its program. Its name only says that it is no box for an assistant beside the mail.
fn is_text_of_a_mail(field: &Element) -> bool {
    let is_that = || is_mail_body(field) || !reads_like_a_chat(field);
    is_in(field, &FOR_MAIL) && keeps_return(field) && is_that()
}

/// Not in a code editor: that saves by itself, and other programs run what was saved.
fn is_document(field: &Element) -> bool {
    let is_there = is_in(field, DOCUMENT_APPS) && !is_in(field, &[WITH_AN_ASSISTANT]);
    is_there && keeps_return(field) && !reads_like_a_chat(field)
}

/// As far as its app tells. One of which nobody was told what stands there looks the same: whoever asks has to have looked.
fn is_empty(field: &Element) -> bool {
    field.hidden.is_none() && strip(&field.value).is_empty()
}

/// A word of it begins with "@". In a shared note, or in Outlook, that tells whoever is called so. Only behind a letter or
/// a digit of an address it does not: in Chinese no space stands before a name.
fn calls_somebody(text: &str) -> bool {
    let is_in_an_address = |at: usize| text[..at].ends_with(|c: char| c.is_ascii_alphanumeric());
    text.match_indices(['@', '＠']).any(|(at, _)| !is_in_an_address(at))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Held;
    use crate::testing::{element, seen};

    const CHROME: &str = "com.google.Chrome";
    const MAIL: &str = "com.apple.mail";
    const NOTES: &str = "com.apple.Notes";

    fn of(app: &str, role: &str, title: &str) -> Element {
        Element {
            app: app.into(),
            ..element(role, title)
        }
    }

    fn holding(value: &str, field: Element) -> Element {
        Element {
            value: value.into(),
            ..field
        }
    }

    fn note() -> Element {
        of(NOTES, "AXTextArea", "Note")
    }

    fn body() -> Element {
        Element {
            takes_text: Some(true),
            ..of(MAIL, "AXWebArea", "message body")
        }
    }

    fn grows_in(text: &str, on: &[&Element]) -> bool {
        let on: Vec<Arc<Element>> = on.iter().map(|on| Arc::new((*on).clone())).collect();
        grows(text, &seen(&on, &Held::default()))
    }

    #[test]
    fn a_text_grows_where_half_of_it_does_no_harm() {
        const SEEN: &str = "somebody may see it being written";
        const SEARCHES: &str = "it searches or goes there while one writes";
        const NOBODY_KNOWS: &str = "nobody knows what happens there";
        for (field, why_not) in [
            (note(), None),
            (body(), None),
            // The name of a field says nothing more in a program for mail.
            (of("com.microsoft.Outlook", "AXTextArea", "Message body"), None),
            (of("com.microsoft.Outlook", "AXTextArea", ""), None),
            (holding("Flour", note()), Some("something stands there")),
            (holding("Dear Ana", body()), Some("something stands there")),
            (of("net.whatsapp.WhatsApp", "AXTextArea", "Write a message"), Some(SEEN)),
            (of(NOTES, "AXTextArea", "Ask anything"), Some(SEEN)),
            (of("com.microsoft.Outlook", "AXTextArea", "Ask Copilot"), Some(SEEN)),
            // A chat on a page can call its field so.
            (of(CHROME, "AXTextArea", "Message Body"), Some(SEEN)),
            (of(CHROME, "AXTextField", "Name"), Some(SEEN)),
            (of(CHROME, "AXTextArea", "Report"), Some(SEEN)),
            (of(MAIL, "AXTextField", "To:"), Some(SEEN)),
            (of(MAIL, "AXTextField", "Subject:"), Some(SEEN)),
            (of(CHROME, "AXTextField", "Search messages"), Some(SEARCHES)),
            (of(CHROME, "AXTextField", "Address and search bar"), Some(SEARCHES)),
            (of("com.apple.Terminal", "AXTextArea", ""), Some("a terminal")),
            (of(CHROME, "AXSecureTextField", ""), Some("it hides what is in it")),
            (of(CHROME, "AXTextField", "Card number"), Some("it hides what is in it")),
            (of(NOTES, "AXButton", "New Note"), Some(NOBODY_KNOWS)),
            (of("com.apple.campo", "AXTextField", "Search"), Some(NOBODY_KNOWS)),
            (of("md.obsidian", "AXTextArea", "Trains"), Some(NOBODY_KNOWS)),
            (
                of("com.microsoft.VSCode", "AXTextArea", "Editor content"),
                Some(NOBODY_KNOWS),
            ),
        ] {
            let grows = why_not.map_or(Grows::Here, Grows::OutOfSight);
            assert_eq!(may_grow(&field), grows, "{field:?}");
            // Whoever types it has seen itself what stands there, so that says nothing against it.
            let is_for_a_text = matches!(kind(&field), Kind::Document | Kind::Body);
            assert_eq!(grows_in("Milk", &[&field]), is_for_a_text, "{field:?}");
        }
    }

    #[test]
    fn a_text_that_does_more_than_stand_there_does_not_grow() {
        for (text, grows) in [
            ("The train leaves at nine", true),
            ("The train leaves at nine.\nPlatform four", true),
            ("write to theo@example.org", true),
            // It tells whoever is called so.
            ("@Theo look at this", false),
            ("look at this, @Theo", false),
            ("look at this (@Theo)", false),
            ("＠Theo", false),
            ("明日の電車@Theo", false),
            ("@", false),
            // It goes to the next field, takes letters back, or ends a program.
            ("Train\tnine", false),
            ("\u{8}\u{8}", false),
            ("Train\r", false),
            ("\u{3}", false),
            ("my password is hunter2", false),
        ] {
            for field in [note(), body()] {
                assert_eq!(grows_in(text, &[&field]), grows, "{text:?} in {field:?}");
            }
        }
        // All that may have the keys has to be one.
        assert!(!grows_in("Milk", &[&note(), &of(CHROME, "AXTextField", "Name")]));
        assert!(!grows_in("Milk", &[]));
    }
}

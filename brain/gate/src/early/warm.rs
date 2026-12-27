//! What only these rules need is built here. That takes a moment, and whoever does not let Dardo begin while they still
//! talk never needs it, so it is no part of [`crate::warm`].

use std::sync::Arc;

use dardo_lines::{Command, Element, Verb};

use super::presses::puts_the_caret;
use super::{Seen, may_grow, of_line, of_words};
use crate::keys::Held;

/// Asks whether an app and a page may go out while they still talk, of a field of each kind that has patterns of its own
/// whether it gets the caret and whether a text may grow there, and whether a step may be tried. So the first line finds
/// them there. For a thread of its own, once, when somebody begins to work like that.
pub fn warm() {
    // With a code, the number of a line and a long word in it, a text is looked at more closely for a secret.
    const TEXT: &str = "look at the international code in line 120";
    let held = Held::default();
    let ask = |verb: Verb, on: &[Arc<Element>]| {
        let seen = Seen {
            on,
            app: None,
            held: &held,
            before: &[],
            said: "open the night trains",
        };
        of_line(&Command::new(verb), &seen)
    };
    for name in [
        "Notes",
        // A site that is known, with words that reach every pattern that looks for a secret, and one that is not.
        "https://www.google.com/search?q=documentation+of+the+code+in+line+120",
        "https://example.org/blog/the-night-trains-of-europe",
    ] {
        let name = name.to_owned();
        ask(Verb::Open { name, to_read: false }, &[]);
    }
    for (role, title, app) in [
        ("AXSearchField", "Search", "com.apple.finder"),
        ("AXTextArea", "Note", "com.apple.notes"),
        ("AXTextArea", "Comment", "com.google.chrome"),
        ("AXTextArea", "Editor content", "com.microsoft.vscode"),
        ("AXTextField", "Subject", "com.apple.mail"),
    ] {
        let field = Arc::new(Element {
            role: role.into(),
            title: title.into(),
            app: app.into(),
            ..Element::default()
        });
        may_grow(&field);
        let field = [field];
        puts_the_caret(&field);
        ask(Verb::Type(TEXT.into()), &field);
    }
    // One that waits, and one that may be tried.
    for step in ["if it is there then press send", "open the mail"] {
        of_words("open the mail and send it", step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linear::BUILT;
    use crate::testing::{element, line_on, seen};

    /// It notices what is missing when it runs alone: the other tests build the patterns, too.
    #[test]
    fn the_first_line_that_begins_early_finds_the_patterns_there() {
        crate::warm();
        warm();
        let built = BUILT.get();
        for (text, role, title, app) in [
            ("open \"Correo\"", "AXWebArea", "Horario", "com.apple.Safari"),
            ("open \"~/trenes/plan.pdf\"", "AXWebArea", "Horario", "com.apple.Safari"),
            (
                "open \"https://es.wikipedia.org/wiki/Tren_nocturno#Historia\"",
                "AXWebArea",
                "",
                "com.apple.Safari",
            ),
            (
                "open \"https://duckduckgo.com/?q=recetas+de+arroz\"",
                "AXWebArea",
                "",
                "com.apple.Safari",
            ),
            (
                "open \"https://example.org/blog/como-cancelar-un-viaje-en-tren\" to read",
                "AXWebArea",
                "",
                "com.apple.Safari",
            ),
            ("press cmd+n", "AXTextArea", "Nota", "com.apple.Notes"),
            ("press #1", "AXTextField", "Contraseña", "com.apple.Safari"),
            ("press #1", "AXTextField", "Destino", "com.apple.Safari"),
            ("press #1", "AXButton", "Eliminar", "com.apple.mail"),
            ("press #1", "AXTextArea", "Escribe un mensaje", "net.whatsapp.WhatsApp"),
            ("press #1", "AXTextArea", "Nota", "com.apple.Notes"),
            ("open \"Llama a la estación\"", "AXWebArea", "", "com.apple.Safari"),
            ("type \"llego tarde\"", "AXSearchField", "Buscar", "com.apple.Notes"),
            ("type \"llego tarde\"", "AXTextArea", "Nota", "com.apple.Notes"),
            ("type \"llego tarde\"", "AXTextField", "Asunto:", "com.apple.mail"),
            ("type \"llego tarde\"", "AXTextField", "Buscar", "com.apple.Safari"),
            ("type \"llego tarde\"", "AXTextArea", "Mensaje", "net.whatsapp.WhatsApp"),
            ("type \"llego tarde\"", "AXTextArea", "Editor", "com.apple.dt.Xcode"),
        ] {
            let field = Arc::new(Element {
                app: app.into(),
                ..element(role, title)
            });
            may_grow(&field);
            of_line(&line_on(text, &field), &seen(&[field], &Held::default()));
        }
        for step in ["pulsa enviar", "wenn sie da ist, lösch die Notiz", "メモを開いて"] {
            of_words("Abre el correo.", step);
        }
        assert_eq!(BUILT.get(), built);
    }
}

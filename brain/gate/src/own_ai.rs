//! The chats with an AI that nobody but the user reads, as far as a page can tell.
//!
//! A page calls itself, its fields and its buttons what it likes, so none of these says whose it is. Its address does, as
//! the browser gives it. It has to be one where a chat with that AI begins or goes on that nobody else reads: not one of
//! a project, of a group or of a shared chat, and not one of a GPT that somebody else made and that may act outside. In
//! the field has to stand what Dardo wrote and nothing else, since a link can open a chat with a text already in it. And
//! the box around that field holds only what is always there: no file, and nobody who was called into the chat.
//!
//! What nobody here knows is not private. A name that is missing below costs them one question, as before.

use std::sync::LazyLock;

use dardo_lines::{Element, Page};
use regex::Regex;
use url::Position;

use crate::early::address::public;
use crate::linear::build;
use crate::own_words::{Calls, is_only_text, words};
use crate::spoken::plain;

/// An AI that people talk to in a browser.
struct Table {
    /// What people call it and what is written of that by ear, as a pattern of plain words.
    names: &'static str,
    host: &'static str,
    /// All that may stand behind the host.
    pages: &'static str,
    /// What its page calls the field of a chat, for nobody to see.
    ids: &'static [&'static str],
    /// What people are told that this field is, or what it shows while it is empty.
    fields: &'static str,
}

/// A chat of ChatGPT that goes on (`/c/…`) is not here: in the plan of a company whoever got its link may read what comes
/// later, too. Nor is one of Grok, whose makers do not say what such a link shows. Those of Claude and of Gemini say that
/// theirs shows what was there by then, and those of Claude that nobody reads the chats of others in a project of a team.
///
/// The names are of December 2026: what Chrome and Safari told of these pages with nobody signed in, and what at least two
/// public programs look for in the page of somebody who is, which nobody has looked at from here. One is enough for the
/// button that opens the choice of a microphone, since that says nothing of who reads the chat. Grok shows more to who is
/// signed in than is known here, and Copilot has no names at all, so there it asks.
const TABLE: [Table; 4] = [
    Table {
        names: "chat ?g ?p ?t|gpt",
        host: "chatgpt.com",
        pages: r"/(?:\?temporary-chat=true)?",
        ids: &["prompt-textarea", "mobile-composer-prompt"],
        fields: "(?:chat with|message|ask) chatgpt|(?:chat con|preguntale a) chatgpt",
    },
    Table {
        names: "claude",
        host: "claude.ai",
        pages: "/new|/chat/[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}",
        ids: &[],
        fields: "write your prompt to claude",
    },
    Table {
        names: "geminis?",
        host: "gemini.google.com",
        // One of a Gem or of a notebook has another address. The number is that of their account.
        pages: r"(?:/u/\d)?/app(?:/[0-9a-f]{12,20})?",
        ids: &[],
        fields: "ask gemini|enter a prompt (?:here|for gemini)|pregunta a gemini|introduce una peticion para gemini",
    },
    Table {
        names: "gro[ck]k?",
        host: "grok.com",
        pages: "/",
        ids: &[],
        fields: "ask grok anything|message grok",
    },
];

/// One of them with its patterns ready.
pub(crate) struct Ai {
    /// Its names among those of the others.
    pub calls: Calls,
    host: &'static str,
    pages: Regex,
    ids: &'static [&'static str],
    fields: Regex,
}

pub(crate) static AIS: LazyLock<Vec<Ai>> = LazyLock::new(|| {
    let names = TABLE.each_ref().map(|ai| ai.names);
    let whole = |pattern: &str| build(&format!("^(?:{pattern})$"));
    let ready = |ai: &Table| Ai {
        calls: Calls::new(ai.names, &names),
        host: ai.host,
        pages: whole(ai.pages),
        ids: ai.ids,
        fields: whole(ai.fields),
    };
    TABLE.iter().map(ready).collect()
});

/// What stands beside the field at all times, by its whole name.
static IS_ALWAYS_THERE: LazyLock<Regex> = LazyLock::new(|| {
    build(concat!(
        r"^(?:add files and more|add files, connectors, and more|add files, skills, and connectors|attach|",
        r"anadir archivos y mas|open input menu to select tools and upload types|upload (?:&|and) tools|",
        r"subidas y herramientas|microphone|dictation options)$",
    ))
});

/// The list of its models, by the name of that list or of the model that is chosen.
static IS_ITS_MODEL: LazyLock<Regex> = LazyLock::new(|| {
    build(concat!(
        r"^(?:model select|select chatgpt model|(?:selected )?model: [\w .-]+|",
        r"open mode picker(?:, currently [\w .-]+)?|abrir selector de modo(?:, actualmente [\w .-]+)?|",
        r"instant|thinking|medium|high|extra high|pro)$",
    ))
});

/// What sends it. A page has other buttons that send, such as "Share".
static SENDS: LazyLock<Regex> =
    LazyLock::new(|| build(r"^(?:(?:send|submit)(?: message| prompt)?|enviar(?: mensaje)?)$"));

/// The last things in the box, also while there is nothing to send yet. Some say with which keys.
static HEARS: LazyLock<Regex> = LazyLock::new(|| {
    build(concat!(
        r"^(?:dictate|(?:start )?dictation|dictar|iniciar dictado|press and hold to record|",
        r"(?:use|enter) voice mode|start voice(?: mode)?|iniciar el modo voz)(?: \([^()]{1,16}\))?$",
    ))
});

/// A file that was put there, or the button that takes it away. Some pages may show it beside the box and not in it.
static IS_A_FILE: LazyLock<Regex> = LazyLock::new(|| {
    build(concat!(
        r"^(?:remove|delete|quitar|eliminar) |",
        r"\.(?:pdf|docx?|xlsx?|pptx?|csv|txt|md|zip|png|jpe?g|gif|heic|webp|mov|mp4|mp3|m4a|wav)\b",
    ))
});

/// That others read what is written there, as a page would say it beside the box.
static IS_FOR_OTHERS: LazyLock<Regex> = LazyLock::new(|| {
    build(concat!(
        r"\b(?:shared with|visible to|group chat|(?:anyone|everyone) (?:at|in|with)|",
        r"(?:others?|people|members?|admins?|team) can (?:see|read|view)|",
        r"compartid[oa]s? con|visible para|chat de grupo|cualquiera con|",
        r"(?:otros|todos|personas|miembros|equipo) pueden? (?:ver|leer))\b",
    ))
});

/// So many groups around the box are looked at for one of these.
const BESIDE: usize = 2;

/// The AI that reads what is sent from this page, where nobody else does. `written`: all that may stand in its field.
/// `button`: what is pressed for it, unless that is Return.
pub(crate) fn alone_reads(page: &Page, written: &str, button: Option<&Element>) -> Option<&'static Ai> {
    let ai = AIS.iter().find(|ai| !page.is_framed && ai.is_at(&page.address))?;
    let ends = ends_of_the_box(page).filter(|_| ai.has_field(&page.field) && ai.holds(page, written))?;
    // A page can have more than one that is called "Send".
    let is_it = |button: &Element| ends.iter().any(|end| is(end, &SENDS) && is_the_same(end, button));
    button.is_none_or(is_it).then_some(ai)
}

fn is(on: &Element, names: &Regex) -> bool {
    names.is_match(&plain(on.name()))
}

fn is_the_same(on: &Element, other: &Element) -> bool {
    let has_a_place = on.area.w > 0 && on.area.h > 0;
    has_a_place && (&on.role, on.name()) == (&other.role, other.name()) && on.area.is_where(other.area)
}

impl Ai {
    /// `address`: as the browser says it.
    fn is_at(&self, address: &str) -> bool {
        public(address).is_some_and(|url| {
            let is_its_own = url.scheme() == "https" && url.host_str() == Some(self.host);
            is_its_own && self.pages.is_match(&url[Position::BeforePath..])
        })
    }

    /// It is where one writes to it. A page has other fields, such as the one that asks what is wrong with an answer, and in
    /// a project this one is called "New chat in Garden".
    fn has_field(&self, field: &Element) -> bool {
        let is_known = |name: &str| self.fields.is_match(&plain(name));
        let is_it = match (field.title.as_str(), field.label.as_str()) {
            ("", "") => self.ids.contains(&field.id.as_str()) || is_known(&field.placeholder),
            ("", name) | (name, "") => is_known(name),
            (title, label) => is_known(title) && is_known(label),
        };
        field.role == "AXTextArea" && is_it
    }

    /// Its field holds this and nothing else.
    fn holds(&self, page: &Page, written: &str) -> bool {
        let Some(there) = page.written.as_deref().map(str::trim) else {
            return false;
        };
        match written.trim().is_empty() {
            // Some pages say of an empty field what it shows then.
            true => there.is_empty() || there == page.field.placeholder || self.fields.is_match(&plain(there)),
            false => is_only_text(there) && words(there) == words(written),
        }
    }
}

/// What people can see or hear that it is.
fn names(on: &Element) -> impl Iterator<Item = &str> {
    [&on.title, &on.label, &on.placeholder].into_iter().map(String::as_str)
}

/// The buttons at the end of the box, such as the one that sends. `None`: there is more in it than what is always there, or
/// a file beside it, or words that others read it.
fn ends_of_the_box(page: &Page) -> Option<Vec<&Element>> {
    let is_the_end = |on: &Element| match on.role.as_str() {
        "AXButton" => is(on, &SENDS) || is(on, &HEARS),
        "AXCheckBox" | "AXLink" => is(on, &HEARS),
        _ => false,
    };
    let is_known = |on: &Element| match on.role.as_str() {
        "AXStaticText" => names(&page.field).any(|name| name == on.value),
        "AXButton" | "AXPopUpButton" if is(on, &IS_ALWAYS_THERE) => true,
        "AXPopUpButton" => is(on, &IS_ITS_MODEL),
        // Around a button of that name and the choice of a microphone. What it holds is told, too.
        "AXGroup" => is(on, &HEARS),
        _ => is_the_end(on),
    };
    let mut around = page.around.iter();
    let ends = loop {
        let all = around.next()?.as_ref().filter(|all| all.iter().all(is_known))?;
        let ends: Vec<&Element> = all.iter().filter(|on| is_the_end(on)).collect();
        if !ends.is_empty() {
            break ends;
        }
    };
    let says = |on: &Element, what: &Regex| is(on, what) || what.is_match(&plain(&on.value));
    let speaks_against = |on: &Element| says(on, &IS_A_FILE) || says(on, &IS_FOR_OTHERS);
    let mut beside = around.take(BESIDE).flatten().flatten();
    (!beside.any(speaks_against)).then_some(ends)
}

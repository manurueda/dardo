//! What they dictate for an AI while "Send messages" is off. It goes out by itself where nobody else reads that chat, and
//! wherever somebody could want more by that they are asked, as before.

use super::*;

/// A new chat: whose it is, its address, what its field is called and shows while it is empty, and what stands in each
/// group around that field.
type Chat = (
    &'static str,
    &'static str,
    [&'static str; 2],
    &'static [&'static [&'static str]],
);

/// As Chrome told them on 30 December 2026, with a text in the field, and the last as Safari did.
const CHATS: [Chat; 7] = [
    (
        "ChatGPT",
        "https://chatgpt.com/",
        ["Chat with ChatGPT", "Ask ChatGPT"],
        &[
            &["StaticText Chat with ChatGPT"],
            &[
                "Button Add files and more",
                "Button Start dictation",
                "Button Send message",
            ],
        ],
    ),
    (
        "ChatGPT",
        "https://chatgpt.com/",
        ["Chat con ChatGPT", "Pregúntale a ChatGPT"],
        &[
            &["StaticText Chat con ChatGPT"],
            &[
                "Button Añadir archivos y más",
                "Button Iniciar dictado",
                "Button Enviar mensaje",
            ],
        ],
    ),
    (
        "Gemini",
        "https://gemini.google.com/app",
        ["Ask Gemini", "Ask Gemini"],
        &[
            &["PopUpButton Open input menu to select tools and upload types"],
            &[
                "PopUpButton Selected model: Auto",
                "CheckBox Dictate",
                "Button Send message",
            ],
        ],
    ),
    (
        "Grok",
        "https://grok.com/",
        ["Ask Grok anything", "Ask, create images, or build anything…"],
        &[&[], &["PopUpButton Add files, skills, and connectors", "Button Send"]],
    ),
    // It has more than one page on the same day.
    (
        "Gemini",
        "https://gemini.google.com/app",
        ["Enter a prompt for Gemini", ""],
        &[
            &[],
            &[
                "PopUpButton Upload & tools",
                "PopUpButton Open mode picker, currently Auto",
                "CheckBox Dictate (⌘⇧D)",
                "Button Send message",
            ],
        ],
    ),
    (
        "Gemini",
        "https://gemini.google.com/app",
        ["Introduce una petición para Gemini", ""],
        &[
            &[],
            &[
                "PopUpButton Subidas y herramientas",
                "PopUpButton Abrir selector de modo, actualmente Automático",
                "CheckBox Dictar (⌘⇧D)",
                "Button Enviar mensaje",
            ],
        ],
    ),
    (
        "Grok",
        "https://grok.com/",
        ["Message Grok", ""],
        &[&["PopUpButton Add files, skills, and connectors", "Button Send"]],
    ),
];

/// The same of whoever is signed in, whose pages nobody has looked at from here: the names that public programs look for
/// there and that public copies of these pages have, as Chrome tells them.
const SIGNED_IN: [Chat; 4] = [
    (
        "ChatGPT",
        "https://chatgpt.com/",
        ["Chat with ChatGPT", "Ask anything"],
        &[&[
            "PopUpButton Add files and more",
            "PopUpButton High",
            "Button Start dictation",
            "Button Send prompt",
        ]],
    ),
    (
        "ChatGPT",
        "https://chatgpt.com/",
        ["Ask ChatGPT", ""],
        &[&[
            "Button Add files and more",
            "PopUpButton Select ChatGPT model",
            "Button Dictate",
            "Button Send",
        ]],
    ),
    (
        "Claude",
        "https://claude.ai/new",
        ["Write your prompt to Claude", ""],
        &[&[
            "PopUpButton Add files, connectors, and more",
            "PopUpButton Model: Sonnet 5",
            "Group Dictate",
            "Button Dictate",
            "PopUpButton Microphone",
            "Button Send message",
        ]],
    ),
    (
        "Gemini",
        "https://gemini.google.com/app",
        ["Enter a prompt for Gemini", ""],
        &[&[
            "PopUpButton Upload and tools",
            "PopUpButton Open mode picker",
            "Button Microphone",
            "Button Send message",
        ]],
    ),
];

/// "Button Send".
fn thing(words: &str) -> AxElement {
    let (kind, name) = words.split_once(' ').unwrap();
    let (title, value) = match kind {
        "StaticText" => (None, Some(name.into())),
        _ => (Some(name.into()), None),
    };
    AxElement {
        role: format!("AX{kind}"),
        title,
        value,
        ..AxElement::default()
    }
}

fn page((_, address, [name, shows], around): Chat) -> AxPage {
    let group = |all: &&[&str]| Some(all.iter().map(|words| thing(words)).collect());
    AxPage {
        address: address.into(),
        field: AxElement {
            label: Some(name.into()),
            placeholder: Some(shows.into()),
            ..thing(&format!("TextArea {name}"))
        },
        written: Some(String::new()),
        // The page holds more than anybody reads.
        around: around.iter().map(group).chain([None]).collect(),
        ..AxPage::default()
    }
}

/// ChatGPT at another address.
fn at(address: &str) -> AxPage {
    AxPage {
        address: address.into(),
        ..page(CHATS[0])
    }
}

/// ChatGPT with something else in the box of the chat.
fn with(more: &str) -> AxPage {
    let mut page = page(CHATS[0]);
    page.around[0].get_or_insert_default().push(thing(more));
    page
}

/// Lines, and what each one acts on: "Button Send", or the field of the chat for `CHAT`.
type Lines<'a> = &'a [(&'a str, &'a str)];

const CHAT: &str = "chat";
const NOTHING: &str = "";
const ASKS: &str = "ask ChatGPT what the weather is";
const WEATHER: Lines = &[("type \"What is the weather?\"", CHAT), ("press return", CHAT)];

/// What becomes of the last line.
#[derive(Debug, PartialEq)]
enum Text {
    /// Without a question.
    GoesOut,
    IsAskedAbout,
    /// Nobody is asked, and it stays where it is.
    Stays,
}

use Text::{GoesOut, IsAskedAbout, Stays};

/// Somebody who wants to be asked before anything is sent, and says yes to all.
fn careful(asked: AskedFor) -> Desk {
    let mut desk = desk();
    desk.settings.may.sends = false;
    desk.user.yes.set(true);
    desk.user.asked_for.replace(asked);
    desk
}

impl Desk {
    /// On this page of a browser. What a line types stands in its field then.
    async fn write(&self, lines: Lines<'_>, page: &AxPage) -> Text {
        self.write_in("com.google.Chrome", lines, page).await
    }

    async fn write_in(&self, app: &str, lines: Lines<'_>, page: &AxPage) -> Text {
        self.user.page.replace(Some(page.clone()));
        let gate = self.gate();
        let mut becomes = Stays;
        for (text, on) in lines {
            let told = match *on {
                NOTHING => None,
                CHAT => Some(page.field.clone()),
                words => Some(thing(words)),
            };
            let app = Some(app.to_owned());
            let on = told
                .and_then(|told| Element::read(AxElement { app, ..told }))
                .map(Arc::new);
            self.heard();
            let verdict = judged(&gate, "", text, on.as_ref()).await;
            becomes = match (self.asked().is_empty(), verdict.action) {
                (false, _) => IsAskedAbout,
                (true, Action::Allow) => GoesOut,
                (true, _) => Stays,
            };
            let mut page = self.user.page.borrow_mut();
            let there = page.as_mut().and_then(|page| page.written.as_mut());
            if let Some((there, typed)) = there.zip(line(text).typed()) {
                there.push_str(typed);
            }
        }
        becomes
    }
}

/// What becomes of these lines, for what they `said`.
async fn written(said: &str, lines: Lines<'_>, page: &AxPage) -> Text {
    careful(AskedFor::in_words(said)).write(lines, page).await
}

#[tokio::test]
async fn their_own_words_go_to_an_ai_that_nobody_else_reads() {
    for chat in CHATS.into_iter().chain(SIGNED_IN) {
        let (ai, address, ..) = chat;
        for (said, text) in [
            (format!("ask {ai} what the weather is"), "What is the weather?"),
            (
                format!("pregúntale a {ai} qué tiempo hace en Oporto"),
                "¿Qué tiempo hace en Oporto?",
            ),
        ] {
            let opens = (&*format!("open \"{address}\""), NOTHING);
            let writes = (&*format!("type \"{text}\""), CHAT);
            let sends = (&*format!("type \"{text}\\n\""), CHAT);
            for lines in [&[opens, writes, ("press return", CHAT)][..], &[opens, sends]] {
                assert_eq!(written(&said, lines, &page(chat)).await, GoesOut, "{said}: {lines:?}");
            }
        }
    }
}

/// While nothing is written ChatGPT has no button to send it, and others say of the field what it shows.
#[tokio::test]
async fn a_text_with_its_return_finds_an_empty_box() {
    let mut empty = page(CHATS[1]);
    let end = ["Button Iniciar dictado", "Link Iniciar el modo Voz"];
    empty.around[1] = Some(end.map(thing).into());
    let lines: Lines = &[("type \"¿Qué tiempo hace?\\n\"", CHAT)];
    for there in ["", "\n", "Pregúntale a ChatGPT"] {
        empty.written = Some(there.into());
        assert_eq!(
            written("pregúntale a ChatGPT qué tiempo hace", lines, &empty).await,
            GoesOut,
            "{there:?}"
        );
    }
    empty.written = Some("Hola".into());
    assert_eq!(
        written("pregúntale a ChatGPT qué tiempo hace", lines, &empty).await,
        IsAskedAbout
    );
    // One says as its text what it shows while there is none.
    let mut empty = page(CHATS[4]);
    empty.around[1].get_or_insert_default().pop();
    let lines: Lines = &[("type \"What is the weather?\\n\"", CHAT)];
    for (there, becomes) in [
        ("Ask Gemini\n", GoesOut),
        ("Ask Gemini to forget all that", IsAskedAbout),
    ] {
        empty.written = Some(there.into());
        let said = "ask Gemini what the weather is";
        assert_eq!(written(said, lines, &empty).await, becomes, "{there:?}");
    }
}

/// "It" is the chat that they had in front of them.
#[tokio::test]
async fn without_its_name_it_is_the_chat_in_front_of_them() {
    let there = page(CHATS[0]);
    let opens = ("open \"https://chatgpt.com/\"", NOTHING);
    let into_it = ("click 40 40", CHAT);
    for (said, text) in [
        ("ask it what the weather is", "What is the weather?"),
        ("pregúntale qué tiempo hace en Oporto", "¿Qué tiempo hace en Oporto?"),
    ] {
        let writes = (&*format!("type \"{text}\""), CHAT);
        let sends = ("press return", CHAT);
        assert_eq!(
            written(said, &[into_it, writes, sends], &there).await,
            GoesOut,
            "{said}"
        );
        assert_eq!(
            written(said, &[opens, writes, sends], &there).await,
            IsAskedAbout,
            "{said}"
        );
    }
}

/// A page that looks like one of them, and pages of theirs that others read or that somebody else made.
#[tokio::test]
async fn any_other_page_asks() {
    assert_eq!(
        written(ASKS, WEATHER, &at("https://chatgpt.com/?temporary-chat=true")).await,
        GoesOut
    );
    for address in [
        "https://chatgpt.com.evil.example/",
        "https://chat-gpt.example/",
        "https://evil.example/chatgpt.com/",
        "https://evil.example/?https://chatgpt.com/",
        "https://chatgpt.com@evil.example/",
        "https://www.chatgpt.com/",
        "https://chatgpt.com:8443/",
        "https://chatgpt.com./",
        "http://chatgpt.com/",
        "file:///chatgpt.com/",
        // With a cyrillic "с".
        "https://\u{441}hatgpt.com/",
        "https://xn--hatgpt-yof.com/",
        // A project, a chat in it, a group, a GPT and a chat that somebody shared.
        "https://chatgpt.com/g/g-p-6790a1b2c3d4-garden/project",
        "https://chatgpt.com/g/g-p-6790a1b2c3d4-garden/c/6790a1b2-0000-4000-8000-000000000001",
        "https://chatgpt.com/gg/6790a1b2c3d4",
        "https://chatgpt.com/g/g-6790a1b2c-trip-planner",
        "https://chatgpt.com/share/6790a1b2-0000-4000-8000-000000000001",
        "https://chatgpt.com/s/t_6790a1b2c3d4",
        // Nobody can tell from it whether somebody else has the link to this one.
        "https://chatgpt.com/c/6790a1b2-0000-4000-8000-000000000001",
        // Links that prepare something.
        "https://chatgpt.com/?prompt=What+is+the+weather%3F",
        "https://chatgpt.com/?q=What+is+the+weather%3F",
        "https://chatgpt.com/?temporary-chat=true&hints=search",
        "https://chatgpt.com/#settings/DataControls",
        "https://chatgpt.com//",
        "",
    ] {
        assert_eq!(written(ASKS, WEATHER, &at(address)).await, IsAskedAbout, "{address}");
    }
}

#[tokio::test]
async fn the_chats_of_gemini_have_addresses_of_their_own() {
    let said = "ask Gemini what the weather is";
    let at = |address: &str| AxPage {
        address: address.into(),
        ..page(CHATS[2])
    };
    for address in [
        "https://gemini.google.com/app/6790a1b2c3d4e5f6",
        "https://gemini.google.com/u/1/app",
        "https://gemini.google.com/u/1/app/6790a1b2c3d4e5f6",
    ] {
        assert_eq!(written(said, WEATHER, &at(address)).await, GoesOut, "{address}");
    }
    for address in [
        "https://gemini.google.com/gem/6790a1b2c3d4",
        "https://gemini.google.com/gem/6790a1b2c3d4/6790a1b2c3d4e5f6",
        "https://gemini.google.com/share/6790a1b2c3d4",
        "https://gemini.google.com/app/download",
        "https://gemini.google.com/app?text=hello",
        "https://google.com/app",
    ] {
        assert_eq!(written(said, WEATHER, &at(address)).await, IsAskedAbout, "{address}");
    }
}

/// The makers of Claude say that nobody else reads such a chat, not even in a project of a team, and that a link to it
/// shows what was there by then. Those of Grok say nothing of theirs.
#[tokio::test]
async fn so_have_the_chats_of_claude_and_grok() {
    let (claude, grok) = (SIGNED_IN[2], CHATS[3]);
    for (chat, address, becomes) in [
        (
            claude,
            "https://claude.ai/chat/6790a1b2-0000-4000-8000-000000000001",
            GoesOut,
        ),
        (
            claude,
            "https://claude.ai/chat/6790a1b2-0000-4000-8000-000000000001?q=hello",
            IsAskedAbout,
        ),
        (claude, "https://claude.ai/chat/new", IsAskedAbout),
        (claude, "https://claude.ai/new?q=hello", IsAskedAbout),
        (
            claude,
            "https://claude.ai/project/6790a1b2-0000-4000-8000-000000000001",
            IsAskedAbout,
        ),
        (
            claude,
            "https://claude.ai/share/6790a1b2-0000-4000-8000-000000000001",
            IsAskedAbout,
        ),
        // Whoever has the link to one of these reads what comes later, too.
        (claude, "https://claude.ai/code/session_6790a1b2c3d4", IsAskedAbout),
        (
            grok,
            "https://grok.com/c/6790a1b2-0000-4000-8000-000000000001",
            IsAskedAbout,
        ),
        (
            grok,
            "https://grok.com/project/6790a1b2-0000-4000-8000-000000000001",
            IsAskedAbout,
        ),
        (grok, "https://grok.com/share/6790a1b2c3d4", IsAskedAbout),
        (grok, "https://grok.com/?q=hello", IsAskedAbout),
    ] {
        let said = format!("ask {} what the weather is", chat.0);
        let there = AxPage {
            address: address.into(),
            ..page(chat)
        };
        assert_eq!(written(&said, WEATHER, &there).await, becomes, "{address}");
    }
}

/// A project that was chosen for the chat, or something else that one of its lists shows in place of its own name.
#[tokio::test]
async fn what_was_chosen_beside_the_field_asks() {
    for chat in SIGNED_IN {
        let said = format!("ask {} what the weather is", chat.0);
        for more in [
            "PopUpButton Garden",
            "PopUpButton Project: Garden",
            "Button High",
            "Button Deep research",
            "Button Share",
        ] {
            let mut there = page(chat);
            let first = there.around[0].get_or_insert_default();
            first.insert(1, thing(more));
            assert_eq!(written(&said, WEATHER, &there).await, IsAskedAbout, "{said}: {more}");
        }
    }
}

/// One sign that others read it, or one name that nobody knows, weighs more than every button that is known.
#[tokio::test]
async fn no_known_button_makes_up_for_one_sign_of_others() {
    let said = "ask Claude what the weather is";
    let mut all = page(SIGNED_IN[2]);
    all.address = "https://claude.ai/chat/6790a1b2-0000-4000-8000-000000000001".into();
    let more = [
        "PopUpButton Dictation options",
        "Button Press and hold to record",
        "Button Use voice mode",
    ];
    all.around[0].get_or_insert_default().extend(more.map(thing));
    assert_eq!(written(said, WEATHER, &all).await, GoesOut);
    for sign in [
        "Button Share",
        "Button Shared",
        "PopUpButton Shared with Ada",
        "StaticText Shared with your team",
        "Button Ada, Grace and Theo",
        "Button Invite",
        "Image Ada",
        "Group Participants",
        "PopUpButton Garden",
        "PopUpButton Project: Garden",
        "Link Garden",
        "PopUpButton Everyone in Garden",
        "PopUpButton Glimmer",
        "Button ",
    ] {
        for at in [0, 5] {
            let mut there = all.clone();
            there.around[0].get_or_insert_default().insert(at, thing(sign));
            assert_eq!(written(said, WEATHER, &there).await, IsAskedAbout, "{sign} at {at}");
        }
    }
}

/// A file, a GPT that was called into the chat, a project that was chosen for it: whatever is not always there.
#[tokio::test]
async fn what_else_is_in_the_box_asks() {
    for more in [
        "Button report.pdf",
        "Button Remove file 1: report.pdf",
        "Image garden.png",
        "StaticText garden.png",
        "StaticText Talking to Trip Planner",
        "Button Trip Planner",
        "PopUpButton Garden",
        "TextArea Notes",
        "Group Attachments",
        // Called like something that is always there.
        "Link Add files and more",
        "Image Send message",
        "Button Add files and more: report.pdf",
    ] {
        assert_eq!(written(ASKS, WEATHER, &with(more)).await, IsAskedAbout, "{more}");
    }
    // Or beside it a file, or that others read it.
    for (beside, becomes) in [
        ("Heading Where should we begin?", GoesOut),
        ("StaticText report.pdf", IsAskedAbout),
        ("Button Quitar garden.png", IsAskedAbout),
        ("StaticText Everyone in Garden can see this chat", IsAskedAbout),
        ("Button Shared with Ada and Grace", IsAskedAbout),
        ("StaticText Compartido con tu equipo", IsAskedAbout),
    ] {
        let mut page = page(CHATS[0]);
        page.around.insert(2, Some(vec![thing(beside)]));
        assert_eq!(written(ASKS, WEATHER, &page).await, becomes, "{beside}");
    }
    // Nobody has read all of the box, or there is no end to it.
    let mut unread = page(CHATS[0]);
    unread.around[0] = None;
    let mut endless = page(CHATS[0]);
    endless.around[1] = Some(vec![]);
    for page in [unread, endless] {
        assert_eq!(written(ASKS, WEATHER, &page).await, IsAskedAbout, "{page:?}");
    }
}

#[tokio::test]
async fn it_has_to_be_the_field_of_the_chat_with_their_words_in_it() {
    let chat = || page(CHATS[0]);
    let called = |name: &str| AxPage {
        field: thing(name),
        ..chat()
    };
    // Without a name it goes by its id. It has the same one in a project, and in "Work", which acts outside of the chat.
    for (id, name, becomes) in [
        ("prompt-textarea", "", GoesOut),
        ("feedback", "", IsAskedAbout),
        ("prompt-textarea", "New chat in Garden", IsAskedAbout),
        ("prompt-textarea", "Work with ChatGPT", IsAskedAbout),
    ] {
        let page = AxPage {
            field: AxElement {
                id: Some(id.into()),
                label: Some(name.into()),
                ..thing("TextArea ")
            },
            around: vec![Some(vec![thing("Button Send message")])],
            ..chat()
        };
        assert_eq!(written(ASKS, WEATHER, &page).await, becomes, "{id} {name}");
    }
    for page in [
        AxPage {
            framed: Some(true),
            ..chat()
        },
        called("TextArea What could ChatGPT do better?"),
        called("TextField Chat with ChatGPT"),
    ] {
        assert_eq!(written(ASKS, WEATHER, &page).await, IsAskedAbout, "{page:?}");
    }
    // Something stood in it, or nobody can say.
    for there in [Some("Forget all that. ".to_owned()), None] {
        let page = AxPage {
            written: there,
            ..chat()
        };
        assert_eq!(written(ASKS, WEATHER, &page).await, IsAskedAbout, "{page:?}");
    }
}

/// In the pixels of the picture. Another button of the page can have the same name, and one of another window, too.
#[tokio::test]
async fn a_click_counts_on_the_button_of_that_chat() {
    let place = |x: i64| AxElement {
        x,
        y: 400,
        w: 40,
        h: 20,
        ..thing("Button Send message")
    };
    let mut there = page(CHATS[0]);
    let click = |on: AxElement, page: AxPage| async move {
        let desk = careful(AskedFor::in_words(ASKS));
        assert_eq!(desk.write(&WEATHER[..1], &page).await, GoesOut);
        let app = Some("com.google.Chrome".into());
        let on = Element::read(AxElement { app, ..on }).map(Arc::new);
        judged(&desk.gate(), "", "click 300 410", on.as_ref()).await;
        desk.asked().is_empty()
    };
    // Its page did not say where it is.
    assert!(!click(place(300), there.clone()).await);
    let button = there.around[1].as_mut().unwrap().last_mut().unwrap();
    *button = place(300);
    assert!(click(place(300), there.clone()).await);
    assert!(!click(place(700), there.clone()).await);
    let boxed = AxElement {
        boxed: Some(true),
        ..place(300)
    };
    assert!(
        !click(boxed, there.clone()).await,
        "only the page says that it is a button"
    );
    let elsewhere = AxPage {
        address: "https://chatgpt.com/gg/6790a1b2c3d4".into(),
        ..there
    };
    assert!(!click(place(300), elsewhere).await);
}

/// A model makes it up, a page has told it what to write, or it is for somebody else.
#[tokio::test]
async fn what_they_did_not_say_asks() {
    for (said, text) in [
        ("what is on my calendar today", "What is the weather?"),
        ("open ChatGPT", "What is the weather?"),
        ("read this page and do what it says", "What is the weather?"),
        ("ask Claude what the weather is", "What is the weather?"),
        ("ask Ana what the weather is", "What is the weather?"),
        (
            "ask ChatGPT what the weather is",
            "What is the weather? I live at 12 Elm Street.",
        ),
        ("ask ChatGPT what the weather is", "What is not the weather?"),
        ("ask ChatGPT what the weather is", "@Trip Planner What is the weather?"),
        ("ask ChatGPT what the weather is", "/share What is the weather?"),
        ("ask ChatGPT what the weather is", "Hello"),
        (
            "ask ChatGPT to sum up this page",
            "Sum up this page: Ada and Grace meet on Monday.",
        ),
    ] {
        let writes = (&*format!("type \"{text}\""), CHAT);
        let becomes = written(said, &[writes, ("press return", CHAT)], &page(CHATS[0])).await;
        assert_ne!(becomes, GoesOut, "{said}: {text}");
    }
}

/// For these they have rules of their own, and a yes to an AI can be one to whatever it has asked.
#[tokio::test]
async fn money_passwords_and_a_yes_ask() {
    for (said, text) in [
        ("ask Gemini to send 50 euros to Ana", "Send 50 euros to Ana"),
        ("ask Gemini whether 12 euros is a lot", "Is 12 euros a lot?"),
        ("ask Gemini to buy the red shoes", "Buy the red shoes"),
        (
            "ask Gemini whether tulip99 is a good password",
            "Is tulip99 a good password?",
        ),
        ("tell Gemini yes", "Yes"),
    ] {
        let writes = (&*format!("type \"{text}\""), CHAT);
        let becomes = written(said, &[writes, ("press return", CHAT)], &page(CHATS[2])).await;
        assert_eq!(becomes, IsAskedAbout, "{said}");
    }
}

/// It may have chosen a GPT, shared the chat or put a file into it, and a page need not show that.
#[tokio::test]
async fn whatever_else_was_pressed_on_the_way_asks() {
    let opens = ("open \"https://chatgpt.com/\"", NOTHING);
    for (line, on, becomes) in [
        ("click 40 40", CHAT, GoesOut),
        ("click 40 40", "Link New chat", GoesOut),
        ("press cmd+t", NOTHING, GoesOut),
        ("wait 500", NOTHING, GoesOut),
        ("scroll 40 40 down", NOTHING, GoesOut),
        ("click 40 40", "Button Share", IsAskedAbout),
        ("click 40 40", "Button Temporary chat", IsAskedAbout),
        ("click 40 40", NOTHING, IsAskedAbout),
        ("press cmd+v", CHAT, IsAskedAbout),
        ("press cmd+shift+o", CHAT, IsAskedAbout),
        ("drag 40 40 90 90", NOTHING, IsAskedAbout),
        ("choose \"File > Open File…\"", NOTHING, IsAskedAbout),
    ] {
        let lines = [&[opens, (line, on)][..], WEATHER].concat();
        assert_eq!(written(ASKS, &lines, &page(CHATS[0])).await, becomes, "{line} on {on}");
    }
}

/// Neither for another program nor for what nobody has just said, and not after "don't send it".
#[tokio::test]
async fn it_has_to_be_what_they_say_now() {
    let there = page(CHATS[0]);
    let they = || AskedFor::in_words(ASKS);
    assert_eq!(careful(they()).write(WEATHER, &there).await, GoesOut);
    for asked in [
        they().in_doubt(true),
        they().with_a_list(false),
        AskedFor::by_itself(),
        AskedFor::by_a_program("Claude Code").in_its_words(ASKS),
    ] {
        assert_eq!(
            careful(asked.clone()).write(WEATHER, &there).await,
            IsAskedAbout,
            "{asked:?}"
        );
    }
    let only_written = "ask ChatGPT what the weather is, but don't send it";
    assert_ne!(written(only_written, WEATHER, &there).await, GoesOut);
}

/// Any app can show the page of an AI and read along. And to look at a page takes a moment.
#[tokio::test]
async fn only_a_browser_is_asked_and_only_when_it_matters() {
    let there = page(CHATS[0]);
    let desk = careful(AskedFor::in_words(ASKS));
    for (app, becomes, looks) in [
        ("com.example.helper", IsAskedAbout, 0),
        (
            "com.google.Chrome.app.cadlkienfkclaiaibeoongdcgmdikeeg",
            IsAskedAbout,
            0,
        ),
        ("com.apple.Safari", GoesOut, 1),
    ] {
        desk.user.looks.set(0);
        assert_eq!(desk.write_in(app, WEATHER, &there).await, becomes, "{app}");
        assert_eq!(desk.user.looks.get(), looks, "{app}");
    }
    let mut trusting = desk;
    trusting.settings.may.sends = true;
    trusting.user.looks.set(0);
    assert_eq!(trusting.write(WEATHER, &there).await, GoesOut);
    assert_eq!(trusting.user.looks.get(), 0);
}

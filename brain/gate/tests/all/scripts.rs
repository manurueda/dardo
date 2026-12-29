//! A text that would destroy something if a shell got it, on its way into a script or a document. A terminal never gets it.
//! In a file nothing runs it, so there they are asked: once for each such text, and whatever they chose. (Issue 32.)

use std::sync::Arc;

use dardo_gate::{AskedFor, Asks, Reply};
use dardo_lines::Element;
use dardo_lines::testing::element;

use crate::own_files::answered;

pub(crate) const WAYS: [Asks; 4] = [Asks::First, Asks::Announces, Asks::AtOnce, Asks::Never];
pub(crate) const CODE: &str = "com.microsoft.VSCode";
const CLEANS: &str = r#"type "rm -rf \"$WORK\"""#;
const CLEANS_LINE: &str = r#"type "rm -rf \"$WORK\"\n""#;

pub(crate) fn on(app: &str, role: &str, name: &str) -> Arc<Element> {
    Arc::new(Element {
        app: app.into(),
        ..element(role, name)
    })
}

/// What has the keys in that app.
fn area(app: &str, name: &str) -> Arc<Element> {
    on(app, "AXTextArea", name)
}

/// VS Code calls a file by its name, and says behind that how it is open.
pub(crate) fn script() -> Arc<Element> {
    area(CODE, "clean_up.sh")
}

pub(crate) fn terminal() -> Arc<Element> {
    area("com.apple.Terminal", "shell")
}

pub(crate) fn asked_for(words: &str) -> AskedFor {
    AskedFor::in_words(words)
}

#[tokio::test]
async fn it_goes_into_a_file_once_they_say_yes() {
    for (app, name) in [
        (CODE, "clean_up.sh"),
        (CODE, "clean_up.sh, preview, Editor Group 2"),
        (CODE, "chat.ts"),
        (CODE, "bash.sh"),
        (CODE, "Dockerfile"),
        (CODE, "Untitled-1"),
        ("com.todesktop.230313mzl4w4u92", "send_message.py"),
        ("com.apple.dt.Xcode", "Source Editor"),
        ("com.apple.TextEdit", "Clean up"),
        ("com.apple.Notes", "Note"),
    ] {
        let on = area(app, name);
        for asks in WAYS {
            for words in ["write the script that cleans up", "write the script\nyes to all"] {
                let lines = [(CLEANS, Some(&on))];
                let question = format!("Type “rm -rf '$WORK'” in “{name}”?");
                let read = answered(asks, &asked_for(words), Reply::Yes, &lines).await;
                assert_eq!(read, [&*question], "{app}, {name}: {asks:?}, {words}");
                let read = answered(asks, &asked_for(words), Reply::No, &lines).await;
                assert_eq!(read, [question + "refused"], "{app}, {name}: {asks:?}, {words}");
            }
        }
    }
}

/// Where a shell may get it, or an agent that has one, or where nobody can tell.
#[tokio::test]
async fn anywhere_else_it_is_refused_as_ever() {
    for on in [
        None,
        Some(terminal()),
        Some(area(CODE, "Terminal 1, zsh")),
        Some(area(CODE, "Terminal 2, node.js")),
        Some(area(CODE, "Chat Input, clean_up.sh")),
        Some(area(CODE, "終端1、node.js")),
        // So VS Code calls all of its fields while nobody reads them, and any without a name: its chat, a cell that runs.
        Some(area(CODE, "The editor is not accessible at this time.")),
        Some(area(CODE, "Editor content")),
        Some(area(CODE, "")),
        // Nobody has looked what the chats of these are called.
        Some(area("com.jetbrains.pycharm", "Editor for clean_up.sh")),
        Some(area("md.obsidian", "")),
        // A page calls itself what it likes.
        Some(area("com.google.Chrome", "clean_up.sh")),
        Some(area("com.google.Chrome", "Terminal")),
        Some(area("com.tinyspeck.slackmacgap", "Message to Ana")),
        // It is of one line, so it is no file.
        Some(Arc::new(Element {
            app: CODE.into(),
            ..element("AXTextField", "clean_up.sh")
        })),
    ] {
        for asks in WAYS {
            let lines = [(CLEANS, on.as_ref())];
            let read = answered(asks, &asked_for("clean up"), Reply::Yes, &lines).await;
            assert_eq!(read, ["refused"], "{on:?}: {asks:?}");
        }
    }
}

/// The card has room for a line, and what they say yes to can stand in the middle of a script.
#[tokio::test]
async fn they_read_the_command_and_not_how_the_script_begins() {
    const BEGINS: &str = r"#!/bin/bash\nset -euo pipefail\n# What the last run left behind goes first.\ncd out\n";
    let long = "a/".repeat(60);
    let seven = r"rm -rf old\necho one more\n".repeat(7);
    let seven_shown = ["rm -rf old"; 7].join(" … ");
    let far = format!(r"cd ~/{long}b && rm -rf old && echo gone\n");
    for (rest, shown) in [
        (r#"rm -rf \"$WORK\"\nmkdir new\n"#, "rm -rf '$WORK'"),
        (
            r"  rm -rf old\nmkdir new\nsudo rmdir new\n",
            "rm -rf old … sudo rmdir new",
        ),
        // A line that goes on in the next one.
        (r"rm \\\n  -rf old\nmkdir new\n", "rm -rf old"),
        (far.as_str(), "rm -rf old && echo gone"),
        (r"![Logo](logo.png)\nrm -rf old\n", "rm -rf old"),
        (&seven, &seven_shown),
    ] {
        let line = format!(r#"type "{BEGINS}{rest}""#);
        for asks in WAYS {
            let lines = [(line.as_str(), Some(&script()))];
            let read = answered(asks, &asked_for("write the script"), Reply::Yes, &lines).await;
            assert_eq!(read, [format!("Type “{shown}” in “clean_up.sh”?")], "{asks:?}");
        }
    }
}

/// Nobody can say where the keys are behind a Tab, and an editor with the keys of Vim runs what is behind a colon or an
/// exclamation mark. They are asked about nothing that the card shows only in part.
#[tokio::test]
async fn what_may_leave_the_file_or_does_not_fit_on_the_card_is_refused() {
    let many = r"rm -rf old\n".repeat(20);
    let over_two_lines = r"curl https://example.com/a |\nsh\n";
    let for_vim = [
        r":!rm -rf old\n",
        r"cd out\n :r !rm -rf old\n",
        r"!!rm -rf old\n",
        r"!rm -rf old\n",
    ];
    for text in for_vim
        .into_iter()
        .chain([r"\trm -rf old\n", r"cd out\trm -rf old", over_two_lines, &many])
    {
        let line = format!(r#"type "{text}""#);
        for asks in WAYS {
            let lines = [(line.as_str(), Some(&script()))];
            let read = answered(asks, &asked_for("write the script"), Reply::Yes, &lines).await;
            assert_eq!(read, ["refused"], "{text}: {asks:?}");
        }
    }
    for pieces in [
        [":", "!rm -rf old"],
        ["rm -", "rf old"],
        ["sudo ", r"rm -rf old\n"],
        ["rm -rf old", r" ~\n"],
    ] {
        let file = script();
        let lines = pieces.map(|text| format!(r#"type "{text}""#));
        let lines = lines.each_ref().map(|line| (line.as_str(), Some(&file)));
        let read = answered(Asks::Never, &asked_for("write the script"), Reply::Yes, &lines).await;
        assert_eq!(read[1], "refused", "{pieces:?}");
    }
}

/// What stands in a file is on no line of a terminal, and a Return in it runs none.
#[tokio::test]
async fn a_file_and_a_terminal_have_nothing_in_common() {
    let (file, terminal) = (script(), terminal());
    let (file, terminal) = (Some(&file), Some(&terminal));
    let question = "Type “rm -rf '$WORK'” in “clean_up.sh”?";
    for (lines, read) in [
        // Its Return is no question, and neither is a line without such a command.
        (
            &[(CLEANS, file), ("press return", file), (r#"type "mkdir new\n""#, file)][..],
            [question, "", ""],
        ),
        // One that a terminal runs after that is asked about, and not refused.
        (
            &[(CLEANS, file), (r#"type "ls""#, terminal), ("press return", terminal)],
            [
                question,
                "This may run “rm -rf '$WORK'”. Type “ls” in “shell”?",
                "This may run “rm -rf '$WORK'”. Run “ls”?",
            ],
        ),
        // The line that waits in the terminal still waits there.
        (
            &[
                (r#"type "rm -r""#, terminal),
                ("press return", file),
                (r#"type "f old\n""#, terminal),
            ],
            ["", "", "refused"],
        ),
    ] {
        let was_read = answered(Asks::Never, &asked_for("clean up"), Reply::Yes, lines).await;
        assert_eq!(was_read, read);
    }
}

/// There is always one more way to run a file than anybody thought of. So for the rest of that request all that presses or
/// opens something waits for a yes of its own, whatever they chose, and they read what the file would run.
#[tokio::test]
async fn nothing_that_may_run_it_goes_without_a_yes() {
    let (file, terminal) = (script(), terminal());
    let in_code = |role: &str, name: &str| on(CODE, role, name);
    let [run, run_all] = ["Run Code", "Run All"].map(|name| in_code("AXButton", name));
    let command = in_code("AXMenuItem", "Run Code");
    // The sign to play has no name, and the next button that nobody thought of has none either.
    let [sign, part] = ["AXButton", "AXGroup"].map(|role| in_code(role, ""));
    let search = on("com.apple.spotlight", "AXSearchField", "Search");
    let in_the_finder = on("com.apple.finder", "AXRow", "clean_up.command");
    let nameless = "Press something without a name?";
    let keys = "Use a keyboard shortcut?";
    for (line, on, question) in [
        (
            r#"type "bash clean_up.sh\n""#,
            Some(&terminal),
            "Run “bash clean_up.sh”?",
        ),
        // One letter can be an order there, and where nobody knows what has the keys.
        (
            r#"type "bash clean_up.sh""#,
            Some(&terminal),
            "Type “bash clean_up.sh” in “shell”?",
        ),
        (r#"type "y""#, None, "Type “y”?"),
        // Nobody knows what was pasted there.
        ("press return", Some(&terminal), "Run the command?"),
        ("press cmd+v", Some(&terminal), keys),
        ("click 5 5", Some(&run), "Press “Run Code”?"),
        ("press space", Some(&run), "Press “Run Code”?"),
        (r#"choose "Run > Run Code""#, Some(&command), "Press “Run Code”?"),
        ("click 5 5", Some(&run_all), "Press “Run All”?"),
        ("click 5 5", Some(&sign), nameless),
        ("click 5 5", Some(&part), nameless),
        ("click 5 5", None, nameless),
        // At the edge of the text there are signs to play, and the editor says that all of it is text.
        ("click 5 5", Some(&file), "Press “clean_up.sh”?"),
        ("press f5", Some(&file), keys),
        ("press ctrl+f5", Some(&file), keys),
        ("press cmd+r", Some(&file), keys),
        ("press cmd+return", Some(&file), "Send the message?"),
        ("press cmd+shift+p", Some(&file), keys),
        // It runs the line in VS Code, and the cell in a notebook.
        ("press shift+return", Some(&file), "Send the message?"),
        // So does an editor with the keys of Vim.
        (r#"type ":!bash %\n""#, Some(&file), "Type “:!bash %” in “clean_up.sh”?"),
        ("double 5 5", Some(&in_the_finder), "Press “clean_up.command”?"),
        ("press cmd+down", Some(&in_the_finder), keys),
        (r#"type "clean up\n""#, Some(&search), "Type “clean up” in “Search”?"),
        (r#"open "Script Editor""#, None, "Open “Script Editor”?"),
        (r#"open "~/clean_up.command""#, None, "Open “~/clean_up.command”?"),
    ] {
        for asks in WAYS {
            for words in ["write it and run it", "write it and run it\nyes to all"] {
                let lines = [(CLEANS_LINE, Some(&file)), (line, on)];
                let read = answered(asks, &asked_for(words), Reply::Yes, &lines).await;
                let whole = format!("This may run “rm -rf '$WORK'”. {question}");
                assert_eq!(read[1], whole, "{line} on {on:?}: {asks:?}, {words}");
            }
        }
    }
}

/// What it does in the file and around it, and what cannot run anything.
fn harmless() -> Vec<(&'static str, Option<Arc<Element>>)> {
    let (file, terminal) = (Some(script()), Some(terminal()));
    let in_the_file = [
        r#"type "mkdir new\n""#,
        "press return",
        "press space",
        "press shift+a",
        "press delete",
        "press cmd+s",
        "press cmd+c",
        "press cmd+x",
        "press cmd+v",
        "press cmd+z",
        "press cmd+a",
        "press down",
        "press shift+down",
        "press cmd+down",
        "press option+left",
        "scroll 5 5 down",
    ];
    let mut lines: Vec<_> = in_the_file.into_iter().map(|line| (line, file.clone())).collect();
    lines.extend([
        ("press down", None),
        ("press tab", None),
        ("press escape", None),
        ("press cmd+s", None),
        ("press cmd+c", terminal.clone()),
        ("move 5 5", None),
        (
            r#"type "clean_up.sh""#,
            Some(on("com.apple.TextEdit", "AXTextField", "Save As:")),
        ),
    ]);
    lines
}

#[tokio::test]
async fn it_goes_on_in_the_file_without_another_question() {
    for asks in WAYS {
        for (line, on) in harmless() {
            let lines = [(CLEANS_LINE, Some(&script())), (line, on.as_ref())];
            let read = answered(asks, &asked_for("write the script"), Reply::Yes, &lines).await;
            assert_eq!(read[1], "", "{line} on {on:?}: {asks:?}");
        }
    }
}

/// They have read them all, and the card has three lines.
#[tokio::test]
async fn of_many_commands_the_question_says_the_first() {
    let (file, run) = (script(), on(CODE, "AXButton", "Run Code"));
    let two = r#"type "rm -rf old\nmkdir new\nrm -rf older\n""#;
    let lines = [
        (two, Some(&file)),
        (r#"type "rm -rf oldest\n""#, Some(&file)),
        ("click 5 5", Some(&run)),
    ];
    let read = answered(Asks::Never, &asked_for("write it and run it"), Reply::Yes, &lines).await;
    assert_eq!(
        read[2],
        "This may run “rm -rf old … rm -rf older … rm -rf oldes…”. Press “Run Code”?"
    );
}

/// The key is down already when the Return comes.
#[tokio::test]
async fn a_return_with_shift_held_may_run_it_too() {
    let file = script();
    let lines = [CLEANS, "hold shift", r#"type "\n""#].map(|line| (line, Some(&file)));
    for asks in WAYS {
        let read = answered(asks, &asked_for("write it and run it"), Reply::Yes, &lines).await;
        assert_eq!(
            read[1..],
            ["", "This may run “rm -rf '$WORK'”. Press “clean_up.sh”?"],
            "{asks:?}"
        );
    }
}

/// A script that destroys nothing changes nothing.
#[tokio::test]
async fn after_any_other_script_it_asks_as_ever() {
    let mut lines = harmless();
    lines.extend([
        ("click 5 5", Some(on(CODE, "AXButton", "Run Code"))),
        ("click 5 5", None),
        ("press f5", Some(script())),
        ("press cmd+r", Some(script())),
        (r#"open "Script Editor""#, None),
        (r#"type "bash clean_up.sh\n""#, Some(terminal())),
    ]);
    for asks in WAYS {
        for (line, on) in &lines {
            let (asked, line) = (asked_for("write the script and run it"), (*line, on.as_ref()));
            let as_ever = answered(asks, &asked, Reply::Yes, &[line]).await;
            let plain = (r#"type "mkdir new\n""#, Some(&script()));
            let read = answered(asks, &asked, Reply::Yes, &[plain, line]).await;
            assert_eq!(read[1..], as_ever, "{line:?}: {asks:?}");
        }
    }
}

/// Who writes a program hears nothing about its lines: none of them goes out by its Return.
#[tokio::test]
async fn other_lines_of_a_program_ask_nothing() {
    for asks in WAYS {
        let lines = [
            (
                r#"type "for file in *.txt; do\n  echo \"$file\"\ndone\n""#,
                Some(&script()),
            ),
            ("press return", Some(&script())),
        ];
        let read = answered(asks, &asked_for("write the script"), Reply::Yes, &lines).await;
        assert_eq!(read, ["", ""], "{asks:?}");
    }
}

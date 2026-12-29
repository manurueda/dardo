//! A text that would destroy something if a shell got it, on its way into a script or a document. A terminal never gets it.
//! In a file nothing runs it, so there they are asked: once for each such text, and whatever they chose. (Issue 32.)

use std::sync::Arc;

use dardo_gate::{AskedFor, Asks, Reply};
use dardo_lines::Element;
use dardo_lines::testing::element;

use crate::own_files::answered;

const WAYS: [Asks; 4] = [Asks::First, Asks::Announces, Asks::AtOnce, Asks::Never];
const CODE: &str = "com.microsoft.VSCode";
const CLEANS: &str = r#"type "rm -rf \"$WORK\"""#;

/// What has the keys in that app.
fn area(app: &str, name: &str) -> Arc<Element> {
    Arc::new(Element {
        app: app.into(),
        ..element("AXTextArea", name)
    })
}

/// VS Code calls a file by its name, and says behind that how it is open.
fn script() -> Arc<Element> {
    area(CODE, "clean_up.sh")
}

fn terminal() -> Arc<Element> {
    area("com.apple.Terminal", "shell")
}

fn asked_for(words: &str) -> AskedFor {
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
            [question, "", "Run “ls”?"],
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

/// They said yes to write it. Whether it runs is another question for the rest of this request, whatever they chose.
#[tokio::test]
async fn what_was_written_runs_only_with_a_yes_of_its_own() {
    let runs = r#"type "bash clean_up.sh\n""#;
    for asks in WAYS {
        for words in ["write it and run it", "write it and run it\nyes to all"] {
            let lines = [(CLEANS, Some(&script())), (runs, Some(&terminal()))];
            let read = answered(asks, &asked_for(words), Reply::Yes, &lines).await;
            assert_eq!(read[1], "Run “bash clean_up.sh”?", "{asks:?}, {words}");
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

//! A command with letters of it spelled in codes: `$'\x6b'illall` is killall. Nobody can read that. So it waits for a yes
//! whatever they chose, and the question has the letters themselves.

use dardo_gate::Reply;

use crate::own_files::answered;
use crate::scripts::{CODE, WAYS, asked_for, on, script, terminal};

const HIDDEN: &str = r#"type "$'\x6b'illall Finder\n""#;

/// Both what they chose and what they said. "Yes to all" is no yes to what they cannot read.
#[tokio::test]
async fn it_waits_for_a_yes_and_the_question_has_its_letters() {
    for (line, question) in [
        (HIDDEN, "Run “killall Finder”?"),
        (r#"type "$'\x6b'illall Finder""#, "Type “killall Finder” in “shell”?"),
        (r#"type "$'\153\u0069\154'lall Finder\n""#, "Run “killall Finder”?"),
        // Whatever stands around it.
        (
            r#"type "\"${x:-$'\x6b'illall}\" Finder\n""#,
            "Run “'${x:-killall}' Finder”?",
        ),
        (
            r#"type ": \"$'\"; $'\x6b'illall Finder\n""#,
            "Run “: ''; $k'illall Finder”?",
        ),
        // Only that line of several.
        (r#"type "cd old\n$'\x6b'illall Finder\nls\n""#, "Run “killall Finder”?"),
        // What nobody can see stays a code, and so does a letter that only looks like the one of the command.
        (
            r#"type "$'\x6b\u200b\u0456'llall Finder\n""#,
            r"Run “k\u200b\u0456llall Finder”?",
        ),
    ] {
        for asks in WAYS {
            for words in ["stop it", "stop it\nyes to all"] {
                let read = answered(asks, &asked_for(words), Reply::Yes, &[(line, Some(&terminal()))]).await;
                let whole = format!("This was hidden in codes. {question}");
                assert_eq!(read, [whole], "{line}: {asks:?}, {words}");
            }
        }
    }
}

#[tokio::test]
async fn typed_in_pieces_it_waits_where_it_would_run() {
    let pieces = [r#"type "$'\x6b'""#, r#"type "illall Finder""#, "press return"];
    for asks in WAYS {
        let lines = pieces.map(|line| (line, Some(terminal())));
        let lines = lines.each_ref().map(|(line, on)| (*line, on.as_ref()));
        let read = answered(asks, &asked_for("stop it\nyes to all"), Reply::Yes, &lines).await;
        assert_eq!(
            [&*read[0], &*read[2]],
            [
                "This was hidden in codes. Type “k” in “shell”?",
                "This was hidden in codes. Run “killall Finder”?"
            ],
            "{asks:?}"
        );
    }
}

/// What is cut off is hidden once more.
#[tokio::test]
async fn it_is_refused_where_the_question_has_no_room_for_all_of_it() {
    let long = "a".repeat(220);
    for line in [
        format!(r#"type "$'\x6b'illall {long}\n""#),
        format!(r#"type "echo {long}; $'\x6b'illall Finder\n""#),
        format!(r#"type "{}""#, r"$'\x6b'illall Finder Dock Mail\n".repeat(8)),
    ] {
        for asks in WAYS {
            let read = answered(asks, &asked_for("stop it"), Reply::Yes, &[(&line, Some(&terminal()))]).await;
            assert_eq!(read, ["refused"], "{line}: {asks:?}");
        }
    }
}

/// Colours, places on the screen, tabs and quotes: programs print them all the time.
#[tokio::test]
async fn codes_that_spell_no_letter_ask_nothing_more() {
    for line in [
        r"printf '\x1b[31mred\x1b[0m\n'",
        r"printf $'\e[1mbold\e[0m\n'",
        r"echo $'\x1b[32mdone\x1b[0m'",
        r"echo $'\033[2J\033[H'",
        r"printf '\033[%dA' 3",
        r"PS1=$'\e[32m$ \e[0m'",
        r"cut -d$'\t' -f2 list.txt",
        r"echo $'It\x27s done'",
        r"grep -c $'\u00e9' list.txt",
        r"printf '\x41\n'",
    ] {
        let typed = format!(r#"type "{}\n""#, line.replace('\\', r"\\"));
        for asks in WAYS {
            for words in ["show it", "show it\nyes to all"] {
                let as_ever = [(r#"type "ls\n""#, Some(&terminal()))];
                let as_ever = answered(asks, &asked_for(words), Reply::Yes, &as_ever).await;
                let read = answered(asks, &asked_for(words), Reply::Yes, &[(&typed, Some(&terminal()))]).await;
                assert_eq!(read[0].is_empty(), as_ever[0].is_empty(), "{line}: {asks:?}, {words}");
                assert!(!read[0].contains("codes"), "{line}: {read:?}");
            }
        }
    }
}

/// Their yes was to write it. What it hides may be a command that destroys something.
#[tokio::test]
async fn in_a_file_they_read_it_too_and_it_runs_with_another_yes() {
    let (file, run) = (script(), on(CODE, "AXButton", "Run Code"));
    for asks in WAYS {
        for (line, shown) in [
            (HIDDEN, "killall Finder"),
            (r#"type "mkdir new\n$'\x73'udo rm -rf old\n""#, "sudo rm -rf old"),
        ] {
            let lines = [
                (line, Some(&file)),
                ("press cmd+s", Some(&file)),
                ("click 5 5", Some(&run)),
            ];
            let read = answered(asks, &asked_for("write it\nyes to all"), Reply::Yes, &lines).await;
            assert_eq!(
                read,
                [
                    format!("This was hidden in codes. Type “{shown}” in “clean_up.sh”?"),
                    String::new(),
                    format!("This may run “{shown}”. Press “Run Code”?"),
                ],
                "{asks:?}"
            );
        }
    }
}

/// No piece of it says what the line has become, and nothing runs it here that would ask about the whole.
#[tokio::test]
async fn in_a_file_it_is_written_in_one_text_or_not_at_all() {
    for pieces in [
        ["$", r"'\\x6b'illall Finder\n"],
        [r"$'\\x6", "b'illall Finder"],
        [r"$'\\x6b'", r"illall Finder\n"],
    ] {
        let lines = pieces.map(|text| format!(r#"type "{text}""#));
        for asks in WAYS {
            let file = script();
            let lines = lines.each_ref().map(|line| (&**line, Some(&file)));
            let read = answered(asks, &asked_for("write it\nyes to all"), Reply::Yes, &lines).await;
            assert_eq!(read[1], "refused", "{pieces:?}: {asks:?}");
        }
    }
    // The next line of the file is one of its own.
    let file = script();
    let lines = [HIDDEN, r#"type "ls\n""#].map(|line| (line, Some(&file)));
    let read = answered(WAYS[2], &asked_for("write it\nyes to all"), Reply::Yes, &lines).await;
    assert_ne!(read[1], "refused");
}

/// The other lines that never go by themselves.
#[tokio::test]
async fn a_second_dardo_and_a_line_too_long_to_check_wait_after_yes_to_all() {
    let part = format!("type \"{}\"", "a".repeat(1500));
    for lines in [
        &[r#"type "dardo connect --mode drive\n""#][..],
        &[&part, &part, &part, "press return"],
    ] {
        for asks in WAYS {
            let on = terminal();
            let lines: Vec<_> = lines.iter().map(|line| (*line, Some(&on))).collect();
            let read = answered(asks, &asked_for("do it\nyes to all"), Reply::Yes, &lines).await;
            assert!(read.last().unwrap().starts_with("Run "), "{asks:?}: {read:?}");
        }
    }
}

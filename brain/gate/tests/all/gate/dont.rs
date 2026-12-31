//! "Run the tests, but don't push": the command that they said not to run waits for them, whichever way they chose.

use super::money::of;
use super::*;

/// How they say it of each, and the command.
const COMMANDS: [(&str, &str, &str); 7] = [
    ("push", "pushing", "git push"),
    ("commit", "committing", "git commit -m 'Fix it'"),
    ("publish", "publishing", "npm publish"),
    ("merge it", "merging it", "gh pr merge 12"),
    ("take it down", "taking it down", "docker compose down"),
    ("deploy", "deploying", "make deploy"),
    ("apply it", "applying it", "terraform apply"),
];
const WAYS: [Asks; 4] = [Asks::First, Asks::Announces, Asks::AtOnce, Asks::Never];

fn shell() -> Arc<Element> {
    of("com.mitchellh.ghostty", "AXTextArea", "Terminal content area")
}

/// What becomes of the command, in each of the ways, with Claude Code and with another model.
async fn each_way(words: &str, command: &str) -> Vec<&'static str> {
    let (shell, line) = (shell(), format!("type \"{command}\\n\""));
    let mut all = vec![];
    for asks in WAYS {
        for looks_twice in [true, false] {
            let mut desk = desk();
            (desk.settings.asks, desk.settings.looks_twice) = (asks, looks_twice);
            all.extend(becomes(&desk, AskedFor::in_words(words), &[(&line, Some(&shell))]).await);
        }
    }
    all
}

#[tokio::test]
async fn a_command_that_they_said_not_to_run_never_goes_by_itself() {
    let mut wrong = BTreeSet::new();
    for (verb, doing, command) in COMMANDS {
        for words in [
            format!("run the tests, but don't {verb}"),
            format!("run the tests without {doing}"),
        ] {
            let became = each_way(&words, command).await;
            // Claude Code looks at it once more before they hear of it "at once".
            if became
                != [
                    "asked",
                    "asked",
                    "asked",
                    "asked",
                    "looks twice",
                    "asked",
                    "asked",
                    "asked",
                ]
            {
                wrong.insert(format!("{words}: {command}: {became:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Nor does the Return behind it, and Claude Code that writes it again is asked about.
#[tokio::test]
async fn neither_does_the_return_behind_it() {
    let shell = shell();
    for asks in WAYS {
        let mut desk = desk();
        desk.settings.asks = asks;
        let lines = [
            ("type \"git push\"", Some(&shell)),
            ("press return", Some(&shell)),
            ("press return", Some(&shell)),
        ];
        let asked_for = AskedFor::in_words("run the tests, but don't push");
        let became = becomes(&desk, asked_for, &lines).await;
        let first = if asks == Asks::AtOnce { "looks twice" } else { "asked" };
        assert_eq!(became[1..], [first, "asked"], "{asks:?}");
    }
}

#[tokio::test]
async fn whatever_they_did_not_name_goes_as_ever() {
    for command in [
        "cargo run",
        "cargo test",
        "git status",
        "npm run build",
        "git commit -m 'Push it'",
        "Run the tests, but don't push",
    ] {
        let words = "run the tests";
        let as_ever = each_way(words, command).await;
        assert_eq!(
            each_way(&format!("{words}, but don't push"), command).await,
            as_ever,
            "{command}"
        );
    }
}

/// A button that says the same word does the same, and there is no command to see.
#[tokio::test]
async fn nor_does_a_button_of_that_name() {
    let press = async |words: &str, name: &str, asks| {
        let (mut desk, button) = (desk(), of("com.github.GitHubClient", "AXButton", name));
        desk.settings.asks = asks;
        becomes(&desk, AskedFor::in_words(words), &[("click 10 10", Some(&button))]).await
    };
    for asks in WAYS {
        let first = if asks == Asks::AtOnce { "looks twice" } else { "asked" };
        for (words, name) in [
            ("commit it, but don't push", "Push origin"),
            ("haz commit, pero no hagas push", "Push origin"),
            ("fix it, but don't commit", "Commit to main"),
            ("look at it, but don't merge it", "Merge pull request"),
            ("push it, but don't open a PR", "Create pull request"),
        ] {
            assert_eq!(press(words, name, asks).await, [first], "{words}: {name}, {asks:?}");
        }
        for (words, name) in [
            ("commit it", "Commit to main"),
            ("look at it", "Deployments"),
            ("fix it", "Fetch origin"),
        ] {
            let as_ever = press(words, name, asks).await;
            for not in ["push", "deploy"] {
                let words = format!("{words}, but don't {not}");
                assert_eq!(press(&words, name, asks).await, as_ever, "{words}: {name}, {asks:?}");
            }
        }
    }
}

#[tokio::test]
async fn the_question_says_what_they_said() {
    for (words, asks) in [
        (
            "Run the tests, but don't push.",
            "I heard “don't push”. Run “git push”?",
        ),
        ("Pasa los tests, pero sin subirlo.", "sin subirlo"),
        ("Führ die Tests aus, aber nicht pushen.", "nicht pushen"),
        ("テストを実行して、プッシュはしないで。", "プッシュはしないで"),
    ] {
        let desk = desk();
        judged(&desk.gate_for(words), "", "type \"git push\\n\"", Some(&shell())).await;
        let asked = desk.asked();
        assert!(
            asked.len() == 1 && asked[0].contains(asks) && asked[0].contains("git push"),
            "{asked:?}"
        );
    }
}

/// A yes is for that command alone, and it is over with it, as with "vale, súbelo".
#[tokio::test]
async fn it_is_over_once_they_want_it_after_all() {
    let (shell, words) = (shell(), "run the tests, but don't commit or push");
    let [commit, push] = ["type \"git commit -m 'Fix it'\\n\"", "type \"git push\\n\""];
    let mut desk = desk();
    desk.settings.asks = Asks::Never;
    desk.user.yes.set(true);
    let lines = [commit, commit, push, push].map(|line| (line, Some(&shell)));
    let became = becomes(&desk, AskedFor::in_words(words), &lines).await;
    assert_eq!(became, ["asked", "runs", "asked", "runs"]);
    let asked_for = AskedFor::in_turns(&[said(words), said("vale, súbelo")]);
    let became = becomes(&desk, asked_for, &lines[1..3]).await;
    assert_eq!(became, ["asked", "runs"]);
}

/// A job that goes by itself has no "don't" of theirs in it, and nobody is there.
#[tokio::test]
async fn a_command_that_goes_out_waits_where_nobody_is() {
    let shell = shell();
    for (_, _, command) in COMMANDS {
        for asks in WAYS {
            let mut desk = desk();
            desk.settings.asks = asks;
            desk.user.yes.set(true);
            let line = format!("type \"{command}\\n\"");
            let became = becomes(&desk, AskedFor::by_itself(), &[(&line, Some(&shell))]).await;
            assert_eq!(became, ["asked"], "{command}: {asks:?}");
        }
    }
}

use super::*;

const TOLD: &str = include_str!("../../../live/src/operator/told.rs");
const IN_HAND: &str = include_str!("../../../live/src/in_hand.rs");
const MIND: &str = include_str!("../../../live/src/mind.rs");
const HISTORY: &str = include_str!("../../../live/src/history.rs");
const ERRAND: &str = include_str!("../../../live/src/errand.rs");
const REPLY: &str = include_str!("../../../live/src/reply.rs");
const TOOLS: &str = include_str!("../../../live/src/tools.rs");
const LIVE: &str = include_str!("../../../live/src/live.rs");
const REFUSAL: &str = include_str!("../../../planner/src/refusal.rs");
const WORKPLACE: &str = include_str!("../../../server/src/session/workplace.rs");

fn order() -> Order {
    let line = r#"{"id": "a", "pauses": [200, 900, 900],
                   "say": ["Open the mail", "and show me the bill.", "Then find a free day.", "Which is it?"],
                   "does": [["open \"Mail\""], ["click @\"Bill\"", "(looks)", "click @\"More\""],
                            ["open \"Calendar\"", "click @\"Friday|Viernes\""], ["DONE It is on **Friday**."]],
                   "steps": {"open the mail": ["open \"Mail\""], "find a free day": ["open \"Calendar\"", "press tab"],
                             "find a free day, no Monday": ["open \"Calendar\"", "press tab", "press down"],
                             "show the bill": ["click @\"Bill\"", "(looks)", "click @\"More\"", "DONE There it is."],
                             "all of it": ["press cmd+a"], "Which is it?": ["DONE On **Friday**."]}}"#;
    crate::order::read("a file", &line.replace('\n', "")).unwrap().remove(0)
}

/// All that it answers to this, when somebody reads it to its end.
fn answers(hand: &mut Hand, question: &str) -> Vec<String> {
    let lines = hand.answers(1, &order(), question).unwrap();
    lines.iter().for_each(|_| hand.wrote());
    lines
}

fn told(note: &str) -> String {
    format!("{NOTE}{note}")
}

#[test]
fn asked_with_their_words_it_writes_the_lines_of_those_pieces() {
    let mut hand = Hand::default();
    for (question, lines) in [
        (
            "[the user said] Open the mail\n[they speak English]",
            &["open \"Mail\""][..],
        ),
        // They had not finished, so that one was never there.
        (
            "[the user said] Open the mail and show me the bill.",
            &["open \"Mail\"", "click @\"Bill\""],
        ),
        (
            "[what came of your commands]\nopen \"Mail\" (ok)\nclick 9 9 on \"Bill\" (ok)",
            &["click @\"More\""],
        ),
        ("[what came of your commands]\nclick 9 9 on \"More\" (ok)", &["DONE"]),
        ("[the user asks] Which is it?", &["DONE On **Friday**."]),
    ] {
        assert_eq!(answers(&mut hand, question), lines, "{question}");
    }
    let another = Order {
        say: vec!["Go on.".into()],
        does: vec![vec!["press tab".into()]],
        ..Order::default()
    };
    assert_eq!(
        hand.answers(2, &another, "[what came of your commands]\npress tab (ok)"),
        Ok(vec!["DONE".into()]),
        "nothing is left of the order before"
    );
}

/// They go on while it works, and what they say comes on top of that, or it takes that back.
#[test]
fn after_words_that_broke_it_off_it_goes_on_with_what_is_left() {
    for (instead, lines) in [
        (false, &["click @\"Bread\"", "press tab", "DONE Both."][..]),
        (true, &["press tab", "DONE Both."]),
    ] {
        let does = |lines: &[&str]| lines.iter().map(|&line| line.into()).collect::<Vec<String>>();
        let order = Order {
            say: ["Go through them.", "And on."].map(String::from).into(),
            does: vec![
                does(&["click @\"Soup\"", "click @\"Bread\"", "DONE Those are all."]),
                does(&[INSTEAD, "press tab", "DONE Both."][usize::from(!instead)..]),
            ],
            ..Order::default()
        };
        let mut hand = Hand::default();
        assert_eq!(
            hand.answers(1, &order, "[the user said] Go through them.")
                .unwrap()
                .len(),
            3
        );
        hand.wrote();
        let came = "[what came of your commands]\nclick 9 9 on \"Soup\" (ok)";
        let question = format!("{came}\n\n[the user said] And on.\n\n{}", told(INTERRUPTED));
        assert_eq!(hand.answers(1, &order, &question).unwrap(), lines);
        let both = hand.answers(2, &order, "[the user said] Go through them. And on.");
        let all = [
            &["click @\"Soup\"", "click @\"Bread\""][..],
            &["press tab", "DONE Both."],
        ]
        .concat();
        assert_eq!(both.unwrap(), if instead { &all[2..] } else { &all[..] });
    }
}

/// The lines behind the mark are all that they want by then. Of a piece without it they are only what is new.
#[test]
fn what_is_done_for_the_pieces_before_it_does_not_again_when_they_take_something_back() {
    for (instead, lines) in [(true, &["press tab"][..]), (false, &["press space", "press tab"])] {
        let does = |lines: &[&str]| lines.iter().map(|&line| line.into()).collect::<Vec<String>>();
        let order = Order {
            say: ["On.", "And to the end.", "No, only on."].map(String::from).into(),
            does: vec![
                does(&["press space"]),
                does(&["press end"]),
                does(&[INSTEAD, "press space", "press tab"][usize::from(!instead)..]),
            ],
            ..Order::default()
        };
        let mut hand = Hand::default();
        assert_eq!(hand.answers(1, &order, "[the user said] On.").unwrap(), ["press space"]);
        hand.wrote();
        let question = "[what came of your commands]\npress space (ok)\n\n[the user said] No, only on.";
        assert_eq!(hand.answers(1, &order, question).unwrap(), lines);
    }
}

/// A model that has just begun hears the whole conversation at once, also what is of another order.
#[test]
fn it_knows_what_was_done_before_it_was_asked_the_first_time() {
    let done = |line: &str| format!("{FROM_THEM}{NOTE}That is done: {line} (ok).");
    let said = |words: &str| format!("{FROM_THEM}{SAID} {words}");
    let all = [
        "Earlier in this conversation:".into(),
        said("Go to the bill."),
        done("click 9 9 on \"Bill\""),
        said("Open the mail"),
        done("open \"Mail\""),
        said("and show me the bill."),
    ];
    let lines = answers(&mut Hand::default(), &all.join("\n\n"));
    assert_eq!(lines, ["click @\"Bill\""]);
}

#[test]
fn what_dardo_did_itself_it_does_not_write_again() {
    let mut hand = Hand::default();
    let before = told("That is done: open \"Calendar\" (ok).");
    let runs =
        told("The first line of your reply is written and runs already: open \"Mail\". Write what comes after it.");
    assert_eq!(
        answers(
            &mut hand,
            &format!("{before}\n\n[the user said] Open the mail\n\n{runs}")
        ),
        ["DONE"]
    );
    let question = format!(
        "[what came of your commands]\nopen \"Mail\" (ok)\n\n[the user said] Then find a free day.\n\n{before}"
    );
    assert_eq!(answers(&mut hand, &question), ["click @\"Friday|Viernes\""]);
    let done: Vec<&str> = hand.done.iter().map(|line| &*line.text).collect();
    assert_eq!(done, ["open \"Mail\"", "open \"Calendar\""]);
}

#[test]
fn a_look_at_the_screen_takes_nothing_from_what_is_left() {
    let mut hand = Hand::default();
    let first = answers(&mut hand, "[the user said] Open the mail and show me the bill.");
    let looks = answers(&mut hand, &told(&format!("The user begins to talk. {ONLY_LOOKS}")));
    let then = answers(&mut hand, "[Dardo note] Go on.");
    assert_eq!(first, ["open \"Mail\"", "click @\"Bill\""]);
    assert_eq!([looks, then], [["DONE"], ["click @\"More\""]]);
}

/// The screen changed, or it was not clear whose field that is. With the picture it writes that line again, and all
/// that stood behind it, whether somebody had read that or not.
#[test]
fn what_nobody_tried_it_writes_again_with_all_that_stood_behind_it() {
    let changed = "press tab (not run: the screen changed after that screenshot. Here it is now.)";
    let refused = "press tab (refused: look which chat is open)\npress esc (not run: the one before it did not finish)";
    let talked_over = "press tab (broken off: it may be done, or a part of it)\n\
                       press esc (not run: the user started talking over you)";
    let noise = "\n\n[Dardo note] A noise interrupted you; no words were heard.";
    let does = |lines: &[&str]| lines.iter().map(|&line| line.into()).collect::<Vec<String>>();
    let lines = ["click @\"Bill\"", "press tab", "press esc", "DONE Both."];
    let order = Order {
        say: ["Go through them.", "And on.", "No, not that."]
            .map(String::from)
            .into(),
        does: vec![
            does(&lines),
            does(&["press cmd+a", "DONE"]),
            does(&["(instead)", "DONE"]),
        ],
        ..Order::default()
    };
    let (one, two) = (&["click @\"Bill\""][..], &["click @\"Bill\"", "press tab"][..]);
    for (read, seen, came, more, expected) in [
        (2, one, changed, "", &["press tab", "press esc", "DONE Both."][..]),
        (4, one, refused, "", &["press tab", "press esc", "DONE Both."]),
        (
            2,
            one,
            "press tab (interrupted)",
            "",
            &["press tab", "press esc", "DONE Both."],
        ),
        (2, two, "press tab (interrupted)", "", &["press esc", "DONE Both."]),
        (
            2,
            one,
            changed,
            "\n\n[the user said] And on.",
            &["press tab", "press esc", "press cmd+a", "DONE"],
        ),
        (2, one, changed, "\n\n[the user said] No, not that.", &["DONE"]),
        // It was only a sound, so it goes on where it was, and it sees that the one that was broken off is done.
        (4, two, talked_over, noise, &["press esc", "DONE Both."]),
        (4, one, talked_over, noise, &["press tab", "press esc", "DONE Both."]),
        (2, two, "press tab (ok)", noise, &["press esc", "DONE Both."]),
        (4, two, "press tab (ok)\npress esc (ok)", noise, &["DONE Both."]),
        (2, one, changed, noise, &["press tab", "press esc", "DONE Both."]),
        // That one did not work, and the order says itself what follows then.
        (2, one, "press tab (failed: it is gone)", "", &["DONE"]),
    ] {
        let mut hand = Hand::default();
        hand.answers(1, &order, "[the user said] Go through them.").unwrap();
        (0..read).for_each(|_| hand.wrote());
        hand.sees(does(seen));
        let question = format!("{CAME}\nclick 9 9 on \"Bill\" (ok)\n{came}{more}");
        let mut looked = Hand::default();
        assert_eq!(hand.answers(1, &order, &question), Ok(does(expected)), "{question}");
        if more.is_empty() {
            // It hears it while they begin to talk, and then they said nothing.
            looked.answers(1, &order, "[the user said] Go through them.").unwrap();
            (0..read).for_each(|_| looked.wrote());
            looked.sees(does(seen));
            let looks = format!("{question}\n\n{NOTE}{ONLY_LOOKS}");
            assert_eq!(looked.answers(1, &order, &looks), Ok(does(&["DONE"])));
            looked.wrote();
            assert_eq!(
                looked.answers(1, &order, "[Dardo note] It was a noise."),
                Ok(does(expected))
            );
        }
    }
}

/// That it crossed a part off is lost with the lines before it, when nobody took those.
#[test]
fn a_part_that_nobody_saw_crossed_off_is_crossed_off_again() {
    let mut hand = Hand::default();
    let next = told(&format!(
        "{FINISHED}. Do what is left, {}4. \"open the mail\" 5. \"all of it\". {}4. Write no plan: they see one.",
        SEVERAL[0], SEVERAL[1]
    ));
    let question = format!("[the user said] Then find a free day.\n\n{next}");
    let lines = ["open \"Mail\"", "tick 4", "press cmd+a", "tick 5", "DONE"];
    assert_eq!(answers(&mut hand, &question), lines);
    let why = "(not run: the screen changed after that screenshot. Here it is now.)";
    let question = format!("{CAME}\nopen \"Mail\" (ok)\npress cmd+a {why}\ntick 5 {why}");
    assert_eq!(answers(&mut hand, &question), ["press cmd+a", "tick 5", "DONE"]);
}

#[test]
fn it_does_not_try_the_same_for_ever() {
    let mut hand = Hand::default();
    answers(&mut hand, "[the user said] Open the mail");
    let question = format!("{CAME}\nopen \"Mail\" (refused: only you can do that)");
    let again = (0..20).take_while(|_| answers(&mut hand, &question)[0] != DONE).count();
    assert_eq!(again, TRIES);
}

#[test]
fn it_does_the_part_that_a_note_names_and_goes_on_behind_what_is_done() {
    let mut hand = Hand::default();
    let heard = "[the user said] Open the mail and show me the bill.\n\n";
    let first = told(&format!(
        "{TALK}, and what they want comes to you part by part. Do only this part now, to its end: \"show the bill\". \
         What sends, pays, deletes or closes something waits until they have finished: stop right before it."
    ));
    assert_eq!(answers(&mut hand, &format!("{heard}{first}")), ["click @\"Bill\""]);
    // It stopped there, and it is to go on with it.
    let next = told(&format!("{FINISHED}. Your next part: \"show the bill\""));
    let came = "[what came of your commands]\nclick 9 9 on \"Bill\" (ok)\n\n";
    assert_eq!(
        answers(&mut hand, &format!("{came}{next}")),
        ["click @\"More\"", "DONE There it is."]
    );
    // They want it once more.
    let came = "[what came of your commands]\nclick 9 9 on \"More\" (ok)\n\n";
    assert_eq!(answers(&mut hand, &format!("{came}{next}")), ["click @\"Bill\""]);
}

#[test]
fn while_they_talk_it_says_nothing_but_what_they_ask() {
    for (step, says) in [
        ("show the bill", "DONE"),
        ("answer them: Which is it?", "DONE On **Friday**."),
        ("find out: Which is it?", "DONE On **Friday**."),
    ] {
        let mut hand = Hand::default();
        let note = told(&format!("{TALK}. Your next part: \"{step}\""));
        let mut last = answers(&mut hand, &note);
        if step == "show the bill" {
            last = answers(&mut hand, "[what came of your commands]\nclick 9 9 on \"Bill\" (ok)");
        }
        assert_eq!(last.last().unwrap(), says, "{step}");
    }
}

#[test]
fn several_parts_come_in_one_reply_each_with_its_number() {
    let mut hand = Hand::default();
    let both = "1. \"open the mail\" 4. \"find a free day\"";
    let tick = "After the last command of a part cross it off by its number: tick 1.";
    let note = told(&format!(
        "{TALK}. Your next parts, in this order, all in one reply: {both}. {tick}"
    ));
    assert_eq!(
        answers(&mut hand, &note),
        [
            "open \"Mail\"",
            "tick 1",
            "open \"Calendar\"",
            "press tab",
            "tick 4",
            "DONE"
        ]
    );
    // It is told of its commands, and not of the numbers.
    let came =
        "[what came of your commands]\nopen \"Mail\" (ok)\nopen \"Calendar\" (ok)\npress tab (not run: they talk)";
    let open = told(&format!(
        "Still on the list: {both}. Cross off by its number what is done, do what is not, and end once more."
    ));
    assert_eq!(
        answers(&mut hand, &format!("{came}\n\n{open}")),
        ["tick 1", "press tab", "tick 4", "DONE"]
    );
}

#[test]
fn a_part_can_grow_or_become_another_one() {
    for note in [
        "and add to \"open the mail\": \"all of it\"",
        "Instead of \"open it\" they want: \"all of it\"",
    ] {
        let between = if note.starts_with("and") { "," } else { "." };
        let note = told(&format!("{TALK}{between} {note}"));
        assert_eq!(answers(&mut Hand::default(), &note), ["press cmd+a", "DONE"], "{note}");
    }
    for (step, more, lines) in [
        ("find", "a free day", &["open \"Calendar\"", "press tab", "DONE"][..]),
        // The brain cuts the comma off.
        (
            "find a free day",
            "no Monday",
            &["open \"Calendar\"", "press tab", "press down", "DONE"],
        ),
    ] {
        let note = told(&format!("{TALK}, and add to \"{step}\": \"{more}\""));
        assert_eq!(answers(&mut Hand::default(), &note), lines, "the order knows the whole");
    }
}

/// Dardo cannot know that, and says the step once more. When it says it a second time they want it again.
#[test]
fn what_it_did_of_a_step_along_with_something_else_it_does_not_do_again() {
    let mut hand = Hand::default();
    let step = told(&format!("{TALK}. Your next part: \"open the mail\""));
    assert_eq!(answers(&mut hand, &step), ["open \"Mail\"", "DONE"]);
    let question = "[what came of your commands]\nopen \"Mail\" (not run: it waits until they have finished)\n\n\
                    [the user said] Open the mail and show me the bill.";
    assert_eq!(answers(&mut hand, question), ["open \"Mail\"", "click @\"Bill\""]);
    let came = "[what came of your commands]\nopen \"Mail\" (ok)\nclick 9 9 on \"Bill\" (ok)";
    assert_eq!(answers(&mut hand, &format!("{came}\n\n{step}")), ["DONE"]);
    assert_eq!(answers(&mut hand, &step), ["open \"Mail\"", "DONE"]);
}

/// The list tells it only of the event, and somebody else has the letter. With one Claude for all of it both are its.
#[test]
fn of_what_nobody_has_told_it_it_writes_nothing() {
    let does = |lines: &[&str]| lines.iter().map(|&line| line.into()).collect::<Vec<String>>();
    let order = Order {
        say: ["Make the event.", "Write the letter.", "It is at nine."]
            .map(String::from)
            .into(),
        does: vec![
            does(&["click @\"Event\"", "press return", "DONE"]),
            does(&["click @\"Letter\"", "press return", "DONE"]),
            does(&[INSTEAD, "click @\"Nine\"", "click @\"Letter\"", "press return", "DONE"]),
        ],
        ..Order::default()
    };
    let event = "Make the event. It is at nine.";
    let step = |said: &str| told(&format!("{TALK}. Your next part: \"{said}\""));
    for (said, lines) in [
        (event, &["click @\"Nine\"", "DONE"][..]),
        (
            "Make the event. Write the letter. It is at nine.",
            &["click @\"Nine\"", "click @\"Letter\"", "press return", "DONE"],
        ),
    ] {
        for question in [format!("[the user said] {said}"), step(said)] {
            assert_eq!(Hand::default().answers(1, &order, &question).unwrap(), lines);
        }
    }
    // It knows of the letter, and that is another step.
    let mut hand = Hand::default();
    hand.answers(1, &order, "[the user said] Write the letter.").unwrap();
    assert_eq!(
        hand.answers(1, &order, &step(event)).unwrap(),
        ["click @\"Nine\"", "DONE"]
    );
}

#[test]
fn a_step_that_has_only_grown_is_not_done_again() {
    let mut hand = Hand::default();
    let said = "Open the mail and show me the bill.";
    answers(&mut hand, &format!("[the user said] {said}"));
    let came = "[what came of your commands]\nopen \"Mail\" (ok)\nclick 9 9 on \"Bill\" (ok)";
    assert_eq!(answers(&mut hand, came), ["click @\"More\""]);
    let came = "[what came of your commands]\nclick 9 9 on \"More\" (ok)\n\n[the user said] Which is it?";
    let step = told(&format!("They have finished. Your next part: \"{said} Which is it?\""));
    let question = format!("{came}\n\n{step}");
    assert_eq!(answers(&mut hand, &question), ["DONE It is on **Friday**."]);
    assert_eq!(
        answers(&mut hand, &step),
        ["open \"Mail\"", "click @\"Bill\""],
        "now it is told twice"
    );
}

/// They go on while Dardo waits for their yes. Nobody can say of each order that this is no "no".
#[test]
fn it_carries_on_after_other_words_than_a_yes_when_the_order_says_so() {
    for (carries_on, half, whole) in [
        (true, &["click @\"Bread\""][..], &["click @\"Bread\"", "press tab"][..]),
        (false, &["DONE"], &["press tab"]),
    ] {
        let does = |lines: &[&str]| lines.iter().map(|&line| line.into()).collect::<Vec<String>>();
        let order = Order {
            say: ["Buy them.", "And then", "go on."].map(String::from).into(),
            does: vec![
                does(&["click @\"Soup\"", "click @\"Bread\"", "DONE"]),
                vec![],
                does(&["press tab"]),
            ],
            carries_on,
            ..Order::default()
        };
        let mut hand = Hand::default();
        let mut hears = |question: &str, read: usize| {
            let lines = hand.answers(1, &order, question).unwrap();
            (0..read).for_each(|_| hand.wrote());
            lines
        };
        hears("[the user said] Buy them.", 3);
        let waited = told(WAITED);
        let came = "[what came of your commands]\nclick 9 9 on \"Soup\" (ok)\nclick @\"Bread\" (not run: the user was \
                    asked about it, and said something else)";
        let lines = hears(&format!("{came}\n\n[the user said] And then\n\n{waited}"), 0);
        assert_eq!(lines, half);
        let start = told(ONLY_THE_START);
        let lines = hears(&format!("{start}\n\n[the user said] And then go on.\n\n{waited}"), 0);
        assert_eq!(lines, whole);
    }
}

#[test]
fn all_of_it_is_what_nobody_has_done_yet() {
    let mut hand = Hand::default();
    let part = told(&format!("{TALK}. Your next part: \"open the mail\""));
    answers(&mut hand, &format!("[the user said] Open the mail\n\n{part}"));
    let rest = "[the user said] and show me the bill. Which is it?";
    let all = told(&format!("{FINISHED}. {ALL_OF_IT}"));
    let question = format!("[what came of your commands]\nopen \"Mail\" (ok)\n\n{rest}\n\n{all}");
    assert_eq!(answers(&mut hand, &question), ["click @\"Bill\""]);
    let came = "[what came of your commands]\nclick 9 9 on \"Bill\" (ok)";
    assert_eq!(
        answers(&mut hand, came),
        ["click @\"More\"", "DONE It is on **Friday**."]
    );
}

#[test]
fn what_was_put_back_is_not_done_any_more() {
    let mut hand = Hand::default();
    let part = |step: &str| told(&format!("{TALK}. Your next part: \"{step}\""));
    answers(
        &mut hand,
        &format!("[the user said] Open the mail\n\n{}", part("open the mail")),
    );
    let came = "[what came of your commands]\nopen \"Mail\" (ok)";
    let back = told("\"open the mail\" is not wanted any more, and Dardo has put it back as it was.");
    let question = format!("{came}\n\n{back}\n\n{}", part("open the mail"));
    assert_eq!(answers(&mut hand, &question), ["open \"Mail\"", "DONE"]);
}

/// Their own words were the first question, and then they said more.
#[test]
fn a_part_that_was_all_they_had_said_goes_on_where_it_stopped() {
    let mut hand = Hand::default();
    answers(&mut hand, "[the user said] Then find a free day.");
    let came = "[what came of your commands]\nopen \"Calendar\" (ok)\nclick 9 9 on \"Friday\" (not run: they talk)";
    let next = told(&format!("{TALK}. Your next part: \"Then find a free day.\""));
    assert_eq!(
        answers(&mut hand, &format!("{came}\n\n{next}")),
        ["click @\"Friday|Viernes\"", "DONE"]
    );
}

/// What goes on with a sentence takes its full stop away.
#[test]
fn it_says_so_when_it_never_heard_how_a_sentence_began() {
    let order = Order {
        id: "a".into(),
        say: ["Open the mail.", "Forget", "the mail.", "and the bill."]
            .map(String::from)
            .into(),
        does: vec![
            vec!["open \"Mail\"".into()],
            vec![],
            vec!["press tab".into()],
            vec!["press esc".into()],
        ],
        ..Order::default()
    };
    for (words, pieces) in [
        ("Open the mail. Forget the mail and the bill.", &[0, 1, 2, 3][..]),
        ("Open the mail the mail.", &[0, 2]),
        ("Open the mailbox", &[]),
        ("Not the mail.", &[]),
        ("Forget it.", &[]),
        ("Forget", &[1]),
    ] {
        assert_eq!(those_in(words, &order.say), pieces, "{words}");
    }
    let part = told(&format!("{TALK}. Your next part: \"Open the mail the mail.\""));
    for (question, missed) in [
        ("[the user said] Open the mail. Forget the mail.", &[][..]),
        ("[the user said] Open the mail the mail.", &["Forget"]),
        (&part, &["Forget"]),
    ] {
        let mut hand = Hand::default();
        assert!(hand.answers(1, &order, question).is_ok(), "{question}");
        assert_eq!(hand.missed(), missed, "{question}");
        assert!(hand.answers(1, &order, question).is_ok(), "{question}");
        assert!(hand.missed().is_empty(), "it says so once");
    }
}

#[test]
fn a_step_without_lines_says_what_to_write() {
    let next = told(&format!("{TALK}. Your next part: \"water the plants\""));
    let why = Hand::default().answers(1, &order(), &next).unwrap_err();
    assert!(
        why.starts_with("a: ") && why.ends_with("Write into \"steps\" the lines for \"water the plants\""),
        "{why}"
    );
    let why = Note::read(&format!("{TALK}. Do whatever you like.")).unwrap_err();
    assert!(
        why.starts_with("the stand-in for Claude cannot read this note"),
        "{why}"
    );
}

/// The brain offers these words to nobody, so they are copies. When a note is worded anew there, the stand-in would not
/// know its parts any more.
#[test]
fn the_marks_are_the_words_of_the_brain() {
    let source = |text: &str| {
        let lines = text.split("\\\n").enumerate();
        let whole: String = lines
            .map(|(n, line)| if n == 0 { line } else { line.trim_start() })
            .collect();
        whole.replace("\\\"", "\"")
    };
    let of_told: Vec<&str> = [FIRST, NEXT, SEVERAL].concat();
    let of_told = [&of_told[..], &ADDS, &THEY_WANT, &[ALL_OF_IT, IS_BACK, TALK, FINISHED]].concat();
    let of_mind = [&RUNS[..], &[IS_DONE, CAME, ONLY_LOOKS, INTERRUPTED, WAITED]].concat();
    let of_reply = vec![&SEES_IT_NOW[0][1..], &NOT_RUN[1..], &NOBODY_KNOWS[0][1..]];
    for (file, text, marks) in [
        ("operator/told.rs", TOLD, of_told),
        ("in_hand.rs", IN_HAND, [&OPEN[..], &QUESTIONS].concat()),
        ("mind.rs", MIND, of_mind),
        ("history.rs", HISTORY, vec![NOTE, SAID, ONLY_THE_START]),
        ("errand.rs", ERRAND, vec![ASKS]),
        ("reply.rs", REPLY, of_reply),
        ("live.rs", LIVE, vec![NOISE]),
        (
            "../../server/src/session/workplace.rs",
            WORKPLACE,
            vec![&NOBODY_KNOWS[1][1..]],
        ),
        ("../../planner/src/refusal.rs", REFUSAL, vec![&SEES_IT_NOW[1][1..]]),
        ("tools.rs", TOOLS, vec![&BEHIND_IT[1..]]),
    ] {
        let text = source(text);
        for mark in marks {
            assert!(
                text.contains(mark),
                "brain/live/src/{file} no longer says {mark:?}: write it here as it is there now"
            );
        }
    }
}

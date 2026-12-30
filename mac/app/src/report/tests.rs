use std::{fs, slice};

use dardo_data::{Moment, Record};
use dardo_kernel::Config;
use dardo_protocol::Mode;
use dardo_protocol::brain::{Answer, Asks, OrderLine, Question};
use dardo_system::Rect;
use dardo_text::Language;
use serde_json::json;

use super::*;
use crate::orders::Orders;
use crate::settings::Settings;

const SEEN: &str = "Screen 1512 x 982 at 2x, picture 1280 x 831";

fn line(line: &str, how: &str) -> OrderLine {
    OrderLine {
        line: line.into(),
        how: how.into(),
        after_ms: 400,
        seen: Some("/home/ana/.dardo/pictures/2026-12-23 00.41.07.123.jpg".into()),
        ..OrderLine::default()
    }
}

fn order(ended: End, did: &[(&str, &str)]) -> Order {
    Order {
        at: at_the_time(),
        said: "send the invoice to Ana".into(),
        by: By::Voice,
        who: None,
        app: Some("Mail".into()),
        did: did.iter().map(|(what, how)| line(what, how)).collect(),
        ended,
        why: None,
        took_ms: 900,
    }
}

/// In seconds since 1970: a failure is about what was done then.
fn at_the_time() -> f64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    now.as_secs_f64() - 1.0
}

/// The title and the lines of what is written there, without those that every page has.
fn written(report: &Report) -> (String, Vec<String>) {
    let page = report.page(&[SEEN.into()]);
    assert!(room(&page) <= LONGEST, "{page}");
    let page = Url::parse(&page).unwrap();
    assert!(
        page.as_str().starts_with(&format!("{REPOSITORY}/issues/new?")),
        "{page}"
    );
    let mut parts = page.query_pairs().map(|(_, part)| part.into_owned());
    let title = parts.next().unwrap();
    let mut lines: Vec<String> = parts.next().unwrap().lines().map(String::from).collect();
    assert_eq!(lines.pop().as_deref(), Some(SEEN));
    lines.pop_if(|last| last.is_empty());
    (title, lines)
}

fn told(evidence: &Evidence, orders: &[Order]) -> Option<(String, Vec<String>)> {
    evidence.report(orders, &Fault::default()).as_ref().map(written)
}

fn fails(what: &str, tried: &[&str]) -> Evidence {
    let mut evidence = Evidence::default();
    evidence.fails(what, &tried.iter().map(|&tried| tried.into()).collect::<Vec<_>>(), true);
    evidence
}

fn fault(what: &str, wanted: &str, said: &str) -> Fault {
    let [what, wanted, said] = [what, wanted, said].map(String::from);
    Fault { what, wanted, said }
}

const WRITE_IT: &str = "<!-- What had you asked for? Write it here, if everybody may read it. -->";

#[test]
fn the_card_says_what_was_tried_and_the_record_what_was_done() {
    let evidence = fails(
        "I could not copy the links.",
        &["Open it: it is gone", "Load it again: the same"],
    );
    let last = order(End::Failed, &[("press cmd+r", "ok")]);
    let (title, lines) = told(&evidence, &[last]).unwrap();
    assert_eq!(title, "I could not copy the links.");
    assert_eq!(
        lines,
        [
            WRITE_IT,
            "",
            "What it tried, in its words:",
            "1. Open it: it is gone",
            "2. Load it again: the same",
            "",
            "What it did, in 0.9 s:",
            "1. Pressed cmd+r in Mail",
        ]
    );
    // It was about nothing that was done, or nobody knows more.
    let long_ago = Order {
        at: 20.0,
        ..order(End::Done, &[("press cmd+r", "ok")])
    };
    for orders in [&[long_ago][..], &[]] {
        assert_eq!(
            told(&fails("No network.", &[]), orders).unwrap(),
            ("No network.".into(), vec![])
        );
    }
}

#[test]
fn it_says_how_large_the_screen_and_its_picture_are() {
    let area = Rect::new(0.0, 0.0, 1512.0, 982.0);
    let (id, scale) = (1, 2.0);
    let screen = Some(Display { id, area, scale });
    let picture = Mapping {
        width: 1280,
        height: 831,
        display: id,
        area,
    };
    assert_eq!(sizes(screen, 1, Some(picture)), SEEN);
    assert_eq!(sizes(screen, 1, None), "Screen 1512 x 982 at 2x, no picture yet");
    assert_eq!(
        sizes(screen, 3, None),
        "Screen 1512 x 982 at 2x, one of 3, no picture yet"
    );
    assert_eq!(sizes(None, 0, None), "No screen, no picture yet");
}

/// Nobody has said what went wrong: a brain of before writes the word alone.
#[test]
fn without_a_word_of_it_the_title_is_what_did_not_work() {
    let title = |ended, did: &[(&str, &str)]| told(&Evidence::default(), &[order(ended, did)]).unwrap().0;
    let refused = "refused: you have pressed this already, and it may be paid: look at the page, and wait as long as it \
                   is busy. If it shows that nothing was paid, write the line again";
    for (ended, did, expected) in [
        (
            End::Done,
            &[("type (9 letters)", "error: no_echo"), ("press cmd+w", "ok")][..],
            "Typed 9 letters: the terminal does not show the text",
        ),
        (
            End::Done,
            &[("press return", refused)],
            "Pressed return: refused: you have pressed this already, and it may be paid",
        ),
        (End::ByEsc, &[("press cmd+w", "ok")], "I stopped it after 0.9 s"),
        (End::Done, &[("press cmd+w", "ok")], "It did not do what I asked"),
    ] {
        assert_eq!(title(ended, did), expected);
    }
}

#[test]
fn each_step_says_what_it_was_where_and_what_came_of_it() {
    let on = |kind: Option<&str>, name: Option<&str>, line: OrderLine| OrderLine {
        kind: kind.map(String::from),
        on: name.map(String::from),
        ..line
    };
    let all = order(End::Done, &[]);
    let steps = |did: Vec<OrderLine>| {
        let evidence = Evidence {
            apps: vec!["Notes".into(), "Budget of Ana".into()],
            told: vec!["Ana".into()],
            ..Evidence::default()
        };
        told(&evidence, &[Order { did, ..all.clone() }]).unwrap().1.split_off(3)
    };
    for (did, expected) in [
        (
            on(Some("button"), Some("\"Send\""), line("click 1 2", "ok")),
            "Clicked a button in Mail",
        ),
        (
            on(None, Some("\"Send\""), line("click 1 2", "ok")),
            "Clicked something with a name in Mail",
        ),
        // An older record has the kind of what has no name.
        (
            on(None, Some("the textarea in \"Ana\""), line("click 1 2", "ok")),
            "Clicked a text area in Mail",
        ),
        (
            on(None, None, line("click 1 2", "ok")),
            "Clicked in Mail, where it knew of nothing",
        ),
        // Nobody has looked what is there.
        (
            line("click 1 2", "not run: the one before it did not finish"),
            "Clicked in Mail: not done, the one before it did not finish",
        ),
        (
            line("click @\"Ana\"", "could not find \"Ana\" on screen"),
            "Clicked \"…\" in Mail: could not find \"…\" on screen",
        ),
        (
            on(Some("textarea"), Some("\"To Ana\""), line("type (9 letters)", "ok")),
            "Typed 9 letters in a text area in Mail",
        ),
        (
            on(Some("textfield"), None, line("press return", "ok")),
            "Pressed return in a text field in Mail",
        ),
        (
            line("press cmd+w", "nothing changed"),
            "Pressed cmd+w in Mail: nothing changed",
        ),
        (line("scroll 1 2 down", "nothing changed"), "Scrolled in Mail"),
        (line("tab \"Ana\"", "ok"), "Went to a tab by its name in Mail"),
        (line("tab 3", "ok"), "Went to tab 3 of the terminal in Mail"),
        (
            line("choose \"File > Send to Ana\"", "ok"),
            "Chose a command in the menus in Mail",
        ),
        (line("open \"Notes\"", "ok"), "Opened Notes"),
        (line("open \"Budget of Ana\"", "ok"), "Opened an app"),
        (line("open \"Letter to Ana\"", "ok"), "Opened something by its name"),
        (line("open \"https://example.com/ana\"", "ok"), "Opened a page"),
        (
            line("open \"https://example.com/ana\" to read", "ok"),
            "Looked at a page",
        ),
        (line("open \"~/ana/letter.txt\"", "ok"), "Opened a file or a folder"),
        (
            line("open \"Bluetooth settings\"", "ok"),
            "Opened a page of the settings",
        ),
        (line("open \"Dardo settings\"", "ok"), "Opened Dardo settings"),
        (line("theirs (14 letters)", "ok"), "Left something to me"),
        (line("plan 9", "ok"), "Made a list of 9"),
        (
            line("delegate (7 letters)", "ok"),
            "Began a task in the background: 7 hidden letters",
        ),
        (
            line("tick", "the one before it comes first"),
            "Crossed one off the list: the one before it comes first",
        ),
    ] {
        assert_eq!(steps(vec![did, line("press cmd+w", "ok")])[0], format!("1. {expected}"));
    }
    // It says something and looks at the screen all the time.
    let quiet = [
        "say (7 letters)",
        "show 1000",
        "tick",
        "answer",
        "done",
        "report",
        "wait 200",
        "note (3 letters)",
    ];
    let did = quiet
        .map(|quiet| line(quiet, "ok"))
        .into_iter()
        .chain([line("press cmd+w", "ok")])
        .collect();
    assert_eq!(steps(did), ["1. Pressed cmd+w in Mail"]);
}

/// The app stands there once, as long as it is the same one.
#[test]
fn what_is_the_same_in_a_row_is_one_line() {
    let click = |app: Option<&str>| OrderLine {
        app: app.map(String::from),
        kind: Some("button".into()),
        ..line("click 1 2", "ok")
    };
    let while_they_talk = "not run: the user started talking over you";
    let did = vec![
        click(None),
        click(None),
        click(None),
        click(Some("Notes")),
        line("type (9 letters)", "ok"),
        line("type (12 letters)", "ok"),
        line("press return", "ok"),
        line("press cmd+w", while_they_talk),
        line("click 1 2", while_they_talk),
        line("click 1 2", while_they_talk),
        OrderLine {
            after_ms: 25_000,
            ..line("press cmd+w", "ok")
        },
    ];
    let lines = told(
        &Evidence::default(),
        &[Order {
            did,
            ..order(End::Done, &[])
        }],
    )
    .unwrap()
    .1;
    assert_eq!(
        lines[3..],
        [
            "1. Clicked a button in Mail, 3 times",
            "2. Clicked a button in Notes",
            "3. Typed 2 texts with 21 letters in Mail",
            "4. Pressed return",
            "5. 2 clicks, 1 key pressed in Mail: not done, the user started talking over you",
            "6. Pressed cmd+w, 25 s later",
        ]
    );
}

/// Nobody finds anything in a look that was left out, nor in a line that ran a moment later.
#[test]
fn what_was_not_run_says_once_why_and_only_when_somebody_misses_it() {
    let talks = "not run: the user started talking over you";
    let waits = "not run: it waits until they have finished";
    let not_run = |after_ms, line: &str, how: &str| OrderLine {
        how: how.into(),
        ..after(after_ms, line)
    };
    let in_notes = |line| OrderLine {
        app: Some("Notes".into()),
        ..line
    };
    let did = vec![
        after(1_000, "click 1 2"),
        not_run(2_000, "press return", waits),
        not_run(4_000, "press return", waits),
        in_a_text(after(6_000, "press return"), "To"),
        not_run(7_000, "show 800", "not run: the one before it did not finish"),
        not_run(9_000, "press cmd+n", waits),
        after(22_000, "press cmd+n"),
        not_run(23_000, "type (12 letters)", talks),
        not_run(23_000, "press return", talks),
        not_run(23_000, "tick 2", talks),
        in_notes(not_run(23_000, "type (4 letters)", talks)),
        not_run(23_000, "show 1500", talks),
        not_run(23_000, "open \"Notes\"", talks),
        not_run(23_000, "say \"It is done.\"", talks),
    ];
    let order = at(0.0, "write to Nora", End::Done, "Mail", 24_000, did);
    let lines = told(&Evidence::default(), &[order]).unwrap().1;
    assert_eq!(
        lines[3..],
        [
            "1. Clicked in Mail, where it knew of nothing",
            "2. Pressed return in a text area",
            "3. Pressed cmd+n: not done, it waits until they have finished",
            "4. Pressed cmd+n, 13 s later",
            "5. 2 texts typed, 1 key pressed, 2 other steps in Mail, Notes: not done, the user started talking over you",
        ]
    );
}

fn asked(how: Asks, rule: &str, says: &str, answer: Answer, took_ms: i64) -> Question {
    Question {
        how,
        rule: rule.into(),
        does: vec![],
        says: says.into(),
        answer,
        took_ms,
    }
}

#[test]
fn each_question_has_its_rule_the_answer_and_how_long_it_took() {
    let risky = |answer, took_ms| asked(Asks::First, "risk 0.75 >= 0.6", "¿Pulso eso en \"…\"?", answer, took_ms);
    let click = |after_ms, asked: Vec<Question>| OrderLine {
        after_ms,
        asked,
        ..line("click 1 2", "ok")
    };
    let did = vec![
        click(21_400, vec![risky(Answer::Yes, 21_000)]),
        click(24_400, vec![risky(Answer::Yes, 2_000)]),
        OrderLine {
            after_ms: 30_000,
            asked: vec![Question {
                does: vec!["deletes".into()],
                ..risky(Answer::No, 4_000)
            }],
            ..line("press cmd+backspace", "denied: risk 0.75 >= 0.6 (not confirmed)")
        },
        // It was over before anybody could read it.
        click(30_100, vec![asked(Asks::Tells, "sends", "Lo envío", Answer::Yes, 3)]),
        click(
            33_200,
            vec![asked(Asks::Tells, "sends", "Lo envío", Answer::Yes, 3_000)],
        ),
        click(
            40_200,
            vec![asked(
                Asks::Leaves,
                "only they can",
                "Entra con tu cuenta",
                Answer::Gone,
                7_000,
            )],
        ),
    ];
    let lines = told(
        &Evidence::default(),
        &[Order {
            did,
            ..order(End::Done, &[])
        }],
    )
    .unwrap()
    .1;
    assert_eq!(
        lines[3..],
        [
            "1. Clicked in Mail, where it knew of nothing, 2 times",
            "   - asked first: ¿Pulso eso en \"…\"? (rule: risk 0.75 >= 0.6). I said yes after 21 s and 2 s",
            "2. Pressed cmd+backspace",
            "   - asked first: ¿Pulso eso en \"…\"? (rule: risk 0.75 >= 0.6, deletes). I said no after 4 s",
            "3. Clicked, where it knew of nothing",
            "4. Clicked, where it knew of nothing",
            "   - said what comes: Lo envío (rule: sends). I let it go after 3 s",
            "5. Clicked, where it knew of nothing",
            "   - left it to me: Entra con tu cuenta (rule: only they can). It was gone after 7 s",
        ]
    );
}

fn at(seconds: f64, said: &str, ended: End, app: &str, took_ms: i64, did: Vec<OrderLine>) -> Order {
    Order {
        at: at_the_time() - 600.0 + seconds,
        said: said.into(),
        app: Some(app.into()),
        took_ms,
        did,
        ..order(ended, &[])
    }
}

/// "press return" after so many milliseconds.
fn after(after_ms: i64, what: &str) -> OrderLine {
    OrderLine {
        after_ms,
        ..line(what, "ok")
    }
}

/// They talk while it works, so what they had asked for is in many orders, and the last one says nothing.
#[test]
fn a_job_is_all_that_went_on_from_what_they_had_asked_for() {
    let blind = |after_ms, took_ms| OrderLine {
        asked: vec![asked(
            Asks::First,
            "risk 0.75 >= 0.6",
            "¿Pulso eso?",
            Answer::Yes,
            took_ms,
        )],
        ..after(after_ms, "click 325 191")
    };
    let in_a_page = |after_ms, what: &str, name: &str| OrderLine {
        kind: Some("textfield".into()),
        on: Some(format!("\"{name}\"")),
        ..after(after_ms, what)
    };
    let talks = "not run: the user started talking over you";
    let mut orders = vec![
        at(
            0.0,
            "abre la nota de Grace",
            End::Done,
            "Notes",
            900,
            vec![after(400, "open \"Notes\"")],
        ),
        at(
            60.0,
            "mira la lista de Grace y rellena la tabla",
            End::WentOn,
            "Terminal",
            4400,
            vec![],
        ),
        at(
            64.4,
            "con los nombres",
            End::WentOn,
            "Google Chrome",
            55_000,
            vec![
                after(300, "show 1000"),
                after(11_700, "plan 9"),
                blind(37_600, 21_000),
                blind(41_800, 2_000),
                in_a_page(42_100, "click 40 60", "Name of Grace Hopper"),
                in_a_page(42_400, "type (12 letters)", "Name of Grace Hopper"),
                after(42_500, "press return"),
                after(45_900, "tick"),
            ],
        ),
        at(
            119.4,
            "deja de pedirme permiso por cada clic",
            End::WentOn,
            "Google Chrome",
            66_600,
            vec![
                in_a_page(3_600, "click 40 90", "Name of Ada Lovelace"),
                in_a_page(3_800, "type (11 letters)", "Name of Ada Lovelace"),
                after(6_100, "tick"),
                OrderLine {
                    how: talks.into(),
                    ..after(9_000, "press return")
                },
                OrderLine {
                    how: talks.into(),
                    ..after(9_000, "click 40 120")
                },
            ],
        ),
        at(
            186.0,
            "vale",
            End::Done,
            "Google Chrome",
            10_000,
            vec![after(900, "show 800"), after(1_000, "tick"), after(1_100, "answer")],
        ),
        at(
            200.0,
            "",
            End::Done,
            "Google Chrome",
            20_800,
            vec![after(20_000, "report"), after(20_100, "answer")],
        ),
    ];
    orders.reverse();
    let fault = fault(
        "It asked before each click, though none of them changed anything.",
        "Fill in a table with the names from a list.",
        "mira la lista de Grace",
    );
    let evidence = Evidence {
        apps: ["Notes", "Terminal", "Google Chrome"].map(String::from).into(),
        ..Evidence::default()
    };
    let whole = evidence.report(&orders, &fault).unwrap();
    let (title, lines) = written(&whole);
    assert_eq!(
        title,
        "It asked before each click, though none of them changed anything."
    );
    assert_eq!(
        lines,
        [
            "I had asked, by voice: Fill in a table with the names from a list.",
            "",
            "What it did, in 2 min 41 s, over 5 requests that went on from one another:",
            "1. Made a list of 9, 11 s later",
            "2. Clicked in Google Chrome, where it knew of nothing, 2 times",
            "   - asked first: ¿Pulso eso? (rule: risk 0.75 >= 0.6). I said yes after 21 s and 2 s",
            "3. Clicked a text field",
            "4. Typed 12 letters in a text field",
            "5. Pressed return",
            "6. Clicked a text field",
            "7. Typed 11 letters in a text field",
            "8. 1 click, 1 key pressed in Google Chrome: not done, the user started talking over you",
        ]
    );
    // It is the same job wherever in it they begin, and without that the last one in which something was done.
    for said in [
        "Deja de pedirme permiso",
        "con los nombres",
        "",
        "something that nobody said",
    ] {
        let fault = Fault {
            said: said.into(),
            ..fault.clone()
        };
        assert_eq!(evidence.report(&orders, &fault).unwrap(), whole, "{said}");
    }
    let earlier = Fault {
        said: "Abre la nota".into(),
        ..fault
    };
    assert_eq!(
        written(&evidence.report(&orders, &earlier).unwrap()).1[3..],
        ["1. Opened Notes"]
    );
}

/// In a field of this app that has a name.
fn in_a_text(line: OrderLine, name: &str) -> OrderLine {
    OrderLine {
        kind: Some("textarea".into()),
        on: Some(format!("\"{name}\"")),
        ..line
    }
}

fn came(line: OrderLine, how: &str) -> OrderLine {
    OrderLine {
        how: how.into(),
        ..line
    }
}

/// A sentence for another program was taken for a payment, and the return behind it for a second one.
#[test]
fn a_question_a_long_wait_and_a_refusal_need_nobody_to_ask_back() {
    let area = |line| in_a_text(line, "Terminal content area");
    let pays = Question {
        does: vec!["pays".into()],
        ..asked(
            Asks::First,
            "risk 0.75 >= 0.6",
            "¿Escribo \"…\"? Di \"…\"",
            Answer::Yes,
            85_100,
        )
    };
    let waits = "not run: it waits until they have finished";
    let refused = "refused: you have pressed this already, and it may be paid: look at the page, and wait as long as it is \
                   busy. If it shows that nothing was paid, write the line again: it waits for their yes";
    let texts = [9_000, 20_100, 31_000, 44_000].map(|ms| came(after(ms, "type (205 letters)"), waits));
    let ran = OrderLine {
        asked: vec![pays],
        ..area(after(131_300, "type (205 letters)"))
    };
    let mut did = texts.to_vec();
    did.extend([ran, came(area(after(131_500, "press return")), refused)]);
    let order = at(
        0.0,
        "dile en la otra pestaña que mire si Theo pidió ya las sillas de la fiesta",
        End::WentOn,
        "Terminal",
        131_500,
        did,
    );
    let fault = fault(
        "It refused to press Enter to send a chat message, wrongly treating it as a payment.",
        "Ask an agent in another terminal tab whether the chairs for a party were ordered",
        "dile en la otra pestaña que mire",
    );
    let (title, lines) = written(&Evidence::default().report(&[order], &fault).unwrap());
    assert_eq!(
        title,
        "It refused to press Enter to send a chat message, wrongly treating it as a payment."
    );
    assert_eq!(
        lines,
        [
            "I had asked, by voice: Ask an agent in another terminal tab whether the chairs for a party were ordered",
            "",
            "What it did, in 2 min 12 s:",
            "1. Typed 205 letters in Terminal, 4 times, over 35 s: not done, it waits until they have finished",
            "2. Typed 205 letters in a text area",
            "   - asked first: ¿Escribo \"…\"? Di \"…\" (rule: risk 0.75 >= 0.6, pays). I said yes after 1 min 25 s",
            "3. Pressed return in a text area: refused: you have pressed this already, and it may be paid",
        ]
    );
}

/// Somebody was to get the picture, and it was only taken.
#[test]
fn what_it_did_and_what_was_asked_for_stand_side_by_side() {
    let shot = "press cmd+shift+3";
    let did = vec![
        came(after(3_500, shot), "not run: it waits until they have finished"),
        in_a_text(after(24_700, shot), "Terminal content area"),
    ];
    let said = "hazle una foto a la página y pásasela a Claude";
    let order = at(0.0, said, End::WentOn, "Terminal", 24_700, did);
    let fault = fault(
        "It only saved the screenshot to a file instead of giving it to the coding agent.",
        "Take a screenshot and give it to the coding agent in the terminal",
        said,
    );
    let (title, lines) = written(&Evidence::default().report(&[order], &fault).unwrap());
    assert_eq!(
        title,
        "It only saved the screenshot to a file instead of giving it to the coding agent."
    );
    assert_eq!(
        lines,
        [
            "I had asked, by voice: Take a screenshot and give it to the coding agent in the terminal",
            "",
            "What it did, in 25 s:",
            "1. Pressed cmd+shift+3 in Terminal: not done, it waits until they have finished",
            "2. Pressed cmd+shift+3 in a text area, 21 s later",
        ]
    );
}

/// Two that came in the old way: "It did not do what I asked. 1. Opened \"…\"", and only the words of a card. In what app
/// it was, whether anything had stood there and how Dardo worked had to be asked of who sent them.
#[test]
fn where_it_wrote_and_what_came_of_it_need_nobody_to_ask_back() {
    let not_seen = "error: not_seen: what has the keys may take no text, as a list does, so do not say that it is written, \
                    and send nothing. Look first whether the text stands there";
    let field = |line| in_a_text(line, "Message to Claude");
    let (click, text) = ("click 640 700", "type (45 letters)");
    let mut did = vec![
        field(after(2_100, click)),
        came(field(after(3_000, text)), not_seen),
        came(
            after(3_000, "press return"),
            "not run: the one before it did not finish",
        ),
    ];
    let said = "escribe en Claude Code que revise el informe de Nora y que me diga qué falta";
    let opens = after(4_200, "open \"Claude\"");
    let orders = [
        at(
            6.5,
            "no se ha escrito nada",
            End::Done,
            "Claude",
            4_200,
            vec![opens.clone()],
        ),
        at(0.0, said, End::WentOn, "Google Chrome", 6_300, did.clone()),
    ];
    let what = "Dardo clicked where it took the text field to be, but the text could not be typed, so nothing was written \
                or sent.";
    let fault = fault(
        what,
        "Write a request in Claude Code to review a report and say what is missing",
        "escribe en Claude Code que revise",
    );
    let apps = ["Claude", "Google Chrome"].map(String::from).to_vec();
    let mut evidence = Evidence {
        apps,
        ..Evidence::default()
    };
    let (title, lines) = written(&evidence.report(&orders, &fault).unwrap());
    assert_eq!(
        title,
        "Dardo clicked where it took the text field to be, but the text could not be typed, so…"
    );
    assert_eq!(
        lines,
        [
            what,
            "",
            "I had asked, by voice: Write a request in Claude Code to review a report and say what is missing",
            "",
            "What it did, in 11 s, over 2 requests that went on from one another:",
            "1. Clicked a text area in Google Chrome",
            "2. Typed 45 letters in a text area: nobody can tell whether the text is there",
            "3. Pressed return: not done, the one before it did not finish",
            "4. Opened Claude",
        ]
    );
    // It tries once more, gives up, and they press the button of its card.
    let in_claude = |line: OrderLine| OrderLine {
        app: Some("Claude".into()),
        ..field(line)
    };
    did.extend([
        opens,
        in_claude(after(9_800, "click 610 720")),
        came(in_claude(after(10_600, text)), not_seen),
    ]);
    let order = Order {
        at: at_the_time() - 13.0,
        ..at(0.0, said, End::Failed, "Google Chrome", 13_000, did)
    };
    evidence.fails(
        "No envié el mensaje a Claude Code: el texto no aparece en su caja. Si apagas «Trabajar detrás de mis ventanas» \
         (nombre aproximado) en el menú de Dardo, lo intento con la ventana al frente.",
        &[
            "Escribí en la caja de Claude: sigue vacía".into(),
            "Abrí Claude y repetí: se queda detrás y la caja sigue vacía".into(),
        ],
        true,
    );
    let (title, lines) = told(&evidence, &[order]).unwrap();
    assert_eq!(
        title,
        "No envié el mensaje a Claude Code: el texto no aparece en su caja."
    );
    assert_eq!(
        lines,
        [
            "No envié el mensaje a Claude Code: el texto no aparece en su caja. Si apagas \"…\" (nombre aproximado) en el \
             menú de Dardo, lo intento con la ventana al frente.",
            "",
            WRITE_IT,
            "",
            "What it tried, in its words:",
            "1. Escribí en la caja de Claude: sigue vacía",
            "2. Abrí Claude y repetí: se queda detrás y la caja sigue vacía",
            "",
            "What it did, in 13 s:",
            "1. Clicked a text area in Google Chrome",
            "2. Typed 45 letters in a text area: nobody can tell whether the text is there",
            "3. Pressed return: not done, the one before it did not finish",
            "4. Opened Claude",
            "5. Clicked a text area in Claude",
            "6. Typed 45 letters in a text area: nobody can tell whether the text is there",
        ]
    );
}

/// All of these are in the job, and Dardo and a model repeat them where they can.
#[test]
fn nothing_private_is_in_it() {
    let theirs = [
        "Quintanilla",
        "quintanilla",
        "Nora",
        "Theo",
        "Wurttemberg",
        "surgery",
        "red folder",
        "meet me",
        "secret",
        "Zanzibar",
        "example",
        "invoice",
        "acme",
        "4821",
        "555",
        "0134",
        "45.90",
        "Kestrel",
        "kestrel",
        "budget",
        "hunter",
        "Marta",
        "mudanza",
        "the keys under the mat",
        "Osprey",
        "ada",
        "Bluebird",
    ];
    let said = "tell Nora Quintanilla that the surgery is on the 14th and leave the keys under the mat";
    let evidence = {
        let mut evidence = Evidence {
            told: [
                "Kestrel",
                "kestrel",
                "Marta: in Zanzibar since the mudanza",
                "ada",
                "Ada",
            ]
            .map(String::from)
            .into(),
            apps: ["Notes", "Mail", "Ada OS"].map(String::from).into(),
            says: Some("report this, you told Theo about it".into()),
            ..Evidence::default()
        };
        evidence.writes("meet me in Wurttemberg with the red folder at 555 0134");
        evidence
    };
    let asks = Question {
        does: vec!["sends".into()],
        ..asked(
            Asks::First,
            "types into textarea \"To Nora Quintanilla\" in \"Osprey project\"",
            "Send \"…\" to Nora Quintanilla for 45.90 €?",
            Answer::Yes,
            21_000,
        )
    };
    let steps = vec![
        OrderLine {
            app: Some("Ada OS".into()),
            on: Some("\"Nora Quintanilla, 3 new\"".into()),
            ..line("click 1 2", "ok")
        },
        OrderLine {
            wrote: Some("click @\"Osprey\"".into()),
            kind: Some("textarea".into()),
            on: Some("\"To Nora\"".into()),
            asked: vec![asks],
            ..line(
                "type (54 letters)",
                "error: still_there: the text \"meet me\" is still in its field",
            )
        },
        line("open \"Bluebird budget of Nora\"", "ok"),
        line(
            "open \"https://example.com/acme?invoice=4821\"",
            "error: open_not_found: but this computer has \"Bluebird\"",
        ),
        line("open \"~/secret/hunter.txt\"", "ok"),
        line("tab \"Osprey\"", "error: no_tab"),
        line("choose \"Window > Bluebird\"", "nothing changed"),
        line("click @\"Nora\"", "could not find \"Nora\" on screen"),
        line(
            "drag 1 2 3 4",
            "Nora Quintanilla is at nora@example.com, 555-0134, /home/ada/budget.xlsx, and has 4821",
        ),
        line("remember (12 letters)", "the user did not say [\"Marta\"]"),
    ];
    let ends = Order {
        said: said.into(),
        why: Some("Nora Quintanilla did not get it: nobody answers at 555 0134.".into()),
        did: steps.clone(),
        ..order(End::Failed, &[])
    };
    let fault = fault(
        "Nora's message went to Theo Wurttemberg, and it said \"meet me\" at 555 0134. Osprey stayed open; it asked 3 times.",
        "Tell Nora Quintanilla that the surgery is on the 14th, and write to nora@example.com about Zanzibar.",
        "tell Nora Quintanilla that",
    );
    let mut card = evidence;
    card.fails(
        "I could not write to Nora Quintanilla: Theo's chat (555 0134) says \"meet me in Wurttemberg\" for 45.90 €.",
        &[
            "Look for Osprey in /home/ada/budget.xlsx: no".into(),
            "Ask Kestrel: with the red folder at 555 0134 it is gone".into(),
        ],
        true,
    );
    let many: Vec<OrderLine> = steps.iter().cloned().cycle().take(90).collect();
    for did in [steps, many] {
        let orders = [Order { did, ..ends.clone() }];
        for fault in [&fault, &Fault::default()] {
            let (title, lines) = written(&card.report(&orders, fault).unwrap());
            let page = format!("{title}\n{}", lines.join("\n"));
            for theirs in theirs {
                assert!(!page.contains(theirs), "{theirs}: {page}");
            }
        }
        // Nobody was told anything, and no model has said it.
        let page = written(
            &Evidence {
                failure: None,
                ..Evidence {
                    told: card.told.clone(),
                    apps: card.apps.clone(),
                    ..Evidence::default()
                }
            }
            .report(&orders, &Fault::default())
            .unwrap(),
        );
        for theirs in ["Quintanilla", "Theo", "Osprey", "Bluebird", "4821", "0134", "Ada"] {
            assert!(
                !page.0.contains(theirs) && !page.1.iter().any(|line| line.contains(theirs)),
                "{theirs}: {page:?}"
            );
        }
    }
}

/// What a model writes though it was asked not to, and what it may.
#[test]
fn a_model_tells_it_without_a_name_a_number_or_their_words() {
    let mut sieve = Sieve::new(
        ["see you at eight with the red folder".to_owned()].into_iter(),
        &[],
        &["Google Chrome".into(), "Kestrel Notes".into()],
    );
    sieve.hears("escribe a Marta que el jueves llego tarde y que Theo trae el coche");
    sieve.hears("open the shared notes and write that the door code changed again");
    for (told, expected) in [
        // These are nobody's.
        (
            "It clicked Save instead of Cancel in Google Chrome, and Dardo said nothing.",
            None,
        ),
        ("It asked 12 times, waited for 85 seconds and said HTTP 503.", None),
        (
            "Dardo 0.5.9 pressed Return twice in Claude Code, though I'd said no.",
            None,
        ),
        ("It sent the note in Kestrel Notes at risk 0.75.", None),
        ("Return was not pressed. Nothing was sent.", None),
        ("Write to somebody in WhatsApp, and open the Wi-Fi settings.", None),
        // These are not.
        (
            "It wrote to Marta instead of Theo.",
            Some("It wrote to \"…\" instead of \"…\"."),
        ),
        ("Marta did not get it.", Some("\"…\" did not get it.")),
        (
            "Nobody's chat opened, nor Ines's.",
            Some("Nobody's chat opened, nor \"…\"'s."),
        ),
        (
            "Ada Lovelace got it. Grace's chat did not open.",
            Some("\"…\" got it. \"…\"'s chat did not open."),
        ),
        ("It called 600 11 22 33 for 5 €.", Some("It called \"…\" for \"…\" €.")),
        (
            "It saw a red folder: see you at eight with it.",
            Some("It saw a red folder: \"…\" it."),
        ),
        (
            "Kestrel stayed open, and so did Kestrel.",
            Some("\"…\" stayed open, and so did \"…\"."),
        ),
    ] {
        assert_eq!(sieve.of_a_model(told), expected.unwrap_or(told));
    }
    let asked = "Open the notes, and write that the door code changed again to a señor";
    assert_eq!(sieve.of_what_they_asked(asked), "Open the \"…\", \"…\" to a \"…\"");
    // What went wrong may be said as they said it, and a card can be in any language.
    assert_eq!(
        sieve.in_english(asked),
        "Open the notes, and write that the door code changed again to a \"…\""
    );
    assert_eq!(
        sieve.of_a_model("No envié el mensaje a Marta: su caja está vacía."),
        "No envié el mensaje a \"…\": su caja está vacía."
    );
}

/// A name stands in the marks of the language in which they were told.
#[test]
fn a_name_is_in_it_in_no_language() {
    for language in Written::all() {
        let name = language.texts().writing.quoted("ada/letters-7b");
        let mut evidence = Evidence::default();
        evidence.fails(&format!("vLLM has no model {name}."), &[name], false);
        let (title, lines) = told(&evidence, &[]).unwrap();
        let said = [&title, &lines[1]].map(|said| said.replace('\u{200F}', ""));
        assert_eq!(said, ["vLLM has no model \"…\".", "1. \"…\""], "{language:?}");
    }
}

#[test]
fn nothing_that_they_told_dardo_is_in_it() {
    let mut evidence = Evidence {
        told: ["I take pills for my heart.", "Marta", "In hospital"]
            .map(String::from)
            .into(),
        ..Evidence::default()
    };
    // Whatever a model says of it.
    let what = "I did not write to Marta: you said that I take pills for my heart, and she is In hospital.";
    evidence.fails(what, &["Look for Marta's chat: no".into()], true);
    let (title, lines) = told(&evidence, &[]).unwrap();
    assert_eq!(
        [&*title, &*lines[0], &*lines[1]],
        [
            "I did not write to \"…\": you said that \"…\", and she is \"…\".",
            "What it tried, in its words:",
            "1. Look for \"…\"'s chat: no"
        ]
    );
    // And whatever came of a line.
    let failed = Order {
        why: Some("Marta is not there.".into()),
        ..order(End::Failed, &[("tab (5 letters)", "error: Marta is In hospital")])
    };
    evidence.forget();
    let (title, lines) = told(&evidence, &[failed]).unwrap();
    assert_eq!(title, "\"…\" is not there.");
    assert!(lines[3].ends_with(": \"…\" is \"…\""), "{lines:?}");
}

/// An older version wrote it into the record, where the app has its last orders from.
#[test]
fn nothing_that_they_told_dardo_comes_from_an_older_record() {
    let home = tempfile::tempdir().unwrap();
    let record = Record::in_folder(home.path());
    let did = [
        (
            "forget (7 letters)",
            "none has these words. This is kept: - I take pills for my heart By a name: Marta",
        ),
        (
            "remember (12 letters)",
            "(5 letters) is another one already: Marta: In hospital. Ask them which one they mean",
        ),
        (
            "untask (7 letters)",
            "none has these words. On their list: 1. Call the doctor",
        ),
        ("press cmd+f", "ok"),
    ];
    let did = did.map(|(line, how)| json!({"line": line, "how": how, "ms": 5}));
    let order = json!({
        "at": Moment::now(), "said": "forget the car", "by": "voice", "did": did, "ended": "done", "ms": {"end": 9},
    });
    fs::write(record.path(), format!("{order}\n")).unwrap();
    let orders = Orders::of(&record).unwrap().all();
    let (title, lines) = told(&Evidence::default(), &orders).unwrap();
    let read = format!("{title}\n{}", lines.join("\n"));
    for theirs in ["pills", "Marta", "hospital", "doctor", "car"] {
        assert!(!read.contains(theirs), "{read}");
    }
    for says in ["none has these words", "is another one already", "Pressed cmd+f"] {
        assert!(read.contains(says), "{read}");
    }
}

#[test]
fn it_is_about_the_last_thing_that_was_done() {
    let talked = order(End::Done, &[("say (12 letters)", "ok"), ("done", "ok")]);
    let (pressed, typed) = (
        order(End::Done, &[("press cmd+w", "ok")]),
        order(End::Done, &[("type (3 letters)", "ok")]),
    );
    let step = |evidence: &Evidence, orders: &[&Order]| {
        let orders: Vec<Order> = orders.iter().copied().cloned().collect();
        Some(told(evidence, &orders)?.1.last()?.clone())
    };
    let nobody = Evidence::default();
    assert_eq!(
        step(&nobody, &[&talked, &pressed, &typed]).as_deref(),
        Some("1. Pressed cmd+w in Mail")
    );
    assert_eq!(step(&nobody, &[&talked]), None, "nothing was done");
    // What failed is it until something else goes well.
    let title = |evidence: &Evidence| told(evidence, &[]).map(|(title, _)| title);
    let mut evidence = fails("It is gone.", &["Look: no"]);
    evidence.ends(&order(End::Failed, &[("press cmd+f", "ok")]));
    evidence.ends(&talked);
    assert_eq!(title(&evidence).as_deref(), Some("It is gone."));
    evidence.ends(&pressed);
    assert_eq!(title(&evidence), None);
}

/// A line passes while they read the card.
#[test]
fn the_button_of_a_card_is_about_what_stands_on_it() {
    let title = |evidence: &Evidence| told(evidence, &[]).map(|(title, _)| title);
    let mut evidence = fails("It is gone.", &["Look: no"]);
    evidence.fails_in_passing("The microphone stopped.");
    assert_eq!(title(&evidence).as_deref(), Some("The microphone stopped."));
    evidence.is_on_the_card("It is gone.");
    assert_eq!(title(&evidence).as_deref(), Some("It is gone."));
    // The same comes back, and nobody reads it twice.
    let mut fails_again = |what| evidence.fails(what, &[format!("Look for “{what}”: no")], true);
    fails_again("It is **locked**.");
    fails_again("It is **locked**.");
    for (card, says) in [("It is gone.", "It is gone."), ("It is locked.", "It is **locked**.")] {
        evidence.is_on_the_card(card);
        assert_eq!(title(&evidence).as_deref(), Some(says), "each has its own");
    }
    evidence.forget();
    evidence.is_on_the_card("It is gone.");
    assert_eq!(title(&evidence), None, "they have deleted it");
}

/// Everybody reads it in a list, and has to see there what is wrong.
#[test]
fn its_title_is_one_short_sentence_and_all_of_it_stands_below() {
    let mut evidence = Evidence::default();
    evidence.writes("weather");
    evidence.writes("calendar");
    let what = "I couldn't add any plugin: the weather and calendar extensions failed to install, so both \
                services still need your sign-in.";
    evidence.fails(what, &["Open the list: it is empty".into()], true);
    let (title, lines) = told(&evidence, &[]).unwrap();
    assert_eq!(title, "I couldn't add any plugin");
    let all = "I couldn't add any plugin: the \"…\" and \"…\" extensions failed to install, so both services \
               still need your sign-in.";
    assert_eq!(
        lines,
        [all, "", "What it tried, in its words:", "1. Open the list: it is empty"]
    );
}

#[test]
fn only_a_sentence_that_is_too_long_for_a_title_is_made_shorter() {
    // Each has five letters, and a space before the next.
    let trains = |n: usize| vec!["train"; n].join(" ");
    let japanese = format!("カレンダーを開けませんでした。{}", "もう一度試しました。".repeat(9));
    for (what, short) in [
        (
            "I could not open the note. It was moved to another folder while I was reading it, and nobody knows \
             to which one.",
            "I could not open the note.",
        ),
        (&*japanese, "カレンダーを開けませんでした。"),
        (
            "Je n’ai pas trouvé le train : la page des départs ne montre que ceux du matin, et rien pour le soir \
             ni pour la nuit.",
            "Je n’ai pas trouvé le train",
        ),
        // Two words before the ":" say nothing.
        (
            "Not verified: the note says that the train leaves late in the evening, although the mail \
             says at eight.",
            "Not verified: the note says that the train leaves late in the evening, although the mail…",
        ),
        // Nor does this.
        (
            "Lo siento. La página de los trenes no se abre, y en lo que ya había leído de ella no hay ninguno para \
             esta tarde.",
            "Lo siento. La página de los trenes no se abre, y en lo que ya había leído de ella no hay…",
        ),
        (&trains(16), &format!("{}…", trains(15))),
    ] {
        let (title, lines) = told(&fails(what, &["Look: no"]), &[]).unwrap();
        assert_eq!(title, short);
        assert_eq!(lines[..3], [what, "", "What it tried, in its words:"]);
    }
    let just_fits = format!("{}.", trains(15));
    let (title, lines) = told(&fails(&just_fits, &["Look: no"]), &[]).unwrap();
    assert_eq!((title.chars().count(), title), (TITLE, just_fits));
    assert_eq!(lines[0], "What it tried, in its words:", "it stands there once");
}

/// [`written`] looks at the length.
#[test]
fn it_never_gets_too_long_for_an_address() {
    for long in ["é".repeat(500), "もう一度試しました".repeat(60), "\"\n".repeat(300)] {
        let evidence = fails(&long, &[&*long; 5]);
        let order = Order {
            why: Some(long.clone()),
            ..order(End::Failed, &[("press cmd+w", &*long); 60])
        };
        for fault in [Fault::default(), fault(&long, &long, "")] {
            written(&evidence.report(slice::from_ref(&order), &fault).unwrap());
        }
    }
}

/// What went well becomes one line, and what did not stays as it is.
#[test]
fn of_a_long_job_what_went_well_is_summed_up() {
    let risky = asked(Asks::First, "risk 0.75 >= 0.6", "¿Pulso eso?", Answer::Yes, 21_000);
    let mut did: Vec<OrderLine> = vec![];
    for n in 0..60 {
        let app = Some(["Notes", "Terminal"][n / 30].into());
        let kind = Some("button".into());
        did.push(OrderLine {
            app: app.clone(),
            kind: kind.clone(),
            ..line("click 1 2", "ok")
        });
        did.push(OrderLine {
            app: app.clone(),
            ..line("type (7 letters)", "ok")
        });
        did.push(OrderLine {
            app: app.clone(),
            ..line(
                if n == 3 { "press cmd+w" } else { "press return" },
                if n == 3 { "nothing changed" } else { "ok" },
            )
        });
        if n % 20 == 19 {
            did.push(OrderLine {
                app,
                kind,
                asked: vec![risky.clone()],
                after_ms: 400,
                ..line("click 1 2", "ok")
            });
        }
    }
    let evidence = Evidence::default();
    let lines = told(
        &evidence,
        &[Order {
            did: did.clone(),
            ..order(End::Done, &[])
        }],
    )
    .unwrap()
    .1
    .split_off(3);
    assert_eq!(
        lines[..5],
        [
            "1. 4 clicks, 4 texts typed, 3 keys pressed in Notes, which went well",
            "2. Pressed cmd+w: nothing changed",
            "3. 16 clicks, 16 texts typed, 16 keys pressed in Notes, which went well",
            "4. Clicked a button",
            "   - asked first: ¿Pulso eso? (rule: risk 0.75 >= 0.6). I said yes after 21 s",
        ]
    );
    let steps = lines
        .iter()
        .filter(|line| line.starts_with(|sign: char| sign.is_ascii_digit()))
        .count();
    assert_eq!(steps, MOST);
    // Many that did not work, and there is no room for all of them.
    let failing = |n: usize| OrderLine {
        how: format!("error: no {}", "word ".repeat(n)),
        ..line("press cmd+w", "ok")
    };
    did.extend((1..200).map(|n| failing(1 + n % 15)));
    let lines = told(
        &evidence,
        &[Order {
            did,
            ..order(End::Done, &[])
        }],
    )
    .unwrap()
    .1
    .split_off(3);
    assert!(
        lines[0].starts_with('(') && lines[0].ends_with(" steps are left out here.)"),
        "{}",
        lines[0]
    );
    assert!(
        lines.len() > 20 && lines.last().unwrap().contains("Pressed cmd+w"),
        "{lines:?}"
    );
}

#[test]
fn it_says_with_what_one_sees_the_same() {
    let config = Config {
        provider: "claude-code:claude-opus-5-6".into(),
        decider: "structured:claude-code:claude-haiku-4-5".into(),
        live_provider: "openai:ft:gpt-5-mini:acme:kestrel:x1".into(),
        stt: "whisper:large-v3".into(),
        ..Config::default()
    };
    let (usual, of_most) = (Settings::default(), Config::default());
    let setup = |settings, config, is_live| Setup {
        version: "0.5.10",
        macos: "27.0".into(),
        seen: SEEN.into(),
        speaks: Some(Language::Spanish),
        mac_in: Some("en-US".into()),
        config,
        settings,
        is_live,
    };
    let chip = if cfg!(target_arch = "aarch64") {
        "Apple silicon"
    } else {
        "Intel"
    };
    assert_eq!(
        setup(&usual, Some(&config), true).lines(),
        [
            &*format!("Dardo 0.5.10, macOS 27.0, {chip}"),
            SEEN,
            "I speak Spanish, the Mac is in en-US",
            "Thinks with claude-opus-5-6 through Claude Code, in Live with my own gpt-5-mini with a key for openai, \
             judges with claude-haiku-4-5 through Claude Code, hears with whisper large-v3 on this Mac",
            "Works with my mouse and keyboard, counts down 3 s before it sends, deletes or closes, Live is on",
        ]
    );
    assert_eq!(
        setup(&usual, Some(&of_most), true).lines()[3],
        "Thinks with claude-sonnet-5-6 through Claude Code, also in Live, judges on this Mac, hears with cohere \
         transcribe-2-nano on this Mac"
    );
    let theirs = Settings {
        mode: Mode::Background,
        drive: false,
        ask_first: true,
        pays: true,
        companion: false,
        only_app: Some("Kestrel Notes".into()),
        words: vec!["Kestrel".into()],
        ..Settings::default()
    };
    let lines = setup(&theirs, None, false).lines();
    assert_eq!(
        lines[3..],
        [
            "Works behind my windows and may not use my mouse, asks me before it sends, deletes or closes, Live is off",
            "Changed in the settings: works in one app only, pays on, companion off",
        ]
    );
    let fast = Settings {
        mode: Mode::Background,
        ultra_fast: true,
        ..Settings::default()
    };
    assert_eq!(
        setup(&fast, None, true).lines()[3..],
        ["Works behind my windows, sends, deletes and closes at once, Live is on"]
    );
}

/// Whoever renames one of them hears of it here.
#[test]
fn the_settings_that_it_tells_are_there() {
    let all = json!(Settings::default());
    for name in setup::TOLD {
        assert!(!all[name].is_null(), "{name}");
    }
}

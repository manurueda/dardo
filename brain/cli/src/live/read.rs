//! What the reader of the whole doubted, in the whole program. Most of these stories are one moment, tried every tenth of
//! a second: something comes about when a line that cannot be taken back is due.

use std::cell::{Cell, RefCell};

use dardo_kernel::Config;
use dardo_kernel::testing::Reply;
use serde_json::json;

use super::played::{App, Who, a_session};
use super::while_they_talk::{Told, after};

/// The app still starts when they say so. By the time it is there nobody wants it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_do_not_want_while_it_still_opens_is_put_back() {
    let answer = |who: Who, asked: &str| match who {
        Who::List if asked.contains("I do not want that.") => after(500, "UNDO 1"),
        Who::Live if asked.contains("Open Photoshop.") => after(500, "open \"Photoshop\"\nDONE"),
        _ => "DONE".into(),
    };
    let said = ["Open Photoshop.", "No, I do not want that."];
    let told = Told::once(&said, answer, async |app| {
        app.talks(1200, 900).await;
        app.talks(900, 12000).await;
    });
    let told = told.await;
    let (_, opened) = told.runs("open \"Photoshop\"");
    let back = format!(r#""undoes":{}"#, json!([opened]));
    assert!(told.0.iter().any(|it| it.contains(&back)), "{}", told.0.join("\n"));
}

/// They have said yes, and in the same breath that they do not want it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_yes_that_they_take_back_at_once_sends_nothing() {
    let answer = |who: Who, asked: &str| match who {
        Who::List if asked.contains("not to her") => after(500, "UNDO 1"),
        Who::Live if asked.contains("Send Ada the mail.") => after(500, "click 100 60\nDONE It is sent."),
        _ => "DONE".into(),
    };
    let said = ["Send Ada the mail.", "Yes.", "Yes. No, wait, not to her."];
    let told = Told::once(&said, answer, async |app| {
        app.talks(900, 4000).await;
        app.talks(300, 300).await;
        app.talks(900, 8000).await;
    });
    let told = told.await;
    told.at(r#""does":["sends"]"#);
    assert_eq!(told.lines("click 100 60"), [], "{}", told.0.join("\n"));
}

/// The button is held until they have finished. They begin to say "No, not to her", and turn Live off in the middle of it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_say_as_they_turn_it_off_is_no_yes() {
    let answer = |who: Who, asked: &str| match who {
        Who::Live if asked.contains("click 100 60 (not run") => after(500, "click 100 60\nDONE It is sent."),
        Who::Live if asked.contains("Send Ada the mail.") => after(1000, "click 100 60\nDONE It is sent."),
        _ => "DONE".into(),
    };
    let told = Told::once(&["Send Ada the mail."], answer, async |app| {
        app.talks(900, 700).await;
        app.talks(2500, 0).await;
        app.does("THEY TURN IT OFF", "live.stop", json!({}), 15000).await;
    });
    let told = told.await;
    assert_eq!(told.lines("click 100 60"), [], "{}", told.0.join("\n"));
}

/// What cannot be taken back waits on the list. They begin to say "No, leave it", and turn Live off in the middle of it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nothing_is_deleted_when_they_turn_it_off_in_the_middle_of_a_no() {
    let answer = |who: Who, asked: &str| match who {
        Who::List if asked.contains("And delete the mail.") => after(500, "READY 2 delete the mail"),
        Who::Live if asked.contains("delete the mail") => after(500, "click 100 320\nDONE It is deleted."),
        Who::Live if asked.contains("Open Photoshop.") => after(500, "open \"Photoshop\"\nDONE"),
        _ => "DONE".into(),
    };
    let said = ["Open Photoshop.", "And delete the mail."];
    let told = Told::once(&said, answer, async |app| {
        app.talks(1200, 900).await;
        app.talks(1200, 400).await;
        app.talks(2000, 0).await;
        app.does("THEY TURN IT OFF", "live.stop", json!({}), 15000).await;
    });
    let told = told.await;
    assert_eq!(told.lines("click 100 320"), [], "{}", told.0.join("\n"));
}

/// "Delete the mail. No, leave it": they turn Live off in the middle of that "no".
async fn turns_it_off_in_the_middle_of_a_no(works_while_talking: bool) -> Told {
    let answer = |who: Who, asked: &str| match who {
        Who::Live if asked.contains("Delete the mail.") => after(500, "click 100 320\nDONE It is deleted."),
        _ => "DONE".into(),
    };
    let config = Config {
        works_while_talking,
        ..Config::default()
    };
    let told = a_session(config, ["Delete the mail."], answer, async |app| {
        app.talks(1200, 400).await;
        app.talks(2000, 0).await;
        app.does("THEY TURN IT OFF", "live.stop", json!({}), 15000).await;
    });
    Told(told.await)
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn one_sentence_alone_deletes_nothing_when_they_were_taking_it_back() {
    let told = turns_it_off_in_the_middle_of_a_no(true).await;
    assert_eq!(told.lines("click 100 320"), [], "{}", told.0.join("\n"));
}

/// As it is today, and it is no find: the button ends all of it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn with_the_switch_off_the_button_deletes_nothing() {
    let told = turns_it_off_in_the_middle_of_a_no(false).await;
    assert_eq!(told.lines("click 100 320"), [], "{}", told.0.join("\n"));
}

/// They ask for a moment while a line waits. When they say go, the model has to hear what it has done already: a new
/// letter is open.
#[tokio::test(flavor = "local", start_paused = true)]
async fn after_a_moment_it_goes_on_where_it_was() {
    thread_local!(static GOES: Cell<bool> = const { Cell::new(false) });
    let answer = |who: Who, asked: &str| {
        let has = |words: &str| asked.contains(words);
        GOES.set(GOES.get() || has("Yes, write it now."));
        match who {
            Who::List if has("One moment.") => after(300, "WAIT"),
            Who::List if has("And write to Ana") => after(500, "NOW 2 write to Ana that I come at nine"),
            Who::List if GOES.get() => "DONE".into(),
            Who::List => "WAIT".into(),
            Who::Live if has("type \"I come at nine.\" on \"Message\" (ok)") => "DONE It is written.".into(),
            Who::Live if has("press cmd+n (ok)") => after(500, "type \"I come at nine.\"\nDONE It is written."),
            Who::Live if has("write to Ana") => {
                after(500, "press cmd+n\ntype \"I come at nine.\"\nDONE It is written.")
            }
            Who::Live if has("Open Photoshop.") => after(500, "open \"Photoshop\"\nDONE"),
            _ => "DONE".into(),
        }
    };
    let said = [
        "Open Photoshop.",
        "And write to Ana that I come at nine.",
        "And write to Ana that I come at nine. One moment.",
        "Yes, write it now.",
    ];
    let told = Told::once(&said, answer, async |app| {
        app.talks(1200, 900).await;
        app.talks(1500, 400).await;
        app.talks(4000, 3000).await;
        app.talks(700, 12000).await;
    });
    let told = told.await;
    assert_eq!(told.lines("press cmd+n").len(), 1, "{}", told.0.join("\n"));
    assert_eq!(told.lines("type \"I come at nine.\"").len(), 1, "{}", told.0.join("\n"));
}

/// What they can ask for: as they say it, the line that does it, and what the model hears of that line.
const THINGS: [(&str, &str, &str); 4] = [
    ("open photoshop", "open \"Photoshop\"", "open \"photoshop\""),
    ("delete the mail", "click 100 320", "click 100 320 on \"delete\""),
    ("send ada the mail", "click 100 60", "click 100 60 on \"send\""),
    ("open the notes", "open \"Notes\"", "open \"notes\""),
];

thread_local! {
    /// Of each of them: whether Claude was told to do it, and whether it heard that it is done, or may be.
    static TOLD: RefCell<[[bool; 2]; 4]> = const { RefCell::new([[false; 2]; 4]) };
    /// Whoever keeps the list never answers.
    static NOBODY_KEEPS_IT: Cell<bool> = const { Cell::new(false) };
    /// So many milliseconds it takes to take something off the list.
    static A_NO_TAKES: Cell<u64> = const { Cell::new(2000) };
}

/// A Claude that does each thing that it is told once, and only what is its turn. The one of the list writes it as its
/// instructions say.
fn does_each_once(who: Who, asked: &str) -> Reply {
    match who {
        Who::List => keeps(asked),
        Who::Task => after(500, "open \"Notes\"\nDONE Here they are."),
        Who::Live => does(&asked.to_lowercase()),
    }
}

fn keeps(asked: &str) -> Reply {
    if NOBODY_KEEPS_IT.get() {
        return after(3_600_000, "DONE");
    }
    let is_new = |line: &&str| line.starts_with('s') && !line.contains("in place of");
    let new: String = asked.lines().filter(is_new).collect::<Vec<_>>().join("\n");
    let lines = [
        ("And delete the mail.", "READY 2 delete the mail"),
        ("And send Ada the mail.", "READY 2 send Ada the mail"),
        ("And open the notes.", "NOW 3 open the notes"),
        ("No, leave the mail.", "UNDO 2"),
    ];
    let lines = lines
        .iter()
        .filter(|(said, _)| new.contains(said))
        .map(|(_, line)| *line);
    match lines.collect::<Vec<_>>() {
        lines if lines.is_empty() => "DONE".into(),
        lines => {
            let takes = if lines.contains(&"UNDO 2") {
                A_NO_TAKES.get()
            } else {
                500
            };
            after(takes, &lines.join("\n"))
        }
    }
}

fn does(asked: &str) -> Reply {
    let has = |words: String| asked.contains(&words);
    let parts = ["your next part: \"", "do only this part now, to its end: \""];
    let part = parts.iter().find_map(|it| asked.split(it).nth(1)?.split('"').next());
    let is_numbered = has("in one reply: ".into()) || has("still on the list: ".into());
    let number = |said: &str| (1..=9).find(|n| has(format!("{n}. \"{said}")));
    let mut lines = vec![];
    TOLD.with_borrow_mut(|told| {
        for ((said, line, shown), told) in THINGS.iter().zip(told.iter_mut()) {
            told[0] |= has((*said).into());
            told[1] |= ["ok", "broken off"].iter().any(|how| has(format!("{shown} ({how}")));
            // The real one would see on the picture that it is done.
            told[1] |= !said.contains("photoshop") && has(format!("{} (interrupted", line.to_lowercase()));
        }
        if has("no, leave the mail".into()) {
            told[1][0] = false;
        }
        told[3][0] |= has("their request \"find the notes for me\" ended: stopped".into());
        for ((said, line, _), told) in THINGS.iter().zip(told.iter()) {
            let is_its_turn = match part {
                Some(part) => part.contains(said),
                None => !is_numbered || number(said).is_some(),
            };
            if is_its_turn && *told == [true, false] {
                lines.push((*line).to_owned());
            }
            if is_its_turn {
                lines.extend(number(said).map(|n| format!("tick {n}")));
            }
        }
    });
    lines.push("DONE".into());
    after(500, &lines.join("\n"))
}

/// "Open Photoshop. And delete the mail." The app takes four seconds to start, and then the mail is due. Meanwhile they
/// `play` something.
async fn when_it_is_due(said: &[&'static str], plays: impl AsyncFnOnce(&App)) -> Told {
    TOLD.set([[false; 2]; 4]);
    let told = Told::once(said, does_each_once, async |app| {
        app.tells_the_time();
        app.talks(1200, 900).await;
        plays(app).await;
    });
    told.await
}

/// Around the moment: about so many milliseconds after their last word it is due.
const MOMENTS: std::ops::Range<usize> = 600..3600;

impl Told {
    /// Where the app shows for the `nth` time that it hears them.
    fn hears(&self, nth: usize) -> usize {
        let is_heard = |it: &str| it.contains(r#"{"active":true,"who":"user"}"#);
        let mut heard = self.0.iter().enumerate().filter(|(_, it)| is_heard(it));
        let nth = heard.nth(nth - 1);
        nth.unwrap_or_else(|| panic!("nobody heard them\n{}", self.0.join("\n")))
            .0
    }

    fn is_deleted_after(&self, at: usize) -> bool {
        self.lines("click 100 320").iter().any(|(line, _)| *line > at)
    }

    /// Each of these lines went out, and none of them twice.
    fn did_once(&self, lines: &[&str]) -> bool {
        lines.iter().all(|line| self.lines(line).len() == 1)
    }
}

/// At which moments it goes wrong, and all of the first one.
fn is_right(wrong: &[(String, Told)]) {
    let moments: Vec<&str> = wrong.iter().map(|(moment, _)| &**moment).collect();
    assert!(wrong.is_empty(), "{moments:?}\n{}", wrong[0].1.0.join("\n"));
}

const DELETES: &str = "click 100 320";
const NOTES: &str = "open \"Notes\"";

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_cough_about_when_it_is_due_changes_nothing() {
    let mut wrong = vec![];
    for silent in MOMENTS.step_by(100) {
        let said = ["Open Photoshop.", "And delete the mail.", ""];
        let told = when_it_is_due(&said, async |app| {
            app.talks(1200, silent).await;
            app.talks(300, 12000).await;
        });
        let told = told.await;
        if !told.did_once(&[DELETES]) {
            wrong.push((format!("{silent} ms"), told));
        }
    }
    is_right(&wrong);
}

/// Whoever keeps the list takes two seconds to say so.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_take_back_before_it_is_due_is_not_deleted() {
    let mut wrong = vec![];
    for silent in MOMENTS.step_by(100) {
        let said = ["Open Photoshop.", "And delete the mail.", "No, leave the mail."];
        let told = when_it_is_due(&said, async |app| {
            app.talks(1200, silent).await;
            app.talks(1200, 12000).await;
        });
        let told = told.await;
        if told.is_deleted_after(told.hears(3)) {
            wrong.push((format!("{silent} ms"), told));
        }
    }
    is_right(&wrong);
}

/// Nobody reads their "no": the speech model fails, or whoever keeps the list never answers that, or nothing at all.
#[tokio::test(flavor = "local", start_paused = true)]
async fn after_a_no_that_nobody_reads_nothing_is_deleted() {
    let mut wrong = vec![];
    let no = "No, leave the mail.";
    for (how, no, nobody_keeps_it) in [
        ("the speech model fails", "FAILS", false),
        ("no answer to that", no, false),
        ("no answer at all", no, true),
    ] {
        NOBODY_KEEPS_IT.set(nobody_keeps_it);
        A_NO_TAKES.set(3_600_000);
        for silent in MOMENTS.step_by(200) {
            let said = ["Open Photoshop.", "And delete the mail.", no];
            let told = when_it_is_due(&said, async |app| {
                app.talks(1200, silent).await;
                app.talks(1200, 40000).await;
            });
            let told = told.await;
            if told.is_deleted_after(told.hears(3)) {
                wrong.push((format!("{how}, {silent} ms"), told));
            }
        }
    }
    NOBODY_KEEPS_IT.set(false);
    A_NO_TAKES.set(2000);
    is_right(&wrong);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_add_about_when_it_is_due_is_done_once() {
    let mut wrong = vec![];
    for (nobody_keeps_it, every) in [(false, 100), (true, 300)] {
        NOBODY_KEEPS_IT.set(nobody_keeps_it);
        for silent in MOMENTS.step_by(every) {
            let said = ["Open Photoshop.", "And delete the mail.", "And open the notes."];
            let told = when_it_is_due(&said, async |app| {
                app.talks(1200, silent).await;
                app.talks(1200, 12000).await;
            });
            let told = told.await;
            if !told.did_once(&[DELETES, NOTES]) {
                wrong.push((format!("{silent} ms, nobody keeps the list: {nobody_keeps_it}"), told));
            }
        }
    }
    NOBODY_KEEPS_IT.set(false);
    is_right(&wrong);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_type_about_when_it_is_due_is_done_once() {
    let mut wrong = vec![];
    for silent in MOMENTS.step_by(100) {
        let told = when_it_is_due(&["Open Photoshop.", "And delete the mail."], async |app| {
            app.talks(1200, silent).await;
            let typed = json!({"text": "find the notes for me"});
            app.does("THEY TYPE", "input.text.append", typed, 12000).await;
        });
        let told = told.await;
        // What they typed may be broken off, and is handed over then.
        let times = [DELETES, NOTES].map(|line| told.lines(line).len());
        if times[0] != 1 || times[1] == 0 {
            wrong.push((format!("{silent} ms: deleted {}, notes {}", times[0], times[1]), told));
        }
    }
    is_right(&wrong);
}

/// Esc, or their hand on the mouse. They have finished, so both stop all of it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn after_a_stop_nothing_is_deleted() {
    let mut wrong = vec![];
    for scope in ["escape", "user-input"] {
        for silent in MOMENTS.step_by(200) {
            let told = when_it_is_due(&["Open Photoshop.", "And delete the mail."], async |app| {
                app.talks(1200, silent).await;
                let nack = json!({"scope": scope, "cmd_ids": [], "released": []});
                app.does("THEY STOP IT", "computer.input.nack", nack, 12000).await;
            });
            let told = told.await;
            if told.is_deleted_after(told.at("THEY STOP IT")) {
                wrong.push((format!("{scope}, {silent} ms"), told));
            }
        }
    }
    is_right(&wrong);
}

/// The button of the app and the lid of the Mac only send silence, so the ear reads the half that it got.
#[tokio::test(flavor = "local", start_paused = true)]
async fn half_a_no_deletes_nothing() {
    let mut wrong = vec![];
    for silent in MOMENTS.step_by(200) {
        let said = ["Open Photoshop.", "And delete the mail.", "No, leave the"];
        let told = when_it_is_due(&said, async |app| {
            app.talks(1200, silent).await;
            app.talks(600, 3000).await;
            app.does("THEY TURN IT OFF", "live.stop", json!({}), 12000).await;
        });
        let told = told.await;
        if told.is_deleted_after(told.hears(3)) {
            wrong.push((format!("{silent} ms"), told));
        }
    }
    is_right(&wrong);
}

/// They had finished, so by the contract what is on the list goes on. Esc ends that, too.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_had_said_goes_on_once_when_they_turn_it_off() {
    let mut wrong = vec![];
    for silent in MOMENTS.step_by(200) {
        for stops in [false, true] {
            let told = when_it_is_due(&["Open Photoshop.", "And delete the mail."], async |app| {
                app.talks(1200, silent).await;
                app.does("THEY TURN IT OFF", "live.stop", json!({}), 100).await;
                if stops {
                    let nack = json!({"scope": "escape", "cmd_ids": [], "released": []});
                    app.does("THEY STOP IT", "computer.input.nack", nack, 0).await;
                }
                app.does("THEY WAIT", "live.stop", json!({}), 12000).await;
            });
            let told = told.await;
            let is_wrong = match stops {
                true => told.is_deleted_after(told.at("THEY STOP IT")),
                false => !told.did_once(&[DELETES]),
            };
            if is_wrong {
                wrong.push((format!("{silent} ms, stops: {stops}"), told));
            }
        }
    }
    is_right(&wrong);
}

/// While they talk the mouse only makes room, and all goes on once they have finished.
#[tokio::test(flavor = "local", start_paused = true)]
async fn their_hand_on_the_mouse_while_they_talk_loses_nothing() {
    let mut wrong = vec![];
    for talk in [300, 900, 1500, 2100, 2700, 3300] {
        let all = "And delete the mail. And open the notes.";
        let said = ["Open Photoshop.", "And delete the mail.", all];
        let told = when_it_is_due(&said, async |app| {
            app.talks(1200, 400).await;
            app.talks(talk, 0).await;
            let nack = json!({"scope": "user-input", "cmd_ids": [], "released": []});
            app.does("THEY TAKE THE MOUSE", "computer.input.nack", nack, 0).await;
            app.talks(1500, 12000).await;
        });
        let told = told.await;
        if !told.did_once(&[DELETES, NOTES]) {
            wrong.push((format!("after {talk} ms"), told));
        }
    }
    is_right(&wrong);
}

/// It asks on its card, and they say "Yes", and go on.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_yes_with_more_behind_it_sends_once() {
    let mut wrong = vec![];
    for silent in [3500, 4500] {
        let said = [
            "Open Photoshop.",
            "And send Ada the mail.",
            "Yes.",
            "And open the notes.",
        ];
        let told = when_it_is_due(&said, async |app| {
            app.talks(1200, silent).await;
            app.talks(300, 1500).await;
            app.talks(1200, 12000).await;
        });
        let told = told.await;
        if !told.did_once(&[SENDS, NOTES]) {
            wrong.push((format!("{silent} ms"), told));
        }
    }
    is_right(&wrong);
}

const SENDS: &str = "click 100 60";

/// In one breath it is no plain yes: it asks once more. How is it today?
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_yes_in_one_breath_with_more_is_as_ever() {
    let mut all = vec![];
    for works_while_talking in [false, true] {
        TOLD.set([[false; 2]; 4]);
        let config = Config {
            works_while_talking,
            ..Config::default()
        };
        let said = ["Send Ada the mail.", "Yes.", "Yes. And open the notes.", "Yes."];
        let told = a_session(config, said, does_each_once, async |app| {
            app.tells_the_time();
            app.talks(1200, 4500).await;
            app.talks(300, 350).await;
            app.talks(1200, 5000).await;
            app.talks(300, 12000).await;
        });
        let told = Told(told.await);
        let asks = told
            .0
            .iter()
            .filter(|it| it.starts_with("tells the app confirm.request"))
            .count();
        all.push(([SENDS, NOTES].map(|line| told.lines(line).len()), asks, told));
    }
    let is = |(times, asks, _): &([usize; 2], usize, Told)| (*times, *asks);
    let records: Vec<String> = all.iter().map(|(.., told)| told.0.join("\n")).collect();
    let (off, on) = (is(&all[0]), is(&all[1]));
    assert_eq!(off, on, "OFF\n{}\nON\n{}", records[0], records[1]);
    assert_eq!(on.0, [1, 1], "OFF\n{}\nON\n{}", records[0], records[1]);
}

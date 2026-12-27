//! The whole program once they have switched on that Dardo works while they talk. It begins what can be taken back, keeps
//! what cannot, and puts back what they do not want after all.

use std::cell::Cell;
use std::time::Duration;

use dardo_kernel::Config;
use dardo_kernel::testing::Reply;
use serde_json::{Value, json};

use super::played::{App, Who, a_session};

/// So many milliseconds after it was asked.
fn after(ms: u64, answer: &str) -> Reply {
    Reply {
        before_first: Duration::from_millis(ms),
        ..Reply::from(answer)
    }
}

/// What the app and each Claude are told, in its order.
struct Told(Vec<String>);

impl Told {
    async fn once(said: &[&'static str], answers: fn(Who, &str) -> Reply, plays: impl AsyncFnOnce(&App)) -> Told {
        let config = Config {
            works_while_talking: true,
            ..Config::default()
        };
        Told(a_session(config, said.iter().copied(), answers, plays).await)
    }

    /// Where these words come first.
    fn at(&self, words: &str) -> usize {
        let found = self.0.iter().position(|it| it.contains(words));
        found.unwrap_or_else(|| panic!("nowhere: {words}\n{}", self.0.join("\n")))
    }

    /// Where it is known that they have finished, with these words at the end.
    fn finish(&self, words: &str) -> usize {
        self.at(&format!(r#"{{"final":true,"role":"user","text":"{words}"}}"#))
    }

    /// Where the app gets this line, each time with its id.
    fn lines(&self, line: &str) -> Vec<(usize, Value)> {
        let commands = self.0.iter().enumerate().filter_map(|(at, it)| {
            let commands: Value = serde_json::from_str(it.strip_prefix("tells the app computer.commands: ")?).unwrap();
            let command = &commands["cmds"][0];
            (command["line"] == line).then(|| (at, command["cmd_id"].clone()))
        });
        commands.collect()
    }

    /// It gets this one once.
    fn runs(&self, line: &str) -> (usize, Value) {
        let mut all = self.lines(line);
        assert_eq!(all.len(), 1, "{line}\n{}", self.0.join("\n"));
        all.remove(0)
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_ask_for_begins_while_they_still_talk() {
    let answer = |who: Who, asked: &str| match who {
        Who::List if asked.contains("And open the notes.") => after(500, "NOW 2 open the notes"),
        Who::List if asked.contains("Open the calendar.") => after(500, "NOW 1 open the calendar"),
        Who::Live if asked.contains("\"open the notes\"") => after(1000, "open \"Notes\"\nDONE"),
        Who::Live if asked.contains("Open the calendar.") => after(2000, "open \"Calendar\"\nDONE"),
        _ => "DONE".into(),
    };
    let told = Told::once(&["Open the calendar.", "And open the notes."], answer, async |app| {
        app.talks(900, 700).await;
        app.talks(1200, 4000).await;
    });
    let told = told.await;
    let (calendar, notes) = (told.runs("open \"Calendar\"").0, told.runs("open \"Notes\"").0);
    assert!(calendar < told.finish("And open the notes."), "{}", told.0.join("\n"));
    assert!(calendar < notes);
}

/// The model wants to do it in the middle of their next sentence, and that can be "no, to Bruno".
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_sends_or_pays_waits_for_their_last_word_and_for_their_yes() {
    let answer = |who: Who, asked: &str| {
        let has = |words: &str| asked.contains(words);
        match who {
            Who::List if has("Send Ada the mail.") => after(500, "READY 1 send Ada the mail"),
            Who::List if has("Buy the ticket.") => after(500, "READY 1 buy the ticket"),
            // The calculator is open by then, so it looks once more and wants the same again.
            Who::Live if has("click 100 60 (not run") => after(500, "click 100 60\nDONE It is sent."),
            Who::Live if has("click 100 160 (not run") => after(500, "click 100 160\nDONE It is bought."),
            Who::Live if has("Send Ada the mail. And open the calculator.") => {
                after(500, "open \"Calculator\"\nclick 100 60\nDONE It is sent.")
            }
            Who::Live if has("Buy the ticket. And open the calculator.") => {
                after(500, "open \"Calculator\"\nclick 100 160\nDONE It is bought.")
            }
            Who::Live if has("Send Ada the mail.") => after(1000, "click 100 60\nDONE It is sent."),
            Who::Live if has("Buy the ticket.") => after(1000, "click 100 160\nDONE It is bought."),
            _ => "DONE".into(),
        }
    };
    for (wants, line, does, yes) in [
        ("Send Ada the mail.", "click 100 60", "sends", "Yes."),
        ("Buy the ticket.", "click 100 160", "pays", "Yes, pay it."),
    ] {
        let said = [wants, "And open the calculator.", yes];
        let told = Told::once(&said, answer, async |app| {
            app.talks(900, 700).await;
            app.talks(1500, 4000).await;
            app.talks(400, 3000).await;
        });
        let told = told.await;
        let waited = told.at(&format!(
            r#""how":"not run: it waits until they have finished","line":"{line}""#
        ));
        let (finished, answered) = (told.finish("And open the calculator."), told.finish(yes));
        let asked = told.at(&format!(r#""does":["{does}"]"#));
        let all = told.0.join("\n");
        assert!(waited < finished && finished < asked, "{all}");
        assert!(asked < answered && answered < told.runs(line).0, "{all}");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_do_not_want_after_all_is_put_back() {
    let answer = |who: Who, asked: &str| match who {
        Who::List if asked.contains("I do not want that.") => after(500, "UNDO 1"),
        Who::Live if asked.contains("Open the maps and the weather.") => {
            after(500, "open \"Maps\"\nwait 3000\nopen \"Weather\"\nDONE")
        }
        _ => "DONE".into(),
    };
    let said = ["Open the maps and the weather.", "No, I do not want that."];
    let told = Told::once(&said, answer, async |app| {
        app.talks(1200, 900).await;
        app.talks(900, 6000).await;
    });
    let told = told.await;
    let (_, maps) = told.runs("open \"Maps\"");
    let back = told.at(&format!(r#""undoes":{}"#, json!([maps])));
    assert!(back < told.at("As it was."), "{}", told.0.join("\n"));
    assert_eq!(told.lines("open \"Weather\""), [], "{}", told.0.join("\n"));
}

/// Nothing of what it was at goes on, nor does what stands behind that on the list.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_stop_is_for_all_that_they_have_asked_for() {
    let answer = |who: Who, asked: &str| match who {
        Who::List if asked.contains("And open the notes.") => after(500, "NOW 2 open the notes"),
        Who::Live if asked.contains("\"open the notes\"") => after(500, "open \"Notes\"\nDONE"),
        Who::Live if asked.contains("Open the maps and the weather.") => {
            after(500, "open \"Maps\"\nwait 3000\nopen \"Weather\"\nDONE")
        }
        _ => "DONE".into(),
    };
    let said = ["Open the maps and the weather.", "And open the notes.", "Stop."];
    let told = Told::once(&said, answer, async |app| {
        app.talks(1200, 900).await;
        app.talks(900, 700).await;
        app.talks(400, 6000).await;
    });
    let told = told.await;
    assert!(told.runs("open \"Maps\"").0 < told.finish("Stop."));
    for line in ["open \"Weather\"", "open \"Notes\""] {
        assert_eq!(told.lines(line), [], "{}", told.0.join("\n"));
    }
}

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
        Who::Live if asked.contains("Send Ada the mail.") => {
            after(500, "click 100 60\nDONE It is sent.")
        }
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
    panic!("LOOK\n{}", told.0.join("\n"));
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
            Who::Live if has("type \"I come at nine.\" (ok)") => "DONE It is written.".into(),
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

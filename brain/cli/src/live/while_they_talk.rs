//! The whole program once they have switched on that Dardo works while they talk: it begins what can be taken back, keeps
//! what cannot, and puts back what they do not want after all.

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

    /// Where the app gets this line, and its id. It gets it once.
    fn runs(&self, line: &str) -> (usize, Value) {
        let commands = self.0.iter().enumerate().filter_map(|(at, it)| {
            let commands: Value = serde_json::from_str(it.strip_prefix("tells the app computer.commands: ")?).unwrap();
            let command = &commands["cmds"][0];
            (command["line"] == line).then(|| (at, command["cmd_id"].clone()))
        });
        let all: Vec<_> = commands.collect();
        assert_eq!(all.len(), 1, "{line}\n{}", self.0.join("\n"));
        all[0].clone()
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

/// The model wants to send it in the middle of their next sentence, and that can be "no, to Bruno".
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_sends_waits_for_their_last_word_and_for_their_yes() {
    let answer = |who: Who, asked: &str| match who {
        Who::List if asked.contains("Send Ada the mail.") => after(500, "READY 1 send Ada the mail"),
        Who::Live if asked.contains("And open the calculator.") => {
            after(500, "open \"Calculator\"\nclick 100 60\nDONE It is sent.")
        }
        // What it asks for next is seen on the screen of now.
        Who::Live if asked.contains("click 100 60 (not run") => after(500, "click 100 60\nDONE It is sent."),
        Who::Live if asked.contains("Send Ada the mail.") => after(1000, "click 100 60\nDONE It is sent."),
        _ => "DONE".into(),
    };
    let said = ["Send Ada the mail.", "And open the calculator.", "Yes."];
    let told = Told::once(&said, answer, async |app| {
        app.talks(900, 700).await;
        app.talks(1500, 4000).await;
        app.talks(400, 3000).await;
    });
    let told = told.await;
    let waited = told.at(r#""how":"not run: it waits until they have finished","line":"click 100 60""#);
    let asked = told.at("confirm.request");
    let sent = told.runs("click 100 60").0;
    assert!(waited < told.finish("And open the calculator.") && told.finish("And open the calculator.") < asked);
    assert!(
        asked < told.finish("Yes.") && told.finish("Yes.") < sent,
        "{}",
        told.0.join("\n")
    );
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
    assert!(
        !told
            .0
            .iter()
            .any(|it| it.contains("\"line\":\"open \\\"Weather\\\"\",\"mode\""))
    );
}

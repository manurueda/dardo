//! A whole session of the program once they have switched on that Dardo works while they talk.

use std::time::Duration;

use dardo_kernel::Config;
use dardo_kernel::testing::Reply;

use super::played::{App, Who, a_session};

const SAID: &[&str] = &[
    "Open the calendar.",
    "And open the notes.",
    "And send Ada the mail.",
    "Yes.",
    "Open the maps.",
    "No, the calculator.",
];

/// So many milliseconds after it was asked.
fn after(ms: u64, answer: &str) -> Reply {
    Reply {
        before_first: Duration::from_millis(ms),
        ..Reply::from(answer)
    }
}

fn answer(who: Who, asked: &str) -> Reply {
    let has = |words: &str| asked.contains(words);
    match who {
        Who::List if has("No, the calculator.") => after(500, "CHANGE 5 open the calculator"),
        Who::List if has("Open the maps.") => after(500, "NOW 5 open the maps"),
        Who::List if has("And send Ada the mail.") => after(500, "READY 3 send Ada the mail"),
        Who::List if has("And open the notes.") => after(500, "NOW 2 open the notes"),
        Who::List if has("Open the calendar.") => after(500, "NOW 1 open the calendar"),
        Who::List => after(500, "DONE"),
        _ if has("open the calculator") => after(500, "open \"Calculator\"\nDONE"),
        _ if has("Open the maps.") => after(500, "open \"Maps\"\nDONE"),
        _ if has("end Ada the mail") => after(1000, "click 100 60\nDONE It is sent."),
        _ if has("open the notes") => after(1000, "open \"Notes\"\nDONE"),
        _ if has("Open the calendar.") => after(2000, "open \"Calendar\"\nDONE"),
        _ => "SILENT".into(),
    }
}

async fn plays(app: &App) {
    app.talks(900, 700).await;
    app.talks(1200, 700).await;
    app.talks(1500, 3000).await;
    app.talks(400, 3000).await;
    app.talks(700, 900).await;
    app.talks(900, 4000).await;
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_ask_for_begins_while_they_still_talk() {
    let config = Config {
        works_while_talking: true,
        ..Config::default()
    };
    let now = a_session(config, SAID.iter().copied(), answer, plays).await.join("\n");
    println!("BEGINS\n{now}\nENDS");
}

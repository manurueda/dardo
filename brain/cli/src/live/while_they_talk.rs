//! A whole session of the program once they have switched on that Dardo works while they talk.

use dardo_kernel::Config;

use super::played::{App, Who, a_session};

/// Whoever goes on after a pause is written down anew, with all that they have said.
const SAID: &[&str] = &[
    "Open the calendar.",
    "Open the calendar. Go to Friday.",
    "Open the calendar. Go to Friday. And send Ada the mail.",
    "Yes.",
];

fn answer(who: Who, asked: &str) -> &'static str {
    let has = |words: &str| asked.contains(words);
    match who {
        Who::List if has("send Ada the mail.") => "READY 3 send Ada the mail",
        Who::List if has("Go to Friday.") => "NOW 2 go to Friday",
        Who::List if has("Open the calendar.") => "NOW 1 open the calendar",
        Who::List => "DONE",
        _ if has("end Ada the mail") => "click 100 60\nDONE It is sent.",
        _ if has("o to Friday") => "press cmd+t\nDONE",
        _ if has("pen the calendar") => "open \"Calendar\"\nDONE",
        _ => "SILENT",
    }
}

async fn plays(app: &App) {
    app.talks(900, 300).await;
    app.talks(700, 300).await;
    app.talks(900, 3000).await;
    app.talks(400, 3000).await;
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

//! A whole session of the program once they have switched on that Dardo works while they talk.

use dardo_kernel::Config;

use super::played::{App, Who, a_session};

const SAID: &[&str] = &[
    "Answer Ada, Theo and Ana.",
    "And open the calendar.",
    "Send Ada the mail.",
    "And tell me what time it is.",
    "Yes.",
    "Open the shop.",
    "No, not the shop.",
];

fn answer(who: Who, asked: &str) -> &'static str {
    let has = |words: &str| asked.contains(words);
    match who {
        Who::List if has("not the shop.") => "UNDO 5",
        Who::List if has("And tell me what time it is.") => "READY 4 answer: what time it is",
        Who::List if has("And open the calendar.") => "NOW 2 open the calendar",
        Who::List => "DONE",
        _ if has("pen the shop") => "open \"https://shop.example\"\npress cmd+1\npress cmd+2\npress cmd+3\nDONE",
        _ if has("what time it is") => "DONE It is five.",
        _ if has("Send Ada the mail") => "press cmd+1\nclick 100 60\nDONE It is sent.",
        _ if has("pen the calendar") => "open \"Calendar\"\nDONE",
        _ if has("Answer Ada, Theo and Ana.") => {
            "plan about \"Answers\" \"Ada\" \"Theo\" \"Ana\"\npress cmd+1\ntype \"See you at 5\"\ntick\npress cmd+2\n\
             type \"Thank you\"\ntick\npress cmd+3\ntype \"On my way\"\ntick\nDONE All three are written."
        }
        _ => "SILENT",
    }
}

async fn plays(app: &App) {
    app.talks(900, 900).await;
    app.talks(900, 4000).await;
    app.talks(700, 900).await;
    app.talks(1200, 3000).await;
    app.talks(400, 3000).await;
    app.talks(700, 900).await;
    app.talks(700, 3000).await;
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

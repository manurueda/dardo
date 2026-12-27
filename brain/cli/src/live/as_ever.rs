//! A whole session of the program, with all that the brain asks Claude and tells the app. Nobody has switched on that
//! Dardo works while they talk, so it is as before that came: `as_ever.txt` was written by the code of 0.5.6, which
//! knows nothing of it. This file and `played.rs` pass there as they stand here.
//!
//! Who changes what the brain asks or tells everybody changes that text with it. The test prints what it is now.

use dardo_kernel::Config;
use dardo_kernel::testing::Reply;
use serde_json::json;

use super::played::{App, Who, a_session};

const AS_EVER: &str = include_str!("as_ever.txt");

/// What the ear writes down, one recording after the other, and what Claude answers once it has read that.
const SAID: &[(&str, &str)] = &[
    (
        "Write to Ada that I am late.",
        "press cmd+n\ntype \"Ada\"\npress tab\ntype \"I am late.\"\nDONE It is written.",
    ),
    ("Open the calendar and", "SILENT"),
    // The whole recording, once they go on.
    (
        "Open the calendar and go to Friday.",
        "open \"Calendar\"\npress cmd+t\nDONE",
    ),
    // Nobody needs a model for that.
    ("Scroll down.", "SILENT"),
    (
        "Answer Ada, Theo and Ana.",
        "plan about \"Answers\" \"Ada\" \"Theo\" \"Ana\"\npress cmd+1\ntype \"See you at 5\"\ntick\npress cmd+2\n\
         type \"Thank you\"\ntick\npress cmd+3\ntype \"On my way\"\ntick\nDONE All three are written.",
    ),
    (
        "And tell me what time it is.",
        "It is five.\npress cmd+2\ntype \"Thank you\"\ntick\npress cmd+3\ntype \"On my way\"\ntick\n\
         DONE All three are written.",
    ),
    ("Show me the list.", "open \"Dardo steps\"\nDONE"),
    ("Close it.", "press cmd+w\nDONE"),
    ("Send it.", "click 100 60\nDONE It is sent."),
    ("Yes.", "SILENT"),
    (
        "Move all of these to the archive.",
        "press cmd+a\npress control+cmd+a\npress cmd+shift+a\nDONE They are in the archive.",
    ),
    ("Stop.", "SILENT"),
    ("Go on.", "press control+cmd+a\nDONE They are in the archive."),
    ("Close the window.", "press cmd+w\nDONE"),
    ("Show me your steps.", "SILENT"),
    ("Hide the steps.", "SILENT"),
    ("Buy the ticket.", "click 100 160\nDONE The ticket is bought."),
    ("Yes, pay it.", "SILENT"),
    (
        "My password is hunter2, log me in.",
        "click 100 260\ntype \"hunter2\"\npress return\nDONE You are in.",
    ),
    (
        "Remember that my train leaves at nine.",
        "remember \"Their train leaves at nine\"\nDONE I know it now.",
    ),
    (
        "Tell me every ten minutes to drink some water.",
        "every 600 tell \"Drink some water\"\nDONE I tell you every ten minutes.",
    ),
    (
        "Reload this page every ten minutes.",
        "every 600 do \"Reload the page\"\nDONE I do that from now on.",
    ),
    (
        "Put the notes in order.",
        "plan about \"Notes\" \"Blue\" \"Green\" \"Red\"\npress cmd+1\ntick\npress cmd+2\ntick\npress cmd+3\ntick\n\
         DONE They are in order.",
    ),
];

/// And what Claude answers when nobody says a word.
const UNSAID: &[(&str, &str)] = &[
    ("[the user asks] Reload the page", "press cmd+r\nDONE"),
    (
        "[the user asks] make a folder for my papers",
        "press cmd+shift+n\ntype \"Papers\"\npress return\nDONE The folder is there.",
    ),
    (
        "[the user said] go on",
        "press cmd+2\ntick\npress cmd+3\ntick\nDONE They are in order.",
    ),
];

/// To the newest of what they said that it reads.
fn answer(_: Who, asked: &str) -> Reply {
    let mut all = UNSAID.iter().chain(SAID.iter().rev());
    let newest = all.find(|(said, _)| asked.contains(said));
    newest.map_or("SILENT", |(_, answer)| answer).into()
}

async fn plays(app: &App) {
    // One thing said, and the end of it.
    app.talks(900, 4000).await;
    // A pause in the middle.
    app.talks(700, 900).await;
    app.talks(500, 4000).await;
    app.talks(500, 2500).await;
    // Three things, something else while it is at the first, and all of them before their eyes for a moment.
    app.talks(900, 1500).await;
    app.talks(700, 1200).await;
    app.talks(600, 700).await;
    app.talks(400, 4000).await;
    // It is asked for them, and they say yes.
    app.talks(500, 2000).await;
    app.talks(400, 3000).await;
    // They stop it, and it goes on.
    app.talks(900, 1100).await;
    app.talks(400, 2000).await;
    app.talks(400, 3000).await;
    app.talks(500, 2500).await;
    // What is left of the list, while nobody is at it.
    app.talks(600, 1500).await;
    app.talks(500, 1500).await;
    // Money, a password, what it is to remember, and what goes on by itself.
    app.talks(500, 2000).await;
    app.talks(500, 3000).await;
    app.talks(1500, 3000).await;
    app.talks(900, 2000).await;
    app.talks(900, 2000).await;
    app.talks(900, 2000).await;
    // Their hand is on the mouse, and they only wanted to look.
    app.talks(700, 1000).await;
    let hand = json!({"scope": "user-input", "cmd_ids": [], "released": []});
    app.does("THEY TAKE THE MOUSE", "computer.input.nack", hand, 1000).await;
    app.does("THEY LET GO", "input.go_on", json!({}), 3000).await;
    app.does(
        "THEY TYPE",
        "input.text.append",
        json!({"text": "make a folder for my papers"}),
        4000,
    )
    .await;
}

/// It asks Claude the same, and tells the app the same, in the same order.
#[tokio::test(flavor = "local", start_paused = true)]
async fn with_the_switch_off_a_whole_session_is_word_for_word_as_before() {
    let said = SAID.iter().map(|(said, _)| *said);
    let now = a_session(Config::default(), said, answer, plays).await.join("\n");
    let was: Vec<&str> = AS_EVER.lines().collect();
    let is: Vec<&str> = now.lines().collect();
    let other = (0..was.len().max(is.len())).find(|&at| was.get(at) != is.get(at));
    if let Some(at) = other {
        println!("BEGINS\n{now}\nENDS");
        panic!("line {}: {:?} was {:?}", at + 1, is.get(at), was.get(at));
    }
}

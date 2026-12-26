//! With `works_while_talking` off, Dardo does what it did before: the same questions word for word, the same lines, at
//! the same moments. These tests play `orders/today.jsonl` through the whole brain, one order after another, and compare
//! all that came of it with `today.txt`. Nothing writes that file by itself.

use std::fs;

use dardo_score::{Count, Happened, Player, difference, read};

/// The orders as they are played, and what each of them is for.
const ORDERS: [&str; 13] = [
    // Its words say it all: no model is asked.
    "needs-no-model",
    // Claude does one sentence.
    "one-sentence",
    // They breathe within it. Claude is asked already, and that is thrown away.
    "a-breath-in-the-middle",
    // They had finished, and go on before anything was done: all of it is one request.
    "goes-on-before-anything-was-done",
    // They go on when something was done and more was under way: that is stopped.
    "goes-on-while-it-works",
    // Three sentences, and Claude is asked after each.
    "three-sentences",
    // The first half ends with a word that needs another one: Dardo waits longer.
    "half-a-sentence",
    // A text goes into a terminal, with Return.
    "tells-the-terminal",
    // A mail goes out, and they want to be asked before. They say yes.
    "a-mail-that-asks-first",
    // They stop it in the middle of its work.
    "stop-while-it-works",
    // A line does not work, and Claude writes another one.
    "a-line-that-fails",
    // It is typed, and no voice is in it.
    "typed",
    // Claude looks at what came of its line before it goes on.
    "looks-in-between",
];

const CHANGED: &str = "With works_while_talking off Dardo does something else than before. If that is not on purpose, it is \
                       a mistake. If it is (new instructions, for example), put the text below into \
                       brain/score/today.txt and say so in the commit.";

async fn all_played() -> Vec<Happened> {
    let orders = read("orders/today.jsonl", include_str!("../orders/today.jsonl"));
    let orders = orders.unwrap_or_else(|why| panic!("{why}"));
    let ids: Vec<&str> = orders.iter().map(|order| &*order.id).collect();
    assert_eq!(ids, ORDERS, "each of them is explained here");
    let player = Player::new(false).await;
    let mut all = vec![];
    for order in &orders {
        all.push(player.play(order).await);
    }
    all
}

fn text(all: &[Happened]) -> String {
    all.iter().map(Happened::to_string).collect()
}

/// It is read when the test runs, for whoever makes it from what the test prints.
fn today() -> String {
    fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/today.txt")).unwrap_or_default()
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn off_is_today() {
    let new = text(&all_played().await);
    if let Some(difference) = difference(&today(), &new) {
        panic!("{CHANGED}\n\n{difference}\n\n===== today.txt begins =====\n{new}===== today.txt ends =====");
    }
}

#[test]
fn one_word_one_line_or_one_moment_is_enough_to_differ() {
    let today = today();
    for (from, to) in [
        (
            "[the user said] Show me the trains",
            "[the user said] Show us the trains",
        ),
        (" on \"Lemon cake\": ok", " on \"Boat trip\": ok"),
        ("     0 they say \"Scroll down.\"", "     1 they say \"Scroll down.\""),
    ] {
        let told = difference(&today, &today.replacen(from, to, 1));
        assert!(told.is_some_and(|told| told.contains(to)), "{from}");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_second_play_of_the_same_orders_gives_the_same_text() {
    let (one, other) = (text(&all_played().await), text(&all_played().await));
    assert_eq!(difference(&one, &other), None);
}

/// Of the brain as it is today: it waits with everything until they have finished, but for what needs no model.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nothing_that_nobody_takes_back_comes_before_they_have_finished() {
    for happened in all_played().await {
        assert!(Count::of(&happened).too_early.is_empty(), "{happened}");
    }
}

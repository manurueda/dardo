//! How long the orders of `orders/speed.jsonl` take of Dardo itself, stage by stage (`Stages`). How long they may take
//! stands in `speed.txt`. Nothing writes that file by itself.

use std::fs;

use dardo_score::{Order, Player, Stages, read};

/// So many ms more are still the same: a moment of the microphone.
const MORE: u64 = 20;
/// So long it may compute for one order, in a build that nobody has made fast. The machines of GitHub took 0 to
/// 350 ms, the most with four pictures of the screen.
const COMPUTES: u64 = 600;
/// One slow moment of the computer is no slow Dardo.
const TRIES: usize = 3;
const SLOWER: &str = "Dardo takes longer than before. If that is on purpose, put the text below into \
                      brain/score/speed.txt and say so in the commit.";

fn orders() -> Vec<Order> {
    let orders = read("orders/speed.jsonl", include_str!("../orders/speed.jsonl"));
    orders.unwrap_or_else(|why| panic!("{why}"))
}

async fn plays(order: &Order, works_while_talking: bool) -> Stages {
    let player = Player::new(works_while_talking).await;
    player.notes_words();
    Stages::of(order, &player.play(order).await)
}

/// It is read when the test runs, for whoever makes it from what the test prints.
fn before() -> String {
    fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/speed.txt")).unwrap_or_default()
}

fn row(order: &str, switch: &str, rest: &str) -> String {
    format!("{order:<33}{switch:<4}{rest}\n")
}

/// The numbers of an order in such a table.
fn numbers(table: &str, order: &str, switch: &str) -> Option<Vec<Option<u64>>> {
    let words = table.lines().map(|line| line.split_whitespace().collect::<Vec<_>>());
    let row = words.into_iter().find(|words| words.starts_with(&[order, switch]))?;
    Some(row[2..].iter().map(|number| number.parse().ok()).collect())
}

/// What takes longer now, and what no longer comes. A question more is always too much.
fn slower(before: &[Option<u64>], now: &Stages) -> Vec<String> {
    let all = Stages::NAMES.iter().zip(before).zip(now.numbers());
    let worse = all.filter_map(|((name, before), now)| {
        let more = if *name == "asks" { 0 } else { MORE };
        let is_worse = before.is_some_and(|before| now.is_none_or(|now| now > before + more));
        let number = |number: Option<u64>| number.map_or("nothing".into(), |number| number.to_string());
        is_worse.then(|| format!("{name} {} and not {}", number(now), number(*before)))
    });
    worse.collect()
}

/// By a clock that stands still while somebody computes: every wait that Dardo has on purpose is in it to the
/// millisecond, and on each computer the same comes out.
#[tokio::test(flavor = "local", start_paused = true)]
async fn no_order_waits_longer_than_before() {
    let before = before();
    let head: String = Stages::NAMES.iter().map(|name| format!("{name:>11}")).collect();
    let (mut table, mut worse) = (row("ms after their last sound", "", &head), String::new());
    for order in &orders() {
        for (switch, is_on) in [("off", false), ("on", true)] {
            let now = plays(order, is_on).await;
            table += &row(&order.id, switch, &now.to_string());
            let told = match numbers(&before, &order.id, switch) {
                Some(before) => slower(&before, &now),
                None => vec!["nobody has written down how long it may take".into()],
            };
            if !told.is_empty() {
                worse += &format!("{} {switch}: {}\n", order.id, told.join(", "));
            }
        }
    }
    println!("{table}");
    if !worse.is_empty() {
        panic!("{SLOWER}\n\n{worse}\n===== speed.txt begins =====\n{table}===== speed.txt ends =====");
    }
}

/// By the clock of this computer: what it computes comes on top of what it waits.
#[tokio::test(flavor = "local")]
async fn no_order_computes_for_long() {
    let before = before();
    let mut slow = vec![];
    // What they say while it works would only take more time here.
    for order in orders().iter().filter(|order| order.say.len() == 1) {
        let names = Stages::NAMES
            .iter()
            .zip(numbers(&before, &order.id, "off").unwrap_or_default());
        let waits = names
            .into_iter()
            .find_map(|(name, number)| number.filter(|_| *name == "own"));
        let waits = waits.unwrap_or_else(|| panic!("{}: it is not in speed.txt", order.id));
        let mut tries = vec![];
        while tries.len() < TRIES && tries.iter().all(|computes| *computes > COMPUTES) {
            tries.push(plays(order, false).await.own.saturating_sub(waits));
        }
        println!("{}: it computes for {tries:?} ms", order.id);
        slow.extend((tries.len() == TRIES).then(|| format!("{} {tries:?}", order.id)));
    }
    assert!(slow.is_empty(), "for more than {COMPUTES} ms: {slow:?}");
}

#[test]
fn what_no_longer_comes_and_one_question_more_are_worse() {
    let before = [
        Some(100),
        None,
        None,
        Some(120),
        Some(900),
        Some(910),
        Some(910),
        Some(1200),
        Some(300),
        Some(1),
    ];
    let now = Stages {
        words: Some(120),
        asked: Some(141),
        letters: Some(700),
        press: Some(910),
        over: 1220,
        own: 100,
        asks: 2,
        ..Stages::default()
    };
    let expected = [
        "asked 141 and not 120",
        "last_press nothing and not 910",
        "asks 2 and not 1",
    ];
    assert_eq!(slower(&before, &now), expected);
}

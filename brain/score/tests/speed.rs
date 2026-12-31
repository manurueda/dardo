//! How long the orders of `orders/speed.jsonl` take of Dardo itself, stage by stage (`Stages`). How long they took
//! before stands in `speed.txt`. Nothing writes that file by itself.

use std::fs;
use std::hint::black_box;
use std::time::{Duration, Instant};

use dardo_score::{Order, Player, Stages, read};

/// So many ms more or less are still the same: a moment of the microphone.
const SAME: u64 = 20;
/// No order computes for longer than this computer needs for so many of [`sum`], in a build that nobody has made fast.
/// On the machines of GitHub the longest one takes half of that.
const SUMS: u32 = 10;
/// One slow moment of the computer is no slow Dardo.
const TRIES: usize = 5;
/// So many orders are a long conversation.
const BEFORE: usize = 50;
const OTHER: &str = "Dardo does not take as long as before. If it is slower and that is not on purpose, it is a \
                     mistake. If all of it is on purpose, put the text below into brain/score/speed.txt and say so in \
                     the commit.";
const HOW: &str = "In ms after their last sound, and `on` is with works_while_talking. What each name stands for is \
                   in brain/score/src/stages.rs:";
const COMPUTES: &str = "Dardo computes for too long until such an order is over. Claude, the Mac and every wait are \
                        played, and take no time here:";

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

/// Each number that is another one now, also when Dardo is faster: else the next version could lose that again, and
/// nobody would see it. What is as much later as the one before it is later because of that, and is not told: the first
/// name is where the time comes in. A question more or less is never the same.
fn changes(before: &[Option<u64>], now: &Stages) -> Vec<String> {
    let number = |number: Option<u64>| number.map_or("nothing".into(), |number| number.to_string());
    let (mut changes, mut last) = (vec![], 0);
    for ((name, before), now) in Stages::NAMES.iter().zip(before).zip(now.numbers()) {
        let same = if *name == "asks" { 0 } else { SAME };
        let later = now.zip(*before).map(|(now, before)| now as i64 - before as i64);
        if later.map_or(now != *before, |later| later != last && later.unsigned_abs() > same) {
            changes.push(format!("{name} {} and not {}", number(now), number(*before)));
        }
        last = later.unwrap_or(last);
    }
    changes
}

/// By a clock that stands still while somebody computes: every wait that Dardo has on purpose is in it to the
/// millisecond, and on each computer the same comes out.
#[tokio::test(flavor = "local", start_paused = true)]
async fn each_order_waits_as_long_as_before() {
    let before = before();
    let head: String = Stages::NAMES.iter().map(|name| format!("{name:>11}")).collect();
    let (mut table, mut all) = (row("ms after their last sound", "", &head), String::new());
    for order in &orders() {
        for (switch, is_on) in [("off", false), ("on", true)] {
            let now = plays(order, is_on).await;
            table += &row(&order.id, switch, &now.to_string());
            let told = match numbers(&before, &order.id, switch) {
                Some(before) => changes(&before, &now),
                None => vec!["nobody has written down how long it takes".into()],
            };
            if !told.is_empty() {
                all += &format!("{} {switch}: {}\n", order.id, told.join(", "));
            }
        }
    }
    println!("{table}");
    if !all.is_empty() {
        panic!("{OTHER}\n\n{HOW}\n{all}\n===== speed.txt begins =====\n{table}===== speed.txt ends =====");
    }
}

/// The same work on every computer. It tells how fast this one is now, with all else that it does.
fn sum() -> Duration {
    let began = Instant::now();
    let mut sum = 0_u64;
    for n in 0..5_000_000 {
        sum = (sum ^ black_box(n)).wrapping_mul(0x0100_0000_01b3);
    }
    black_box(sum);
    began.elapsed()
}

/// When it computes for too long: how long that was, and how long it may be. Such a clock goes on at once when nobody
/// computes, so a play takes what is computed in it, wherever in the order that is: also while Claude writes, where the
/// table shows nothing of it.
async fn computes_for_long(order: &Order, player: &Player) -> Option<String> {
    let mut told = None;
    for _ in 0..TRIES {
        let before = sum();
        let began = Instant::now();
        player.play(order).await;
        let takes = began.elapsed();
        // However fast this computer is, and whatever else it does.
        let most = (before + sum()) * SUMS;
        let numbers = format!(
            "{} ms, and at most {} on this computer",
            takes.as_millis(),
            most.as_millis()
        );
        println!("{}: {numbers}", order.id);
        if takes <= most {
            return None;
        }
        told = Some(numbers);
    }
    told
}

/// Neither as the first one nor in a long conversation.
#[tokio::test(flavor = "local", start_paused = true)]
async fn no_order_computes_for_long() {
    let (orders, long) = (orders(), Player::new(false).await);
    for order in orders.iter().cycle().take(BEFORE) {
        long.play(order).await;
    }
    let after = format!("after {BEFORE} others");
    let mut slow = String::new();
    for order in &orders {
        let first = Player::new(false).await;
        for (when, player) in [("as the first one", &first), (&*after, &long)] {
            if let Some(numbers) = computes_for_long(order, player).await {
                slow += &format!("{} {when}: {numbers}\n", order.id);
            }
        }
    }
    assert!(slow.is_empty(), "{COMPUTES}\n\n{slow}");
}

#[test]
fn what_is_told_is_where_the_time_comes_in() {
    let before = Stages {
        finished: Some(100),
        asked: Some(120),
        letters: Some(900),
        press: Some(910),
        last_press: Some(910),
        over: 1200,
        own: 300,
        asks: 1,
        ..Stages::default()
    };
    let told = |now: Stages| changes(&before.numbers(), &now);
    let a_moment = Stages {
        asked: Some(140),
        over: 1180,
        ..before.clone()
    };
    assert!(told(a_moment).is_empty());
    let asks_later = Stages {
        asked: Some(220),
        letters: Some(1000),
        press: Some(1010),
        last_press: Some(1310),
        over: 1600,
        own: 700,
        ..before.clone()
    };
    assert_eq!(
        told(asks_later),
        ["asked 220 and not 120", "last_press 1310 and not 910"]
    );
    let is_faster = Stages {
        over: 1100,
        own: 200,
        ..before.clone()
    };
    assert_eq!(told(is_faster), ["over 1100 and not 1200"]);
    let is_another = Stages {
        director: Some(50),
        last_press: None,
        asks: 2,
        ..before.clone()
    };
    let expected = [
        "director 50 and not nothing",
        "last_press nothing and not 910",
        "asks 2 and not 1",
    ];
    assert_eq!(told(is_another), expected);
}

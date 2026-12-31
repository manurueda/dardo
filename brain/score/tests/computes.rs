//! Only for whoever reads the benchmark: how long this computer works at each order when no time passes, and at the
//! orders of a long conversation.

use std::io::{self, Write};
use std::time::Instant;

use dardo_score::{Order, Player, read};

fn orders() -> Vec<Order> {
    read("orders/speed.jsonl", include_str!("../orders/speed.jsonl")).unwrap()
}

fn says(text: &str) {
    let mut out = io::stderr().lock();
    let _ = writeln!(out, "{text}");
}

/// The same work on every computer.
fn sum() -> u128 {
    let began = Instant::now();
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for n in 0..20_000_000_u64 {
        hash = (hash ^ std::hint::black_box(n & 255)).wrapping_mul(0x0100_0000_01b3);
    }
    std::hint::black_box(hash);
    began.elapsed().as_millis()
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn each_order_alone() {
    for order in &orders() {
        let (mut plays, mut sums) = (vec![], vec![]);
        for _ in 0..5 {
            sums.push(sum());
            let player = Player::new(false).await;
            let began = Instant::now();
            player.play(order).await;
            plays.push(began.elapsed().as_millis());
        }
        says(&format!("WALL alone {} {plays:?} ms, the sum {sums:?} ms", order.id));
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_long_conversation() {
    let (player, orders) = (Player::new(false).await, orders());
    for round in 0..12 {
        let known = sum();
        let mut plays = vec![];
        for order in &orders {
            let began = Instant::now();
            player.play(order).await;
            plays.push(began.elapsed().as_millis());
        }
        says(&format!("WALL long round {round}: {} ms {plays:?}, the sum {known} ms", plays.iter().sum::<u128>()));
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_happens() {
    for order in &orders() {
        let player = Player::new(false).await;
        player.notes_words();
        let happened = player.play(order).await;
        let since = happened.all.iter().rfind(|moment| matches!(moment.what, dardo_score::What::Quiet));
        for line in happened.to_string().lines().filter(|line| !line.trim_start().starts_with('|')) {
            says(&format!("WHAT {}", line.chars().take(150).collect::<String>()));
        }
        says(&format!("WHAT their last sound of {} was at {:?}", order.id, since.map(|moment| moment.at)));
    }
}

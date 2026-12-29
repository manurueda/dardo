//! What they dictate is written at once, and goes out a moment later: many go on behind a whole sentence. With the switch
//! on and off it goes out once and whole, nobody is asked, and it goes at once when they say so.

use std::ops::Range;
use std::thread;

use dardo_protocol::brain::SessionUpdate;
use dardo_score::{Count, Happened, Order, Player, What, read};

/// For whoever wants everything done at once.
#[tokio::main(flavor = "local", start_paused = true)]
async fn plays(works_while_talking: bool, order: Order) -> Happened {
    let player = Player::new(works_while_talking).await;
    player.sets(&SessionUpdate {
        ultra_fast: Some(true),
        sends: Some(true),
        ..SessionUpdate::default()
    });
    player.play(&order).await
}

/// How long after their last sound it goes out, in milliseconds, by how the id begins.
const RIGHT: [(&str, Range<i64>); 4] = [
    ("goes-on-", 3400..4500),
    ("says-so-", 0..900),
    ("ends-in-it-", 0..3000),
    ("is-an-order-", 0..3000),
];

/// `None`: it is right.
fn is_wrong(id: &str, happened: &Happened) -> Option<String> {
    let count = Count::of(happened);
    let out = happened.lines().filter(|(_, ran)| !ran.effects.is_empty()).count();
    let asked = happened
        .all
        .iter()
        .filter(|moment| matches!(moment.what, What::IsAsked { .. }))
        .count();
    let (_, within) = RIGHT
        .iter()
        .find(|(begins, _)| id.starts_with(begins))
        .expect("it says what it is for");
    let is_in_time = count.all_done.is_some_and(|ms| within.contains(&ms));
    let is_right = (out, asked) == (1, 0) && count.too_early.is_empty() && is_in_time;
    let came = format!(
        "out {out}, asked {asked}, {:?} ms after their last sound",
        count.all_done
    );
    (!is_right).then(|| format!("{came}, and right is 1, 0, {within:?}, none before their end"))
}

#[test]
fn what_they_dictate_goes_out_once_and_whole() {
    let orders = read("orders/a_moment.jsonl", include_str!("../orders/a_moment.jsonl"));
    let mut told = vec![];
    for order in orders.unwrap_or_else(|why| panic!("{why}")) {
        for on in [false, true] {
            let its = order.clone();
            let happened = thread::spawn(move || plays(on, its)).join().expect("it can be played");
            if let Some(why) = is_wrong(&order.id, &happened) {
                told.push(format!("#### {}, switch on: {on}: {why}\n{happened}", order.id));
            }
        }
    }
    let names: Vec<&str> = told.iter().filter_map(|told| told.lines().next()).collect();
    assert!(told.is_empty(), "{}: {names:#?}\n\n{}", told.len(), told.join("\n"));
}

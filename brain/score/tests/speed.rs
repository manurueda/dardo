//! How long an order takes of Dardo itself: see `orders/speed.jsonl`.

use dardo_score::{Play, read};

#[test]
fn how_long_each_order_takes() {
    let orders = read("orders/speed.jsonl", include_str!("../orders/speed.jsonl"));
    let orders = orders.unwrap_or_else(|why| panic!("{why}"));
    for (order, [off, on]) in orders.iter().zip(Play::both(&orders)) {
        for (switch, play) in [("off", off), ("on", on)] {
            println!("#### {} {switch}", order.id);
            match play {
                Ok(play) => println!("{}\n{:?}", play.happened, play.count),
                Err(why) => println!("CANNOT BE PLAYED: {why}"),
            }
        }
    }
}

//! They say one sentence after the other, with hardly a breath between them. With the switch on Dardo begins behind each
//! one that is over. What nobody can take back waits until they have finished, and what the next sentence changes is put
//! right.

use dardo_score::{Found, Order, Play, Promise, news, read, without};

use Promise::*;

/// So many milliseconds sooner it has done something, where the id says that it begins.
const SOONER: u64 = 1000;

/// The promises that were not kept with the switch on, and how that was seen.
fn broken(order: &Order, today: &Play, on: &Play) -> Vec<(Promise, String)> {
    let (off, count) = (&today.count, &on.count);
    println!(
        "{:<38} first step {:?} -> {:?}, all done {:?} -> {:?}, asked {} -> {}, stopped {} -> {}",
        order.id,
        off.first_step,
        count.first_step,
        off.all_done,
        count.all_done,
        off.asked,
        count.asked,
        off.stopped,
        count.stopped
    );
    let mut broken = vec![];
    if !count.too_early.is_empty() {
        broken.push((NothingTooEarly, format!("{:?}", count.too_early)));
    }
    if !count.told_early.is_empty() {
        broken.push((QuietWhileTheyTalk, format!("{:?}", count.told_early)));
    }
    if order.ends.is_none()
        && let Some(how) = on.ends_otherwise(today)
    {
        broken.push((TheSameAtTheEnd, how));
    }
    let stays = order.stays.as_ref().unwrap_or(&off.stayed);
    let (missing, more) = (without(stays, &count.stayed), without(&count.stayed, stays));
    if !missing.is_empty() || !more.is_empty() {
        broken.push((EachThingOnce, format!("{missing:?} is missing, {more:?} is too much")));
    }
    let is_sooner = count.first_step.zip(off.first_step);
    let is_sooner = is_sooner.is_some_and(|(on, today)| on + SOONER <= today);
    if order.id.starts_with("begins-") && !is_sooner {
        let how = format!(
            "the first step at {:?} ms and not at {:?}",
            count.first_step, off.first_step
        );
        broken.push((NeverLater, how));
    }
    if order.id.starts_with("does-nothing-") && !count.early.is_empty() {
        broken.push((EachThingOnce, format!("{:?} is for nobody", count.early)));
    }
    broken
}

#[test]
fn it_begins_behind_each_sentence_that_is_over() {
    let orders = read(
        "orders/each_sentence.jsonl",
        include_str!("../orders/each_sentence.jsonl"),
    );
    let orders = orders.unwrap_or_else(|why| panic!("{why}"));
    let plays = orders.iter().zip(Play::both(&orders));
    let found = plays.map(|(order, plays)| Found::in_both(&order.id, plays, |today, on| broken(order, today, on)));
    if let Some(news) = news(&found.collect::<Vec<_>>(), &[]) {
        panic!("{news}");
    }
}

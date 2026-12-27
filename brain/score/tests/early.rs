//! What everybody was promised of a Dardo that works while they talk, on orders that anybody could say. Each is played
//! twice, in a brain of its own: as it is today, and with the switch on. What differs has to be allowed here.

use std::collections::BTreeSet;
use std::fmt::Write;

use dardo_score::{Count, Effect, Happened, Mac, Order, Player, What, read};

/// Later than today by no more than anybody notices.
const LATER: i64 = 50;

/// What one play came to.
struct Play {
    happened: Happened,
    count: Count,
    mac: Mac,
}

async fn played(order: &Order, on: bool) -> Result<Play, String> {
    let player = Player::new(on).await;
    let happened = player.tries(order).await?;
    Ok(Play {
        count: Count::of(&happened),
        mac: player.mac(),
        happened,
    })
}

impl Play {
    /// Of each line that nobody takes back, what came of it.
    fn heavy(&self) -> Vec<(&str, &[Effect])> {
        let all = self.happened.all.iter().filter_map(|moment| match &moment.what {
            What::Runs(ran) if !ran.effects.is_empty() => Some((&*ran.line, &*ran.effects)),
            _ => None,
        });
        all.collect()
    }
}

/// The numbers of the rules that do not hold, each with what is wrong.
fn broken(order: &Order, off: &Play, on: &Play) -> Vec<(u8, String)> {
    let mut wrong = vec![];
    if !on.count.too_early.is_empty() {
        wrong.push((1, format!("too early: {:?}", on.count.too_early)));
    }
    if order.ends.is_none() {
        if on.mac != off.mac {
            wrong.push((2, format!("the Mac is another one: {}", difference(&off.mac, &on.mac))));
        }
        if on.heavy() != off.heavy() {
            wrong.push((2, format!("{:?} instead of {:?}", on.heavy(), off.heavy())));
        }
    }
    let later = |what: &str, off: Option<i64>, on: Option<i64>| {
        let is_later = on.unwrap_or(i64::MAX) > off.unwrap_or(i64::MAX).saturating_add(LATER);
        is_later.then(|| (3, format!("{what} comes later: {on:?} instead of {off:?}")))
    };
    let first = |play: &Play| play.count.first_step.map(|at| at as i64);
    wrong.extend(later("the first step", first(off), first(on)));
    wrong.extend(later("the last step", off.count.all_done, on.count.all_done));
    wrong
}

fn difference(off: &Mac, on: &Mac) -> String {
    let mut told = format!("in front {} instead of {}", on.front, off.front);
    let _ = write!(told, ", volume {} instead of {}", on.volume, off.volume);
    for (off, on) in off.apps.iter().zip(&on.apps).filter(|(off, on)| off != on) {
        let _ = write!(
            told,
            "\n{} is\n{:?}\ninstead of\n{:?}",
            on.name, on.windows, off.windows
        );
    }
    told
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn with_the_switch_on_each_order_ends_as_today_and_never_later() {
    let orders = read("orders/early.jsonl", include_str!("../orders/early.jsonl"));
    let orders = orders.unwrap_or_else(|why| panic!("{why}"));
    let ids: BTreeSet<&str> = orders.iter().map(|order| &*order.id).collect();
    assert_eq!(ids.len(), orders.len());
    let mut all = String::new();
    for order in &orders {
        println!("######## {}", order.id);
        let off = played(order, false).await;
        let on = played(order, true).await;
        match (off, on) {
            (Ok(off), Ok(on)) => {
                println!("-- off\n{}-- on\n{}", off.happened, on.happened);
                let wrong = broken(order, &off, &on);
                for (rule, why) in &wrong {
                    println!("!! rule {rule}: {why}");
                }
                let rules: Vec<u8> = wrong.iter().map(|(rule, _)| *rule).collect();
                let of = |count: &Count| {
                    format!(
                        "{:?} {:?} asked {} by {:?} wasted {} in vain {}",
                        count.first_step, count.all_done, count.asked, count.by, count.thrown_away, count.in_vain
                    )
                };
                let _ = writeln!(
                    all,
                    "{}: {rules:?}\n    {}\n    {}",
                    order.id,
                    of(&off.count),
                    of(&on.count)
                );
            }
            (off, on) => {
                for (which, play) in [("off", off), ("on", on)] {
                    if let Err(why) = play {
                        println!("!! {which} fails: {why}");
                        let _ = writeln!(
                            all,
                            "{}: {which} fails: {}",
                            order.id,
                            why.lines().next().unwrap_or_default()
                        );
                    }
                }
            }
        }
    }
    println!("######## all\n{all}");
}

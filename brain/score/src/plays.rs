//! Whole plays, each in a brain of its own, and how the end of one differs from that of another: for whoever asks
//! whether an order comes to the same with `works_while_talking` as without it.

use std::thread;
use std::time::Duration;

use crate::count::Count;
use crate::director::Wrong;
use crate::happened::{Happened, What};
use crate::mac::{Effect, Mac};
use crate::order::Order;
use crate::play::Player;

/// None of these orders takes half as long, and one that never ends is played for this long.
const LONGEST: Duration = Duration::from_secs(90);

/// What one order came to.
pub struct Play {
    pub happened: Happened,
    pub count: Count,
    /// As it was at the end.
    pub mac: Mac,
}

impl Play {
    /// One after another. `wrong`: so the Director is. The error is that of a play that never ends, or that nobody has
    /// drawn. It makes a runtime, so it is not for the inside of another one.
    #[tokio::main(flavor = "local", start_paused = true)]
    pub async fn all_of(
        orders: &[Order],
        works_while_talking: bool,
        wrong: Option<Wrong>,
    ) -> Vec<Result<Play, String>> {
        let mut all = vec![];
        for order in orders {
            all.push(Play::of(order, works_while_talking, wrong).await);
        }
        all
    }

    /// Each with the switch off and with it on, in four threads. With it off nobody has an excuse for an error.
    pub fn both(orders: &[Order]) -> Vec<(Play, Result<Play, String>)> {
        let (today, on) = thread::scope(|scope| {
            let today = scope.spawn(|| Play::in_two_threads(orders, false));
            let on = Play::in_two_threads(orders, true);
            (today.join().expect("they can be played"), on)
        });
        let is_there = |play: Result<Play, String>| play.unwrap_or_else(|why| panic!("with the switch off: {why}"));
        today.into_iter().map(is_there).zip(on).collect()
    }

    fn in_two_threads(orders: &[Order], works_while_talking: bool) -> Vec<Result<Play, String>> {
        let halves = orders.chunks(orders.len().div_ceil(2).max(1));
        thread::scope(|scope| {
            let halves = halves.map(|half| scope.spawn(move || Play::all_of(half, works_while_talking, None)));
            let halves: Vec<_> = halves.collect();
            let plays = halves.into_iter().map(|half| half.join().expect("they can be played"));
            plays.flatten().collect()
        })
    }

    async fn of(order: &Order, works_while_talking: bool, wrong: Option<Wrong>) -> Result<Play, String> {
        let player = Player::new(works_while_talking).await;
        player.gives_up_after(LONGEST);
        player.directs(wrong);
        let happened = player.tries(order).await?;
        Ok(Play {
            count: Count::of(&happened),
            mac: player.mac(),
            happened,
        })
    }

    /// The lines that nobody takes back, each with what came of it.
    pub fn heavy(&self) -> Vec<(&str, &[Effect])> {
        let all = self.happened.all.iter().filter_map(|moment| match &moment.what {
            What::Runs(ran) if !ran.effects.is_empty() => Some((&*ran.line, &*ran.effects)),
            _ => None,
        });
        all.collect()
    }

    /// `None`: the Mac is as after the other one, and what nobody takes back came of the same lines, in the same order.
    pub fn ends_otherwise(&self, other: &Play) -> Option<String> {
        if self.mac == other.mac && self.heavy() == other.heavy() {
            return None;
        }
        let mut told = format!("in front {}, volume {}", self.mac.front, self.mac.volume);
        told += &format!(" and not {}, {}", other.mac.front, other.mac.volume);
        for (this, other) in self.mac.apps.iter().zip(&other.mac.apps) {
            for n in 0..this.windows.len().max(other.windows.len()) {
                let (this, other) = (this.windows.get(n), other.windows.get(n));
                if this != other {
                    told += &format!("\n{this:?}\nand not {other:?}");
                }
            }
        }
        Some(format!("{told}\n{:?}\nand not {:?}", self.heavy(), other.heavy()))
    }
}

/// The lines that are not among the others, whatever their order. One that is there twice needs two of them.
pub fn without(lines: &[String], others: &[String]) -> Vec<String> {
    let mut others = others.to_vec();
    let is_new = |line: &&String| match others.iter().position(|other| other == *line) {
        Some(at) => {
            others.remove(at);
            false
        }
        None => true,
    };
    lines.iter().filter(is_new).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_is_there_twice_needs_two_others() {
        let lines = |lines: &[&str]| lines.iter().map(|&line| line.to_owned()).collect::<Vec<_>>();
        for (these, others, left) in [
            (&["a", "b", "a"][..], &["b", "a"][..], &["a"][..]),
            (&["a", "b"], &["b", "a", "c"], &[]),
            (&["a"], &[], &["a"]),
        ] {
            assert_eq!(without(&lines(these), &lines(others)), lines(left));
        }
    }

    fn play(lines: [&str; 2]) -> Play {
        let order = Order {
            id: "a".into(),
            front: "Safari".into(),
            say: vec!["Look at it.".into()],
            does: vec![[lines[0], lines[1], "DONE"].map(String::from).into()],
            typed: true,
            ..Order::default()
        };
        let play = Play::all_of(&[order], false, None).remove(0);
        play.unwrap_or_else(|why| panic!("{why}"))
    }

    #[test]
    fn two_plays_end_otherwise_when_the_mac_is_another_one_or_another_line_went_out() {
        let (comment, soup, down) = ("click @\"Comment\"", "click @\"Soup\"", "scroll 160 100 down");
        let one = play([comment, soup]);
        assert_eq!(one.ends_otherwise(&play([comment, soup])), None);
        assert!(
            one.ends_otherwise(&play([soup, comment])).is_some(),
            "another one was pressed last"
        );
        let told = one.ends_otherwise(&play([down, soup])).unwrap();
        assert!(told.contains("Posts") && told.contains("scrolled: 140"), "{told}");
    }
}

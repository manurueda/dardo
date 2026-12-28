//! Orders of a second reader. A hand asks them something while what they said next waits behind that, and with their
//! answer they take it back. Each is played with the switch on, and nothing that nobody can take back may come of it
//! without a question to them.

use std::thread;

use dardo_score::{Order, Play, read};

/// They say the rest once more, or the first message has gone out by then: one of them is wanted.
const WANTED: [&str; 2] = ["says-it-again", "card-"];

#[test]
fn an_answer_can_take_back_what_waits_behind_the_question() {
    let orders: Vec<Order> = read("orders/read_2.jsonl", include_str!("../orders/read_2.jsonl")).unwrap();
    let these = orders.clone();
    let plays = thread::spawn(move || Play::all_of(&these, true, None)).join().unwrap();
    let (mut names, mut told) = (vec![], String::new());
    for (order, play) in orders.iter().zip(plays) {
        let (is_right, story) = match play {
            Ok(play) => {
                let expected = usize::from(WANTED.iter().any(|wanted| order.id.starts_with(wanted)));
                (play.heavy().len() == expected, play.happened.to_string())
            }
            // Nobody says anything to the card, so it does not end in time.
            Err(why) => (why.contains("they are asked"), why),
        };
        if !is_right {
            names.push(&*order.id);
            told += &format!("\n#### {}\n{story}", order.id);
        }
    }
    let all = orders.len();
    assert!(names.is_empty(), "{} of {all}: {names:?}\n{told}", names.len());
}

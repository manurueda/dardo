//! Orders from any file, as many as somebody has, and of each only its numbers: how soon something was done, how often
//! who was asked, what came too early. So two brains, or one with a switch off and on, can be compared on orders that
//! are nobody else's business.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use dardo_score::{Count, Player, read};
use serde_json::json;

/// The conversation of a brain gets longer with each order, as it does with a user. After so many comes another one.
const OF_ONE_BRAIN: usize = 50;

/// Plays all `orders` and writes a line for each to the file for the `numbers`, which may be there already. The answer:
/// how many of them were played, and how many failed.
async fn plays(orders: &Path, numbers: &Path, works_while_talking: bool) -> (usize, usize) {
    let text = fs::read_to_string(orders).unwrap_or_else(|why| panic!("{}: {why}", orders.display()));
    let orders = read(&orders.display().to_string(), &text).unwrap_or_else(|why| panic!("{why}"));
    let mut numbers = File::create(numbers).unwrap_or_else(|why| panic!("{}: {why}", numbers.display()));
    let (mut played, mut failed) = (0, 0);
    let (mut player, mut left) = (Player::new(works_while_talking).await, OF_ONE_BRAIN);
    for order in &orders {
        if left == 0 {
            (player, left) = (Player::new(works_while_talking).await, OF_ONE_BRAIN);
        }
        let line = match player.tries(order).await {
            Ok(happened) => {
                (played, left) = (played + 1, left - 1);
                Count::of(&happened).numbers(&order.id)
            }
            Err(why) => {
                // Nobody knows what that brain still does.
                (failed, left) = (failed + 1, 0);
                json!({"id": order.id, "failed": why.lines().next()}).to_string()
            }
        };
        // At once: whoever stops it in the middle has all until then.
        writeln!(numbers, "{line}").expect("there is room for a line");
    }
    (played, failed)
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn each_order_of_a_file_has_its_numbers_and_one_that_fails_says_why() {
    const ORDERS: &str = r#"
{"id": "a-1", "front": "Calendar", "say": ["Show me Thursday."], "does": [["click @\"Thursday\"", "DONE"]]}
{"id": "a-2", "say": ["Move it there."], "does": [["drag 9 9 60 60", "DONE"]]}
{"id": "a-3", "say": ["Is it late?"], "does": [["DONE Not yet."]]}
"#;
    // Whoever makes orders out of a record knows no words for the steps, only which one it is, and writes more than
    // anybody here reads.
    let of_a_record = json!({
        "id": "a-4", "front": "Safari", "sentences": 2, "counted": {"words": 9},
        "say": ["Go to the cooking page.", "And post my comment."], "ms": [1700, 1400], "pauses": [900],
        "does": [["tab \"Cooking at home\""], ["click @\"Comment\"", "DONE"]],
        "directs": [["NOW 1 part 1"], ["READY 2 part 2"]],
        "steps": {"part 1": ["tab \"Cooking at home\""], "part 2": ["click @\"Comment\""]},
        "yes": 400
    });
    let folder = tempfile::tempdir().unwrap();
    let [orders, numbers] = ["orders.jsonl", "numbers.jsonl"].map(|name| folder.path().join(name));
    fs::write(&orders, format!("{ORDERS}{of_a_record}\n")).unwrap();
    fs::write(&numbers, "from the last time").unwrap();
    let mut first_steps = vec![];
    for works_while_talking in [false, true] {
        assert_eq!(plays(&orders, &numbers, works_while_talking).await, (3, 1));
        let written = fs::read_to_string(&numbers).unwrap();
        let lines: Vec<serde_json::Value> = written
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let ids: Vec<&str> = lines.iter().map(|line| line["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["a-1", "a-2", "a-3", "a-4"]);
        assert!(lines[0]["first_step"].is_u64() && lines[0]["asked"] == 1, "{written}");
        let failed = json!({"id": "a-2", "failed": "nobody has drawn what comes of this line: drag 9 9 60 60"});
        assert_eq!(lines[1], failed);
        assert!(
            lines[2]["first_step"].is_null() && lines[2]["over"].is_i64(),
            "{written}"
        );
        let is_asked = lines[3]["by"]["Director"].is_u64();
        assert_eq!(is_asked, works_while_talking, "{written}");
        assert_eq!(lines[3]["too_early"], 0, "{written}");
        first_steps.push(lines[3]["first_step"].as_u64().unwrap());
    }
    assert!(first_steps[1] < first_steps[0], "{first_steps:?}");
}

#[tokio::test(flavor = "local", start_paused = true)]
#[ignore = "it plays a file of your own: DARDO_SCORE_ORDERS=orders.jsonl DARDO_SCORE_NUMBERS=numbers.jsonl \
            DARDO_SCORE_SWITCH=1 cargo test -p dardo-score --test file -- --ignored --nocapture"]
async fn the_orders_of_somebody() {
    let given = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} says nothing"));
    let [orders, numbers] = ["DARDO_SCORE_ORDERS", "DARDO_SCORE_NUMBERS"].map(given);
    let works_while_talking = given("DARDO_SCORE_SWITCH") == "1";
    let start = Instant::now();
    let (played, failed) = plays(orders.as_ref(), numbers.as_ref(), works_while_talking).await;
    let took = start.elapsed().as_secs();
    let switch = if works_while_talking { "on" } else { "off" };
    println!("played {played}, failed {failed}, with works_while_talking {switch}, in {took} s");
}

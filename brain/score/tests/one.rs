//! Most orders are one sentence, and whoever says one must not notice `works_while_talking`: with it on, all of it is
//! as with it off, word for word and at the same moments. These tests play the orders of `orders/one.jsonl` one after
//! another through one brain, and then through another one.

use std::sync::LazyLock;
use std::thread;

use dardo_score::{Happened, Order, Player, difference, read};

/// The orders as they are played, and what each of these groups is for.
const ORDERS: [&[&str]; 8] = [
    // Their words say it all: no model is asked.
    &["scrolls", "opens-an-app", "louder", "goes-to-a-tab"],
    // Claude does one thing, or three. A question that nobody hears as one, very many words, and a single one.
    &[
        "one-line",
        "three-lines",
        "a-question-without-its-mark",
        "thirty-words",
        "a-single-word",
    ],
    // They breathe within it, and never so long where it could be over.
    &["a-short-breath", "two-breaths", "half-a-sentence"],
    // How it ends: with a number, a name, nothing, an exclamation mark, or as if more came. Nothing was done before it,
    // so nobody is asked about it for that.
    &[
        "ends-with-a-number",
        "ends-with-a-name",
        "ends-with-nothing",
        "ends-with-an-exclamation-mark",
        "ends-with-three-dots",
        "ends-with-and",
        "half-a-text",
    ],
    // A text goes out, into a terminal, a chat or a mail, and a page is paid for. They are asked before, and say yes,
    // or nobody answers.
    &[
        "tells-the-terminal",
        "writes-in-a-chat",
        "a-mail-and-they-say-yes",
        "a-mail-and-nobody-answers",
        "pays",
    ],
    // A line does not work, Claude looks twice, or there is nothing to do.
    &[
        "a-line-that-fails",
        "two-looks",
        "nothing-to-do",
        "thanks",
        "stop",
        "hm",
    ],
    // Typed: that is no voice, and nothing waits for its end.
    &[
        "typed-and-it-opens-something",
        "typed-and-it-sends",
        "typed-two-sentences",
    ],
    // Other languages, with their own full stops.
    &["german", "french", "portuguese", "japanese", "arabic", "chinese"],
];

const NOTICED: &str = "Who says one sentence must not notice the switch. With works_while_talking on, this came \
                       otherwise:";

static ALL: LazyLock<Vec<Order>> = LazyLock::new(|| {
    let orders = read("orders/one.jsonl", include_str!("../orders/one.jsonl"));
    orders.unwrap_or_else(|why| panic!("{why}"))
});

#[tokio::main(flavor = "local", start_paused = true)]
async fn all_played(works_while_talking: bool) -> Vec<Happened> {
    let player = Player::new(works_while_talking).await;
    let mut all = vec![];
    for order in &*ALL {
        all.push(player.play(order).await);
    }
    all
}

#[test]
fn each_order_is_explained_here() {
    let ids: Vec<&str> = ALL.iter().map(|order| &*order.id).collect();
    assert_eq!(ids, ORDERS.concat());
}

#[test]
fn one_sentence_is_the_same_with_the_switch_on() {
    let plays = [false, true].map(|on| thread::spawn(move || all_played(on)));
    let [off, on] = plays.map(|plays| plays.join().expect("they can be played"));
    let all = off.iter().zip(&on);
    let all: Vec<String> = all
        .filter_map(|(off, on)| difference(&off.to_string(), &on.to_string()))
        .collect();
    assert!(all.is_empty(), "{NOTICED}\n\n{}", all.join("\n\n"));
}

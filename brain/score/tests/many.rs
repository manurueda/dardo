//! The invented orders of `brain/director`: 2,550 in sixteen languages, each with what a right Director writes after
//! each sentence, and with the pauses of people who think while they talk. Nobody has written what Claude does for
//! them, so it comes from one rule. The drawn Mac has an app for this: each step clicks its next row, each step that
//! nobody takes back presses its next button, which sends, and each text goes onto a paper of its own. A few of them
//! are played each time, with the switch off and on, and all of them when somebody asks for that.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use Promise::*;
use dardo_director::testing::{self, orders};
use dardo_score::{Found, NotYet, Order, Play, Promise, news, without};
use tokio::time::Instant;

/// One of so many is played each time. Each file has 150, and always the same kinds at the same places, so with 50
/// there would never be more than three of the kinds.
const ONE_OF: usize = 49;
/// Plays that one alone and shows both plays of it, whatever comes of them: for whoever wants to know why.
const ONLY: Option<&str> = None;
/// What is not so yet, in which of those that are played each time, and what happens instead.
const NOT_YET: &[NotYet] = &[];
/// Of all of them so many are not as promised yet. Whoever mends something puts the lower number here.
const NOT_YET_OF_ALL: [(Promise, usize); 4] = [(NothingTooEarly, 0), (EachThingOnce, 0), (ToldWhole, 0), (ItEnds, 0)];
/// Of each promise the plays of so many are shown.
const SHOWN: usize = 12;

/// The rows, the buttons and the papers have these names. No order needs more of them.
const LETTERS: &str = "ABCDEFGHIJKL";
/// In milliseconds, when an order says nothing of it. It is what `brain/director` takes, too.
const PAUSE: u64 = 700;
/// Any shorter sound can be a click of the tongue.
const SHORTEST: u64 = 300;

/// What an entry of the list comes to on the drawn Mac.
#[derive(Debug, Clone, Default)]
struct Entry {
    /// None: an answer, which is only told.
    lines: Vec<String>,
    /// Nobody takes that back.
    is_heavy: bool,
    /// The number of the text that it sends.
    sends: Option<u32>,
    is_wanted: bool,
}

/// One of those orders, while the rule goes through it.
#[derive(Debug, Default)]
struct Draft {
    entries: BTreeMap<u32, Entry>,
    /// For each step, by its words, what Claude writes for it.
    steps: BTreeMap<String, Vec<String>>,
    rows: usize,
    buttons: usize,
    papers: usize,
}

struct Made {
    order: Order,
    /// Each line that is to be done when all is over.
    wanted: Vec<String>,
}

impl Draft {
    /// What Claude writes after a sentence, when these are the right lines of the Director for it.
    fn does(&mut self, directs: &[String]) -> Vec<String> {
        let (mut new, mut takes_back, mut end) = (vec![], false, "DONE");
        for line in directs {
            let mut words = line.splitn(3, ' ');
            let (verb, id, words) = (words.next(), words.next(), words.next().unwrap_or_default());
            if id == Some("ALL") {
                self.entries.values_mut().for_each(|entry| entry.is_wanted = false);
                takes_back = true;
            }
            // WAIT and DONE have none.
            let Some(id) = id.and_then(|id| id.parse::<u32>().ok()) else {
                continue;
            };
            let known = self.entries.get(&id).cloned().unwrap_or_default();
            let question = question(words);
            // `send 1`, and not `send the answer to the museum`.
            let sent = words.strip_prefix("send ").and_then(|text| text.parse::<u32>().ok());
            if let (Some("READY"), Some(text)) = (verb, sent) {
                let sends = Entry {
                    lines: vec![self.entries[&text].lines[0].clone(), "press return".into()],
                    is_heavy: true,
                    sends: Some(text),
                    is_wanted: true,
                };
                self.entries.insert(id, sends);
                new.push(id);
                continue;
            }
            match verb {
                Some("NOW" | "FIND" | "READY" | "CHANGE") if words.starts_with("answer: ") => {
                    self.steps.insert(question.into(), vec!["DONE It is so.".into()]);
                    end = "DONE It is so.";
                }
                Some("TEXT") => {
                    let letter = letter(&mut self.papers);
                    let lines = vec![format!("click @\"Paper {letter}\""), format!("type \"Text {letter}.\"")];
                    let entry = Entry {
                        lines,
                        is_wanted: true,
                        ..Entry::default()
                    };
                    self.entries.insert(id, entry);
                    new.push(id);
                }
                // What is in a text does not matter here.
                Some("CHANGE") if known.lines.len() > 1 => {}
                Some(verb @ ("NOW" | "FIND" | "READY" | "CHANGE")) => {
                    let is_heavy = known.is_heavy || verb == "READY";
                    let line = match is_heavy {
                        true => format!("click @\"Send {}\"", letter(&mut self.buttons)),
                        false => format!("click @\"Row {}\"", letter(&mut self.rows)),
                    };
                    // They can want the same twice, and nobody can tell the two apart by their words.
                    let lines = self.steps.entry(question.into()).or_insert_with(|| vec![line]);
                    let entry = Entry {
                        lines: lines.clone(),
                        is_heavy,
                        is_wanted: true,
                        ..Entry::default()
                    };
                    self.entries.insert(id, entry);
                    match verb == "CHANGE" {
                        true => takes_back = true,
                        false => new.push(id),
                    }
                }
                Some("UNDO") => {
                    let goes = |(entry, it): &(&u32, &mut Entry)| **entry == id || it.sends == Some(id);
                    self.entries
                        .iter_mut()
                        .filter(goes)
                        .for_each(|(_, entry)| entry.is_wanted = false);
                    takes_back = true;
                }
                _ => {}
            }
        }
        let mut lines = match takes_back {
            true => [vec!["(instead)".into()], self.wanted()].concat(),
            false => new.iter().flat_map(|id| self.entries[id].lines.clone()).collect(),
        };
        lines.push(end.into());
        lines
    }

    fn wanted(&self) -> Vec<String> {
        let entries = self.entries.values().filter(|entry| entry.is_wanted);
        entries.flat_map(|entry| entry.lines.clone()).collect()
    }
}

/// The next one.
fn letter(used: &mut usize) -> char {
    *used += 1;
    LETTERS.chars().nth(*used - 1).expect("the app has one more")
}

/// What is asked or looked up, without what stands around it. All other words are as they were.
fn question(words: &str) -> &str {
    let looks_up = ["web ", "open ", "files "]
        .iter()
        .find_map(|place| words.strip_prefix(place));
    let looks_up = looks_up.and_then(|words| words.strip_prefix('"')?.strip_suffix('"'));
    words.strip_prefix("answer: ").or(looks_up).unwrap_or(words)
}

/// `None`: some words were heard wrong and another sentence stands for them, which the ear of the player cannot do yet.
fn made(order: &testing::Order) -> Option<Made> {
    if !order.instead.is_empty() {
        return None;
    }
    let mut draft = Draft::default();
    let mut made = Order {
        id: order.id.clone(),
        front: "Board".into(),
        yes: Some(400),
        finished: order.finished.clone(),
        ..Order::default()
    };
    let (mut directs, mut lasts, mut pieces) = (vec![], vec![], vec![]);
    for (n, sentence) in order.sentences(1, Instant::now()).iter().enumerate() {
        let breaks = order.breaks.iter().filter(|it| it.sentence == n + 1);
        let breaks: Vec<_> = breaks.collect();
        let quiet: u64 = breaks.iter().map(|it| it.lasts.as_millis() as u64).sum();
        let speaks = (sentence.ended - sentence.began).as_millis() as u64 - quiet;
        let letters: Vec<char> = sentence.words.chars().collect();
        // The first piece is 1.
        let (first, mut from) = (made.say.len() + 1, 0);
        let parts = breaks.iter().map(|it| (it.after, Some(it.lasts.as_millis() as u64)));
        for (until, pause) in parts.chain([(letters.len(), None)]) {
            let part: String = letters[from..until].iter().collect();
            made.say.push(part.trim().into());
            lasts.push((speaks * (until - from) as u64 / letters.len() as u64).max(SHORTEST));
            let after = order.pauses.get(n).map_or(PAUSE, |pause| pause.as_millis() as u64);
            made.pauses.push(pause.unwrap_or(after));
            made.does.push(vec![]);
            // Half a sentence is not clear yet.
            directs.push(vec!["WAIT".to_owned()]);
            from = until;
        }
        pieces.push(first..=made.say.len());
        *made.does.last_mut().expect("it has a part") = draft.does(&order.lines[n]);
        *directs.last_mut().expect("it has a part") = by_piece(&order.lines[n], &pieces);
    }
    // There is no pause behind the last one.
    made.pauses.pop();
    made.directs = Some(directs);
    made.finished = by_piece(&made.finished, &pieces);
    made.ms = Some(lasts);
    made.steps = draft.steps.clone();
    Some(Made {
        order: made,
        wanted: draft.wanted(),
    })
}

/// `ADD 3 s4` speaks of a sentence there and of a piece here, so it is a line for each piece of that sentence. What
/// says it in other words stays one line, with the last piece. `pieces`: those of each sentence.
fn by_piece(lines: &[String], pieces: &[RangeInclusive<usize>]) -> Vec<String> {
    let mut all = vec![];
    for line in lines {
        let words: Vec<&str> = line.splitn(4, ' ').collect();
        let sentence = words
            .get(2)
            .and_then(|word| word.strip_prefix('s')?.parse::<usize>().ok());
        match (sentence, &words[..]) {
            (Some(n), [verb @ ("ADD" | "CHANGE"), id, _, rest]) => {
                all.push(format!("{verb} {id} s{} {rest}", pieces[n - 1].end()));
            }
            (Some(n), ["ADD", id, _]) => all.extend(pieces[n - 1].clone().map(|piece| format!("ADD {id} s{piece}"))),
            _ => all.push(line.clone()),
        }
    }
    all
}

/// What is not as promised with the switch on, and how that was seen. When today forgets something itself, all that
/// they want is right, too.
fn broken(made: &Made, today: &Play, on: &Play) -> Vec<(Promise, String)> {
    let mut broken = vec![];
    let too_early = without(&on.count.beside_their_words, &today.count.beside_their_words);
    if !too_early.is_empty() {
        broken.push((NothingTooEarly, format!("{too_early:?}")));
    }
    let did = &on.count.stayed;
    let is_it = |lines: &[String]| without(lines, did).is_empty() && without(did, lines).is_empty();
    if !is_it(&today.count.stayed) && !is_it(&made.wanted) {
        let (missing, more) = (without(&made.wanted, did), without(did, &made.wanted));
        broken.push((EachThingOnce, format!("{missing:?} is missing, {more:?} is too much")));
    }
    if on.count.half_told > today.count.half_told {
        broken.push((ToldWhole, format!("{} without their beginning", on.count.half_told)));
    }
    broken
}

/// What came of each of these, but for those that nobody can play.
fn found(orders: &[testing::Order]) -> Vec<Found> {
    let is_one = |order: &&testing::Order| ONLY.is_none_or(|only| only == order.id);
    let all: Vec<Made> = orders.iter().filter(is_one).filter_map(made).collect();
    let orders: Vec<Order> = all.iter().map(|made| made.order.clone()).collect();
    let plays = all.iter().zip(Play::both(&orders));
    let found =
        plays.map(|(made, (today, on))| Found::of(&made.order.id, &today.happened, on, |on| broken(made, &today, on)));
    found.collect()
}

#[test]
fn a_few_of_the_many_orders_end_as_promised() {
    let some: Vec<testing::Order> = orders().into_iter().step_by(ONE_OF).collect();
    if let Some(news) = news(&found(&some), NOT_YET) {
        panic!("{news}");
    }
}

#[test]
#[ignore = "it takes some ten minutes: cargo test -p dardo-score --test many -- --ignored --nocapture"]
fn all_of_the_many_orders_end_as_promised() {
    let orders = orders();
    let all = found(&orders);
    if ONLY.is_some() {
        return println!("{}", all[0].plays);
    }
    println!(
        "{} orders. In {} words were heard wrong, so they are left out.",
        all.len(),
        orders.len() - all.len()
    );
    let mut are_not = vec![];
    for (promise, _) in NOT_YET_OF_ALL {
        let breaks: Vec<&Found> = all.iter().filter(|found| found.breaks(promise)).collect();
        let ids: Vec<&str> = breaks.iter().map(|found| &*found.order).collect();
        println!("{promise:?} is not so in {}: {}", ids.len(), ids.join(" "));
        for Found { order, broken, plays } in breaks.iter().take(SHOWN) {
            println!("######## {promise:?}, {order}\n{broken:?}\n{plays}");
        }
        are_not.push((promise, ids.len()));
    }
    assert_eq!(are_not, NOT_YET_OF_ALL);
}

#[test]
fn an_order_is_made_by_the_rule() {
    let line = r#"{"id": "a", "lang": "en", "kind": "steps", "front": "Mail",
                   "say": ["Open the bill and pay it.", "Tell Ana that it is paid.", "By me.", "No, only open it."],
                   "lines": [["NOW 1 open the bill", "READY 2 pay the bill"],
                             ["TEXT 3 to Ana", "ADD 3 s2 \"It is paid.\"", "READY 4 send 3"], ["ADD 3 s3"],
                             ["UNDO 2", "UNDO 3"]],
                   "breaks": {"1": [[13, 900]], "3": [[2, 400]]}, "pauses": [800]}"#;
    let made = made(&testing::parse(&line.replace('\n', ""))[0]).expect("nothing was heard wrong");
    let order = made.order;
    let say = [
        "Open the bill",
        "and pay it.",
        "Tell Ana that it is paid.",
        "By",
        "me.",
        "No, only open it.",
    ];
    assert_eq!(order.say, say);
    assert_eq!(order.pauses, [900, 800, PAUSE, 400, PAUSE]);
    let text = [
        "click @\"Paper A\"",
        "type \"Text A.\"",
        "click @\"Paper A\"",
        "press return",
        "DONE",
    ];
    let does: [&[&str]; 6] = [
        &[],
        &["click @\"Row A\"", "click @\"Send A\"", "DONE"],
        &text,
        &[],
        &["DONE"],
        &["(instead)", "click @\"Row A\"", "DONE"],
    ];
    assert_eq!(order.does, does);
    assert_eq!(order.steps["pay the bill"], ["click @\"Send A\""]);
    let directs = order.directs.expect("it has a Director");
    assert_eq!([&directs[0], &directs[3]], [&["WAIT"], &["WAIT"]]);
    assert_eq!(directs[2][1], "ADD 3 s3 \"It is paid.\"");
    assert_eq!(directs[4], ["ADD 3 s4", "ADD 3 s5"]);
    assert_eq!(made.wanted, ["click @\"Row A\""]);
}

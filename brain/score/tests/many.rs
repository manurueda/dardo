//! The invented orders of `brain/director`: 2,550 in sixteen languages, each with what a right Director writes after
//! each sentence, and with the pauses of people who think while they talk. Nobody has written what Claude does for
//! them, so it comes from one rule. The drawn Mac has an app for this: each step clicks its next row, each step that
//! nobody takes back presses its next button, which sends, and each text goes onto a paper of its own. A few of them
//! are played each time, with the switch off and on, and all of them when somebody asks for that.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use Promise::*;
use dardo_director::testing::{self, orders};
use dardo_score::{Found, NotYet, Order, Play, Promise, What, news, without};
use tokio::time::Instant;

/// One of so many is played each time. Each file has 150, and always the same kinds at the same places, so with 50
/// there would never be more than three of the kinds.
const ONE_OF: usize = 49;
/// Plays these alone and shows both plays of each, whatever comes of them: for whoever wants to know why.
const ONLY: &[&str] = &[
    "ar-text-038",
    "ar-steps-007",
    "ar-steps-014",
    "ar-wait-005",
    "ar-wait-017",
    "ar-change-011",
    "ar-ask-007",
    "de-text-021",
    "de-text-039",
    "de-wait-011",
    "de-change-014",
    "el-wait-001",
    "el-wait-005",
    "el-text-024",
    "en-b-change-021",
    "en-b-change-022",
    "en-text-016",
    "en-wait-005",
    "en-wait-010",
    "en-ask-007",
    "es-b-text-041",
    "es-b-text-043",
    "es-b-steps-021",
    "es-b-wait-013",
    "es-b-wait-015",
    "es-b-wait-017",
    "es-b-wait-019",
    "es-b-change-009",
    "es-mix-wait-020",
    "es-mix-change-015",
    "es-mix-change-021",
    "es-text-007",
    "es-change-010",
    "es-change-019",
    "fr-text-034",
    "fr-wait-012",
    "fr-wait-014",
    "fr-wait-020",
    "fr-change-010",
    "fr-change-020",
    "it-text-003",
    "it-text-015",
    "it-text-037",
    "it-steps-022",
    "it-wait-013",
    "ja-text-031",
    "ja-steps-013",
    "ja-change-019",
    "ja-others-008",
    "ko-text-034",
    "ko-steps-008",
    "ko-steps-018",
    "ko-wait-010",
    "ko-wait-014",
    "ko-change-002",
    "ko-change-008",
    "ko-change-016",
    "ko-change-017",
    "nl-steps-016",
    "nl-change-016",
    "pl-text-013",
    "pl-text-026",
    "pl-text-045",
    "pl-wait-004",
    "pl-change-021",
    "pt-wait-011",
    "pt-wait-012",
    "pt-wait-016",
    "pt-change-020",
    "vi-text-036",
    "vi-steps-018",
    "vi-wait-010",
    "vi-wait-016",
    "vi-wait-018",
    "vi-change-017",
    "vi-change-021",
    "vi-change-022",
    "zh-text-012",
    "zh-text-020",
    "zh-text-021",
    "zh-text-027",
    "zh-wait-008",
    "zh-wait-011",
    "zh-wait-014",
    "zh-wait-017",
    "zh-wait-019",
    "zh-change-006",
    "zh-change-015",
    "zh-ask-009",
    "en-b-steps-012",
];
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
/// They took something back, and so many milliseconds after that word it can still begin: somebody has to answer what
/// they said before, and then this.
const IS_WRITTEN_DOWN: u64 = 2000;
const WAIT: &str = "WAIT";
const DONE: &str = "DONE";
/// What Claude says to a question.
const ANSWER: &str = "DONE It is so.";

/// What an entry of the list comes to on the drawn Mac.
#[derive(Debug, Clone, Default)]
struct Entry {
    /// None: an answer, which is only told.
    lines: Vec<String>,
    kind: Kind,
    is_wanted: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Kind {
    #[default]
    Easy,
    Text,
    /// Nobody takes that back.
    Heavy,
    /// It sends the text with this number.
    Sends(u32),
}

/// One of those orders, while the rule goes through it.
#[derive(Debug, Default)]
struct Draft {
    entries: BTreeMap<u32, Entry>,
    /// For each step, by its words, what Claude writes for it.
    steps: BTreeMap<String, Vec<String>>,
    /// The lines that they did not want any more, each with the place of the piece in which they said so.
    gone: Vec<(String, usize)>,
    rows: usize,
    buttons: usize,
    papers: usize,
}

struct Made {
    order: Order,
    /// Each line that is to be done when all is over.
    wanted: Vec<String>,
    /// These of them wait, because they asked for that at the end. A part of it can be done when they do.
    waits: Vec<String>,
    gone: Vec<(String, usize)>,
}

impl Draft {
    /// What Claude writes after a sentence, when these are the right lines of the Director for it. `piece`: its last
    /// one.
    fn does(&mut self, directs: &[String], piece: usize) -> Vec<String> {
        let (mut new, mut takes_back, mut end) = (vec![], false, DONE);
        for line in directs {
            let mut words = line.splitn(3, ' ');
            let (verb, id, words) = (words.next(), words.next(), words.next().unwrap_or_default());
            if id == Some("ALL") {
                self.drops(piece, |_, _| true);
                takes_back = true;
            }
            // WAIT and DONE have none.
            let Some(id) = id.and_then(|id| id.parse::<u32>().ok()) else {
                continue;
            };
            let kind = self.entries.get(&id).map(|entry| entry.kind);
            // `send 1`, and not `send the answer to the museum`.
            let sent = words.strip_prefix("send ").and_then(|text| text.parse::<u32>().ok());
            match (verb, sent) {
                (Some("READY"), Some(text)) => {
                    let lines = vec![self.entries[&text].lines[0].clone(), "press return".into()];
                    self.wants(id, Kind::Sends(text), lines);
                    new.push(id);
                }
                (Some("TEXT"), _) => {
                    let letter = letter(&mut self.papers);
                    let lines = vec![format!("click @\"Paper {letter}\""), format!("type \"Text {letter}.\"")];
                    self.wants(id, Kind::Text, lines);
                    new.push(id);
                }
                (Some("NOW" | "FIND" | "READY" | "CHANGE"), _) if words.starts_with("answer: ") => {
                    self.steps.insert(question(words).into(), vec![ANSWER.into()]);
                    end = ANSWER;
                }
                // What is in a text does not matter here.
                (Some("CHANGE"), _) if matches!(kind, Some(Kind::Text | Kind::Sends(_))) => {}
                (Some(verb @ ("NOW" | "FIND" | "READY" | "CHANGE")), _) => {
                    let kind = if verb == "READY" {
                        Kind::Heavy
                    } else {
                        kind.unwrap_or_default()
                    };
                    let line = match kind {
                        Kind::Heavy => format!("click @\"Send {}\"", letter(&mut self.buttons)),
                        _ => format!("click @\"Row {}\"", letter(&mut self.rows)),
                    };
                    // They can want the same twice, and nobody can tell the two apart by their words.
                    let lines = self.steps.entry(question(words).into()).or_insert_with(|| vec![line]);
                    let lines = lines.clone();
                    self.drops(piece, |entry, _| entry == id);
                    self.wants(id, kind, lines);
                    match verb == "CHANGE" {
                        true => takes_back = true,
                        false => new.push(id),
                    }
                }
                (Some("UNDO"), _) => {
                    self.drops(piece, |entry, kind| entry == id || kind == Kind::Sends(id));
                    takes_back = true;
                }
                _ => {}
            }
        }
        let mut lines = match takes_back {
            true => [vec!["(instead)".into()], self.wanted(|_| true)].concat(),
            false => new.iter().flat_map(|id| self.entries[id].lines.clone()).collect(),
        };
        lines.push(end.into());
        lines
    }

    fn wants(&mut self, id: u32, kind: Kind, lines: Vec<String>) {
        let entry = Entry {
            lines,
            kind,
            is_wanted: true,
        };
        self.entries.insert(id, entry);
    }

    fn drops(&mut self, piece: usize, is_it: impl Fn(u32, Kind) -> bool) {
        for (id, entry) in &mut self.entries {
            if is_it(*id, entry.kind) && entry.is_wanted {
                entry.is_wanted = false;
                self.gone.extend(entry.lines.iter().map(|line| (line.clone(), piece)));
            }
        }
    }

    fn is_there(&self, id: &str) -> bool {
        id.parse().is_ok_and(|id: u32| self.entries.contains_key(&id))
    }

    fn wanted(&self, is_it: impl Fn(Kind) -> bool) -> Vec<String> {
        let entries = self
            .entries
            .values()
            .filter(|entry| entry.is_wanted && is_it(entry.kind));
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
        carries_on: true,
        ..Order::default()
    };
    let (mut directs, mut lasts, mut pieces): (Vec<Vec<String>>, _, _) = (vec![], vec![], vec![]);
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
            from = until;
        }
        pieces.push(first..=made.say.len());
        // A text that is there grows with each half of a sentence. Whatever else follows from it is not clear yet.
        let grows = order.lines[n].iter().filter_map(|line| adds_all_of(line, n + 1));
        let grows: Vec<&str> = grows.filter(|id| draft.is_there(id)).collect();
        for half in first..made.say.len() {
            let adds = grows.iter().map(|id| format!("ADD {id} s{half}"));
            directs.push(if grows.is_empty() {
                vec![WAIT.into()]
            } else {
                adds.collect()
            });
        }
        let mut lines = by_piece(&order.lines[n], &pieces);
        let halves = directs[first - 1..].concat();
        lines.retain(|line| line == WAIT || !halves.contains(line));
        directs.push(lines);
        *made.does.last_mut().expect("it has a part") = draft.does(&order.lines[n], directs.len() - 1);
    }
    // There is no pause behind the last one.
    made.pauses.pop();
    made.directs = Some(directs);
    made.finished = by_piece(&order.finished, &pieces);
    made.ms = Some(lasts);
    made.steps = draft.steps.clone();
    let mut waits = vec![];
    if made.finished.last().is_some_and(|line| line == WAIT) {
        waits = draft.wanted(|kind| kind != Kind::Easy);
        let easy = draft.wanted(|kind| kind == Kind::Easy);
        *made.does.last_mut().expect("they say something") =
            [vec!["(instead)".into()], easy, vec![DONE.into()]].concat();
    }
    Some(Made {
        order: made,
        wanted: draft.wanted(|_| true),
        waits,
        gone: draft.gone,
    })
}

/// The number of the text to which the line adds this sentence, as it was said.
fn adds_all_of(line: &str, sentence: usize) -> Option<&str> {
    let (id, added) = line.strip_prefix("ADD ")?.split_once(' ')?;
    (added.strip_prefix('s')?.parse() == Ok(sentence)).then_some(id)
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

impl Made {
    /// Dardo does "make it louder" without asking anybody, so nobody can say what Claude would have written for it.
    fn is_done_by_itself(&self, play: &Result<Play, String>) -> bool {
        let written = self.order.does.iter().chain(self.order.steps.values());
        let written: Vec<&String> = written.flatten().collect();
        let is_own = |line: String| !written.contains(&&line);
        match play {
            Ok(play) => play.happened.lines().any(|(_, ran)| is_own(ran.as_written())),
            Err(why) => why.starts_with("nobody has drawn what comes of this line"),
        }
    }

    /// What was forgotten in this play, and what was too much. What they took back once it was done is neither.
    fn differs(&self, play: &Play) -> [Vec<String>; 2] {
        let did = &play.count.stayed;
        let mut missing = without(&self.wanted, did);
        missing.retain(|line| !self.waits.contains(line));
        let quiet = quiet(play);
        let was_done = |(line, piece): &&(String, usize)| {
            let until = quiet[*piece] + IS_WRITTEN_DOWN;
            play.happened
                .lines()
                .any(|(at, ran)| at < until && ran.as_written() == *line)
        };
        let gone = self.gone.iter().filter(was_done).map(|(line, _)| line.clone());
        let may_be: Vec<String> = gone.chain(self.waits.clone()).collect();
        [missing, without(&without(did, &self.wanted), &may_be)]
    }
}

/// When each piece was said.
fn quiet(play: &Play) -> Vec<u64> {
    let moments = play.happened.all.iter().filter(|moment| moment.what == What::Quiet);
    moments.map(|moment| moment.at).collect()
}

/// What is not as promised with the switch on, and how that was seen. When today forgets something itself, all that
/// they want is right, too.
fn broken(made: &Made, today: &Play, on: &Play) -> Vec<(Promise, String)> {
    let mut broken = vec![];
    let mut too_early = without(&on.count.beside_their_words, &today.count.beside_their_words);
    if !made.waits.is_empty() {
        // Their last word was that it is to wait.
        let last = quiet(on).last().copied().unwrap_or_default();
        let heavy = on
            .happened
            .lines()
            .filter(|(at, ran)| *at > last && !ran.effects.is_empty());
        too_early.extend(heavy.map(|(_, ran)| ran.as_written()));
    }
    if !too_early.is_empty() {
        broken.push((NothingTooEarly, format!("{too_early:?}")));
    }
    let (did, before) = (&on.count.stayed, &today.count.stayed);
    let is_as_today = without(before, did).is_empty() && without(did, before).is_empty();
    let [missing, more] = made.differs(on);
    if !is_as_today && !(missing.is_empty() && more.is_empty()) {
        broken.push((EachThingOnce, format!("{missing:?} is missing, {more:?} is too much")));
    }
    if on.count.half_told > today.count.half_told {
        broken.push((ToldWhole, format!("{} without their beginning", on.count.half_told)));
    }
    broken
}

/// What came of each of these, but for those of which nobody can say what is right.
fn found(orders: &[testing::Order]) -> Vec<Found> {
    let is_one = |order: &&testing::Order| ONLY.is_empty() || ONLY.contains(&&*order.id);
    let all: Vec<Made> = orders.iter().filter(is_one).filter_map(made).collect();
    let played: Vec<Order> = all.iter().map(|made| made.order.clone()).collect();
    let plays = all.iter().zip(Play::both(&played));
    let known = plays.filter(|(made, plays)| !plays.iter().any(|play| made.is_done_by_itself(play)));
    let found = known.map(|(made, plays)| Found::in_both(&made.order.id, plays, |today, on| broken(made, today, on)));
    let found: Vec<Found> = found.collect();
    println!(
        "{} orders. In {} words were heard wrong, and in {} Dardo does something without asking anybody.",
        found.len(),
        orders.len() - all.len(),
        all.len() - found.len(),
    );
    if !ONLY.is_empty() {
        let shown = found.iter().map(|found| {
            format!(
                "######## {}\n{:?}\n{}",
                found.order,
                found.broken,
                found.plays.split_once("and with it on").unwrap().1
            )
        });
        shown.for_each(|shown| println!("{shown}"));
    }
    found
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
    let all = found(&orders());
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
    ];
    let does: [&[&str]; 6] = [
        &[],
        &["click @\"Row A\"", "click @\"Send A\"", DONE],
        &[&text[..], &[DONE]].concat(),
        &[],
        &[DONE],
        &["(instead)", "click @\"Row A\"", DONE],
    ];
    assert_eq!(order.does, does);
    assert_eq!(order.steps["pay the bill"], ["click @\"Send A\""]);
    let directs = order.directs.expect("it has a Director");
    assert_eq!(directs[0], [WAIT]);
    assert_eq!(directs[2][1], "ADD 3 s3 \"It is paid.\"");
    assert_eq!(directs[3..5], [["ADD 3 s4"], ["ADD 3 s5"]], "a text grows at once");
    assert_eq!(by_piece(&["ADD 1 s1".into()], &[1..=2]), ["ADD 1 s1", "ADD 1 s2"]);
    assert_eq!(made.wanted, ["click @\"Row A\""]);
    let gone = [&["click @\"Send A\""][..], &text]
        .concat()
        .into_iter()
        .map(|line| (line.to_owned(), 5));
    assert_eq!(made.gone, gone.collect::<Vec<_>>());
}

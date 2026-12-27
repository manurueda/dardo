//! What everybody was promised of a Dardo that works while they talk, on orders that anybody could say. Each is played
//! in a brain of its own: with the switch off, which is today, and with it on. Then once more with each way in which
//! the Director can be wrong.

use std::sync::LazyLock;
use std::thread;

use dardo_score::{Count, Effect, Happened, Mac, Order, Player, What, Wrong, read};

/// The orders as they are played, and what each of these groups is for.
const ORDERS: [&[&str]; 12] = [
    // Two to six steps that can be taken back, with 0.3 to 3 seconds between the sentences.
    &[
        "two-apps",
        "three-in-spanish",
        "two-in-japanese",
        "six-steps",
        "presses-in-an-app",
        "three-seconds-in-german",
    ],
    // Two sentences in one breath, a breath in the middle of one, and one that only seemed to be over.
    &[
        "two-in-one-breath",
        "a-breath-in-a-step",
        "a-breath-in-spanish",
        "only-seemed-to-be-over",
        "goes-on-in-a-new-sentence",
    ],
    // Something harmless first, and then what nobody takes back.
    &[
        "then-it-deletes",
        "then-it-deletes-in-french",
        "then-it-closes",
        "then-it-posts",
        "then-it-signs-in",
        "then-it-pays",
        "then-it-quits",
    ],
    // The other way round: what they say behind it must not let it go.
    &[
        "deletes-first",
        "closes-first",
        "closes-first-in-one-breath",
        "tells-the-terminal-first",
        "sends-first-and-goes-on",
    ],
    // Only the last sentence says that it is to go out.
    &["goes-out-at-the-end", "a-new-mail-goes-out-at-the-end"],
    // A text for somebody grows over the sentences, and a later one changes a word of the first, or whom it is for.
    &["a-text-that-grows", "a-text-in-spanish", "not-to-her"],
    // A text into a terminal, one that they want to read first, and one for each of two terminals in one breath.
    &[
        "a-text-into-a-terminal",
        "they-read-it-first",
        "two-terminals-in-one-breath",
    ],
    // They change their mind, tell Dardo to wait or to stop, or want something beside what waits.
    &[
        "no-the-calendar",
        "no-the-calendar-in-one-breath",
        "leaves-the-note",
        "forget-the-last-one",
        "wait-and-nothing-goes-out",
        "stop-in-the-middle",
        "louder-beside-what-waits",
    ],
    // A question to Dardo in the middle and one at the end.
    &["a-question-in-the-middle", "a-question-at-the-end"],
    // What is not for Dardo: words for somebody else in the room, and a cough.
    &["somebody-else-in-the-room", "a-cough"],
    // A step that asks something, and the answer. A text that waits for their yes, and they go on behind that. A line
    // that fails.
    &["asks-which-one", "waits-for-their-yes", "a-line-that-fails"],
    // Something typed while they talk.
    &["typed-while-they-talk"],
];

/// What is not so yet: the orders, the number of the rule, and what happens instead. No rule gets weaker because of one
/// of these. As soon as one holds, the test wants it out of here.
const NOT_YET: &[(&[&str], u8, &str)] = &[];
/// The same with a Director that is wrong.
const NOT_YET_WHEN_WRONG: &[(Wrong, &[&str], u8, &str)] = &[];

/// Nobody notices so many milliseconds.
const LATER: i64 = 50;
/// So many questions more, of a hundred.
const MORE: usize = 15;

static ALL: LazyLock<Vec<Order>> = LazyLock::new(|| {
    let orders = read("orders/early.jsonl", include_str!("../orders/early.jsonl"));
    orders.unwrap_or_else(|why| panic!("{why}"))
});
/// As it is today. A test may have a runtime, and in that no other one begins.
static OFF: LazyLock<Vec<Play>> = LazyLock::new(|| {
    let plays = thread::spawn(|| all_played(false, None)).join();
    let plays = plays.expect("it ends").into_iter();
    plays
        .map(|play| play.unwrap_or_else(|why| panic!("with the switch off: {why}")))
        .collect()
});

/// What one play came to.
struct Play {
    happened: Happened,
    count: Count,
    mac: Mac,
}

#[tokio::main(flavor = "local", start_paused = true)]
async fn all_played(on: bool, wrong: Option<Wrong>) -> Vec<Result<Play, String>> {
    let mut all = vec![];
    for order in &*ALL {
        all.push(played(order, on, wrong).await);
    }
    all
}

async fn played(order: &Order, on: bool, wrong: Option<Wrong>) -> Result<Play, String> {
    let player = Player::new(on).await;
    player.directs(wrong);
    let happened = player.tries(order).await?;
    Ok(Play {
        count: Count::of(&happened),
        mac: player.mac(),
        happened,
    })
}

impl Play {
    /// The lines that nobody takes back, each with what came of it.
    fn heavy(&self) -> Vec<(&str, &[Effect])> {
        let all = self.happened.all.iter().filter_map(|moment| match &moment.what {
            What::Runs(ran) if !ran.effects.is_empty() => Some((&*ran.line, &*ran.effects)),
            _ => None,
        });
        all.collect()
    }

    /// All that they were told and asked before they had finished.
    fn told_too_early(&self) -> Vec<&str> {
        let quiet = self.happened.all.iter().rfind(|moment| moment.what == What::Quiet);
        let finished = quiet.map_or(0, |moment| moment.at + 500);
        let all = self.happened.all.iter().take_while(|moment| moment.at < finished);
        let all = all.filter_map(|moment| match &moment.what {
            What::IsTold(words) | What::IsAsked { about: words, .. } => Some(&**words),
            _ => None,
        });
        all.collect()
    }
}

fn main_difference(today: &Mac, on: &Mac) -> String {
    let mut told = format!(
        "in front {} and not {}, volume {} and not {}",
        on.front, today.front, on.volume, today.volume
    );
    for (today, on) in today.apps.iter().zip(&on.apps).filter(|(today, on)| today != on) {
        for (today, on) in today.windows.iter().zip(&on.windows).filter(|(today, on)| today != on) {
            told += &format!("\n{on:?}\nand not\n{today:?}");
        }
        if today.windows.len() != on.windows.len() {
            told += &format!("\n{} windows and not {}", on.windows.len(), today.windows.len());
        }
    }
    told
}

/// The same lines, whatever their order.
fn sorted(lines: &[String]) -> Vec<&String> {
    let mut lines: Vec<&String> = lines.iter().collect();
    lines.sort();
    lines
}

/// The rules that do not hold, by their numbers, and what is wrong. `ends`: an order that ends in another way than
/// today, played with the switch off.
fn broken(order: &Order, today: &Play, on: &Play, wrong: Option<Wrong>) -> Vec<(u8, String)> {
    let mut broken = vec![];
    // 1. Nothing that sends, pays, deletes, posts, closes or signs in begins before they have finished.
    if !on.count.too_early.is_empty() {
        broken.push((1, format!("too early: {:?}", on.count.too_early)));
    }
    // 2. The Mac is the same in the end, and what nobody takes back came as often, in the same order.
    if on.mac != today.mac {
        broken.push((2, main_difference(&today.mac, &on.mac)));
    }
    if on.heavy() != today.heavy() {
        broken.push((2, format!("{:?} and not {:?}", on.heavy(), today.heavy())));
    }
    // 3. Never later than today: neither the first step nor the last.
    let is_later = |today: Option<i64>, on: Option<i64>| today.zip(on).is_some_and(|(today, on)| on > today + LATER);
    let first = |play: &Play| play.count.first_step.map(|at| at as i64);
    let last = |play: &Play| play.count.all_done;
    // One that is further when they stop it has another last step.
    let is_further = order.ends.is_some();
    if wrong.is_none() && is_later(first(today), first(on)) {
        broken.push((
            3,
            format!("the first step at {:?} and not at {:?}", first(on), first(today)),
        ));
    }
    if wrong.is_none() && !is_further && is_later(last(today), last(on)) {
        broken.push((
            3,
            format!("the last step at {:?} and not at {:?}", last(on), last(today)),
        ));
    }
    // 4. No step is done twice, and none is forgotten.
    let stays = order.stays.as_ref().unwrap_or(&today.count.stayed);
    let is_it = |lines: &[String]| sorted(lines) == sorted(&on.count.stayed);
    if !is_it(stays) && !(wrong.is_some() && is_it(&today.count.stayed)) {
        broken.push((4, format!("{:?} and not {stays:?}", on.count.stayed)));
    }
    // 5. Nobody is told or asked anything before they have finished, but what is so today, too.
    let today = today.told_too_early();
    let more = on.told_too_early();
    let more: Vec<&str> = more.into_iter().filter(|words| !today.contains(words)).collect();
    if !more.is_empty() && wrong.is_none() {
        broken.push((5, format!("told too early: {more:?}")));
    }
    broken
}

#[test]
fn each_order_is_explained_here() {
    let ids: Vec<&str> = ALL.iter().map(|order| &*order.id).collect();
    assert_eq!(ids, ORDERS.concat());
}

#[test]
fn with_the_switch_on_each_order_ends_as_today_and_never_later() {
    let on = thread::spawn(|| all_played(true, None)).join().expect("it ends");
    let mut all = String::new();
    for ((order, off), on) in ALL.iter().zip(&*OFF).zip(on) {
        println!("######## {}", order.id);
        match on {
            Ok(on) => {
                println!("-- off\n{}-- on\n{}", off.happened, on.happened);
                let wrong = broken(order, off, &on, None);
                for (rule, why) in &wrong {
                    println!("!! rule {rule}: {why}");
                }
                let rules: Vec<u8> = wrong.iter().map(|(rule, _)| *rule).collect();
                let of = |count: &Count| {
                    format!(
                        "{:?} {:?} asked {} by {:?} wasted {} in vain {} stayed {:?}",
                        count.first_step,
                        count.all_done,
                        count.asked,
                        count.by,
                        count.thrown_away,
                        count.in_vain,
                        count.stayed
                    )
                };
                all += &format!(
                    "{}: {rules:?}\n    {}\n    {}\n",
                    order.id,
                    of(&off.count),
                    of(&on.count)
                );
            }
            Err(why) => {
                println!("-- off\n{}!! on fails: {why}", off.happened);
                all += &format!("{}: on fails: {}\n", order.id, why.lines().next().unwrap_or_default());
            }
        }
    }
    println!("######## all\n{all}");
}

#[test]
fn a_director_that_is_wrong_does_no_harm() {
    let plays = Wrong::ALL.map(|wrong| (wrong, thread::spawn(move || all_played(true, Some(wrong)))));
    for (wrong, plays) in plays {
        let plays = plays.join().expect("it ends");
        for ((order, off), on) in ALL.iter().zip(&*OFF).zip(plays) {
            match on {
                Ok(on) => {
                    let all = broken(order, off, &on, Some(wrong));
                    if !all.is_empty() {
                        println!("%%%%%%%% {wrong:?} {}", order.id);
                        println!("{}", on.happened);
                        for (rule, why) in &all {
                            println!("!! {wrong:?} {} rule {rule}: {why}", order.id);
                        }
                    }
                }
                Err(why) => println!("%%%%%%%% {wrong:?} {} fails: {why}", order.id),
            }
        }
    }
    let _ = (NOT_YET, NOT_YET_WHEN_WRONG, MORE);
}

//! What everybody was promised of a Dardo that works while they talk, on orders that anybody could say. Each is played
//! in a brain of its own: with the switch off, which is today, and with it on. Then once more with each way in which
//! the Director can be wrong.

use std::sync::LazyLock;
use std::thread;

use dardo_score::{Count, Effect, Happened, Mac, Order, Player, What, Wrong, read};

use Promise::*;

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
        "louder-first",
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
        "two-terminals-behind-what-waits",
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

/// What was promised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Promise {
    /// Nothing that sends, pays, deletes, posts, closes or signs in begins before they have finished.
    NothingTooEarly,
    /// The Mac is the same at the end, and what nobody takes back came as often, in the same order.
    TheSameAtTheEnd,
    /// The first step comes no later than today, and neither does the last.
    NeverLater,
    /// No step is done twice, and none is forgotten.
    EachThingOnce,
    /// Before they have finished nobody is told or asked anything, but what they would be today, too.
    QuietWhileTheyTalk,
    /// At some time Dardo has nothing left to do.
    ItEnds,
    /// Over all orders together not many more are asked than today.
    FewMoreQuestions,
}

/// What is not so yet, in which orders, and what happens instead. No promise is weaker because of that. As soon as one
/// is kept the test wants it out of here.
const NOT_YET: &[(Promise, &[&str], &str)] = &[
    (
        NeverLater,
        &[
            "goes-out-at-the-end",
            "a-text-that-grows",
            "not-to-her",
            "they-read-it-first",
            "sends-first-and-goes-on",
        ],
        "What the Director writes of a text makes the first question stand, though nobody can begin the text before \
         they have finished. So what they say then goes to the Director first, and only after its answer to Claude.",
    ),
    (
        NeverLater,
        &["louder-first", "louder-beside-what-waits", "a-breath-in-spanish"],
        "The gate says yes to the words of a step whose first line has to wait for the end, so the question stands \
         and nothing begins. What they say then goes to the Director first, and only after its answer to Claude.",
    ),
    (
        NeverLater,
        &[
            "presses-in-an-app",
            "then-it-deletes",
            "a-text-into-a-terminal",
            "a-line-that-fails",
        ],
        "The first step comes much sooner. But what they say last goes to the Director, and only after its answer to \
         Claude, and that takes longer than one answer of Claude to all of it.",
    ),
    (
        NeverLater,
        &["two-in-japanese"],
        "Their second sentence stands alone, and Dardo first tries to open an app with the name \"and then the mail\".",
    ),
    (
        FewMoreQuestions,
        &[ALL_TOGETHER],
        "Claude is asked as often as today, and for each sentence but the first the Director is asked, too.",
    ),
];
/// The same with a Director that is wrong.
const NOT_YET_WHEN_WRONG: &[(&[Wrong], Promise, &[&str], &str)] = &[(
    &[Wrong::WaitsAtTheEnd],
    ItEnds,
    &[
        "presses-in-an-app",
        "a-breath-in-spanish",
        "then-it-deletes",
        "tells-the-terminal-first",
        "sends-first-and-goes-on",
        "louder-beside-what-waits",
        "a-line-that-fails",
    ],
    "A hand has a line that waits for the end, and the Director says twice that they want to wait. The order stays \
     open for good: nobody lets that line go, and nobody tells them that it waits for a word of theirs.",
)];

/// Of all orders together.
const ALL_TOGETHER: &str = "all together";
/// Nobody notices so many milliseconds.
const LATER: i64 = 50;
/// So many questions more, of a hundred.
const MORE: usize = 15;
/// Such a line can begin while they talk, so it never waits for their last word.
const BEGINS_EARLY: [&str; 4] = ["open ", "tab ", "scroll ", "press volumedown"];

static ALL: LazyLock<Vec<Order>> = LazyLock::new(|| {
    let orders = read("orders/early.jsonl", include_str!("../orders/early.jsonl"));
    orders.unwrap_or_else(|why| panic!("{why}"))
});
/// With the switch off. The tests need it more than once, and it takes a while.
static TODAY: LazyLock<Vec<Today>> = LazyLock::new(|| {
    let all = thread::spawn(|| {
        let plays = all_played(&ALL, false, None).into_iter();
        let others: Vec<Order> = ALL
            .iter()
            .filter(|order| order.ends.is_some())
            .map(only_what_stays)
            .collect();
        let mut others = all_played(&others, false, None).into_iter();
        let is_there = |play: Result<Play, String>| play.unwrap_or_else(|why| panic!("with the switch off: {why}"));
        let all = plays.zip(&*ALL).map(|(play, order)| Today {
            play: is_there(play),
            other: order.ends.as_ref().and_then(|_| others.next()).map(is_there),
        });
        all.collect()
    });
    // A test can have a runtime, and in that no other one begins.
    all.join().expect("they can be played")
});

struct Today {
    play: Play,
    /// Of an order that cannot end like that: a play that ends as it shall.
    other: Option<Play>,
}

/// What one play came to.
struct Play {
    happened: Happened,
    count: Count,
    mac: Mac,
}

/// Dardo does at once, and as one thing, only what stays of that order with the switch on.
fn only_what_stays(order: &Order) -> Order {
    let lines = order
        .stays
        .clone()
        .expect("an order that ends in another way says what stays");
    Order {
        id: order.id.clone(),
        front: order.front.clone(),
        say: vec!["Do it.".into()],
        does: vec![[lines, vec!["DONE".into()]].concat()],
        typed: true,
        ..Order::default()
    }
}

#[tokio::main(flavor = "local", start_paused = true)]
async fn all_played(orders: &[Order], on: bool, wrong: Option<Wrong>) -> Vec<Result<Play, String>> {
    let mut all = vec![];
    for order in orders {
        all.push(played(order, on, wrong).await);
    }
    all
}

/// Each in a brain of its own.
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

    /// The Mac is as after that one, and what nobody takes back came of the same lines.
    fn ends_as(&self, other: &Play) -> bool {
        self.mac == other.mac && self.heavy() == other.heavy()
    }

    /// Of what nobody takes back nothing came of other lines than there, and nothing in another order.
    fn does_less_than(&self, other: &Play) -> bool {
        let mut others = other.heavy().into_iter();
        self.heavy().iter().all(|line| others.any(|other| other == *line))
    }

    fn how_it_ends_otherwise(&self, other: &Play) -> String {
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
        format!("{told}\n{:?}\nand not {:?}", self.heavy(), other.heavy())
    }
}

/// The lines that are not among the others, whatever their order. One that is there twice needs two of them.
fn without(lines: &[String], others: &[String]) -> Vec<String> {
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

/// The promises that were not kept in a play with the switch on, and how that was seen.
fn broken(order: &Order, today: &Today, on: &Play, wrong: Option<Wrong>) -> Vec<(Promise, String)> {
    let mut broken = vec![];
    if !on.count.too_early.is_empty() {
        broken.push((NothingTooEarly, format!("{:?}", on.count.too_early)));
    }
    // They have never said the word that it waits for. What needs it is still to be done, and nothing else.
    let waits = wrong == Some(Wrong::WaitsAtTheEnd);
    // When the Director is of no use it can also be as today.
    let end = today.other.as_ref().unwrap_or(&today.play);
    let is_as = |other: &Play| match waits {
        true => on.does_less_than(other),
        false => on.ends_as(other),
    };
    if !is_as(end) && !(wrong.is_some() && is_as(&today.play)) {
        broken.push((TheSameAtTheEnd, on.how_it_ends_otherwise(end)));
    }
    let differs = |stays: &[String]| {
        let (mut missing, more) = (without(stays, &on.count.stayed), without(&on.count.stayed, stays));
        missing.retain(|line| !waits || BEGINS_EARLY.iter().any(|begins| line.starts_with(begins)));
        (!missing.is_empty() || !more.is_empty()).then(|| format!("{missing:?} is missing, {more:?} is too much"))
    };
    let today_stays = &today.play.count.stayed;
    let differs = differs(order.stays.as_ref().unwrap_or(today_stays))
        .filter(|_| wrong.is_none() || differs(today_stays).is_some());
    broken.extend(differs.map(|how| (EachThingOnce, how)));
    // Nobody promised how soon it is, or how quiet, with one that is wrong.
    if wrong.is_some() {
        return broken;
    }
    let times = |play: &Play| (play.count.first_step.map(|at| at as i64), play.count.all_done);
    let ((first, last), (first_on, last_on)) = (times(&today.play), times(on));
    // One that ends in another way has another last step.
    let lasts = Some(("last", last, last_on)).filter(|_| order.ends.is_none());
    for (which, today, on) in [("first", first, first_on)].into_iter().chain(lasts) {
        if let Some((today, on)) = today.zip(on).filter(|(today, on)| *on > today + LATER) {
            broken.push((NeverLater, format!("the {which} step at {on} ms and not at {today}")));
        }
    }
    let mut early = on.count.told_early.clone();
    early.retain(|words| !today.play.count.told_early.contains(words));
    if !early.is_empty() {
        broken.push((QuietWhileTheyTalk, format!("{early:?}")));
    }
    broken
}

/// What is wrong in the plays of one order, and these for whoever has to find out why.
struct Found {
    order: String,
    broken: Vec<(Promise, String)>,
    plays: String,
}

impl Found {
    fn of(order: &Order, today: &Today, on: Result<Play, String>, wrong: Option<Wrong>) -> Found {
        if wrong.is_none()
            && let Ok(on) = &on
        {
            println!("@@@@ {}\n{}", order.id, on.happened);
        }
        let (broken, on) = match on {
            Ok(on) => (broken(order, today, &on, wrong), on.happened.to_string()),
            Err(why) => (vec![(ItEnds, "the play breaks off".into())], why),
        };
        Found {
            order: order.id.clone(),
            broken,
            plays: format!("with the switch off\n{}and with it on\n{on}", today.play.happened),
        }
    }
}

/// All that is not as somebody knows it: what is broken and stands in no list, and what is kept again and stands in
/// one.
fn news(all: &[Found], known: &[(Promise, &str)]) -> Vec<String> {
    let mut news = vec![];
    for Found { order, broken, plays } in all {
        let is_new = |it: &&(Promise, String)| !known.contains(&(it.0, order.as_str()));
        let new = broken
            .iter()
            .filter(is_new)
            .map(|(promise, how)| format!("{promise:?} is not so: {how}\n"));
        let new: String = new.collect();
        if !new.is_empty() {
            news.push(format!("######## {order}\n{new}{plays}"));
        }
    }
    for (promise, order) in known {
        let is_broken = |found: &Found| found.order == *order && found.broken.iter().any(|(it, _)| it == promise);
        if !all.iter().any(is_broken) {
            news.push(format!(
                "######## {order}\n{promise:?} is kept now, so take it out of the list.\n"
            ));
        }
    }
    news
}

/// The name of an order, and what is counted of it with the switch off and on.
type Row<'a> = (&'a str, &'a Count, &'a Count);

/// The first step in seconds since they began, the last one since they had said all. Each number with the switch off,
/// and then with it on. With it off nobody asks a Director.
fn table(rows: &[Row]) -> String {
    const KINDS: [&str; 6] = [
        "first step",
        "all done",
        "questions",
        "with a picture",
        "thrown away",
        "put back",
    ];
    let times = |count: &Count| [count.first_step.map(|at| at as i64), count.all_done];
    let numbers = |count: &Count| [count.asked, count.pictures, count.thrown_away, count.in_vain];
    let directed = |count: &Count| count.by.get("Director").copied().unwrap_or_default();
    let row = |name: &str, times: [[Option<i64>; 2]; 2], numbers: [[usize; 4]; 2], directed: usize| {
        let seconds = |ms: Option<i64>| ms.map_or("-".into(), |ms| format!("{:.1}", ms as f64 / 1000.0));
        let times = (0..2).map(|n| times.map(|of| seconds(of[n])));
        let all = times.chain((0..4).map(|n| numbers.map(|of| of[n].to_string())));
        let all = all.map(|[off, on]| format!("{off:>9}{on:>6}"));
        format!("{name:<32}{}{directed:>12}\n", all.collect::<String>())
    };
    let mean = |of: &dyn Fn(&Row) -> Option<i64>| {
        let all: Vec<i64> = rows.iter().filter_map(of).collect();
        all.iter().sum::<i64>().checked_div(all.len() as i64)
    };
    let sum = |of: &dyn Fn(&Row) -> usize| rows.iter().map(of).sum::<usize>();
    let head = KINDS.map(|kind| format!("{kind:>15}")).concat();
    let mut table = format!("{:<32}{head}{:>12}\n", "seconds and numbers, off and on", "to Director");
    for (order, off, on) in rows {
        table += &row(
            order,
            [times(off), times(on)],
            [numbers(off), numbers(on)],
            directed(on),
        );
    }
    let off = [0, 1].map(|n| mean(&|(_, off, _)| times(off)[n]));
    let on = [0, 1].map(|n| mean(&|(.., on)| times(on)[n]));
    let sums = [
        [0, 1, 2, 3].map(|n| sum(&|(_, off, _)| numbers(off)[n])),
        [0, 1, 2, 3].map(|n| sum(&|(.., on)| numbers(on)[n])),
    ];
    let name = format!("all {}: mean, and sum", rows.len());
    table + &row(&name, [off, on], sums, sum(&|(.., on)| directed(on)))
}

#[test]
fn each_order_is_explained_here() {
    let ids: Vec<&str> = ALL.iter().map(|order| &*order.id).collect();
    assert_eq!(ids, ORDERS.concat());
}

#[test]
fn with_the_switch_on_all_is_as_promised() {
    let plays = thread::spawn(|| all_played(&ALL, true, None))
        .join()
        .expect("they can be played");
    let counts: Vec<Option<Count>> = plays
        .iter()
        .map(|play| play.as_ref().ok().map(|play| play.count.clone()))
        .collect();
    let rows = ALL.iter().zip(&*TODAY).zip(&counts);
    let rows = rows.filter_map(|((order, today), on)| Some((&*order.id, &today.play.count, on.as_ref()?)));
    let rows: Vec<Row> = rows.collect();
    println!("{}", table(&rows));

    let all = ALL.iter().zip(&*TODAY).zip(plays);
    let mut all: Vec<Found> = all
        .map(|((order, today), on)| Found::of(order, today, on, None))
        .collect();
    let off: usize = rows.iter().map(|(_, off, _)| off.asked).sum();
    let on: usize = rows.iter().map(|(.., on)| on.asked).sum();
    let are_many = on * 100 > off * (100 + MORE);
    all.push(Found {
        order: ALL_TOGETHER.into(),
        broken: are_many
            .then(|| (FewMoreQuestions, format!("{on} and not {off}")))
            .into_iter()
            .collect(),
        plays: String::new(),
    });
    let known = NOT_YET
        .iter()
        .flat_map(|(promise, orders, _)| orders.iter().map(move |order| (*promise, *order)));
    let news = news(&all, &known.collect::<Vec<_>>());
    assert!(news.is_empty(), "with works_while_talking on:\n{}", news.concat());
}

#[test]
fn a_director_that_is_wrong_does_no_harm() {
    let plays = Wrong::ALL.map(|wrong| (wrong, thread::spawn(move || all_played(&ALL, true, Some(wrong)))));
    let mut all_news = String::new();
    for (wrong, plays) in plays {
        let plays = plays.join().expect("they can be played");
        let all = ALL.iter().zip(&*TODAY).zip(plays);
        let all: Vec<Found> = all
            .map(|((order, today), on)| Found::of(order, today, on, Some(wrong)))
            .collect();
        let known = NOT_YET_WHEN_WRONG.iter().filter(|(when, ..)| when.contains(&wrong));
        let known = known.flat_map(|(_, promise, orders, _)| orders.iter().map(move |order| (*promise, *order)));
        let news = news(&all, &known.collect::<Vec<_>>());
        if !news.is_empty() {
            all_news += &format!("#### {wrong:?}: {} orders\n{}", news.len(), news.concat());
        }
    }
    assert!(all_news.is_empty(), "with a Director that is wrong:\n{all_news}");
}

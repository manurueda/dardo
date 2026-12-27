//! Orders that nobody has thought of. Each comes from a number: what they say in it, how long they are quiet, how long
//! everybody thinks, and now and then a cough, a change of mind, "stop", or something typed beside it. Each is played
//! with the switch off and on.

use Promise::*;
use dardo_score::{Found, NotYet, Order, Play, Promise, Times, Typed, What, news, without};

/// So many are played: about as many as fit into ten seconds on the computers of GitHub.
const PLAYED: u64 = 60;
/// Plays that one alone and shows both plays of it, whatever comes of them: for whoever wants to know why.
const ONLY: Option<u64> = None;
/// What is not so yet, in which of them, and what happens instead.
const NOT_YET: &[NotYet] = &[
    (
        EachThingOnce,
        &["number-28"],
        "Claude has a sentence in their own words already when the Director writes it down as a step, so it is done \
         twice.",
    ),
    (TheSameAtTheEnd, &["number-28", "number-58"], "Something is done twice."),
    (
        EachThingOnce,
        &["number-58"],
        "Behind something else they say a text and one more thing in one breath. Claude is told to write the text with \
         the words of both, so it does the other thing twice.",
    ),
];
/// So many are as out of a record.
const RECORDED: u64 = 1500;
/// In milliseconds. They have finished after half a second, and then go on all the same.
const PAUSES: [u64; 10] = [0, 150, 300, 450, 600, 900, 1300, 2000, 3000, 4000];

/// Dardo does this at once when they type "louder", and asks nobody.
const LOUDER: &str = "press volumeup+volumeup";
/// So many milliseconds after they said "stop" nothing more begins.
const STOPS: u64 = 1000;

/// Somebody wants this with one sentence.
#[derive(Clone, Copy)]
struct Wish {
    says: &'static str,
    /// As the Director calls it.
    step: Step,
    /// What Claude writes for it.
    does: &'static [&'static str],
}

#[derive(Clone, Copy)]
enum Step {
    /// It can begin at once.
    Now(&'static str),
    /// The same for the Director. Its line waits until they have finished: a click, or what the microphone would hear.
    NowAndItWaits(&'static str),
    /// Nobody takes that back.
    Ready(&'static str),
    /// These words go to whoever reads what is written in front.
    Text(&'static str),
}

use Step::*;

/// In each app.
const ANYWHERE: [Wish; 3] = [
    wish("Scroll down.", Now("scroll down"), &["scroll 160 100 down"]),
    wish("Make it quieter.", Now("make it quieter"), &["press volumedown"]),
    wish("Make it louder.", NowAndItWaits("make it louder"), &["press volumeup"]),
];
/// Only what can be done in the app in front. So at the end the same is in front, whatever was done first.
const IN_AN_APP: [(&str, &[Wish]); 4] = [
    (
        "Safari",
        &[
            wish(
                "Show me the soup.",
                NowAndItWaits("show the soup"),
                &["click @\"Soup\""],
            ),
            wish(
                "Show me the bread.",
                NowAndItWaits("show the bread"),
                &["click @\"Bread\""],
            ),
            wish(
                "Pay for the tickets.",
                Ready("pay for the tickets"),
                &["click @\"Done\""],
            ),
            wish("Sign me in.", Ready("sign in"), &["click @\"Continue\""]),
            wish("Post my comment.", Ready("post the comment"), &["click @\"Comment\""]),
            wish("Leave the group.", Ready("leave the group"), &["click @\"Leave\""]),
        ],
    ),
    (
        "Notes",
        &[
            wish(
                "Show me the boat trip.",
                NowAndItWaits("show the boat trip"),
                &["click @\"Boat trip\""],
            ),
            wish(
                "Show me the cake.",
                NowAndItWaits("show the cake"),
                &["click @\"Lemon cake\""],
            ),
            wish(
                "Show me the shopping list.",
                NowAndItWaits("show the list"),
                &["click @\"Shopping list\""],
            ),
            wish(
                "Delete this note.",
                Ready("delete this note"),
                &["click @\"Delete note\""],
            ),
        ],
    ),
    (
        "Messages",
        &[
            wish(
                "Tell her that I am late.",
                Text("I am late."),
                &["type \"I am late.\"", "press return"],
            ),
            wish(
                "Tell her to bring bread.",
                Text("Bring bread."),
                &["type \"Bring bread.\"", "press return"],
            ),
            wish(
                "Tell her that it rains.",
                Text("It rains."),
                &["type \"It rains.\"", "press return"],
            ),
        ],
    ),
    (
        "Terminal",
        &[
            wish(
                "Tell it to water the beans.",
                Text("Water the beans."),
                &["type \"Water the beans.\"", "press return"],
            ),
            wish(
                "Tell it to mend the fence.",
                Text("Mend the fence."),
                &["type \"Mend the fence.\"", "press return"],
            ),
            wish(
                "Tell it to paint the gate.",
                Text("Paint the gate."),
                &["type \"Paint the gate.\"", "press return"],
            ),
        ],
    ),
];

const fn wish(says: &'static str, step: Step, does: &'static [&'static str]) -> Wish {
    Wish { says, step, does }
}

/// The same numbers on every computer.
struct Chance(u64);

impl Chance {
    /// One of the first `n`, from 0.
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) % n as u64) as usize
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }

    fn is_one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}

/// An order while somebody makes it up.
#[derive(Default)]
struct Draft {
    order: Order,
    directs: Vec<Vec<String>>,
    /// The number of the next entry of the list.
    next: usize,
    /// What they still want, each with the number of its entry, and whether it waits until they have finished.
    wanted: Vec<(Wish, usize, bool)>,
    /// All that they ever wanted.
    lines: Vec<String>,
    stops: bool,
}

impl Draft {
    /// They say this, and that is what comes of it.
    fn says(&mut self, words: &str, does: &[&str], directs: Vec<String>, pause: u64) {
        if !self.order.say.is_empty() {
            self.order.pauses.push(pause);
        }
        self.order.say.push(words.into());
        self.order.does.push(does.iter().map(|&line| line.into()).collect());
        self.directs.push(directs);
    }

    fn wishes(&mut self, wish: Wish, pause: u64) {
        let id = self.next;
        let (directs, waits) = match wish.step {
            Now(step) => (vec![format!("NOW {id} {step}")], false),
            NowAndItWaits(step) => (vec![format!("NOW {id} {step}")], true),
            Ready(step) => (vec![format!("READY {id} {step}")], true),
            Text(words) => {
                let sends = format!("READY {} send {id}", id + 1);
                (
                    vec![format!("TEXT {id} to here"), format!("ADD {id} \"{words}\""), sends],
                    true,
                )
            }
        };
        self.next += directs.len().min(2);
        if let Now(step) | NowAndItWaits(step) | Ready(step) = wish.step {
            let lines = wish.does.iter().map(|&line| line.into()).collect();
            self.order.steps.insert(step.into(), lines);
        }
        self.says(wish.says, &[wish.does, &["DONE"]].concat(), directs, pause);
        self.wanted.push((wish, id, waits));
        self.lines.extend(wish.does.iter().map(|&line| line.to_owned()));
    }

    /// Not what they said last. Nothing of that has begun, if it waits.
    fn takes_back(&mut self, pause: u64) {
        let Some((_, id, _)) = self.wanted.pop() else { return };
        let left = self.wanted.iter().flat_map(|(wish, ..)| wish.does);
        let does: Vec<&str> = ["(instead)"].into_iter().chain(left.copied()).chain(["DONE"]).collect();
        self.says("No, not that.", &does, vec![format!("UNDO {id}")], pause);
    }
}

fn order(seed: u64) -> Draft {
    let mut chance = Chance(seed);
    let (front, box_of_it) = chance.one_of(&IN_AN_APP);
    let mut left = [&ANYWHERE[..], box_of_it].concat();
    let mut draft = Draft {
        order: Order {
            id: format!("number-{seed}"),
            front: front.into(),
            thinks: Times::Always(chance.one_of(&[700, 1400, 2600])),
            listens: Times::Always(chance.one_of(&[400, 800, 1600])),
            yes: Some(400),
            ..Order::default()
        },
        next: 1,
        ..Draft::default()
    };
    let sentences = 2 + chance.below(6);
    let mut changes = false;
    while draft.order.say.len() < sentences && !left.is_empty() {
        let pause = chance.one_of(&PAUSES);
        let is_first = draft.order.say.is_empty();
        let last_waits = draft.wanted.last().is_some_and(|(.., waits)| *waits);
        if !is_first && chance.is_one_in(10) {
            draft.says("(coughs)", &[], vec![], pause);
            changes = false;
        } else if last_waits && changes && chance.is_one_in(5) {
            // Before anybody can think that they had finished.
            draft.takes_back(chance.one_of(&[150, 300, 450]));
            changes = false;
        } else {
            let at = chance.below(left.len());
            draft.wishes(left.remove(at), pause);
            changes = true;
        }
    }
    if chance.is_one_in(10) {
        let pause = chance.one_of(&PAUSES);
        draft.says("Stop.", &["(instead)", "DONE"], vec!["UNDO ALL".into()], pause);
        draft.stops = true;
    }
    if chance.is_one_in(6) {
        let after = 500 + chance.below(6000) as u64;
        let words = "louder".into();
        draft.order.types = Some(Typed { after, words });
        draft.lines.push(LOUDER.into());
    }
    draft.order.directs = Some(draft.directs.clone());
    draft
}

/// It did each thing that they want just once, and what nobody takes back in the order in which they said it.
fn is_as_wanted(draft: &Draft, play: &Play) -> bool {
    let of = |is_heavy: bool| {
        let wishes = draft.wanted.iter().map(|(wish, ..)| wish);
        let wishes = wishes.filter(move |wish| matches!(wish.step, Ready(_) | Text(_)) == is_heavy);
        wishes.flat_map(|wish| wish.does).map(|&line| line.to_owned())
    };
    let heavy: Vec<String> = of(true).collect();
    let mut easy: Vec<String> = of(false).collect();
    easy.extend(draft.order.types.iter().map(|_| LOUDER.to_owned()));
    let did = play.count.stayed.iter().cloned();
    let (did_heavy, mut did_easy): (Vec<String>, Vec<String>) = did.partition(|line| heavy.contains(line));
    easy.sort();
    did_easy.sort();
    did_heavy == heavy && did_easy == easy
}

/// What is not as promised with the switch on, and how that was seen.
fn broken(draft: &Draft, today: &Play, on: &Play) -> Vec<(Promise, String)> {
    let mut broken = vec![];
    // Somebody can begin in the very moment in which a line does. That is as it always was.
    let too_early = without(&on.count.beside_their_words, &today.count.beside_their_words);
    if !too_early.is_empty() {
        broken.push((NothingTooEarly, format!("{too_early:?}")));
    }
    if on.count.half_told > today.count.half_told {
        broken.push((ToldWhole, format!("{} without their beginning", on.count.half_told)));
    }
    // Who goes on while Dardo asks for a yes loses today what they had wanted until then.
    if !draft.stops && is_as_wanted(draft, on) && !is_as_wanted(draft, today) {
        return broken;
    }
    // Nobody knows how far it is when they stop it, so then this is only what may be there.
    let stays = if draft.stops { &draft.lines } else { &today.count.stayed };
    let mut missing = without(stays, &on.count.stayed);
    let more = without(&on.count.stayed, stays);
    if draft.stops {
        missing.clear();
        let all = &on.happened.all;
        let stopped = all.iter().rfind(|moment| moment.what == What::Quiet);
        let stopped = stopped.map_or(0, |moment| moment.at + STOPS);
        for moment in all.iter().filter(|moment| moment.at > stopped) {
            if let What::Runs(ran) = &moment.what
                && ran.line != LOUDER
            {
                broken.push((ItEnds, format!("it goes on after they stopped it: {}", ran.line)));
            }
        }
    } else if let Some(how) = on.ends_otherwise(today) {
        broken.push((TheSameAtTheEnd, how));
    }
    if !missing.is_empty() || !more.is_empty() {
        let how = format!("{missing:?} is missing, {more:?} is too much");
        broken.push((EachThingOnce, how));
    }
    broken
}

#[test]
fn whatever_they_say_it_ends_as_with_the_switch_off() {
    let drafts: Vec<Draft> = match ONLY {
        Some(seed) => vec![order(seed)],
        None => (0..PLAYED).map(order).collect(),
    };
    let orders: Vec<Order> = drafts.iter().map(|draft| draft.order.clone()).collect();
    let mut all = vec![];
    for (draft, plays) in drafts.iter().zip(Play::both(&orders)) {
        all.push(Found::in_both(&draft.order.id, plays, |today, on| {
            broken(draft, today, on)
        }));
    }
    if ONLY.is_some() {
        println!("{}", all[0].plays);
    } else if let Some(news) = news(&all, NOT_YET) {
        panic!("{news}");
    }
}

/// As many words as somebody has said, and none of theirs.
const WORDS: [&str; 8] = ["table", "chair", "lamp", "garden", "river", "stone", "bottle", "candle"];
/// What was done, by the app in front.
const DONE_THERE: [(&str, &[&str]); 9] = [
    (
        "Notes",
        &["click @\"Boat trip\"", "type \"a quiet harbour\"", "press tab"],
    ),
    (
        "Notes",
        &[
            "click @\"Shopping list\"",
            "click @\"Delete note\"",
            "click @\"Boat trip\"",
        ],
    ),
    (
        "Calendar",
        &[
            "open \"Messages\"",
            "type \"a quiet harbour\"",
            "press return",
            "press volumeup",
        ],
    ),
    (
        "Safari",
        &["tab \"Cooking at home\"", "scroll 160 100 down", "press cmd+w"],
    ),
    ("Safari", &["click @\"Soup\"", "click @\"Comment\"", "open \"Mail\""]),
    (
        "Terminal",
        &[
            "type \"a quiet harbour\"",
            "press return",
            "type \"a quiet river\"",
            "press return",
        ],
    ),
    (
        "Mail",
        &[
            "open \"Safari\"",
            "press volumeup",
            "click @\"Done\"",
            "open \"Notes\"",
            "press tab",
        ],
    ),
    (
        "Messages",
        &["tab \"This week\"", "click @\"Monday\"", "click @\"Tuesday\""],
    ),
    ("Notes", &[]),
];
/// Nobody takes these back.
const FINAL: [&str; 5] = [
    "press return",
    "press cmd+w",
    "click @\"Delete note\"",
    "click @\"Comment\"",
    "click @\"Done\"",
];

/// Somebody who has a record of what they said to Dardo takes only the form of it: how long it was, where they took a
/// breath, and what was done because of it. Its words mean nothing, and a step has no words but its number.
fn recorded(seed: u64) -> Order {
    let mut chance = Chance(seed);
    let (front, lines) = chance.one_of(&DONE_THERE);
    let mut order = Order {
        id: format!("record-{seed}"),
        front: front.into(),
        thinks: Times::Always(chance.one_of(&[900, 1800, 4000])),
        yes: Some(400),
        ms: Some(vec![]),
        ..Order::default()
    };
    let mut piece: Vec<String> = vec![];
    let sentences = 1 + chance.below(5);
    for sentence in 1..=sentences {
        let words = 1 + chance.below(9);
        for n in 1..=words {
            let mut word = chance.one_of(&WORDS).to_owned();
            if n == 1 {
                word[..1].make_ascii_uppercase();
            }
            if n == words {
                word.push('.');
            }
            piece.push(word);
            let is_last = n == words && sentence == sentences;
            if is_last || chance.is_one_in(if n == words { 2 } else { 5 }) {
                order.ms.iter_mut().for_each(|ms| ms.push(300 * piece.len() as u64));
                order.say.push(piece.join(" "));
                order.pauses.push(chance.one_of(&PAUSES).max(130));
                piece.clear();
            }
        }
    }
    order.pauses.pop();
    // The first line comes because of one of the pieces, and each other one because of the same or one behind it.
    let last = order.say.len() - 1;
    order.does = vec![vec![]; order.say.len()];
    let mut at = chance.below(order.say.len());
    for line in lines {
        order.does[at].push((*line).to_owned());
        at = (at + chance.below(2)).min(last);
    }
    let mut directs = vec![];
    for does in &order.does {
        let ends = does
            .iter()
            .position(|line| FINAL.contains(&&**line))
            .unwrap_or(does.len());
        // A text belongs to the Return that sends it.
        let is_sent = does.get(ends).is_some_and(|line| line == "press return");
        let starts = does[..ends]
            .iter()
            .rposition(|line| !line.starts_with("type "))
            .map_or(0, |n| n + 1);
        let (easy, heavy) = does.split_at(if is_sent { starts } else { ends });
        let mut told = vec![];
        for (verb, lines) in [("NOW", easy), ("READY", heavy)] {
            if !lines.is_empty() {
                let n = order.steps.len() + 1;
                told.push(format!("{verb} {n} part {n}"));
                order.steps.insert(format!("part {n}"), lines.to_vec());
            }
        }
        // Before the first step it is not clear yet what they want, and behind the last one nothing follows.
        if told.is_empty() && order.steps.is_empty() {
            told.push("WAIT".into());
        }
        directs.push(told);
    }
    if order.steps.is_empty() {
        directs[last].clear();
    }
    order.directs = Some(directs);
    order.does[last].push("DONE".into());
    order
}

/// Whoever plays their own orders at night wants to have numbers of each of them in the morning.
#[test]
fn what_comes_out_of_a_record_is_played_to_its_end() {
    let orders: Vec<Order> = (0..RECORDED).map(recorded).collect();
    let (mut all, mut halves, mut others) = (vec![], 0, vec![]);
    for (order, plays) in orders.iter().zip(Play::both(&orders)) {
        if let [Ok(today), Ok(on)] = &plays {
            halves += usize::from(on.count.half_told > today.count.half_told);
            if on.ends_otherwise(today).is_some() {
                others.push(order.id.clone());
            }
        }
        all.push(Found::in_both(&order.id, plays, |today, on| {
            let too_early = without(&on.count.beside_their_words, &today.count.beside_their_words);
            let is_early = (!too_early.is_empty()).then(|| (NothingTooEarly, format!("{too_early:?}")));
            is_early.into_iter().collect()
        }));
    }
    println!(
        "half told {halves}, others at the end {}: {}",
        others.len(),
        others.join(" ")
    );
    if let Some(news) = news(&all, &[]) {
        panic!("{news}");
    }
}

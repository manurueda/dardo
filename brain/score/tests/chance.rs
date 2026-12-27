//! Orders that nobody has thought of. Each comes from a number: what they say in it, how long they are quiet, how long
//! everybody thinks, and now and then a cough, a change of mind, "stop", or something typed beside it. Each is played
//! with the switch off and on.

use std::thread;

use dardo_score::{Order, Play, Times, Typed, What, without};

/// So many are played: about as many as fit into ten seconds on the computers of GitHub.
const PLAYED: u64 = 1200;
/// Plays that one alone and shows both plays of it, whatever comes of them: for whoever wants to know why.
const ONLY: Option<u64> = None;
/// The orders in which something is not as it should be yet, by their numbers, and what happens instead.
const NOT_YET: &[(&[u64], &str)] = &[];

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

/// What is not as it should be with the switch on.
fn wrong(draft: &Draft, today: &Play, on: &Play) -> Vec<String> {
    let mut wrong = vec![];
    // Somebody can begin in the very moment in which a line does. That is as it always was.
    let too_early = without(&on.count.beside_their_words, &today.count.beside_their_words);
    if !too_early.is_empty() {
        wrong.push(format!("too early: {too_early:?}"));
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
                wrong.push(format!("goes on after they stopped it: {}", ran.line));
            }
        }
    } else if is_as_wanted(draft, on) && !is_as_wanted(draft, today) {
        // Who goes on while Dardo asks for a yes loses today what they had wanted until then.
        return wrong;
    } else {
        wrong.extend(on.ends_otherwise(today));
    }
    if !missing.is_empty() || !more.is_empty() {
        wrong.push(format!("{missing:?} is missing, {more:?} is too much"));
    }
    wrong
}

/// Several at once, in the same order as they are.
fn plays(orders: &[Order], works_while_talking: bool) -> Vec<Result<Play, String>> {
    let half = orders.len().div_ceil(2);
    thread::scope(|scope| {
        let halves = orders.chunks(half);
        let halves = halves.map(|half| scope.spawn(move || Play::all_of(half, works_while_talking, None)));
        let halves: Vec<_> = halves.collect();
        let plays = halves.into_iter().map(|half| half.join().expect("they can be played"));
        plays.flatten().collect()
    })
}

#[test]
fn whatever_they_say_it_ends_as_with_the_switch_off() {
    let seeds: Vec<u64> = ONLY.map_or((0..PLAYED).collect(), |only| vec![only]);
    let drafts: Vec<Draft> = seeds.iter().map(|seed| order(*seed)).collect();
    let orders: Vec<Order> = drafts.iter().map(|draft| draft.order.clone()).collect();
    let (today, on) = thread::scope(|scope| {
        let today = scope.spawn(|| plays(&orders, false));
        let on = plays(&orders, true);
        (today.join().expect("they can be played"), on)
    });
    let mut news = String::new();
    for (((seed, draft), today), on) in seeds.iter().zip(&drafts).zip(today).zip(on) {
        let (wrong, plays) = match (today, on) {
            (Ok(today), Ok(on)) => {
                let plays = format!("with the switch off\n{}and with it on\n{}", today.happened, on.happened);
                (wrong(draft, &today, &on), plays)
            }
            (today, on) => (
                vec!["it breaks off".into()],
                [today.err(), on.err()].into_iter().flatten().collect(),
            ),
        };
        if ONLY.is_some() {
            println!("{plays}");
        }
        let is_known = NOT_YET.iter().any(|(seeds, _)| seeds.contains(seed));
        if !wrong.is_empty() && !is_known {
            news += &format!("######## {seed}\n{}\n{plays}", wrong.join("\n"));
        } else if wrong.is_empty() && is_known {
            news += &format!("######## {seed} is as it should be now, so take it out of the list.\n");
        }
    }
    assert!(news.is_empty(), "{news}");
}

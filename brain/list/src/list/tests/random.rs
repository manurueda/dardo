//! Random lives of a list. However they talk, stop it and want things back,
//! whatever the Director makes of that and however the hands end: nothing has two
//! hands, nothing goes out before its time, nothing begins that nobody wants, and
//! nothing hangs.

mod hands;
mod they;

use dardo_lines::LineId;

use self::hands::Has;
use self::they::Question;
use super::*;

const LIVES: u64 = 4000;
/// The first ones are short, so whoever breaks a rule reads a short story.
const LONGEST: u64 = 80;

/// It falls the same way each time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: usize) -> usize {
        let next = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = next.wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % below
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(all.len())]
    }
}

/// A list, and what somebody who looks on knows of all that are around it.
struct Life {
    dice: Dice,
    list: List,
    now: Instant,
    talks: bool,
    /// The number of the last sentence, and of the last one before they had finished.
    said: u64,
    finished: u64,
    asked: Option<Question>,
    /// The Director has answered to all of them up to this one.
    answered: u64,
    /// They asked to wait, and said no more.
    is_held: bool,
    hands: [(Hand, Vec<Has>); 2],
    last_line: LineId,
    /// What each line was for. Those of `None` hold for other words, too: after them
    /// their hand asked something.
    ran_for: BTreeMap<LineId, Option<What>>,
    unwanted: BTreeSet<Id>,
    story: Vec<String>,
}

/// The error: which rule is broken, and how it came to that.
type Holds = Result<(), (&'static str, String)>;

impl Life {
    fn new(seed: u64) -> Life {
        let mut dice = Dice(seed);
        let helpers = Helpers {
            writer: dice.roll(2) == 0,
            scouts: dice.roll(2) == 0,
        };
        let second = match helpers.writer {
            true => Hand::Writer,
            false => Hand::Operator(1),
        };
        Life {
            dice,
            list: List::new(helpers),
            now: Instant::now(),
            talks: false,
            said: 0,
            finished: 0,
            asked: None,
            answered: 0,
            is_held: false,
            hands: [(FIRST, vec![]), (second, vec![])],
            last_line: 0,
            ran_for: BTreeMap::new(),
            unwanted: BTreeSet::new(),
            story: vec![format!("{helpers:?}")],
        }
    }

    fn live(mut self, steps: u64) -> Holds {
        for _ in 0..steps {
            self.now += Duration::from_millis(100);
            match self.dice.roll(100) {
                0..5 => self.make_a_sound(),
                5..25 => self.say(),
                25..35 => self.finish(),
                35..60 => self.directs()?,
                60..90 => {
                    let at = self.dice.roll(2);
                    self.works(at)?;
                }
                90..92 => self.stop(),
                92..96 => self.take_back(),
                _ => self.others(),
            }
            self.looks()?;
        }
        self.comes_to_its_end()
    }

    /// They say only what they have to, and everybody does what there is to do.
    fn comes_to_its_end(mut self) -> Holds {
        for _ in 0..100 {
            if !self.list.has_open() && !self.list.entries().iter().any(|entry| entry.state.is_open()) {
                return Ok(());
            }
            let before = self.story.len();
            if self.talks {
                self.finish();
            }
            self.director_answers()?;
            self.hands_do_all()?;
            self.looks()?;
            if self.story.len() == before {
                self.waits_for_them()?;
            }
        }
        self.holds(false, "it never ends")
    }

    /// Nobody has anything to do, so it has to be their turn. One sentence alone is
    /// for nobody but the first hand.
    fn waits_for_them(&mut self) -> Holds {
        let is_new = |sentence: &&Sentence| sentence.number > self.answered;
        let new = self.list.heard().iter().filter(is_new).count();
        let mut open = self.list.entries().iter().filter(|entry| entry.state.is_open());
        if new == 1 && open.all(has_asked) {
            self.goes_whole();
            return Ok(());
        }
        let is_their_turn = self.is_held || self.list.entries().iter().any(has_asked);
        self.holds(new == 0 && is_their_turn, "it hangs")?;
        self.say();
        Ok(())
    }

    fn notes(&mut self, what: String) {
        self.story.push(what);
    }

    /// What happened last stands first, for whoever sees only the beginning.
    fn holds(&self, is_so: bool, rule: &'static str) -> Holds {
        if is_so {
            return Ok(());
        }
        let story: Vec<&str> = self.story.iter().rev().map(String::as_str).collect();
        let lines: Vec<String> = story.chunks(4).map(|some| some.join(" < ")).collect();
        Err((rule, lines.join("\n")))
    }

    /// What is true at any time.
    fn looks(&self) -> Holds {
        for entry in self.list.entries() {
            let is_let_out = entry.by == By::Voice && self.list.has_finished(entry.id);
            self.holds(!is_let_out || self.may_go_out(), "it may go out before its time")?;
            if let State::Taken(hand) = entry.state {
                let mut has = self.hands.iter().filter(|(it, _)| *it == hand).flat_map(|(_, has)| has);
                let is_there = has.any(|has| has.id == entry.id || entry.what == What::Send(has.id));
                self.holds(is_there, "nobody has it")?;
            }
            let is_whole = matches!(entry.what, What::Whole(_) | What::Text { .. });
            if matches!(entry.state, State::Done(_)) && !is_whole {
                let mut all = entry.ran.iter().filter_map(|line| self.ran_for[line].as_ref());
                self.holds(all.all(|what| *what == entry.what), "it was done in other words")?;
            }
        }
        Ok(())
    }

    /// They have finished, all of it is answered, and they did not ask to wait.
    fn may_go_out(&self) -> bool {
        let mut heard = self.list.heard().iter();
        let is_answered = heard.all(|sentence| sentence.number <= self.answered);
        let is_asked = self.asked.as_ref().is_some_and(|question| !question.is_moot);
        !self.talks && is_answered && !is_asked && !self.is_held
    }

    fn any(&mut self) -> Id {
        let ids: Vec<Id> = self.list.entries().iter().map(|entry| entry.id).collect();
        match ids.is_empty() {
            true => 1,
            false => self.dice.one_of(&ids),
        }
    }

    fn nobody_wants(&mut self, events: &[Event]) {
        self.unwanted.extend(events.iter().filter_map(speaks_of));
    }

    /// When all that they said goes to one hand, nobody wants the rest of the order.
    fn settles(&mut self, events: &[Event]) {
        let added = events.iter().find(|event| matches!(event, Event::Added(_)));
        if let Some(whole) = added.and_then(speaks_of) {
            let is_other = |entry: &&Entry| entry.id != whole && self.list.is_of_this_order(entry);
            let all = self.list.entries().iter().filter(is_other).map(|entry| entry.id);
            self.unwanted.extend(all);
            self.answered = self.said;
        }
    }
}

fn speaks_of(event: &Event) -> Option<Id> {
    match event {
        Event::Added(id) | Event::Changed(id) | Event::Is(id) => Some(*id),
        _ => None,
    }
}

#[test]
fn whatever_happens_nothing_goes_out_too_early_and_nothing_hangs() {
    let mut broken = BTreeMap::new();
    for seed in 0..LIVES {
        if let Err((rule, story)) = Life::new(seed).live(3 + seed * LONGEST / LIVES) {
            broken.entry(rule).or_insert(format!("life {seed}\n{story}"));
        }
    }
    let broken: Vec<String> = broken.iter().map(|(rule, story)| format!("{rule}: {story}")).collect();
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

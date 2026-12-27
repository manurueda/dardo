//! What is said, and what Claude makes of it. One order is one line of JSON, so whoever adds one writes no Rust, and
//! what it does not say is as it was measured. A field that nobody here knows is for another test.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Deserialize;

/// Among the lines of Claude: there it ends its answer, to see what came of it.
pub const LOOKS: &str = "(looks)";
/// The first line of a piece that takes back what they said before it: Claude writes no more of that.
pub const INSTEAD: &str = "(instead)";
/// A piece that has a sound and no words.
pub const COUGHS: &str = "(coughs)";
/// Whoever is asked has nothing more to do.
pub const DONE: &str = "DONE";

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Order {
    /// It says what the order is for.
    pub id: String,
    /// The app in front.
    pub front: String,
    /// The pieces that they say, one after another. There is no pause within one.
    pub say: Vec<String>,
    /// The milliseconds of quiet after each of them but the last.
    pub pauses: Vec<u64>,
    /// Of a word, in milliseconds.
    pub pace: u64,
    /// The same for each piece as a whole.
    pub ms: Option<Vec<u64>>,
    /// For each piece the lines that Claude writes because of it. When one question holds several of them, it writes
    /// all, and the last words at its end: a right Claude says only once that it is done.
    pub does: Vec<Vec<String>>,
    /// For each piece the lines that the Director writes because of it, in its own words: `NOW 1 open the mail`.
    /// Entries count from 1 in this order, and `s2` is the sentence in which the second piece ends. An empty list is
    /// DONE. `None`: nobody has thought of a Director.
    pub directs: Option<Vec<Vec<String>>>,
    /// What it writes when it is asked once more at the end.
    pub finished: Vec<String>,
    /// For each step on the list, by its words, the lines that Claude writes for it, as in `does`. Also for a question
    /// that has just these words, when its pieces do not say it one by one.
    pub steps: BTreeMap<String, Vec<String>>,
    /// Until the first letters of an answer: one for each question of the order that is not for the Director.
    pub thinks: Times,
    /// The same of the Director, for each question to it.
    pub listens: Times,
    /// From one line of an answer to the next.
    pub writes: Times,
    /// The milliseconds that a line takes on the Mac, and then the screen to show it.
    pub takes: u64,
    pub draws: u64,
    /// After so many they say yes to a question. `None`: nobody answers.
    pub yes: Option<u64>,
    /// They said something else in place of their yes. A right Claude writes again what waited for that, as long as
    /// they do not take it back. `false`: it takes it for a no.
    pub carries_on: bool,
    /// The line of this order that does not work, by its number.
    pub fails: Option<usize>,
    /// It is typed, not said.
    pub typed: bool,
    /// What they type while they say all this. Its lines stand in `steps`.
    pub types: Option<Typed>,
    /// With the switch on this order cannot end as today, for this reason. Whoever compares the two has to know how.
    pub ends: Option<String>,
    /// The lines that stay with the switch on, when they are not those of today: what they take back at once was never
    /// done then, or it went back.
    pub stays: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typed {
    /// So many milliseconds after the first sound.
    pub after: u64,
    pub words: String,
}

/// In milliseconds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged, expecting = "a number of milliseconds, or a list of them")]
pub enum Times {
    Always(u64),
    /// One after another. The last one goes on.
    Each(Vec<u64>),
}

impl Times {
    /// `nth`: from 0.
    pub fn nth(&self, nth: usize) -> Duration {
        let ms = match self {
            Times::Always(ms) => Some(ms),
            Times::Each(all) => all.get(nth).or(all.last()),
        };
        Duration::from_millis(ms.copied().unwrap_or_default())
    }

    fn is_empty(&self) -> bool {
        matches!(self, Times::Each(all) if all.is_empty())
    }
}

/// What an order does not say.
impl Default for Order {
    fn default() -> Order {
        Order {
            id: String::new(),
            front: "Notes".into(),
            say: vec![],
            pauses: vec![],
            pace: 340,
            ms: None,
            does: vec![],
            directs: None,
            finished: vec![DONE.into()],
            steps: BTreeMap::new(),
            thinks: Times::Always(1400),
            listens: Times::Always(800),
            writes: Times::Always(100),
            takes: 100,
            draws: 250,
            yes: None,
            carries_on: false,
            fails: None,
            typed: false,
            types: None,
            ends: None,
            stays: None,
        }
    }
}

impl Order {
    /// How long the sound of a piece is.
    pub fn lasts(&self, piece: usize) -> Duration {
        let by_words = || self.pace * self.say[piece].split_whitespace().count() as u64;
        Duration::from_millis(self.ms.as_ref().map_or_else(by_words, |ms| ms[piece]))
    }

    /// Why nobody can play it.
    fn wrong(&self) -> Option<String> {
        let pieces = self.say.len();
        let (pauses, does) = (self.pauses.len(), self.does.len());
        let sounds = self.ms.as_ref().map_or(pieces, Vec::len);
        let between = pieces.saturating_sub(1);
        let directs = self.directs.as_ref().map_or(pieces, Vec::len);
        let its_lines = || self.directs.iter().flatten().flatten().chain(&self.finished);
        let unread = its_lines().find(|line| dardo_director::read(line).is_empty());
        let all: [(bool, String); 9] = [
            (self.id.is_empty(), "it has no id".into()),
            (pieces == 0, "say has no piece".into()),
            (
                self.say.iter().any(|piece| piece.trim().is_empty()),
                "a piece of say has no words".into(),
            ),
            (
                !self.typed && pauses != between,
                format!("pauses has {pauses}, and between the pieces of say are {between}"),
            ),
            (
                does != pieces,
                format!("does has {does} lists, and say has {pieces} pieces"),
            ),
            (
                sounds != pieces,
                format!("ms has {sounds}, and say has {pieces} pieces"),
            ),
            (
                directs != pieces,
                format!("directs has {directs} lists, and say has {pieces} pieces"),
            ),
            (
                unread.is_some(),
                format!(
                    "no Director writes such a line: {}",
                    unread.cloned().unwrap_or_default()
                ),
            ),
            (
                [&self.thinks, &self.listens, &self.writes]
                    .iter()
                    .any(|times| times.is_empty()),
                "a list of times is empty".into(),
            ),
        ];
        all.into_iter().find_map(|(is_so, why)| is_so.then_some(why))
    }
}

/// All orders of a file. The error is for whoever has to put it right. `name`: of the file.
pub fn read(name: &str, text: &str) -> Result<Vec<Order>, String> {
    let lines = text.lines().zip(1..).filter(|(line, _)| !line.trim().is_empty());
    let orders = lines.map(|(line, n)| one(line).map_err(|why| format!("{name}, line {n}: {why}")));
    orders.collect()
}

fn one(line: &str) -> Result<Order, String> {
    let order: Order = serde_json::from_str(line).map_err(|error| {
        let why = error.to_string();
        // It counts the lines of what it was given, and that is this one.
        let why = why.split(" at line ").next().unwrap_or_default();
        format!("{why}, before letter {}", error.column())
    })?;
    match order.wrong() {
        Some(why) => Err(why),
        None => Ok(order),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(all: impl IntoIterator<Item = Duration>) -> Vec<u128> {
        all.into_iter().map(|time| time.as_millis()).collect()
    }

    #[test]
    fn what_an_order_does_not_say_is_as_it_was_measured() {
        let line = r#"{"id": "a", "say": ["Open the mail"], "does": [["open \"Mail\""]], "never": ["press return"]}"#;
        let order = read("a file", line).unwrap().remove(0);
        let expected = Order {
            id: "a".into(),
            say: vec!["Open the mail".into()],
            does: vec![vec!["open \"Mail\"".into()]],
            ..Order::default()
        };
        assert_eq!(order, expected, "what nobody here knows is skipped");
        assert_eq!((&*order.front, order.takes, order.draws), ("Notes", 100, 250));
        let times = [
            order.lasts(0),
            order.thinks.nth(7),
            order.writes.nth(0),
            order.listens.nth(7),
        ];
        assert_eq!(ms(times), [1020, 1400, 100, 800]);
        assert_eq!((order.directs, order.finished), (None, vec!["DONE".into()]));
    }

    #[test]
    fn an_order_says_what_the_director_writes_and_what_comes_of_each_step() {
        let line = r#"{"id": "a", "say": ["Go on.", "Send it."], "pauses": [900], "does": [[], []], "listens": [600],
                       "directs": [["NOW 1 go on"], ["READY 2 send it"]], "steps": {"go on": ["press tab"]}}"#;
        let order = read("a file", &line.replace('\n', "")).unwrap().remove(0);
        assert_eq!(order.directs.unwrap()[1], ["READY 2 send it"]);
        assert_eq!(order.steps["go on"], ["press tab"]);
        assert_eq!(ms([order.listens.nth(3)]), [600]);
    }

    #[test]
    fn a_piece_lasts_as_long_as_its_words_or_as_it_says() {
        let order = Order {
            say: ["Open the mail", "now"].map(String::from).into(),
            pace: 300,
            ..Order::default()
        };
        assert_eq!(ms([order.lasts(0), order.lasts(1)]), [900, 300]);
        let order = Order {
            ms: Some(vec![1500, 200]),
            ..order
        };
        assert_eq!(ms([order.lasts(0), order.lasts(1)]), [1500, 200]);
    }

    #[test]
    fn the_last_of_a_list_of_times_goes_on() {
        let times: Times = serde_json::from_str("[1400, 600]").unwrap();
        assert_eq!(ms((0..4).map(|nth| times.nth(nth))), [1400, 600, 600, 600]);
    }

    #[test]
    fn a_wrong_file_says_where_and_what() {
        let good = r#"{"id": "a", "say": ["Go on"], "does": [[]]}"#;
        for (line, why) in [
            (r#"{"id": "b""#, "EOF while parsing an object, before letter 10"),
            (
                r#"{"id": "b", "thinks": "long"}"#,
                "a number of milliseconds, or a list of them, before letter 29",
            ),
            (r#"{"say": ["Go on"], "does": [[]]}"#, "it has no id"),
            (r#"{"id": "b"}"#, "say has no piece"),
            (
                r#"{"id": "b", "say": [" "], "does": [[]]}"#,
                "a piece of say has no words",
            ),
            (
                r#"{"id": "b", "say": ["Go", "on"], "does": [[], []]}"#,
                "pauses has 0, and between the pieces of say are 1",
            ),
            (
                r#"{"id": "b", "say": ["Go", "on"], "pauses": [9], "does": [[]]}"#,
                "does has 1 lists, and say has 2 pieces",
            ),
            (
                r#"{"id": "b", "say": ["Go"], "does": [[]], "ms": [1, 2]}"#,
                "ms has 2, and say has 1 pieces",
            ),
            (
                r#"{"id": "b", "say": ["Go"], "does": [[]], "writes": []}"#,
                "a list of times is empty",
            ),
            (
                r#"{"id": "b", "say": ["Go"], "does": [[]], "directs": []}"#,
                "directs has 0 lists, and say has 1 pieces",
            ),
            (
                r#"{"id": "b", "say": ["Go"], "does": [[]], "directs": [["LATER 1 go"]]}"#,
                "no Director writes such a line: LATER 1 go",
            ),
        ] {
            let told = read("orders/mine.jsonl", &format!("{good}\n\n{line}\n")).unwrap_err();
            assert_eq!(told, format!("orders/mine.jsonl, line 3: {why}"));
        }
    }

    #[test]
    fn who_types_makes_no_pauses() {
        let line = r#"{"id": "a", "say": ["Go", "on"], "does": [[], []], "typed": true}"#;
        assert!(read("a file", line).unwrap()[0].typed);
    }
}

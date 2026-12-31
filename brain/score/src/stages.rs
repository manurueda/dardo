//! Where the time of an order goes, from what happened: when each part of it was there, counted
//! from the last thing that they said, and how much of all that was Dardo's own.

use std::fmt::{self, Display, Formatter};

use crate::director;
use crate::happened::{Happened, Moment, What};
use crate::order::{DONE, LOOKS, Order};

/// In milliseconds after their last sound, or after they typed it. `None`: that did not come.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stages {
    /// What they said last is text. Only for whoever [notes](crate::Player::notes_words) that.
    pub words: Option<u64>,
    /// Whoever keeps the list was asked for whom it is.
    pub director: Option<u64>,
    /// That one's first line was there.
    pub directed: Option<u64>,
    /// Claude was asked with these words, in a question that it answered.
    pub asked: Option<u64>,
    /// The first letters of that answer.
    pub letters: Option<u64>,
    /// The first line ran, for whatever they had asked before that.
    pub press: Option<u64>,
    /// The last line of what they said last ran.
    pub last_press: Option<u64>,
    /// All of it was over.
    pub over: u64,
    /// So much of it nobody waited for Claude, nor for a line on the computer.
    pub own: u64,
    /// Questions to Claude since they had begun, of either kind.
    pub asks: usize,
}

/// From when until when Claude, or the computer, was at work.
type Span = (u64, u64);

impl Stages {
    pub const NAMES: [&str; 10] = [
        "words",
        "director",
        "directed",
        "asked",
        "letters",
        "press",
        "last_press",
        "over",
        "own",
        "asks",
    ];

    pub fn of(order: &Order, happened: &Happened) -> Stages {
        let all = &happened.all;
        let ends = |moment: &&Moment| matches!(moment.what, What::Quiet | What::Types(_));
        let since = all.iter().rfind(ends).map_or(0, |moment| moment.at);
        let after = || all.iter().filter(move |moment| moment.at >= since);
        let first = |is_it: &dyn Fn(&What) -> bool| {
            let moment = after().find(|moment| is_it(&moment.what));
            moment.map(|moment| moment.at - since)
        };

        let questions = questions(all);
        let said = order.say.last().map_or("", |words| words.trim());
        let answered = questions.iter().find(|question| {
            question.asked >= since && !question.directs && question.letters.is_some() && question.text.contains(said)
        });
        let is_over = |moment: &&Moment| matches!(moment.what, What::IsOver { .. });
        let last = all.iter().rfind(is_over).or(all.last());
        let over = last.map_or(since, |moment| moment.at).max(since);

        let mut busy: Vec<Span> = questions
            .iter()
            .map(|question| (question.asked, question.over))
            .collect();
        busy.extend(
            happened
                .lines()
                .map(|(at, ran)| (at, ran.came.as_ref().map_or(over, |(came, _)| *came))),
        );

        let lines = order.does.last().into_iter().flatten();
        let lines = lines.filter(|line| *line != LOOKS && !line.starts_with(DONE));
        let its_last = lines.last();
        let runs = |what: &What| matches!(what, What::Runs(_));
        Stages {
            words: first(&|what| matches!(what, What::Hears(_))),
            director: questions
                .iter()
                .find(|question| question.directs && question.asked >= since)
                .map(|question| question.asked - since),
            directed: first(&|what| matches!(what, What::Directs(_))),
            asked: answered.map(|question| question.asked - since),
            letters: answered.and_then(|question| Some(question.letters? - since)),
            press: first(&runs),
            last_press: first(&|what| matches!(what, What::Runs(ran) if Some(&ran.as_written()) == its_last)),
            over: over - since,
            own: (over - since) - covered(busy, (since, over)),
            asks: questions.len(),
        }
    }

    /// One for each of [`Stages::NAMES`], empty where nothing came.
    pub fn values(&self) -> [String; 10] {
        let text = |at: Option<u64>| at.map(|at| at.to_string()).unwrap_or_default();
        [
            text(self.words),
            text(self.director),
            text(self.directed),
            text(self.asked),
            text(self.letters),
            text(self.press),
            text(self.last_press),
            self.over.to_string(),
            self.own.to_string(),
            self.asks.to_string(),
        ]
    }
}

/// A row of a table that a person reads.
impl Display for Stages {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.values().iter().try_for_each(|value| {
            let value = if value.is_empty() { "-" } else { value };
            write!(f, "{value:>11}")
        })
    }
}

struct Question<'a> {
    text: &'a str,
    directs: bool,
    asked: u64,
    letters: Option<u64>,
    over: u64,
}

fn questions(all: &[Moment]) -> Vec<Question<'_>> {
    let mut questions = vec![];
    for moment in all {
        match &moment.what {
            What::Asks(asked) => questions.push(Question {
                text: &asked.text,
                directs: director::is_it(&asked.instructions),
                asked: moment.at,
                letters: None,
                over: u64::MAX,
            }),
            What::Writes(nth) => {
                if let Some(question) = questions.get_mut(*nth) {
                    question.letters = Some(moment.at);
                }
            }
            What::Answered(nth) | What::Fails(nth) | What::Dropped { question: nth, .. } => {
                if let Some(question) = questions.get_mut(*nth) {
                    question.over = moment.at;
                }
            }
            _ => {}
        }
    }
    questions
}

/// How much of `whole` lies in any of them.
fn covered(mut spans: Vec<Span>, whole: Span) -> u64 {
    spans.sort_unstable();
    let (mut until, mut covered) = (whole.0, 0);
    for (from, to) in spans {
        let (from, to) = (from.max(until), to.min(whole.1));
        if to > from {
            covered += to - from;
            until = to;
        }
    }
    covered
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::happened::{Question as Asked, Ran};

    fn asks(who: &str, text: &str) -> What {
        What::Asks(Asked {
            who: who.into(),
            instructions: String::new(),
            text: text.into(),
            pictures: 0,
        })
    }

    fn runs(line: &str, came: u64) -> What {
        What::Runs(Ran {
            came: Some((came, Ok(()))),
            ..Ran::of(line)
        })
    }

    #[test]
    fn what_nobody_works_for_is_dardos_own() {
        let order = Order {
            say: vec!["Open the calendar.".into()],
            does: vec![vec!["open \"Calendar\"".into(), "press down".into(), "DONE".into()]],
            ..Order::default()
        };
        let all = [
            (0, What::Says("Open the calendar.".into())),
            // Too soon: they had not finished.
            (900, asks("Live", "Open the")),
            (1000, What::Quiet),
            (1050, What::Dropped { question: 0, lines: 0 }),
            (1120, What::Hears("Open the calendar.".into())),
            (1150, asks("Live", "[the user said] Open the calendar.")),
            (2150, What::Writes(1)),
            (2160, runs("open \"Calendar\"", 2260)),
            (2300, What::Answered(1)),
            (2500, runs("press down", 2510)),
            (
                2600,
                What::IsOver {
                    said: String::new(),
                    how: dardo_protocol::brain::End::Done,
                    why: None,
                },
            ),
        ];
        let all = all.into_iter().map(|(at, what)| Moment { at, what }).collect();
        let happened = Happened { id: "it".into(), all };
        let stages = Stages::of(&order, &happened);
        // 1050 to 1150, 2300 to 2500 and 2510 to 2600.
        let own = 100 + 200 + 90;
        let expected = Stages {
            words: Some(120),
            asked: Some(150),
            letters: Some(1150),
            press: Some(1160),
            last_press: Some(1500),
            over: 1600,
            own,
            asks: 2,
            ..Stages::default()
        };
        assert_eq!(stages, expected);
        let row = "        120          -          -        150       1150       1160       1500       1600        390          2";
        assert_eq!(stages.to_string(), row);
    }
}

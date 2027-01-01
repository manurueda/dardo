//! What came of one order, moment after moment, as data and as text for whoever compares it with another play. Only
//! what is the same in every run is in it: no number of a session, no date, no path and no name of a computer.

use std::fmt::{self, Display, Formatter};

use dardo_lines::quote;
use dardo_protocol::brain::End;
use dardo_undo::Taken;
use serde::Serialize;
use serde_json::json;

use crate::mac::Effect;

#[derive(Debug, Clone, PartialEq)]
pub struct Happened {
    /// Of the order.
    pub id: String,
    pub all: Vec<Moment>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    /// In milliseconds since the first sound of the order, or since it was typed.
    pub at: u64,
    pub what: What,
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// They begin to say this.
    Says(String),
    /// They have said it.
    Quiet,
    Types(String),
    /// Dardo holds that they have finished, and that they said this. Only for a play that
    /// [notes](crate::Player::notes_words) it.
    Hears(String),
    Asks(Question),
    /// Whoever was asked last got the rest of a sentence, and nobody has told it this beginning.
    Misses(String),
    /// The first letters of an answer are there. It is the one to the question with this number: the first one of the
    /// order has 0.
    Writes(usize),
    /// Whoever keeps the list has written this line.
    Directs(String),
    /// All of that answer was read.
    Answered(usize),
    /// No more of that answer comes, for whoever writes it cannot go on.
    Fails(usize),
    /// Nobody wants the rest of that answer, of which there were so many lines.
    Dropped {
        question: usize,
        lines: usize,
    },
    Runs(Ran),
    /// What these lines did goes back, by their numbers: the first one of the order has 0. `became`: each thing that
    /// they had changed. It is as before when it is `Back`.
    PutsBack {
        lines: Vec<usize>,
        became: Vec<Taken<usize>>,
    },
    /// They are asked whether that may be done. `by_itself`: they only hear of it, and it is unless they stop it.
    IsAsked {
        about: String,
        by_itself: bool,
    },
    /// It may.
    LetsItGo,
    IsTold(String),
    /// What they had `said` until then is over.
    IsOver {
        said: String,
        how: End,
        why: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    /// Live, or the name of the model.
    pub who: String,
    /// What it was told before its first question.
    pub instructions: String,
    pub text: String,
    pub pictures: usize,
}

/// A line that the app got.
#[derive(Debug, Clone, PartialEq)]
pub struct Ran {
    pub line: String,
    /// The name of what it was done to, if it was done to something.
    pub on: Option<String>,
    /// What came of it that nobody takes back.
    pub effects: Vec<Effect>,
    /// When it was over, and why it did not work, if it did not. `None`: it was broken off.
    pub came: Option<(u64, Result<(), String>)>,
    /// So many milliseconds it lasts when nobody breaks it off.
    pub takes: u64,
}

impl Ran {
    /// It has just begun.
    pub fn of(line: &str) -> Ran {
        Ran {
            line: line.into(),
            on: None,
            effects: vec![],
            came: None,
            takes: 0,
        }
    }

    /// As an order has it: `click @"Send"`, wherever that was, and `scroll 160 100 down`, however far.
    pub fn as_written(&self) -> String {
        let words: Vec<&str> = self.line.split(' ').collect();
        match (&words[..], &self.on) {
            (["click", ..], Some(name)) => format!("click @{}", quote(name)),
            (["scroll", x, y, "0", by], _) => {
                let to = if by.starts_with('-') { "up" } else { "down" };
                format!("scroll {x} {y} {to}")
            }
            _ => self.line.clone(),
        }
    }
}

impl Happened {
    /// The lines that the app got, each with the moment in which it began.
    pub fn lines(&self) -> impl Iterator<Item = (u64, &Ran)> {
        self.all.iter().filter_map(|moment| match &moment.what {
            What::Runs(ran) => Some((moment.at, ran)),
            _ => None,
        })
    }

    /// Who was asked that.
    fn who(&self, question: usize) -> &str {
        let asks = |moment: &Moment| matches!(moment.what, What::Asks(_));
        let moment = self.all.iter().filter(|moment| asks(moment)).nth(question);
        match moment.map(|moment| &moment.what) {
            Some(What::Asks(question)) => &question.who,
            _ => "somebody",
        }
    }

    /// The line with this number.
    fn ran(&self, line: usize) -> &str {
        let ran = |moment: &Moment| matches!(moment.what, What::Runs(_));
        let moment = self.all.iter().filter(|moment| ran(moment)).nth(line);
        match moment.map(|moment| &moment.what) {
            Some(What::Runs(ran)) => &ran.line,
            _ => "a line",
        }
    }

    fn line(&self, what: &What) -> String {
        match what {
            What::Says(words) => format!("they say {}", quote(words)),
            What::Quiet => "quiet".into(),
            What::Types(words) => format!("they type {}", quote(words)),
            What::Hears(words) => format!("the words are {}", quote(words)),
            What::Asks(question) => question.to_string(),
            What::Misses(half) => format!("and nobody has told it how that began: {}", quote(half)),
            What::Writes(question) => format!("{} writes", self.who(*question)),
            What::Directs(line) => format!("it writes {line}"),
            What::Answered(question) => format!("{} has written all", self.who(*question)),
            What::Fails(question) => format!("{} fails", self.who(*question)),
            What::Dropped { question, lines } => {
                format!("{} is dropped after {}", self.who(*question), count(*lines, "line"))
            }
            What::Runs(ran) => ran.to_string(),
            What::PutsBack { lines, became } => {
                let lines: Vec<&str> = lines.iter().map(|line| self.ran(*line)).collect();
                let became = became
                    .iter()
                    .map(|thing| format!("{} {}", word(thing.what), word(thing.became)));
                let became = became.collect::<Vec<_>>().join(", ");
                let became = if became.is_empty() {
                    "nothing was changed"
                } else {
                    &became
                };
                format!("puts back {}: {became}", lines.join(" and "))
            }
            What::IsAsked {
                about,
                by_itself: false,
            } => format!("they are asked {}", quote(about)),
            What::IsAsked { about, by_itself: true } => format!("they hear what comes {}", quote(about)),
            What::LetsItGo => "they let it go".into(),
            What::IsTold(words) => format!("they are told {}", quote(words)),
            What::IsOver { said, how, why } => {
                let because = why.iter().map(|why| format!(", because {}", quote(why)));
                format!("over, {}: {}{}", word(*how), quote(said), because.collect::<String>())
            }
        }
    }
}

impl Display for Happened {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "== {}", self.id)?;
        for Moment { at, what } in &self.all {
            writeln!(f, "{at:>6} {}", self.line(what))?;
        }
        Ok(())
    }
}

/// The text whole. Instructions are long and change on purpose, so of them it says only whether they are others.
impl Display for Question {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Question {
            who,
            instructions,
            text,
            pictures,
        } = self;
        let (letters, hash) = (instructions.chars().count(), hash(instructions));
        let pictures = count(*pictures, "picture");
        write!(
            f,
            "asks {who} ({letters} letters of instructions {hash:016x}, {pictures})"
        )?;
        text.lines().try_for_each(|line| match line {
            "" => write!(f, "\n       |"),
            _ => write!(f, "\n       | {line}"),
        })
    }
}

impl Display for Ran {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "runs {}", self.line)?;
        if let Some(on) = &self.on {
            write!(f, " on {}", quote(on))?;
        }
        match &self.came {
            None => write!(f, ": broken off")?,
            Some((_, Ok(()))) => write!(f, ": ok")?,
            Some((_, Err(why))) => write!(f, ": {why}")?,
        }
        self.effects.iter().try_for_each(|effect| write!(f, ", {effect}"))
    }
}

fn count(n: usize, what: &str) -> String {
    match n {
        0 => format!("no {what}"),
        1 => format!("1 {what}"),
        _ => format!("{n} {what}s"),
    }
}

/// As the brain and the app say it to each other: `went on`.
fn word(what: impl Serialize) -> String {
    json!(what).as_str().unwrap_or_default().to_owned()
}

/// FNV-1a: the same on every computer and with every compiler.
fn hash(text: &str) -> u64 {
    let mix = |hash: u64, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    text.bytes().fold(0xcbf2_9ce4_8422_2325, mix)
}

#[cfg(test)]
mod tests {
    use dardo_undo::{Became, Thing};

    use super::*;

    #[test]
    fn a_stranger_can_read_what_came() {
        let asks = |text: &str, pictures| {
            What::Asks(Question {
                who: "Live".into(),
                instructions: "Be brief.".into(),
                text: text.into(),
                pictures,
            })
        };
        let ran = Ran {
            on: Some("Send".into()),
            effects: vec![Effect::Sends],
            came: Some((1950, Ok(()))),
            ..Ran::of("click 20 40")
        };
        let failed = Ran {
            came: Some((2100, Err("no_tab".into()))),
            ..Ran::of("tab \"Bread\"")
        };
        let said = "Send it, please";
        let is_over = |how, why: Option<&str>| What::IsOver {
            said: said.into(),
            how,
            why: why.map(String::from),
        };
        let puts_back = |lines: Vec<usize>, became: &[(Thing, Became)]| What::PutsBack {
            became: became
                .iter()
                .map(|&(what, became)| Taken {
                    lines: lines.clone(),
                    what,
                    became,
                })
                .collect(),
            lines,
        };
        let is_asked = |by_itself| What::IsAsked {
            about: "Send it?".into(),
            by_itself,
        };
        let all = [
            (0, What::Says(said.into())),
            (1020, What::Quiet),
            (1170, asks("[the user said] Send it", 0)),
            (1200, What::Dropped { question: 0, lines: 0 }),
            (1300, asks("[a note]\n\n[the user said] Send it, please", 1)),
            (1300, What::Misses("Send".into())),
            (1700, What::Writes(1)),
            (1750, is_asked(false)),
            (1800, What::LetsItGo),
            (1850, What::Runs(ran)),
            (2000, What::Runs(failed)),
            (2100, What::Runs(Ran::of("press tab"))),
            (
                2100,
                puts_back(
                    vec![1, 2],
                    &[(Thing::Front, Became::Back), (Thing::Field, Became::Yours)],
                ),
            ),
            (2100, puts_back(vec![0], &[])),
            (2100, is_asked(true)),
            (2200, What::Dropped { question: 1, lines: 3 }),
            (2200, What::Answered(1)),
            (2250, What::Fails(1)),
            (2300, What::IsTold("It is \"sent\".".into())),
            (2300, What::Types("Go on".into())),
            (2300, is_over(End::WentOn, None)),
            (12300, is_over(End::Failed, Some("nobody answers"))),
        ];
        let happened = Happened {
            id: "sends-it".into(),
            all: all.map(|(at, what)| Moment { at, what }).into(),
        };
        let expected = r#"== sends-it
     0 they say "Send it, please"
  1020 quiet
  1170 asks Live (9 letters of instructions HASH, no picture)
       | [the user said] Send it
  1200 Live is dropped after no line
  1300 asks Live (9 letters of instructions HASH, 1 picture)
       | [a note]
       |
       | [the user said] Send it, please
  1300 and nobody has told it how that began: "Send"
  1700 Live writes
  1750 they are asked "Send it?"
  1800 they let it go
  1850 runs click 20 40 on "Send": ok, sends
  2000 runs tab "Bread": no_tab
  2100 runs press tab: broken off
  2100 puts back tab "Bread" and press tab: front back, field yours
  2100 puts back click 20 40: nothing was changed
  2100 they hear what comes "Send it?"
  2200 Live is dropped after 3 lines
  2200 Live has written all
  2250 Live fails
  2300 they are told "It is \"sent\"."
  2300 they type "Go on"
  2300 over, went on: "Send it, please"
 12300 over, failed: "Send it, please", because "nobody answers"
"#;
        // Nobody works that out by hand.
        let hash = format!("{:016x}", hash("Be brief."));
        assert_eq!(happened.to_string(), expected.replace("HASH", &hash));
    }

    /// The numbers are those of its authors.
    #[test]
    fn the_hash_is_the_one_that_everybody_knows() {
        assert_eq!(hash(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(hash("a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(hash("foobar"), 0x8594_4171_f739_67e8);
    }
}

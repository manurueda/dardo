//! How it went with an order that was worked on while they still talked, so that it
//! can be counted. Numbers, and names that stand in the code: no word of theirs, no
//! name of an app and nothing from the screen.
//!
//! All times are in milliseconds after [`Entry::at`](crate::Entry::at), as in all of
//! an entry. Below 0 is before their last sound. What nobody knows is left out.

use dardo_kernel::Tokens;
use dardo_kernel::noted::Answer;
use serde::{Deserialize, Serialize};

/// Rows of each list. An order is one line, and nobody wants one of a megabyte.
const MOST: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Early {
    /// Each sentence that stands at the end, as they said them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Sentence>,
    /// Each time that they were taken to have finished.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub finished: Vec<Finish>,
    /// Each question to a model.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub asked: Vec<Asked>,
    /// Each line that was carried out, or refused.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Line>,
    /// Each new state of an entry of the list.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<Turned>,
    /// What had to wait.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<Held>,
    /// Work under way that ended because they said more.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stopped: Vec<Stopped>,
    /// Each text of theirs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<Text>,
    /// What was put back.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub undone: Vec<Undone>,
    /// So many of all these are not here, because the order was too long.
    #[serde(skip_serializing_if = "is_zero")]
    pub left_out: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sentence {
    /// Its first and its last sound.
    pub from: i64,
    pub to: i64,
    /// Its words were there.
    pub known: i64,
    pub letters: u32,
    /// The one before had only seemed to be over.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub goes_on: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finish {
    pub at: i64,
    /// They had not: they went on after all.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub who: String,
    /// So many sentences of theirs that it had not seen yet went with it.
    pub new: u32,
    /// It went out.
    pub at: i64,
    /// The first whole line of the answer was there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<i64>,
    /// Nobody waited for more of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub how: Option<Answer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<Tokens>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub who: String,
    /// The entry of the list that it was for.
    #[serde(rename = "for", skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub verb: String,
    pub from: i64,
    pub to: i64,
    pub ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turned {
    pub id: u32,
    /// The state that it has from then on.
    pub is: String,
    /// The number of the last sentence that it comes from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<u64>,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub id: u32,
    pub why: String,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stopped {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub why: String,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Text {
    pub id: u32,
    /// All of its words stood where they belong.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whole: Option<i64>,
    /// It went out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sent: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Undone {
    pub id: u32,
    /// So many of its lines were put back, and so many could not be.
    pub back: u32,
    pub stuck: u32,
    pub at: i64,
}

impl Early {
    /// As much of it as the record keeps: the first rows of each list, and how
    /// many came after them.
    pub fn cut(mut self) -> Early {
        // All by their names: a new list is not forgotten here.
        let Early {
            said,
            finished,
            asked,
            lines,
            entries,
            held,
            stopped,
            texts,
            undone,
            left_out,
        } = &mut self;
        *left_out += cut(said) + cut(finished) + cut(asked) + cut(lines) + cut(entries);
        *left_out += cut(held) + cut(stopped) + cut(texts) + cut(undone);
        self
    }
}

/// So many were too many.
fn cut<T>(rows: &mut Vec<T>) -> u32 {
    let more = rows.len().saturating_sub(MOST);
    rows.truncate(MOST);
    more as u32
}

fn is_zero(number: &u32) -> bool {
    *number == 0
}

#[cfg(test)]
mod tests {
    use dardo_protocol::brain::Order;

    use super::*;
    use crate::{By, Did, End, Entry, Times};

    /// They wanted their notes, and a mail about a train to which they added
    /// something after a pause.
    const LINE: &str = concat!(
        r#"{"at":"2026-12-26T09:20:11.500+01:00","#,
        r#""said":"Open my notes. Write to Ada that the train is late and that I walk.","by":"voice","#,
        r#""did":[{"line":"open \"Notes\"","how":"ok","ms":-5600}],"ended":"done","#,
        r#""ms":{"words":-7120,"request":-7120,"action":-5600,"end":2400},"#,
        r#""early":{"said":[{"from":-9100,"to":-7300,"known":-7120,"letters":14},"#,
        r#"{"from":-5200,"to":-2600,"known":-2450,"letters":36},"#,
        r#"{"from":-1800,"to":0,"known":160,"letters":16,"goes_on":true}],"#,
        r#""finished":[{"at":-2100,"not":true},{"at":500}],"#,
        r#""asked":[{"who":"director","new":1,"at":-7120,"line":-6300,"end":-6200,"how":"used","#,
        r#""tokens":{"input":5000,"cached":4000,"output":60,"microdollars":5000,"unpriced":0}},"#,
        r#"{"who":"director","new":1,"at":-2450,"end":-1800,"how":"thrown away"},"#,
        r#"{"who":"reader","new":0,"at":900}],"#,
        r#""lines":[{"who":"operator 1","for":1,"verb":"open","from":-6000,"to":-5600,"ok":true},"#,
        r#"{"who":"quick","verb":"press","from":700,"to":740,"ok":false}],"#,
        r#""entries":[{"id":1,"is":"now","from":7,"at":-6300},{"id":2,"is":"done","at":2380}],"#,
        r#""held":[{"id":2,"why":"sends","at":-1200}],"#,
        r#""stopped":[{"id":2,"why":"changed","at":170},{"why":"more","at":180}],"#,
        r#""texts":[{"id":2,"whole":1300,"sent":2380},{"id":4,"whole":1500}],"#,
        r#""undone":[{"id":1,"back":1,"stuck":0,"at":900}]}}"#
    );

    /// Nobody knows yet what came of it.
    fn asked(who: &str, new: u32, at: i64) -> Asked {
        Asked {
            who: who.into(),
            new,
            at,
            line: None,
            end: None,
            how: None,
            tokens: None,
        }
    }

    fn early() -> Early {
        let sentence = |from, to, known, letters| Sentence {
            from,
            to,
            known,
            letters,
            goes_on: false,
        };
        let tokens = Tokens {
            input: 5000,
            cached: 4000,
            output: 60,
            microdollars: 5000,
            unpriced: 0,
        };
        Early {
            said: vec![
                sentence(-9100, -7300, -7120, 14),
                sentence(-5200, -2600, -2450, 36),
                Sentence {
                    goes_on: true,
                    ..sentence(-1800, 0, 160, 16)
                },
            ],
            finished: vec![Finish { at: -2100, not: true }, Finish { at: 500, not: false }],
            asked: vec![
                Asked {
                    line: Some(-6300),
                    end: Some(-6200),
                    how: Some(Answer::Used),
                    tokens: Some(tokens),
                    ..asked("director", 1, -7120)
                },
                Asked {
                    end: Some(-1800),
                    how: Some(Answer::ThrownAway),
                    ..asked("director", 1, -2450)
                },
                asked("reader", 0, 900),
            ],
            lines: vec![
                Line {
                    who: "operator 1".into(),
                    id: Some(1),
                    verb: "open".into(),
                    from: -6000,
                    to: -5600,
                    ok: true,
                },
                Line {
                    who: "quick".into(),
                    id: None,
                    verb: "press".into(),
                    from: 700,
                    to: 740,
                    ok: false,
                },
            ],
            entries: vec![
                Turned {
                    id: 1,
                    is: "now".into(),
                    from: Some(7),
                    at: -6300,
                },
                Turned {
                    id: 2,
                    is: "done".into(),
                    from: None,
                    at: 2380,
                },
            ],
            held: vec![Held {
                id: 2,
                why: "sends".into(),
                at: -1200,
            }],
            stopped: vec![
                Stopped {
                    id: Some(2),
                    why: "changed".into(),
                    at: 170,
                },
                Stopped {
                    id: None,
                    why: "more".into(),
                    at: 180,
                },
            ],
            texts: vec![
                Text {
                    id: 2,
                    whole: Some(1300),
                    sent: Some(2380),
                },
                Text {
                    id: 4,
                    whole: Some(1500),
                    sent: None,
                },
            ],
            undone: vec![Undone {
                id: 1,
                back: 1,
                stuck: 0,
                at: 900,
            }],
            left_out: 0,
        }
    }

    fn entry() -> Entry {
        Entry {
            at: "2026-12-26T09:20:11.500+01:00".parse().unwrap(),
            said: "Open my notes. Write to Ada that the train is late and that I walk.".into(),
            by: By::Voice,
            who: None,
            app: None,
            did: vec![Did::ran("open \"Notes\"", None, -5600)],
            ended: End::Done,
            why: None,
            ms: Times {
                words: Some(-7120),
                request: Some(-7120),
                action: Some(-5600),
                end: 2400,
                ..Times::default()
            },
            talk_ms: None,
            changed: None,
            early: Some(early()),
        }
    }

    #[test]
    fn an_order_that_began_early_is_one_line_too() {
        assert_eq!(serde_json::to_string(&entry()).unwrap(), LINE);
        assert_eq!(serde_json::from_str::<Entry>(LINE).unwrap(), entry());
        assert_eq!(entry().tidied(), entry(), "there is no word in it");
    }

    #[test]
    fn an_older_line_has_nothing_of_it_and_stays_as_it_is() {
        let older = r#"{"at":"2026-12-23T00:41:07.123+01:00","said":"next train","by":"typed","did":[],"ended":"done","ms":{"end":7}}"#;
        let read: Entry = serde_json::from_str(older).unwrap();
        assert_eq!(read.early, None);
        assert_eq!(serde_json::to_string(&read).unwrap(), older);
    }

    #[test]
    fn of_an_order_that_is_too_long_the_rest_is_counted() {
        let one = |at| asked("director", 1, at);
        let long = Early {
            asked: (0..500).map(one).collect(),
            ..early()
        };
        let kept = long.cut();
        assert_eq!((kept.asked.len(), kept.left_out), (200, 300));
        assert_eq!(kept.asked[199], one(199), "the first ones are there");
        assert_eq!((&kept.said, &kept.undone), (&early().said, &early().undone));
        assert!(serde_json::to_string(&kept).unwrap().ends_with(r#"],"left_out":300}"#));
        assert_eq!(early().cut(), early(), "that one is short");
    }

    /// Its schema knows no time below 0.
    #[test]
    fn the_app_hears_that_what_was_done_early_was_done_at_once() {
        let order = Order::from(entry());
        assert_eq!((order.did[0].after_ms, order.took_ms), (0, 2400));
        assert!(!serde_json::to_string(&order).unwrap().contains("early"));
        let odd = Times { end: -1, ..entry().ms };
        assert_eq!(Order::from(Entry { ms: odd, ..entry() }).took_ms, 0);
    }
}

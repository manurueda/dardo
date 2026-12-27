//! What is counted of an order: how soon something was done for it, how much was done in vain, and what came before they
//! had finished. Values in, values out.

use std::collections::BTreeSet;

use dardo_lines::Grammar;
use dardo_protocol::brain::End;

use crate::happened::{Happened, Moment, Ran, What};

/// They have finished when they are quiet for so long after their last sound.
const FINISHES: u64 = 500;

/// Times are in milliseconds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Count {
    /// From the first sound until the first line had done something.
    pub first_step: Option<u64>,
    /// From the last sound until the last line had. Below 0 all of it was done while they still talked.
    pub all_done: Option<i64>,
    /// Questions.
    pub asked: usize,
    /// Those of which no line was done and no word told.
    pub thrown_away: usize,
    /// So often work ended of which something was done already, because they went on.
    pub stopped: usize,
    /// The lines that began to do something before they had finished.
    pub early: Vec<String>,
    /// Those of them of which something came that nobody takes back.
    pub too_early: Vec<String>,
}

impl Count {
    pub fn of(happened: &Happened) -> Count {
        let ran = || happened.all.iter().filter_map(line);
        let done = || ran().filter_map(|(_, ran)| did_something(ran));
        let is_early = |(at, _): &(u64, &Ran)| *at < finished(happened);
        let lines = |lines: Vec<(u64, &Ran)>| lines.into_iter().map(|(_, ran)| ran.line.clone()).collect();
        let asks = |moment: &&Moment| matches!(moment.what, What::Asks(_));
        let asked = happened.all.iter().filter(asks).count();
        Count {
            first_step: done().min(),
            all_done: done().max().map(|at| at as i64 - last_sound(happened) as i64),
            asked,
            thrown_away: asked - used(happened).len(),
            stopped: stopped(happened),
            early: lines(ran().filter(is_early).filter(|(_, ran)| acts(ran)).collect()),
            too_early: lines(
                ran()
                    .filter(is_early)
                    .filter(|(_, ran)| !ran.effects.is_empty())
                    .collect(),
            ),
        }
    }
}

fn line(moment: &Moment) -> Option<(u64, &Ran)> {
    match &moment.what {
        What::Runs(ran) => Some((moment.at, ran)),
        _ => None,
    }
}

/// It is not only to show, to say or to point at something.
fn acts(ran: &Ran) -> bool {
    let read = Grammar::default().read(&ran.line).and_then(Result::ok);
    read.is_some_and(|line| line.acts())
}

/// When it had. `None`: it has not.
fn did_something(ran: &Ran) -> Option<u64> {
    match ran.came {
        Some((at, Ok(()))) if acts(ran) => Some(at),
        _ => None,
    }
}

/// What was typed makes none: then it is when they typed it.
fn last_sound(happened: &Happened) -> u64 {
    let sounds = |moment: &&Moment| matches!(moment.what, What::Quiet | What::Types(_));
    happened.all.iter().rfind(sounds).map_or(0, |moment| moment.at)
}

/// Whoever types something has finished with that.
fn finished(happened: &Happened) -> u64 {
    let is_typed = happened.all.iter().any(|moment| matches!(moment.what, What::Types(_)));
    last_sound(happened) + if is_typed { 0 } else { FINISHES }
}

/// The questions to whose answers a line was done or a word told. Until another one writes, all is of the last one.
fn used(happened: &Happened) -> BTreeSet<usize> {
    let mut writes = None;
    let mut used = BTreeSet::new();
    for moment in &happened.all {
        match &moment.what {
            What::Writes(question) => writes = Some(*question),
            What::Dropped { question, .. } if writes == Some(*question) => writes = None,
            What::Runs(ran) if did_something(ran).is_some() => used.extend(writes),
            What::IsTold(_) => used.extend(writes),
            _ => {}
        }
    }
    used
}

/// What they wanted until then ended with that they said more, and a line of it had been done.
fn stopped(happened: &Happened) -> usize {
    let (mut has_begun, mut stopped) = (false, 0);
    for moment in &happened.all {
        match &moment.what {
            What::Runs(ran) => has_begun |= did_something(ran).is_some(),
            What::IsOver { how, .. } => {
                stopped += usize::from(has_begun && *how == End::WentOn);
                has_begun = false;
            }
            _ => {}
        }
    }
    stopped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::happened::Question;
    use crate::mac::Effect;

    fn count(all: impl IntoIterator<Item = (u64, What)>) -> Count {
        let all = all.into_iter().map(|(at, what)| Moment { at, what }).collect();
        Count::of(&Happened { id: "a".into(), all })
    }

    fn says() -> What {
        What::Says("Go on".into())
    }

    fn asks() -> What {
        What::Asks(Question {
            who: "Live".into(),
            instructions: String::new(),
            text: "go on".into(),
            pictures: 0,
        })
    }

    fn told() -> What {
        What::IsTold("It is open.".into())
    }

    fn over(how: End) -> What {
        What::IsOver {
            said: "Go on".into(),
            how,
            why: None,
        }
    }

    /// It is done at that moment.
    fn runs(line: &str, done: u64) -> What {
        What::Runs(Ran {
            came: Some((done, Ok(()))),
            ..Ran::of(line)
        })
    }

    #[test]
    fn the_first_step_is_the_first_line_that_did_something() {
        let failed = What::Runs(Ran {
            came: Some((800, Err("no_tab".into()))),
            ..Ran::of("tab \"Bread\"")
        });
        let all = [
            (0, says()),
            (600, What::Quiet),
            (650, told()),
            (700, failed),
            (800, runs("answer \"It is open.\"", 900)),
            (850, runs("circle 9 9 5", 950)),
            (900, What::Runs(Ran::of("press tab"))),
            (1000, runs("open \"Mail\"", 1100)),
            (1200, runs("press tab", 1300)),
        ];
        assert_eq!(count(all).first_step, Some(1100));
        assert_eq!(count([(0, says()), (600, What::Quiet)]).first_step, None);
    }

    #[test]
    fn all_is_done_so_long_after_the_last_sound() {
        let talk = |last| [(0, says()), (600, What::Quiet), (900, says()), (last, What::Quiet)];
        let line = (2000, runs("press tab", 2100));
        assert_eq!(count(talk(1500).into_iter().chain([line.clone()])).all_done, Some(600));
        assert_eq!(count([line].into_iter().chain(talk(2500))).all_done, Some(-400));
        assert_eq!(count(talk(1500)).all_done, None);
    }

    #[test]
    fn a_question_is_thrown_away_when_nothing_came_of_it() {
        let all = [
            (0, asks()),
            (100, What::Dropped { question: 0, lines: 0 }),
            (100, asks()),
            // That needed no model.
            (150, runs("open \"Mail\"", 160)),
            (200, What::Writes(1)),
            (210, runs("press tab", 220)),
            (230, What::Answered(1)),
            (300, asks()),
            (400, What::Writes(2)),
            (410, What::Answered(2)),
            (420, told()),
            (500, asks()),
            (600, What::Writes(3)),
            (610, What::Dropped { question: 3, lines: 1 }),
            (620, told()),
        ];
        let count = count(all);
        assert_eq!((count.asked, count.thrown_away), (4, 2));
    }

    #[test]
    fn work_is_stopped_when_they_go_on_in_the_middle_of_it() {
        for (how, stopped) in [(End::WentOn, 1), (End::ByVoice, 0), (End::Done, 0)] {
            let all = [(0, runs("press tab", 100)), (200, over(how)), (300, over(End::WentOn))];
            assert_eq!(count(all).stopped, stopped, "{how:?}, and then nothing was done yet");
        }
    }

    #[test]
    fn they_have_finished_half_a_second_after_the_last_sound_of_all() {
        let all = [
            (0, says()),
            (600, What::Quiet),
            (1100, runs("open \"Mail\"", 1200)),
            (1200, runs("answer \"It is open.\"", 1300)),
            (1500, says()),
            (2000, What::Quiet),
            (2499, runs("press tab", 2600)),
            (2500, runs("press space", 2600)),
        ];
        assert_eq!(count(all).early, ["open \"Mail\"", "press tab"]);
        let typed = [(0, What::Types("Go on".into())), (0, runs("press tab", 100))];
        assert!(count(typed).early.is_empty());
    }

    #[test]
    fn too_early_is_what_nobody_takes_back() {
        let sends = |line: &str| {
            What::Runs(Ran {
                effects: vec![Effect::Sends],
                ..Ran::of(line)
            })
        };
        let all = [
            (0, says()),
            (500, What::Quiet),
            (900, runs("press tab", 990)),
            (999, sends("press return")),
            (1000, sends("click 9 9")),
        ];
        assert_eq!(count(all).too_early, ["press return"], "whatever the app said of it");
    }
}

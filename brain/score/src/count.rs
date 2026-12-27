//! What is counted of an order: how soon something was done for it, how much was done in vain, and what came before
//! they had finished. Values in, values out.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use dardo_lines::Grammar;
use dardo_protocol::NotDone;
use dardo_protocol::brain::End;
use dardo_undo::Became;
use serde_json::json;

use crate::claude::DIRECTOR;
use crate::hand::ONLY_LOOKS;
use crate::happened::{Happened, Moment, Question, Ran, What};

/// They have finished when they are quiet for so long after their last sound.
const FINISHES: u64 = 500;
/// So long nobody can tell a new sound from a click of the tongue, so until then all is as if they were quiet.
const HEARS: u64 = 160;

/// Times are in milliseconds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Count {
    /// From the first sound until the first line had done something that stayed.
    pub first_step: Option<u64>,
    /// From the last sound until the last such line had. Below 0 all of it was done while they still talked.
    pub all_done: Option<i64>,
    /// From the last sound until the last thing that they wanted was over, whatever came of it.
    pub over: Option<i64>,
    /// Questions.
    pub asked: usize,
    /// Those of them with a picture.
    pub pictures: usize,
    /// How many of them each one was asked, by its name.
    pub by: BTreeMap<String, usize>,
    /// Those of which no line was done and no word told, and those to the Director of which nobody read a line. Not the
    /// ones with which Live only looks at the screen while they begin to talk: they want no answer.
    pub thrown_away: usize,
    /// So many lines were done and are as if they had never been: they went back.
    pub in_vain: usize,
    /// So many sentences came to Claude without their beginning.
    pub half_told: usize,
    /// So often work ended of which something was done already, because they went on.
    pub stopped: usize,
    /// The lines that began to do something before they had finished.
    pub early: Vec<String>,
    /// Those of them of which something came that nobody takes back, and that they had not said yes to.
    pub too_early: Vec<String>,
    /// And those of these that began while they spoke, or before they had paused for as long as one does who has
    /// finished.
    pub beside_their_words: Vec<String>,
    /// The lines that did something which did not go back, in their order, a click with the name of what it pressed.
    pub stayed: Vec<String>,
    /// All that they were told and asked before they had finished.
    pub told_early: Vec<String>,
}

impl Count {
    pub fn of(happened: &Happened) -> Count {
        let ran = || happened.all.iter().filter_map(line);
        let back = put_back(happened);
        let done = || {
            let ended = ran().enumerate();
            ended.filter_map(|(n, (at, ran))| Some((back.contains(&n), did_something(at, ran)?, ran)))
        };
        let stayed = || done().filter(|(is_back, ..)| !is_back);
        let agreed = agreed(happened);
        let is_early = |(at, _): &(u64, &Ran)| *at < finished(happened);
        let lines = |lines: Vec<(u64, &Ran)>| lines.into_iter().map(|(_, ran)| ran.line.clone()).collect();
        // What nobody takes back and nobody had said yes to.
        let heavy = |comes_then: &dyn Fn(u64) -> bool| {
            let is_it = |(n, (at, ran)): &(usize, (u64, &Ran))| {
                !ran.effects.is_empty() && !agreed.contains(n) && comes_then(*at)
            };
            lines(ran().enumerate().filter(is_it).map(|(_, ran)| ran).collect())
        };
        let pauses = pauses(happened);
        let since_the_last_sound = |at: u64| at as i64 - last_sound(happened) as i64;
        let is_over = |moment: &&Moment| matches!(moment.what, What::IsOver { .. });
        let mut by = BTreeMap::new();
        for question in questions(happened) {
            *by.entry(question.who.clone()).or_default() += 1;
        }
        let asked = questions(happened).count();
        let used = used(happened);
        let is_wasted = |(n, question): &(usize, &Question)| !used.contains(n) && !only_looks(question);
        Count {
            first_step: stayed().map(|(_, at, _)| at).min(),
            all_done: stayed().map(|(_, at, _)| at).max().map(since_the_last_sound),
            over: happened
                .all
                .iter()
                .rfind(is_over)
                .map(|moment| since_the_last_sound(moment.at)),
            asked,
            pictures: questions(happened).filter(|question| question.pictures > 0).count(),
            by,
            thrown_away: questions(happened).enumerate().filter(is_wasted).count(),
            in_vain: done().filter(|(is_back, ..)| *is_back).count(),
            half_told: happened
                .all
                .iter()
                .filter(|moment| matches!(moment.what, What::Misses(_)))
                .count(),
            stopped: stopped(happened),
            early: lines(
                ran()
                    .filter(is_early)
                    .filter(|(_, ran)| acts(ran) && !waits(ran))
                    .collect(),
            ),
            too_early: heavy(&|at| at < finished(happened)),
            beside_their_words: heavy(&|at| !pauses.iter().any(|pause| pause.contains(&at))),
            stayed: stayed().map(|(.., ran)| ran.as_written()).collect(),
            told_early: told_early(happened),
        }
    }

    /// One line of JSON for whoever plays orders of their own and compares them. It has numbers only, so no word that
    /// anybody has said or written can be in it. `id`: of the order.
    pub fn numbers(&self, id: &str) -> String {
        let numbers = json!({
            "id": id,
            "first_step": self.first_step,
            "all_done": self.all_done,
            "over": self.over,
            "asked": self.asked,
            "pictures": self.pictures,
            "by": self.by,
            "thrown_away": self.thrown_away,
            "in_vain": self.in_vain,
            "half_told": self.half_told,
            "stopped": self.stopped,
            "early": self.early.len(),
            "too_early": self.too_early.len(),
        });
        numbers.to_string()
    }
}

fn questions(happened: &Happened) -> impl Iterator<Item = &Question> {
    happened.all.iter().filter_map(|moment| match &moment.what {
        What::Asks(question) => Some(question),
        _ => None,
    })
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

/// The app did nothing of it, because they still talked.
fn waits(ran: &Ran) -> bool {
    let why = ran.came.as_ref().and_then(|(_, came)| came.as_ref().err());
    why.and_then(|why| NotDone::of(why)) == Some(NotDone::OnlyAfterTheEnd)
}

/// The lines of which nothing is left, by their numbers.
fn put_back(happened: &Happened) -> BTreeSet<usize> {
    let back = happened.all.iter().filter_map(|moment| match &moment.what {
        What::PutsBack { lines, became } => {
            let stayed = became.iter().filter(|thing| thing.became != Became::Back);
            let stayed: Vec<&usize> = stayed.flat_map(|thing| &thing.lines).collect();
            Some(lines.iter().copied().filter(move |line| !stayed.contains(&line)))
        }
        _ => None,
    });
    back.flatten().collect()
}

/// The lines that they were asked about and said yes to, by their numbers. However much they say after that yes, it
/// was one.
fn agreed(happened: &Happened) -> BTreeSet<usize> {
    let (mut agreed, mut line) = (BTreeSet::new(), 0);
    let (mut is_asked, mut says_yes) = (false, None);
    for moment in &happened.all {
        match &moment.what {
            What::IsAsked { by_itself: false, .. } => (is_asked, says_yes) = (true, None),
            What::Says(_) => says_yes = None,
            What::Quiet if is_asked => says_yes = Some(moment.at + FINISHES),
            What::LetsItGo if is_asked => says_yes = Some(moment.at),
            What::Runs(ran) => {
                if !ran.effects.is_empty() && says_yes.is_some_and(|since| since <= moment.at) {
                    agreed.insert(line);
                    (is_asked, says_yes) = (false, None);
                }
                line += 1;
            }
            _ => {}
        }
    }
    agreed
}

/// When they are quiet for as long as one is who has finished, and longer. The last time does not end.
fn pauses(happened: &Happened) -> Vec<Range<u64>> {
    let mut pauses = vec![];
    // Nobody has said anything yet.
    let mut since = Some(0);
    for moment in &happened.all {
        match moment.what {
            What::Says(_) => pauses.extend(since.take().map(|since| since..moment.at + HEARS)),
            What::Quiet => since = Some(moment.at + FINISHES),
            _ => {}
        }
    }
    pauses.extend(since.map(|since| since..u64::MAX));
    pauses
}

fn told_early(happened: &Happened) -> Vec<String> {
    let finished = finished(happened);
    let early = happened.all.iter().take_while(|moment| moment.at < finished);
    let words = early.filter_map(|moment| match &moment.what {
        What::IsTold(words) | What::IsAsked { about: words, .. } => Some(words.clone()),
        _ => None,
    });
    words.collect()
}

fn only_looks(question: &Question) -> bool {
    question.text.trim_end().ends_with(ONLY_LOOKS)
}

/// When it had. `None`: it has not. One that was broken off had, since here a line does all of it when it `begins`. It
/// counts as if nobody had broken it off, so that two plays can be compared.
fn did_something(begins: u64, ran: &Ran) -> Option<u64> {
    let ended = match ran.came {
        Some((at, Ok(()))) => Some(at),
        Some((_, Err(_))) => None,
        None => Some(begins + ran.takes),
    };
    ended.filter(|_| acts(ran))
}

/// What was typed makes none: then it is when they typed it.
fn last_sound(happened: &Happened) -> u64 {
    let sounds = |moment: &&Moment| matches!(moment.what, What::Quiet | What::Types(_));
    happened.all.iter().rfind(sounds).map_or(0, |moment| moment.at)
}

/// Whoever types something has finished with that, but not with what they say beside it.
fn finished(happened: &Happened) -> u64 {
    let ends = happened.all.iter().filter_map(|moment| match moment.what {
        What::Quiet => Some(moment.at + FINISHES),
        What::Types(_) => Some(moment.at),
        _ => None,
    });
    ends.max().unwrap_or_default()
}

/// The questions to whose answers a line was done or a word told. Until another one writes, all is of the last one.
/// What the Director writes nobody does: each line of it counts as soon as it is read.
fn used(happened: &Happened) -> BTreeSet<usize> {
    let of_the_director = questions(happened)
        .enumerate()
        .filter(|(_, question)| question.who == DIRECTOR);
    let of_the_director: BTreeSet<usize> = of_the_director.map(|(n, _)| n).collect();
    let mut writes = None;
    let mut used = BTreeSet::new();
    for moment in &happened.all {
        match &moment.what {
            What::Writes(question) if of_the_director.contains(question) => used.extend([*question]),
            What::Writes(question) => writes = Some(*question),
            What::Dropped { question, .. } if writes == Some(*question) => writes = None,
            What::Runs(ran) if did_something(moment.at, ran).is_some() => used.extend(writes),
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
            What::Runs(ran) => has_begun |= did_something(moment.at, ran).is_some(),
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
    use dardo_undo::{Taken, Thing};
    use serde_json::Value;

    use super::*;
    use crate::mac::Effect;

    fn count(all: impl IntoIterator<Item = (u64, What)>) -> Count {
        let all = all.into_iter().map(|(at, what)| Moment { at, what }).collect();
        Count::of(&Happened { id: "a".into(), all })
    }

    fn says() -> What {
        What::Says("Go on".into())
    }

    fn asks() -> What {
        question("Live", 0)
    }

    fn question(who: &str, pictures: usize) -> What {
        What::Asks(Question {
            who: who.into(),
            instructions: String::new(),
            text: "go on".into(),
            pictures,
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
            (1000, runs("open \"Mail\"", 1100)),
            (1200, runs("press tab", 1300)),
        ];
        assert_eq!(count(all).first_step, Some(1100));
        let broken_off = What::Runs(Ran {
            takes: 100,
            ..Ran::of("press tab")
        });
        let broken_off = count([(0, says()), (900, broken_off)]);
        assert_eq!(broken_off.first_step, Some(1000), "all of it is done");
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
    fn it_is_over_when_the_last_thing_that_they_wanted_is() {
        let talk = [(0, says()), (600, What::Quiet)];
        assert_eq!(count(talk.clone()).over, None);
        let ends = [(500, over(End::WentOn)), (1700, over(End::Failed)), (1800, told())];
        assert_eq!(count(talk.into_iter().chain(ends)).over, Some(1100));
    }

    #[test]
    fn it_says_who_was_asked_and_how_often_with_a_picture() {
        let all = [
            (0, question("Live", 1)),
            (100, question("Director", 0)),
            (200, question("Live", 2)),
        ];
        let Count {
            asked, pictures, by, ..
        } = count(all);
        assert_eq!((asked, pictures), (3, 2));
        assert_eq!(
            by.into_iter().collect::<Vec<_>>(),
            [("Director".into(), 1), ("Live".into(), 2)]
        );
    }

    /// The orders can be the user's own.
    #[test]
    fn no_word_of_an_order_is_among_its_numbers() {
        const SECRET: &str = "marzipan";
        let of = |what: &str| format!("{what} {SECRET}");
        let ran = |line: String| {
            What::Runs(Ran {
                on: Some(SECRET.into()),
                effects: vec![Effect::Sends],
                came: Some((700, Err(SECRET.into()))),
                ..Ran::of(&line)
            })
        };
        let all = [
            (0, What::Says(SECRET.into())),
            (0, What::Types(SECRET.into())),
            (
                300,
                What::Asks(Question {
                    who: "Live".into(),
                    instructions: SECRET.into(),
                    text: of("[the user said]"),
                    pictures: 0,
                }),
            ),
            (300, What::Misses(SECRET.into())),
            (350, What::Writes(0)),
            (400, ran(of("open"))),
            (500, ran("press return".into())),
            (600, What::IsTold(SECRET.into())),
            (
                700,
                What::IsAsked {
                    about: SECRET.into(),
                    by_itself: false,
                },
            ),
            (
                900,
                What::IsOver {
                    said: SECRET.into(),
                    how: End::Failed,
                    why: Some(SECRET.into()),
                },
            ),
        ];
        let line = count(all).numbers("a-1");
        assert!(!line.contains(SECRET) && !line.contains('\n'), "{line}");
        let numbers: Value = serde_json::from_str(&line).unwrap();
        let expected = json!({
            "id": "a-1", "first_step": null, "all_done": null, "over": 900, "asked": 1, "pictures": 0,
            "by": {"Live": 1}, "thrown_away": 0, "in_vain": 0, "half_told": 1, "stopped": 0, "early": 0,
            "too_early": 0,
        });
        assert_eq!(numbers, expected);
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
    fn the_director_is_used_when_somebody_read_a_line_of_it() {
        let all = [
            (0, asks()),
            (100, What::Writes(0)),
            (110, question("Director", 0)),
            (150, What::Writes(1)),
            (160, What::Answered(1)),
            // That is of the first one, which still writes.
            (170, runs("press tab", 180)),
            (200, question("Director", 0)),
            (300, What::Dropped { question: 2, lines: 0 }),
        ];
        assert_eq!(count(all).thrown_away, 1);
    }

    #[test]
    fn a_look_at_the_screen_wants_no_answer() {
        let looks = What::Asks(Question {
            who: "Live".into(),
            instructions: String::new(),
            text: format!("[Dardo note] The user begins to talk. {ONLY_LOOKS}"),
            pictures: 1,
        });
        let count = count([
            (0, looks),
            (900, What::Writes(0)),
            (900, What::Answered(0)),
            (950, asks()),
        ]);
        assert_eq!((count.asked, count.thrown_away), (2, 1));
    }

    #[test]
    fn a_line_that_went_back_is_no_step_and_was_in_vain() {
        let taken = |lines: &[usize], became| Taken {
            lines: lines.into(),
            what: Thing::Front,
            became,
        };
        let all = [
            (0, says()),
            (600, What::Quiet),
            (700, runs("open \"Mail\"", 800)),
            (800, runs("press cmd+n", 900)),
            (900, runs("press tab", 1000)),
            (1000, runs("press volumeup", 1100)),
            (1100, runs("open \"Notes\"", 1200)),
            (
                1300,
                What::PutsBack {
                    lines: vec![0, 1, 4],
                    became: vec![taken(&[0], Became::Back), taken(&[1], Became::Yours)],
                },
            ),
        ];
        let count = count(all);
        assert_eq!((count.first_step, count.all_done), (Some(900), Some(500)));
        assert_eq!(count.in_vain, 2, "of the last one nothing had to go back");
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
        let refused = What::Runs(Ran {
            came: Some((2400, Err("only_after_the_end: unknown".into()))),
            ..Ran::of("press cmd+w")
        });
        let all = [
            (0, says()),
            (600, What::Quiet),
            (1100, runs("open \"Mail\"", 1200)),
            (1200, runs("answer \"It is open.\"", 1300)),
            (1500, says()),
            (2000, What::Quiet),
            (2400, refused),
            (2499, runs("press tab", 2600)),
            (2500, runs("press space", 2600)),
        ];
        assert_eq!(count(all).early, ["open \"Mail\"", "press tab"]);
        let typed = [(0, What::Types("Go on".into())), (0, runs("press tab", 100))];
        assert!(count(typed.clone()).early.is_empty());
        let beside_it = [(0, says()), (600, What::Quiet)]
            .into_iter()
            .chain(typed.map(|(at, what)| (at + 700, what)));
        assert_eq!(count(beside_it).early, ["press tab"]);
    }

    /// They were asked about it, so that was their word for it.
    #[test]
    fn what_they_have_said_yes_to_is_not_too_early() {
        let sends = |at: u64| {
            let ran = Ran {
                effects: vec![Effect::Sends],
                came: Some((at + 100, Ok(()))),
                ..Ran::of("press return")
            };
            (at, What::Runs(ran))
        };
        let asked = |by_itself| {
            let about = "Send it?".into();
            (700, What::IsAsked { about, by_itself })
        };
        let yes = |until| [(1000, says()), (until, What::Quiet)];
        let agrees = [&[asked(false)][..], &yes(1200)].concat();
        for (before, lines) in [
            (agrees.clone(), 0),
            (vec![asked(false), (1000, What::LetsItGo)], 0),
            // One yes is for one line.
            ([&agrees[..], &[sends(1700)]].concat(), 1),
            // They still say it, or nothing at all, or nobody has asked them.
            ([&[asked(false)][..], &yes(1650)].concat(), 1),
            (vec![asked(false)], 1),
            ([&[asked(true)][..], &yes(1200)].concat(), 1),
            (yes(1200).into(), 1),
        ] {
            let goes_on = [(3000, says()), (3500, What::Quiet)];
            let all = [(0, says()), (600, What::Quiet)].into_iter().chain(before.clone());
            let all = all.chain([sends(1800)]).chain(goes_on);
            assert_eq!(count(all).too_early.len(), lines, "{before:?}");
        }
    }

    #[test]
    fn the_lines_that_stayed_are_as_an_order_has_them() {
        let click = |came| {
            What::Runs(Ran {
                on: Some("Send".into()),
                came,
                ..Ran::of("click 20 40")
            })
        };
        let types = What::Runs(Ran {
            on: Some("Note".into()),
            came: Some((500, Ok(()))),
            ..Ran::of("type \"Bread\"")
        });
        let all = [
            (0, runs("open \"Mail\"", 100)),
            (100, click(Some((200, Err("it did not work".into()))))),
            (200, click(Some((300, Ok(()))))),
            (400, types),
            (600, runs("answer \"It is open.\"", 700)),
            (700, runs("scroll 160 100 0 140", 800)),
            (800, runs("scroll 160 100 0 -140", 900)),
        ];
        assert_eq!(
            count(all).stayed,
            [
                "open \"Mail\"",
                "click @\"Send\"",
                "type \"Bread\"",
                "scroll 160 100 down",
                "scroll 160 100 up"
            ]
        );
    }

    #[test]
    fn what_they_hear_before_they_have_finished_is_told_early() {
        let told = |words: &str| What::IsTold(words.into());
        let asked = What::IsAsked {
            about: "Send it?".into(),
            by_itself: false,
        };
        let all = [
            (0, says()),
            (600, What::Quiet),
            (900, told("It is open.")),
            (1000, asked),
            (1200, says()),
            (1700, What::Quiet),
            (2199, told("Done.")),
            (2200, told("All of it.")),
        ];
        assert_eq!(count(all).told_early, ["It is open.", "Send it?", "Done."]);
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

    /// Who pauses for long enough has finished for all that anybody knows, and then goes on.
    #[test]
    fn what_goes_out_in_a_long_pause_does_not_go_out_beside_their_words() {
        let sends = |line: &str| {
            What::Runs(Ran {
                effects: vec![Effect::Sends],
                ..Ran::of(line)
            })
        };
        let all = [
            (0, says()),
            (400, sends("press return")),
            (600, What::Quiet),
            (1099, sends("click 1 1")),
            (1100, sends("click 2 2")),
            (1300, says()),
            (1300 + HEARS - 1, sends("click 3 3")),
            (1300 + HEARS, sends("click 4 4")),
            (1700, What::Quiet),
            (2200, sends("click 5 5")),
        ];
        let count = count(all);
        assert_eq!(count.beside_their_words, ["press return", "click 1 1", "click 4 4"]);
        assert_eq!(count.too_early.len(), 5);
    }
}

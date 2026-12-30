//! What the record says of an order that was worked on while they still talked.

use std::collections::BTreeSet;
use std::fs;
use std::rc::Rc;
use std::time::Duration;

use dardo_data::{By, End, Times};
use dardo_gate::Reply;
use dardo_kernel::Tokens;
use dardo_kernel::noted::Answer;
use dardo_kernel::testing::ScriptedModel;
use dardo_lines::Grammar;
use dardo_planner::{Ended, How, Journal, Posted};
use dardo_protocol::brain::Order;
use serde_json::{Value, json};
use tokio::time::{sleep, sleep_until};

use super::*;
use crate::session::testing::World;
use crate::session::trace::{Asking, Came, LETTERS, REQUEST, Trace, Traced, WORDS};

const TOKENS: Tokens = Tokens {
    input: 5000,
    cached: 4000,
    output: 60,
    microdollars: 5000,
    unpriced: 0,
};

/// All of it is told in milliseconds after this.
#[derive(Clone, Copy)]
struct Story(Instant);

impl Story {
    fn begins() -> Story {
        Story(Instant::now())
    }

    fn at(self, ms: u64) -> Instant {
        self.0 + Duration::from_millis(ms)
    }

    /// From one time to the other. `replaces`: so many before it.
    fn says(self, letters: u32, [began, ended]: [u64; 2], replaces: u32) -> Noted {
        Noted::Sentence {
            number: 1,
            letters,
            began: self.at(began),
            ended: self.at(ended),
            goes_on: false,
            replaces,
        }
    }

    /// Each at its time.
    async fn tells(self, notes: &dyn Notes, told: impl IntoIterator<Item = (u64, Noted)>) {
        for (ms, what) in told {
            sleep_until(self.at(ms)).await;
            notes.note(what);
        }
    }

    /// What the record has of that, counted from the start.
    fn rows(self, told: &[(u64, Noted)]) -> Value {
        let notes: Vec<Note> = told.iter().map(|&(ms, what)| (self.at(ms), what)).collect();
        json!(in_numbers(&notes, |then| (then - self.0).as_millis() as i64))
    }
}

fn asks(who: Who) -> Noted {
    Noted::Asked { who, sentences: 1 }
}

fn answered(who: Who, how: Answer) -> Noted {
    let tokens = (how == Answer::Used).then_some(TOKENS);
    Noted::Answered { who, how, tokens }
}

/// An app that shows the orders of a user who wants a record, or none.
fn world(record: bool) -> World {
    let terms = json!({"mode": "drive", "capabilities": ["orders"]});
    let world = World::new(terms, ScriptedModel::new([""; 0]));
    world.services.record.keep(record);
    world
}

/// They fell silent after so many seconds.
fn begins(world: &World, said: &str, silent: f64) -> Trace {
    world.place.orders(said, By::Voice, Came::said(silent, None))
}

/// The line went out after so many seconds, and has worked.
fn does(trace: &Trace, line: &str, posted: f64) {
    let cmd = Grammar::default().read(line).unwrap().unwrap();
    let posted = Posted {
        at: posted,
        client_at: None,
    };
    let ended = Ended {
        line: line.into(),
        on: None,
        how: How::Ran,
        posted: Some(posted),
        may_have_sent: false,
    };
    Traced::new(Rc::new(()), trace.clone(), true).ended(&cmd, &ended);
}

/// They want their notes, and a mail about a train, to which they add something
/// after a pause.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_was_done_while_they_talked_was_before_their_last_sound() {
    let (world, story) = (world(true), Story::begins());
    let is_now = |id: u32| Noted::Entry {
        id,
        state: "now",
        from: Some(id.into()),
    };
    sleep_until(story.at(2980)).await;
    let trace = begins(&world, "Open my notes.", 2.8);
    let notes = trace.notes();
    trace.marks(WORDS);
    trace.marks(REQUEST);
    let first = [
        (2980, story.says(14, [1000, 2800], 0)),
        (2980, asks(Who::Director)),
        (3780, Noted::FirstLine(Who::Director)),
        (3780, is_now(1)),
        (3900, answered(Who::Director, Answer::Used)),
    ];
    story.tells(&*notes, first).await;
    trace.marks(LETTERS);
    trace.asks(Asking::first("open \"Notes\"", "a rule", "Shall I open it?"));
    sleep(Duration::from_millis(200)).await;
    trace.answered(Some(&Reply::Yes));
    sleep_until(story.at(4500)).await;
    does(&trace, "open \"Notes\"", 4.5);
    let opened = Noted::Line {
        id: Some(1),
        who: Who::Operator(1),
        verb: "open",
        began: story.at(4100),
        ok: true,
    };
    let more = Noted::Sentence {
        number: 3,
        letters: 16,
        began: story.at(8300),
        ended: story.at(10_100),
        goes_on: true,
        replaces: 0,
    };
    let rest = [
        (4500, opened),
        (7650, story.says(36, [4900, 7500], 0)),
        (7650, asks(Who::Director)),
        (8000, Noted::Finished),
        (8300, Noted::GoesOn),
        (8300, answered(Who::Director, Answer::ThrownAway)),
        (10_260, more),
        (10_260, asks(Who::Director)),
        (10_600, Noted::Finished),
        (11_060, Noted::FirstLine(Who::Director)),
        (11_060, is_now(2)),
        (11_200, answered(Who::Director, Answer::Used)),
        (11_400, Noted::Whole(2)),
        (12_480, Noted::Sent(2)),
    ];
    story.tells(&*notes, rest).await;
    sleep_until(story.at(12_500)).await;
    trace.ends(End::Done);
    drop(trace);
    sleep(Duration::from_millis(1)).await;

    let order = world.orders().remove(0);
    let ms = Times {
        words: Some(-7120),
        request: Some(-7120),
        letters: Some(-6200),
        action: Some(-5600),
        waited: Some(200),
        end: 2400,
    };
    assert_eq!((order.did[0].ms(), order.ms), (-5600, ms));
    let early = json!({
        "began": -7300,
        "said": [
            {"from": -9100, "to": -7300, "known": -7120, "letters": 14},
            {"from": -5200, "to": -2600, "known": -2450, "letters": 36},
            {"from": -1800, "to": 0, "known": 160, "letters": 16, "goes_on": true},
        ],
        "finished": [{"at": -2100, "not": true}, {"at": 500}],
        "asked": [
            {"who": "director", "new": 1, "at": -7120, "line": -6320, "end": -6200, "how": "used", "tokens": TOKENS},
            {"who": "director", "new": 1, "at": -2450, "end": -1800, "how": "thrown away"},
            {"who": "director", "new": 1, "at": 160, "line": 960, "end": 1100, "how": "used", "tokens": TOKENS},
        ],
        "lines": [{"who": "operator 1", "for": 1, "verb": "open", "from": -6000, "to": -5600, "ok": true}],
        "entries": [{"id": 1, "is": "now", "from": 1, "at": -6320}, {"id": 2, "is": "now", "from": 2, "at": 960}],
        "texts": [{"id": 2, "whole": 1300, "sent": 2380}],
    });
    assert_eq!(json!(order.early), early);

    let [began, ended] = ["order.began", "order.ended"].map(|kind| world.app.heard(kind).remove(0));
    assert_eq!(began["at"], ended["at"], "by that the app knows it again");
    let later = order.at.since_1970() - began["at"].as_f64().unwrap();
    assert_eq!((later * 1000.0).round(), 7300.0, "from the first to the last of them");
    let [after, took] = [&ended["did"][0]["after_ms"], &ended["took_ms"]];
    assert_eq!((after, took), (&json!(0), &json!(2400)), "none is below 0 there");
    assert_eq!(ended, json!(Order::from(order)), "the record has the same");
}

/// With the switch off, that is each of them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn an_order_that_nobody_told_anything_of_is_written_as_before() {
    let world = world(true);
    sleep(Duration::from_secs(1)).await;
    let trace = begins(&world, "Next field.", 0.8);
    let _notes = trace.notes();
    trace.marks(WORDS);
    // Before they were silent.
    does(&trace, "press tab", 0.7);
    trace.ends(End::Done);
    drop(trace);
    sleep(Duration::from_secs(2)).await;
    let text = fs::read_to_string(world.services.record.path()).unwrap();
    let rest = concat!(
        r#""said":"Next field.","by":"voice","did":[{"line":"press tab","how":"ok","ms":0}],"#,
        r#""ended":"done","ms":{"words":200,"action":0,"end":200}}"#
    );
    let at = &world.orders()[0].at;
    assert_eq!(text, format!("{{\"at\":\"{at}\",{rest}\n"));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_told_once_it_is_over_is_lost_and_holds_nothing_open() {
    let (world, story) = (world(true), Story::begins());
    sleep_until(story.at(1000)).await;
    let trace = begins(&world, "Next field.", 0.8);
    let notes = trace.notes();
    // Their last sound was after this one, so it moves nothing.
    notes.note(story.says(9, [100, 700], 0));
    does(&trace, "press tab", 1.0);
    drop(trace);
    let late = [(1200, story.says(9, [900, 1100], 0)), (1200, Noted::Finished)];
    story.tells(&*notes, late).await;
    assert!(world.orders().is_empty(), "somebody looks what its last line changed");
    sleep(Duration::from_secs(2)).await;
    let order = world.orders().remove(0);
    let said = json!([{"from": -700, "to": -100, "known": 200, "letters": 9}]);
    assert_eq!(json!(order.early), json!({"said": said}));
    assert_eq!((order.did[0].ms(), order.ms.end), (200, 200));
    notes.note(Noted::Finished);
    assert_eq!(world.orders(), [order]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn without_a_record_nobody_writes_it_down() {
    let (world, story) = (world(false), Story::begins());
    sleep_until(story.at(1000)).await;
    let trace = begins(&world, "Next field.", 0.8);
    let told = [(1000, story.says(9, [500, 900], 0)), (1500, Noted::Finished)];
    story.tells(&*trace.notes(), told).await;
    does(&trace, "press tab", 1.5);
    drop(trace);
    sleep(Duration::from_secs(2)).await;
    let order = world.app.heard("order.ended").remove(0);
    let [after, took] = [&order["did"][0]["after_ms"], &order["took_ms"]];
    assert_eq!(
        (after, took),
        (&json!(700), &json!(700)),
        "it counts from where it began"
    );
    assert!(!world.services.record.path().exists());
    // Nobody's order.
    Trace::default().notes().note(Noted::Finished);
}

#[test]
fn what_was_heard_wrong_gives_its_place_to_what_they_said() {
    let story = Story::begins();
    let told = [
        (1000, story.says(20, [0, 900], 0)),
        (2100, story.says(9, [1500, 2000], 0)),
        (2700, story.says(12, [1500, 2600], 1)),
        // That was a cough, and they said nothing.
        (3200, story.says(5, [3000, 3100], 0)),
        (3400, story.says(0, [3000, 3100], 1)),
    ];
    let said = json!([
        {"from": 0, "to": 900, "known": 1000, "letters": 20},
        {"from": 1500, "to": 2600, "known": 2700, "letters": 12},
    ]);
    assert_eq!(story.rows(&told), json!({"said": said}));
    let notes = told.map(|(ms, what)| (story.at(ms), what));
    assert_eq!(last_sound(&notes), Some(story.at(3100)), "the cough was one, too");
    let more_than_there_are = [told[0], (1200, story.says(3, [0, 1100], 7))];
    let said = json!([{"from": 0, "to": 1100, "known": 1200, "letters": 3}]);
    assert_eq!(story.rows(&more_than_there_are), json!({"said": said}));
}

#[test]
fn an_answer_is_for_the_last_question_of_whoever_asked() {
    let hand = Who::Operator(1);
    let told = [
        (0, asks(Who::Director)),
        (100, asks(hand)),
        (800, Noted::FirstLine(Who::Director)),
        (900, Noted::FirstLine(Who::Director)),
        // Nobody told how the first one ended.
        (1000, asks(Who::Director)),
        (1200, answered(hand, Answer::ThrownAway)),
        (1500, answered(Who::Director, Answer::Failed)),
        // It has no question any more.
        (1600, Noted::FirstLine(Who::Director)),
        (1700, answered(Who::Director, Answer::Used)),
        (1800, asks(hand)),
    ];
    let asked = json!([
        {"who": "director", "new": 1, "at": 0, "line": 800, "end": 1000},
        {"who": "operator 1", "new": 1, "at": 100, "end": 1200, "how": "thrown away"},
        {"who": "director", "new": 1, "at": 1000, "end": 1500, "how": "failed"},
        {"who": "operator 1", "new": 1, "at": 1800},
    ]);
    assert_eq!(Story::begins().rows(&told), json!({"asked": asked}));
}

/// No word of theirs, no name of an app, and nothing from the screen.
#[test]
fn a_row_of_each_kind_has_numbers_and_names_of_the_code() {
    let story = Story::begins();
    let all = [
        Who::Operator(0),
        Who::Director,
        Who::Writer,
        Who::Scout(2),
        Who::Quick,
        Who::Reader,
    ];
    let mut told: Vec<_> = all.map(|who| (0, asks(who))).into();
    told.extend([
        (100, story.says(9, [10, 90], 0)),
        (110, Noted::Stands(1)),
        (120, Noted::Finished),
        (130, Noted::GoesOn),
        (140, Noted::FirstLine(Who::Writer)),
        (150, answered(Who::Writer, Answer::Used)),
        (160, answered(Who::Quick, Answer::ThrownAway)),
        (170, answered(Who::Reader, Answer::Failed)),
        (
            180,
            Noted::Entry {
                id: 3,
                state: "now",
                from: Some(1),
            },
        ),
        (190, Noted::Held { id: 3, why: "sends" }),
        (
            200,
            Noted::Line {
                id: Some(3),
                who: Who::Quick,
                verb: "open",
                began: story.at(195),
                ok: false,
            },
        ),
        (
            210,
            Noted::Stopped {
                id: Some(3),
                why: "more",
            },
        ),
        (220, Noted::Whole(4)),
        (230, Noted::Sent(4)),
        (
            240,
            Noted::Undone {
                id: 3,
                back: 1,
                stuck: 0,
            },
        ),
    ]);
    let text = story.rows(&told).to_string();
    let is_sign = |c: char| c.is_ascii_digit() || "{}[]\":,-".contains(c);
    let words = text.split(is_sign).map(str::trim).filter(|word| !word.is_empty());
    let names = [
        "said finished asked lines entries held stopped texts undone",
        "at back end for from how id is known letters line new not ok sent stuck to tokens verb who whole why",
        "input cached output microdollars unpriced true false",
        "operator director writer scout quick reader used failed",
        // As they were told.
        "now sends open more",
    ];
    let names = names.into_iter().flat_map(|names| names.split(' '));
    let names: BTreeSet<&str> = names.chain(["thrown away"]).collect();
    assert_eq!(words.collect::<BTreeSet<_>>(), names);
}

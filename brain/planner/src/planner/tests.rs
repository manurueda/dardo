use std::iter::{once, repeat_n};
use std::time::Duration;

use dardo_kernel::decider::{NOT_SHOWN, NOTHING_TO_SEE, SHOWN, shown, step_done};
use dardo_kernel::model::Cause;
use dardo_kernel::testing::{Reply as Script, ScriptedDecider, ScriptedModel};
use dardo_kernel::{FrameRing, ModelError, SessionClock};
use dardo_language::ENGLISH;
use dardo_lines::Command;
use dardo_picture::Area;
use dardo_protocol::Mode;
use dardo_providers::Trouble;
use futures_util::future::join;
use tokio::task::LocalSet;
use tokio::time::sleep;

use super::ask::CUT_OFF;
use super::*;
use crate::circles::AGAIN;
use crate::journal::Journal;
use crate::obstacles::{ANOTHER_WAY, Obstacle};
use crate::settings::Settings;
use crate::story::Ended;
use crate::testing::{World, frame_at, screen, settings};
use crate::waits::NOT_HERE;

const CLICK: &str = "click 10 10\n";
const DONE: &str = "done \"it is open\"\n";

struct Run {
    world: World,
    model: Rc<ScriptedModel>,
    outcome: Outcome,
}

impl Run {
    fn ran(&self) -> Vec<String> {
        self.world.hands.ran()
    }

    /// What turn `n` heard.
    fn prompt(&self, n: usize) -> String {
        self.model.prompt(n - 1)
    }
}

fn planner(world: &World, model: &Rc<ScriptedModel>) -> Planner {
    let decider: Rc<dyn Decider> = world.decider.clone();
    let briefing = Briefing {
        hints: vec!["remember this".into()],
        app_notes: Box::new(|| None),
    };
    let minds = Minds {
        model: model.clone(),
        online: world.online.clone(),
        checker: Some(decider.clone()),
        decider: Some(decider),
    };
    Planner::new(world.runner(), minds, briefing)
}

async fn run<R: Into<Script>>(world: World, replies: impl IntoIterator<Item = R>) -> Run {
    let model = ScriptedModel::new(replies);
    let outcome = LocalSet::new().run_until(planner(&world, &model).run()).await;
    Run { world, model, outcome }
}

fn done(summary: &str) -> Outcome {
    Outcome::Done {
        summary: Some(summary.into()),
    }
}

#[tokio::test(start_paused = true)]
async fn a_task_in_one_turn() {
    let run = run(World::new(settings()), ["open \"Notes\"\ndone \"it is open\"\n"]).await;
    assert_eq!((run.outcome.clone(), run.model.turns()), (done("it is open"), 1));
    assert_eq!(run.ran(), ["open \"Notes\"", "done \"it is open\""]);
    let prompt = run.prompt(1);
    assert!(
        prompt.starts_with("Task: open Notes\n") && prompt.contains("remember this"),
        "{prompt}"
    );
}

/// "Tell me when the film is ready", where nothing looks again by itself: the model was asked anew every ten seconds
/// until somebody stopped it. A page may take its time.
#[tokio::test(start_paused = true)]
async fn what_takes_minutes_is_not_waited_for_in_circles() {
    let patient = || {
        let world = World::new(Settings {
            max_turns: 99,
            max_time: Duration::from_secs(9999),
            ..settings()
        });
        world.decider.probability.set(0.6);
        world
    };
    let waits = |times| repeat_n("wait 10000\n", times);
    let ended = run(patient(), once(CLICK).chain(waits(40))).await;
    assert_eq!(ended.outcome, Outcome::Blocked(Obstacle::TakesMinutes));
    assert_eq!(ended.model.turns(), 7);
    let is_told = |n: &usize| ended.prompt(*n).contains(NOT_HERE);
    assert_eq!((1..=7).filter(is_told).collect::<Vec<_>>(), [4], "once");
    // It says something each time, or looks closer.
    for beside in ["say \"Not yet.\"", "inspect 0 0 100 100"] {
        let turn = format!("{beside}\nwait 10000\n");
        let ended = run(patient(), once(CLICK).chain(repeat_n(&*turn, 40))).await;
        assert_eq!(ended.model.turns(), 7, "{beside}");
    }
    // Short ones are no better: each of them is a question to the model.
    let ended = run(patient(), once(CLICK).chain(repeat_n("wait 300\n", 40))).await;
    assert_eq!(ended.model.turns(), 13);
    let slow = once(CLICK).chain(waits(4)).chain([CLICK]).chain(waits(4)).chain([DONE]);
    assert_eq!(run(patient(), slow).await.outcome, done("it is open"));
}

/// As it stands in `done "summary"`, which it was told.
#[tokio::test(start_paused = true)]
async fn a_word_that_was_only_copied_is_no_summary() {
    let copied = format!("{CLICK}done \"Summary\"\n");
    assert_eq!(run(World::new(settings()), [&*copied]).await.outcome, done("done"));
}

#[tokio::test(start_paused = true)]
async fn lines_run_while_the_model_is_still_writing() {
    let world = World::new(settings());
    let reply = Script {
        deltas: [CLICK, "wait 5\n", DONE].map(Into::into).into(),
        between: Duration::from_secs(2),
        ..Script::default()
    };
    let model = ScriptedModel::new([reply]);
    let (ring, planner) = (world.ring.clone(), planner(&world, &model));
    LocalSet::new().run_until(planner.run()).await;
    // The click changed the screen long before the reply ended at 4 s.
    assert!(ring.changed_after(0.0).unwrap().t < 0.1);
}

/// When a journal was told what, in milliseconds.
struct Told(SessionClock, RefCell<Vec<(u64, String)>>);

impl Told {
    fn hears(&self, what: impl Into<String>) {
        let ms = (self.0.now() * 1000.0).round() as u64;
        self.1.borrow_mut().push((ms, what.into()));
    }
}

impl Journal for Told {
    fn note(&self, _: &'static str, _: serde_json::Value) {}

    fn asks(&self) {
        self.hears("asks");
    }

    fn writes(&self) {
        self.hears("writes");
    }

    fn rejected(&self, line: &str, why: &str) {
        self.hears(format!("rejected {line}: {why}"));
    }

    fn ended(&self, _: &Command, line: &Ended) {
        self.hears(line.to_string());
    }
}

#[tokio::test(start_paused = true)]
async fn a_journal_hears_when_the_model_is_asked_and_writes_and_how_each_line_ended() {
    let mut world = World::new(settings());
    world.hands.fails.borrow_mut().extend([None, Some("no_echo")]);
    let told = Rc::new(Told(world.clock, RefCell::default()));
    world.journal = told.clone();
    let reply = Script {
        deltas: [CLICK, "type \"hi\"\nclick 1\n"].map(Into::into).into(),
        before_first: Duration::from_millis(700),
        between: Duration::from_millis(400),
        ..Script::default()
    };
    run(world, [reply]).await;
    let told = told.1.borrow();
    assert_eq!(told[0], (0, "asks".into()));
    let of = |what: &str| {
        told.iter()
            .filter(|(_, it)| it.starts_with(what))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(of("writes").iter().map(|(ms, _)| *ms).collect::<Vec<_>>(), [700, 1100]);
    assert_eq!(of("click"), [(705, "click 10 10 (ok)".into())]);
    assert_eq!(of("type")[0].1, "type \"hi\" (error: no_echo)");
    assert!(of("rejected click 1: ")[0].0 == 1100, "{told:?}");
}

#[tokio::test(start_paused = true)]
async fn the_model_hears_what_happened_and_sees_the_new_screen() {
    let world = World::new(settings());
    world.decider.probability.set(0.6);
    let run = run(world, [CLICK, "press return\ndone \"sent\"\n"]).await;
    assert_eq!((run.outcome.clone(), run.model.turns()), (done("sent"), 2));
    assert!(
        run.prompt(2).contains("Confirmed commands: click 10 10 (ok)"),
        "{}",
        run.prompt(2)
    );
}

#[tokio::test(start_paused = true)]
async fn a_question_for_the_user_ends_the_run() {
    let run = run(World::new(settings()), ["say \"Which Ana?\"\n"]).await;
    assert_eq!(
        run.outcome,
        Outcome::Asked {
            question: "Which Ana?".into()
        }
    );
}

/// "Wait, save it first": what they say instead of a yes is what they want now.
#[tokio::test(start_paused = true)]
async fn what_they_say_to_a_line_that_asks_is_heard_in_the_next_turn() {
    let world = World::new(settings());
    world.user.says.replace(["espera, guarda antes".to_owned()].into());
    let replies = [
        "press cmd+q\npress tab\ndone \"tidy\"\n",
        "press cmd+s\npress cmd+q\ndone \"saved\"\n",
    ];
    let run = run(world, replies).await;
    assert_eq!(run.outcome, done("saved"));
    assert_eq!(run.ran(), ["press cmd+s", "press cmd+q", "done \"saved\""]);
    assert_eq!(run.world.user.asked.borrow().len(), 2);
    let told = run.prompt(2);
    let said = "press cmd+q (not run: the user was asked about it, and said this instead: \"espera, guarda antes\")";
    assert!(told.contains(said) && told.contains("waits for their yes"), "{told}");
}

#[tokio::test(start_paused = true)]
async fn done_is_not_believed_when_the_screen_does_not_show_it() {
    let world = World::new(Settings {
        max_turns: 2,
        ..settings()
    });
    world.decider.probability.set(0.6);
    *world.decider.choice.borrow_mut() = Some(NOT_SHOWN.into());
    let run = run(
        world,
        [format!("{CLICK}{DONE}").as_str(), "press tab\ndone \"now it is\"\n"],
    )
    .await;
    assert!(
        run.prompt(2)
            .contains("You wrote done, but the screen does not show it.")
    );
    let Outcome::Unverified { claim, why, .. } = run.outcome else {
        panic!("{:?}", run.outcome)
    };
    assert!(claim == "now it is" && why.ends_with("no turns left"), "{why}");
}

#[tokio::test(start_paused = true)]
async fn what_an_app_asks_since_the_judge_looked_is_a_doubt() {
    let world = World::new(settings());
    world.decider.probability.set(0.6);
    world.hands.app_asks.borrow_mut().push_back("Save the changes?");
    let replies = [format!("{CLICK}{DONE}"), "press tab\ndone \"saved\"\n".into()];
    let run = run(world, replies.each_ref().map(String::as_str)).await;
    let told = run.prompt(2);
    assert!(
        told.contains("You wrote done, but an app asks this now: \"Save the changes?\"."),
        "{told}"
    );
    assert_eq!(run.outcome, done("saved"), "it is on the picture by then");
}

/// The checker sees the text, and takes that for sent.
#[tokio::test(start_paused = true)]
async fn what_was_only_typed_was_not_sent() {
    let typed = "type \"I am late\"\ndone \"Sent to Ada.\"\n";
    let sent = "press return\ndone \"Sent to Ada.\"\n";
    let (is_sent, why) = (
        done("Sent to Ada."),
        "the model said done, but nothing has sent what you typed last",
    );
    let unverified = Outcome::Unverified {
        claim: "Sent to Ada.".into(),
        why: why.into(),
        may_be: false,
    };
    for (then, expected) in [(sent, is_sent), ("done \"Sent to Ada.\"\n", unverified)] {
        let world = World::new(settings());
        world.decider.probability.set(0.6);
        let run = run(world, [typed, then]).await;
        let told = run.prompt(2);
        assert!(
            told.contains("You wrote done, but nothing has sent what you typed last."),
            "{told}"
        );
        assert_eq!(run.outcome, expected);
    }
}

/// "Tell Ada that I am late, and write that down": the last thing was to type, and it is true all the same.
#[tokio::test(start_paused = true)]
async fn what_was_sent_before_is_sent_whatever_is_typed_later() {
    let world = World::new(settings());
    world.decider.probability.set(0.6);
    let lines =
        "type \"I am late\"\npress return\nopen \"Notes\"\ntype \"Told Ada\"\nsay \"Sent.\"\ndone \"Sent to Ada.\"\n";
    let run = run(world, [lines]).await;
    assert_eq!((run.outcome.clone(), run.model.turns()), (done("Sent to Ada."), 1));
    assert!(run.ran().contains(&"say \"Sent.\"".to_owned()), "{:?}", run.ran());
}

/// Sending a message twice is worse than not being sure.
#[tokio::test(start_paused = true)]
async fn nobody_has_to_do_again_what_leaves_no_trace() {
    let sends = format!("{CLICK}{DONE}");
    let first = [sends.as_str(), "inspect 0 0 50 50\n", DONE, CLICK];
    for (said, turns, why) in [
        (
            NOTHING_TO_SEE,
            1,
            "the model said done, and nothing on the screen could show it",
        ),
        (NOT_SHOWN, 3, "the model said done, but the screen does not show it"),
    ] {
        let world = World::new(settings());
        world.decider.probability.set(0.6);
        *world.decider.choice.borrow_mut() = Some(said.into());
        let run = run(world, first).await;
        let unverified = Outcome::Unverified {
            claim: "it is open".into(),
            why: why.into(),
            may_be: said == NOTHING_TO_SEE,
        };
        assert_eq!((run.outcome.clone(), run.model.turns()), (unverified, turns), "{said}");
        assert_eq!(run.ran().iter().filter(|line| line.starts_with("click")).count(), 1);
    }
}

/// Whoever wants it several times would get it once more. A model that says done after a line that did not get through, or
/// after none, says nothing of the kind.
#[tokio::test(start_paused = true)]
async fn what_nobody_could_look_at_may_be_done_if_its_last_lines_got_through() {
    const SAVES: &str = "press cmd+s\n";
    const LOOKS: &str = "inspect 0 0 50 50\n";
    let fails = Some("no_echo");
    for (replies, ends, may) in [
        (&[CLICK, DONE][..], &[][..], true),
        (&[CLICK, LOOKS, DONE], &[], true),
        (&[SAVES, CLICK, DONE], &[fails], true),
        (&[CLICK, SAVES, DONE], &[None, fails], false),
        (&[DONE], &[], false),
    ] {
        let world = World::new(settings());
        world.hold.misses(Some("no window".into()));
        world.hands.fails.borrow_mut().extend(ends);
        let run = run(world, replies.iter().copied()).await;
        let Outcome::Unverified { may_be, .. } = run.outcome else {
            panic!("{replies:?}: {:?}", run.outcome)
        };
        assert_eq!(may_be, may, "{replies:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn without_a_decider_the_checker_looks_once_at_the_end() {
    let world = World::new(settings());
    let model = ScriptedModel::new([CLICK, CLICK, DONE]);
    let checker = Rc::new(ScriptedDecider::default());
    let mut planner = planner(&world, &model);
    planner.minds.decider = None;
    planner.minds.checker = Some(checker.clone());
    let outcome = LocalSet::new().run_until(planner.run()).await;
    assert_eq!((outcome, model.turns()), (done("it is open"), 3));
    assert_eq!(*checker.asked.borrow(), [["shown"]]);
}

#[tokio::test(start_paused = true)]
async fn a_claim_that_nothing_can_check_is_told_as_such() {
    let world = World::new(settings());
    let mut planner = planner(&world, &ScriptedModel::new([format!("{CLICK}{DONE}").as_str()]));
    planner.minds.decider = None;
    planner.minds.checker = None;
    let outcome = LocalSet::new().run_until(planner.run()).await;
    let Outcome::Unverified { why, .. } = outcome else {
        panic!("{outcome:?}")
    };
    assert_eq!(why, "the model said done, and nothing could check it");
}

#[tokio::test(start_paused = true)]
async fn done_after_a_click_that_did_nothing_is_not_done() {
    let world = World::new(settings());
    world.hands.reacts.set(false);
    let model = ScriptedModel::new([format!("{CLICK}{DONE}").as_str(), DONE]);
    let mut planner = planner(&world, &model);
    planner.minds.decider = None;
    planner.minds.checker = None;
    let outcome = LocalSet::new().run_until(planner.run()).await;
    let prompt = model.prompt(1);
    assert!(
        prompt.contains("No visible screen change after click 10 10"),
        "{prompt}"
    );
    assert!(prompt.contains("the last action changed nothing on screen"));
    assert!(matches!(outcome, Outcome::Unverified { .. }) && model.turns() == 2);
}

/// A message went out, and its window closed with that. Who hears that nothing changed sends it again, and a judge would
/// look at what is the user's.
#[tokio::test(start_paused = true)]
async fn what_no_picture_shows_is_neither_undone_nor_judged() {
    let why = "\"Chat\", where you worked, shows no window.";
    let world = World::new(settings());
    world.hands.reacts.set(false);
    world.hold.misses(Some(why.into()));
    world.decider.probability.set(0.9);
    let run = run(world, [CLICK, DONE]).await;
    for n in [1, 2] {
        let prompt = run.prompt(n);
        assert!(
            prompt.contains(" px, captured at t=") && prompt.contains(&format!("\n{why}\n")),
            "{prompt}"
        );
        assert!(!prompt.contains("No visible screen change"), "{prompt}");
    }
    let Outcome::Unverified { why, .. } = run.outcome else {
        panic!("{:?}", run.outcome)
    };
    assert_eq!(
        why,
        "the model said done, but no picture shows the app where it was done, so it was not checked"
    );
    let asked = run.world.decider.asked.borrow().concat();
    let looks = [shown().name, step_done().name];
    assert!(
        !asked.iter().any(|name| looks.iter().any(|look| *look == **name)),
        "{asked:?}"
    );
}

/// Some buttons change nothing one can see. The checker knows them.
#[tokio::test(start_paused = true)]
async fn whoever_looks_at_the_screen_also_judges_a_click_that_changed_nothing() {
    for (said, verified) in [(SHOWN, true), (NOTHING_TO_SEE, false)] {
        let world = World::new(settings());
        world.hands.reacts.set(false);
        *world.decider.choice.borrow_mut() = Some(said.into());
        let run = run(world, [format!("{CLICK}{DONE}").as_str(), CLICK]).await;
        assert_eq!(
            (run.outcome == done("it is open"), run.model.turns()),
            (verified, 1),
            "{said}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_task_the_screen_shows_complete_ends_without_another_turn() {
    let world = World::new(settings());
    world.decider.probability.set(0.9);
    let run = run(world, [CLICK, "click 99 99\n"]).await;
    assert_eq!(run.outcome, Outcome::Done { summary: None });
    assert_eq!(run.ran(), ["click 10 10"]);
}

/// That came up while the judge looked, so the model sees it first.
#[tokio::test(start_paused = true)]
async fn a_task_the_screen_shows_complete_goes_on_when_an_app_asks_something() {
    let world = World::new(settings());
    world.decider.probability.set(0.9);
    world.hands.app_asks.borrow_mut().push_back("Save the changes?");
    let run = run(world, [CLICK, "press tab\n", "click 99 99\n"]).await;
    assert_eq!(run.outcome, Outcome::Done { summary: None });
    assert_eq!(run.ran(), ["click 10 10", "press tab"]);
}

#[tokio::test(start_paused = true)]
async fn a_busy_model_is_asked_once_more_with_the_same_news() {
    let world = World::new(settings());
    world.decider.probability.set(0.6);
    let busy = || ModelError::status(503, None, "busy");
    let replies = [Script::from("click 10 10\nclick 5000 1\n"), busy().into(), DONE.into()];
    let first = run(world, replies).await;
    assert_eq!((first.outcome.clone(), first.model.turns()), (done("it is open"), 3));
    assert!(first.prompt(2).contains("rejected") && first.prompt(3).contains("rejected"));

    let second = run(World::new(settings()), [busy(), busy()]).await;
    assert_eq!((second.outcome, second.model.turns()), (Outcome::Failed(busy()), 2));
}

/// Claude Code says so for a moment too, while another one renews their login.
#[tokio::test(start_paused = true)]
async fn whoever_is_said_to_be_signed_out_is_asked_for_once_more() {
    let signed_out = || ModelError::new(Cause::SignedOut, "nobody is signed in");
    let first = run(World::new(settings()), [Script::from(signed_out()), DONE.into()]).await;
    assert_eq!((first.outcome, first.model.turns()), (done("it is open"), 2));
    let second = run(World::new(settings()), [signed_out(), signed_out()]).await;
    assert_eq!(
        (second.outcome, second.model.turns()),
        (Outcome::Failed(signed_out()), 2)
    );
}

#[tokio::test(start_paused = true)]
async fn a_call_that_breaks_after_a_line_ran_is_not_repeated() {
    let breaks = |error| {
        let reply = Script {
            error: Some(error),
            ..CLICK.into()
        };
        run(World::new(settings()), [reply, DONE.into()])
    };
    let run = breaks(ModelError::other("refused")).await;
    assert!(matches!(run.outcome, Outcome::Failed(_)) && run.model.turns() == 1);
    // It goes on from there.
    let run = breaks(ModelError::network("reset")).await;
    assert_eq!((run.outcome.clone(), run.model.turns()), (done("it is open"), 2));
    let told = run.prompt(2);
    assert!(told.contains(CUT_OFF) && told.contains("click 10 10"), "{told}");
}

/// Three in a row that did nothing are enough, and ten whatever they did. `x`: its line was
/// refused, as Guide does with all that act. `+`: it ran. `v`: the reply came to its end.
#[tokio::test(start_paused = true)]
async fn replies_that_keep_breaking_off_end_the_run() {
    for (replies, last) in [
        ("xxv", None),
        ("xxxv", Some(3)),
        ("xx+xxv", None),
        ("+++++++++v", None),
        ("++++++++++v", Some(10)),
    ] {
        let why = |n: usize| ModelError::network(format!("it broke off, number {n}"));
        let reply = |(n, reply): (usize, char)| {
            let text = match reply {
                'x' => "click 10 10\nclick 640 4",
                '+' => "say \"It is on the left\"\nsay \"and th",
                _ => "say \"Click it\"\n",
            };
            Script {
                error: (reply != 'v').then(|| why(n + 1)),
                ..text.into()
            }
        };
        let world = World::new(Settings {
            mode: Mode::Guide,
            max_turns: 20,
            ..settings()
        });
        let run = run(world, replies.chars().enumerate().map(reply)).await;
        match last {
            Some(n) => assert_eq!(run.outcome, Outcome::Failed(why(n)), "{replies}"),
            None => assert!(
                matches!(run.outcome, Outcome::Done { .. }),
                "{replies}: {:?}",
                run.outcome
            ),
        }
        assert_eq!(run.model.turns(), last.unwrap_or(replies.len()), "{replies}");
        let half = |line: &String| line.contains("640") || line.contains("and th");
        assert!(!run.ran().iter().any(half), "{replies}: {:?}", run.ran());
    }
}

/// The internet goes as soon as the model was asked so many times, for ten
/// minutes.
async fn run_offline(replies: impl IntoIterator<Item = Script>, asked: usize) -> Run {
    let world = World::new(settings());
    world.decider.probability.set(0.6);
    let model = ScriptedModel::new(replies);
    let planner = planner(&world, &model);
    let goes = async {
        while model.turns() < asked {
            sleep(Duration::from_millis(100)).await;
        }
        world.online.set(false);
        sleep(Duration::from_secs(600)).await;
        assert_eq!(model.turns(), asked, "not meanwhile");
        world.online.set(true);
    };
    let ((), outcome) = LocalSet::new().run_until(join(goes, planner.run())).await;
    Run { world, model, outcome }
}

/// The program of a plan may say it before anybody is sure.
fn no_way() -> Script {
    let offline = Trouble::Offline { of: "Claude Code" };
    Script {
        before_first: Duration::from_secs(1),
        between: Duration::from_secs(1),
        ..ModelError::other("no way to it").means(offline).into()
    }
}

#[tokio::test(start_paused = true)]
async fn without_internet_a_run_waits() {
    let run = run_offline([DONE.into()], 0).await;
    assert_eq!((run.outcome.clone(), run.model.turns()), (done("it is open"), 1));
}

#[tokio::test(start_paused = true)]
async fn a_reply_that_loses_the_internet_goes_on_from_what_it_did() {
    let long = Script {
        deltas: [CLICK, "click 20 20\n"].map(Into::into).into(),
        between: Duration::from_secs(9),
        ..Script::default()
    };
    let fails = Script {
        deltas: vec![CLICK.into()],
        before_first: Duration::ZERO,
        ..no_way()
    };
    for reply in [long, fails] {
        let run = run_offline([reply, DONE.into()], 1).await;
        assert_eq!((run.outcome.clone(), run.model.turns()), (done("it is open"), 2));
        assert_eq!(run.ran(), ["click 10 10", "done \"it is open\""]);
        assert!(run.prompt(2).contains(CUT_OFF));
    }
}

/// It has written nothing yet.
#[tokio::test(start_paused = true)]
async fn a_model_that_loses_the_internet_is_asked_again_with_the_same_news() {
    let late = Script {
        before_first: Duration::from_secs(9),
        ..DONE.into()
    };
    for reply in [late, no_way()] {
        let run = run_offline(["click 10 10\nclick 5000 1\n".into(), reply, DONE.into()], 2).await;
        assert_eq!((run.outcome.clone(), run.model.turns()), (done("it is open"), 3));
        assert!(run.prompt(2).contains("rejected"));
        let told = run.prompt(3);
        assert!(told.contains("rejected") && !told.contains(CUT_OFF), "{told}");
    }
}

#[tokio::test(start_paused = true)]
async fn going_round_in_circles_ends_the_run() {
    let world = World::new(settings());
    world.hands.reacts.set(false);
    world.decider.probability.set(0.3);
    let run = run(world, [CLICK; 6]).await;
    assert_eq!(run.outcome, Outcome::Stuck(vec!["click 10 10".into()]));
    assert_eq!((run.ran().len(), run.model.turns()), (2, 3));
    assert!(run.prompt(3).contains("exactly the same actions"));
}

/// It opens a menu, closes it, and opens it again. The limits of the turns and
/// of the time are for whoever wants them.
#[tokio::test(start_paused = true)]
async fn a_longer_circle_ends_the_run_too() {
    let world = World::new(Settings {
        max_turns: u32::MAX,
        max_time: Duration::MAX,
        ..settings()
    });
    world.hands.reacts.set(false);
    world.decider.probability.set(0.3);
    let run = run(world, ["click 10 10\n", "press escape\n"].into_iter().cycle().take(20)).await;
    assert_eq!((run.outcome.as_str(), run.model.turns()), ("stuck", 5));
    assert!(run.prompt(4).contains(AGAIN) && run.prompt(4).ends_with("Turn 4. Reply with command lines only."));
}

/// It clicks somewhere else each time, and this comes of it. Nothing limits its turns.
async fn clicked(ends: &[Option<&'static str>]) -> Run {
    let world = World::new(Settings {
        max_turns: u32::MAX,
        max_time: Duration::MAX,
        ..settings()
    });
    world.decider.probability.set(0.6);
    world.hands.fails.borrow_mut().extend(ends);
    let replies = (1..=ends.len()).map(|n| format!("click {n}0 10\n"));
    let replies = replies.chain([DONE.to_owned()]).map(|reply| Script::from(&*reply));
    run(world, replies).await
}

/// A page that moves under each click: no reply is like the one before.
#[tokio::test(start_paused = true)]
async fn a_model_that_does_not_get_through_goes_another_way_or_ends() {
    const MOVED: Option<&str> = Some("stale_target");
    let heard = |run: &Run| {
        let turns = 1..=run.model.turns();
        turns
            .filter(|n| run.prompt(*n).contains(ANOTHER_WAY))
            .collect::<Vec<_>>()
    };
    let six = clicked(&[MOVED; 9]).await;
    assert_eq!(
        (&six.outcome, six.model.turns()),
        (&Outcome::Blocked(Obstacle::Moves), 6)
    );
    assert_eq!(heard(&six), [4], "once, after the third");
    let counts_anew = clicked(&[MOVED, MOVED, None, MOVED, MOVED, MOVED, None, MOVED]).await;
    assert_eq!(counts_anew.outcome, done("it is open"));
    assert_eq!(heard(&counts_anew), [7]);
    // An app that is not there: the hint alone leads nowhere.
    let missing = clicked(&[Some("open_not_found"); 9]).await;
    assert_eq!(missing.outcome, Outcome::Blocked(Obstacle::IsMissing));
    // One that only talks to itself writes no command at all, and what a small one copies is none.
    for writes in ["I am sorry, I cannot do that.\n", "click 488 588 [left] [x1]\n"] {
        let world = World::new(Settings {
            max_turns: u32::MAX,
            ..settings()
        });
        let run = run(world, [writes; 9]).await;
        assert_eq!(
            (&run.outcome, run.model.turns()),
            (&Outcome::Blocked(Obstacle::NoCommand), 6)
        );
    }
    assert_eq!(
        Obstacle::NoCommand.told(&ENGLISH.gave_up),
        "Try again, or pick another model."
    );
}

#[tokio::test(start_paused = true)]
async fn turns_and_time_run_out() {
    let short = |settings| {
        let world = World::new(settings);
        world.decider.probability.set(0.3);
        world
    };
    let clicks = ["click 1 1\n", "click 2 2\n", "click 3 3\n"];
    let turns = run(
        short(Settings {
            max_turns: 3,
            ..settings()
        }),
        clicks,
    )
    .await;
    assert_eq!(turns.outcome, Outcome::OutOfTurns(3));
    let slow = clicks.map(|c| Script {
        before_first: Duration::from_secs(40),
        ..c.into()
    });
    let time = run(short(settings()), slow).await;
    assert_eq!((time.outcome, time.model.turns()), (Outcome::OutOfTime, 2));
}

#[tokio::test(start_paused = true)]
async fn a_stop_ends_the_run_at_once_and_lets_the_mouse_go() {
    let world = World::new(settings());
    let reply = Script {
        deltas: ["move 5 5\nhold mouse\nmove 50 50\n", "release mouse\n"]
            .map(Into::into)
            .into(),
        between: Duration::from_secs(20),
        ..Script::default()
    };
    let model = ScriptedModel::new([reply]);
    let planner = planner(&world, &model);
    let start = Instant::now();
    let stop = async {
        sleep(Duration::from_secs(1)).await;
        planner.runner.stop("you said stop");
    };
    let (outcome, ()) = LocalSet::new()
        .run_until(futures_util::future::join(planner.run(), stop))
        .await;
    assert_eq!(outcome, Outcome::Stopped("you said stop".into()));
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(world.hands.ran()[3..], ["move 5 5", "release mouse"]);
}

#[tokio::test(start_paused = true)]
async fn a_screen_that_changes_by_itself_ends_the_turn() {
    let world = World::new(settings());
    let reply = Script {
        deltas: ["wait 5\n", "click 10 10\n"].map(Into::into).into(),
        between: Duration::from_secs(5),
        ..Script::default()
    };
    let model = ScriptedModel::new([reply, DONE.into()]);
    let (planner, ring) = (planner(&world, &model), world.ring.clone());
    let dialog = async {
        sleep(Duration::from_secs(2)).await;
        ring.push(frame_at(2, 2.0));
    };
    let (outcome, ()) = LocalSet::new()
        .run_until(futures_util::future::join(planner.run(), dialog))
        .await;
    assert_eq!((outcome, model.turns()), (done("it is open"), 2));
    assert_eq!(world.hands.ran(), ["wait 5", "done \"it is open\""]);
    assert!(model.prompt(1).contains("The screen changed unexpectedly"));
}

/// A video, news that slide by: whatever the model writes for that place, it looks
/// different by then. It was never clicked, and nothing ended the run.
#[tokio::test(start_paused = true)]
async fn a_place_that_never_rests_is_clicked_the_second_time() {
    let world = World::new(settings());
    world.hands.reacts.set(false);
    world.decider.probability.set(0.3);
    let click = || Script {
        before_first: Duration::from_secs(2),
        ..CLICK.into()
    };
    let model = ScriptedModel::new([click(), click(), DONE.into()]);
    let (planner, ring) = (planner(&world, &model), world.ring.clone());
    let video = async {
        for n in 2..=9 {
            sleep(Duration::from_millis(700)).await;
            let size = 20 + n as i64;
            ring.push(screen(
                n,
                0.7 * n as f64,
                Area::within(0, 0, size * (n as i64 % 2), size, 1000, 800),
            ));
        }
    };
    let (_, ()) = LocalSet::new().run_until(join(planner.run(), video)).await;
    assert!(
        model.prompt(1).contains("click 10 10 (error: stale_target)"),
        "{}",
        model.prompt(1)
    );
    assert_eq!(world.hands.ran()[0], "click 10 10");
}

#[tokio::test(start_paused = true)]
async fn a_run_waits_while_the_client_holds_the_screen() {
    let world = World::new(settings());
    world.hold.report(Some("a password field".into()));
    let (hold, ring) = (world.hold.clone(), world.ring.clone());
    let model = ScriptedModel::new([DONE, DONE]);
    let first = planner(&world, &model);
    let resume = async {
        sleep(Duration::from_secs(10)).await;
        hold.report(None);
        ring.notify();
        let mut frame = frame_at(2, 10.0);
        frame.hold_generation = hold.mark();
        ring.push(frame);
    };
    let (outcome, ()) = LocalSet::new()
        .run_until(futures_util::future::join(first.run(), resume))
        .await;
    assert_eq!(outcome, done("it is open"));

    world.hold.report(Some("a password field".into()));
    let outcome = LocalSet::new().run_until(planner(&world, &model).run()).await;
    let why = "the app stopped sending the screen: a password field";
    assert_eq!(outcome, Outcome::Unseen(why.into()));
}

#[tokio::test(start_paused = true)]
async fn a_run_says_why_it_never_saw_the_screen() {
    for (kept_back, why) in [
        (None, NO_PICTURE),
        (
            Some("a password field"),
            "the app stopped sending the screen: a password field",
        ),
    ] {
        let world = World {
            ring: Rc::new(FrameRing::new(8)),
            ..World::new(settings())
        };
        world.hold.report(kept_back.map(Into::into));
        let model = ScriptedModel::new([DONE]);
        let outcome = LocalSet::new().run_until(planner(&world, &model).run()).await;
        assert_eq!(outcome, Outcome::Unseen(why.into()));
        assert_eq!(model.turns(), 0);
    }
}

#[tokio::test(start_paused = true)]
async fn guide_answers_once_and_looks_closer_when_it_asks_to() {
    let guide = || {
        World::new(Settings {
            mode: Mode::Guide,
            ..settings()
        })
    };
    let answered = run(guide(), ["say \"Click Send\"\n", "say \"again\"\n"]).await;
    assert_eq!((answered.outcome, answered.model.turns()), (done("Click Send"), 1));

    let world = guide();
    world.ring.push(screen(2, 0.0, None));
    let looked = run(world, ["inspect 10 10 100 100\n", "say \"It is blue\"\n"]).await;
    assert_eq!((looked.outcome.clone(), looked.model.turns()), (done("It is blue"), 2));
    assert_eq!(looked.model.sent.borrow()[1].images, 2);
    assert!(looked.prompt(2).contains("Image 2 shows inspect (10, 10, 110, 110)"));

    let refused = run(guide(), ["click 1 1\n", "say \"Click it\"\n"]).await;
    assert!(refused.model.turns() == 2 && refused.prompt(2).contains("Guide mode never acts"));
}

#[tokio::test(start_paused = true)]
async fn opening_an_app_is_done_only_when_it_is_in_front() {
    let world = World::new(Settings {
        max_turns: 1,
        ..settings()
    });
    world.hands.report.borrow_mut().front_app = Some("Slack".into());
    let run = run(world, ["open \"Notes\"\ndone \"it is open\"\n"]).await;
    assert!(run.outcome.why().unwrap().contains("\"Notes\" is not in front"));
}

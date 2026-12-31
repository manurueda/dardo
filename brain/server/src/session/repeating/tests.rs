use dardo_gate::early::Why;
use dardo_kernel::decider::{DecideError, NOTHING_TO_SEE};
use dardo_kernel::model::Cause;
use dardo_kernel::testing::{Reply, ScriptedModel};
use dardo_kernel::{Config, ModelError};
use dardo_lines::Verb;
use dardo_lines::testing::line;
use dardo_list::{Ended, Hand, Hold, How, Work};
use dardo_live::News;
use dardo_protocol::brain::{RepeatTo, RepeatUntil};
use dardo_providers::{Trouble, Where};
use futures_util::FutureExt;
use serde_json::{Value, json};
use tokio::time::Instant;

use super::*;
use crate::session::live::testing::{config, desk, list, they_say, while_they_talk};
use crate::session::testing::{World, judged, judged_by_words, named};

const LOOK: &str = "every 60 look \"See whether Ada has written\" until \"Ada has written\"";

/// What a line of a model asks for, after they have said that. One that sends and does not say what is written once more,
/// as the model is told: it begins without a yes.
fn wish(world: &World, text: &str) -> Result<String, String> {
    let said = Theirs::request(text);
    let begins = || at_once(world, text, &said);
    match begins() {
        Err(why) if why.contains("saying \"WORDS\"") => begins(),
        answer => answer,
    }
}

/// Nobody is asked anything.
fn at_once(world: &World, text: &str, said: &Theirs) -> Result<String, String> {
    let answer = wish_after(world, text, said).now_or_never();
    answer.unwrap_or_else(|| panic!("they are asked: {text}"))
}

pub(super) async fn wish_after(world: &World, text: &str, said: &Theirs) -> Result<String, String> {
    match line(text).verb {
        Verb::Repeat(line) => {
            let asks_first = AskedFor::in_words(&said.all).asks_first();
            wants(
                &world.place,
                || world.place.floor.take().map(Rc::new),
                line,
                said,
                asks_first,
            )
            .await
        }
        other => panic!("{other:?}"),
    }
}

/// An app that shows them, with a picture of its screen.
fn world() -> World {
    World::new(json!({"capabilities": ["repeats"]}), ScriptedModel::new([""; 0]))
}

pub(super) async fn pass(seconds: u64) {
    sleep(Duration::from_secs(seconds)).await;
}

pub(super) fn found(world: &World) -> Vec<String> {
    world.app.values("repeat.found", "what")
}

/// What the app was told of them last.
pub(super) fn told(world: &World) -> Value {
    world.app.heard("repeats.now").pop().unwrap()["all"].take()
}

fn answers(world: &World, choice: &str) {
    world.services.decider.choice.replace(Some(choice.into()));
}

/// Another screen, as anybody sees: each picture is only a little lighter than the one before.
fn another_screen(world: &World) {
    (0..60).for_each(|_| world.app.show_screen());
}

/// The app tells whether they type or click just now.
async fn acts(world: &World, acts: bool) {
    let state = json!({"held": [], "frontmost_app": "Notes", "pointer": {"x": 0, "y": 0}, "acts": acts});
    world.say("client.state", state).await;
}

/// So often somebody was asked whether it is so, or is so once more.
fn asked(world: &World) -> usize {
    let asked = world.services.decider.asked.borrow();
    let is_one = |names: &&Vec<String>| names[..] == ["is_so"] || names[..] == ["is_so_again"];
    asked.iter().filter(is_one).count()
}

/// The settings that everybody has: it counts down, and can do things at once. Whatever a click hits there is this button,
/// and this is what the model writes in a job.
fn acting(button: &str, at_once: bool, writes: &str) -> World {
    let asked = json!({
        "mode": "drive", "confirmations": false, "ultra_fast": at_once, "sends": true, "pays": false, "signs_in": false,
        "capabilities": ["ax.at", "countdown", "repeats"],
    });
    let world = World::with(asked, ScriptedModel::new([""; 0]), judged_by_words());
    world.services.kept.replace(Some(ScriptedModel::new([writes; 2])));
    world.app.there.replace(Some(named("AXButton", button)));
    world
}

const CLICKS: &str = "click 10 10\nDONE Done.";

/// It waits for their yes, and does nothing by itself.
fn waits_for_a_yes(world: &World) -> bool {
    let asked = world.app.heard("confirm.request");
    let is_one = asked.len() == 1 && asked[0].get("by_itself").is_none();
    is_one && world.app.lines().is_empty()
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_to_be_said_comes_at_its_times() {
    let world = World::unseen(json!({"capabilities": ["repeats"]}));
    wish(&world, "every 60 tell \"Get up\" times 2").unwrap();
    pass(59).await;
    assert!(found(&world).is_empty());
    pass(2).await;
    assert_eq!(found(&world), ["Get up"]);
    pass(60).await;
    assert_eq!(found(&world), ["Get up", "Get up"]);
    pass(600).await;
    assert_eq!(found(&world).len(), 2, "that was all they wanted");
}

/// So much of their plan is used, and it begins anew in so many seconds.
pub(super) fn used(world: &World, percent: u32, seconds: f64) {
    let all = vec![Limit {
        hours: 5,
        percent,
        until: now() + seconds,
    }];
    world.place.config.limits.say(Limits { at: now(), all });
}

/// The models run on that plan: when one of them fails, it has no more.
pub(super) fn on_the_plan(world: &World, model: &ScriptedModel) {
    for plan in [&world.services.decider.plan, &model.plan] {
        plan.replace(Some(world.place.config.limits.clone()));
    }
}

pub(super) fn no_more() -> DecideError {
    DecideError::Malformed("You've hit your limit".into())
}

const USED_UP: &str = "Waiting: your Claude plan is used up";

/// "At 99 %, change the account": it is most wanted when there is nearly no more.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_look_waits_for_the_plan_and_does_not_end() {
    let world = world();
    on_the_plan(&world, &ScriptedModel::default());
    let _shown = world.place.config.limits.follow();
    used(&world, 100, 7200.0);
    world.services.decider.error.replace(Some(no_more()));
    wish(&world, LOOK).unwrap();
    pass(3000).await;
    assert_eq!(found(&world), [USED_UP], "they hear it once");
    assert!((9..=11).contains(&asked(&world)), "each 5 minutes: {}", asked(&world));
    assert_eq!(told(&world)[0]["state"], "held");
    // They want to see whether there is more by now.
    wish(&world, "repeat r_1 now").unwrap();
    pass(5).await;
    assert_eq!(found(&world), [USED_UP, USED_UP]);
    // They have taken another account, and it looks as often as ever.
    world.place.config.limits.forget();
    world.services.decider.error.take();
    answers(&world, SHOWN);
    pass(60).await;
    assert_eq!(found(&world).pop().unwrap(), "Ada has written");
}

/// Ada may have written all that time.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_could_not_look_does_not_say_that_it_has_not_happened() {
    let world = world();
    on_the_plan(&world, &ScriptedModel::default());
    let _shown = world.place.config.limits.follow();
    used(&world, 100, 6.0 * 86_400.0);
    world.services.decider.error.replace(Some(no_more()));
    wish(&world, LOOK).unwrap();
    pass(5 * 86_400).await;
    let until = RepeatTo::Until(Some(RepeatUntil::At(now() + 60.0)));
    let changed = world.services.repeats.change(|all| all.change("r_1", &until, now()));
    changed.unwrap();
    pass(120).await;
    let over = "Time is up, and I could not check it: Ada has written";
    assert_eq!(found(&world), [USED_UP, over]);
}

/// Nobody could look for a while. Then somebody did, and saw that it has not happened.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_has_looked_again_says_that_it_has_not_happened() {
    let world = world();
    on_the_plan(&world, &ScriptedModel::default());
    let _shown = world.place.config.limits.follow();
    used(&world, 100, 600.0);
    world.services.decider.error.replace(Some(no_more()));
    wish(&world, LOOK).unwrap();
    pass(500).await;
    assert_eq!(found(&world), [USED_UP]);
    world.services.decider.error.take();
    answers(&world, NOT_SHOWN);
    pass(400).await;
    let until = RepeatTo::Until(Some(RepeatUntil::At(now() + 30.0)));
    let changed = world.services.repeats.change(|all| all.change("r_1", &until, now()));
    changed.unwrap();
    pass(60).await;
    let over = "Time is up, and it has not happened: Ada has written";
    assert_eq!(found(&world), [USED_UP, over]);
}

/// Ada may have written while the computer slept, or while the screen was locked.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_has_not_looked_for_long_does_not_say_it_either() {
    let world = world();
    answers(&world, NOT_SHOWN);
    let until = RepeatUntil::At(now() + 3600.0);
    wish(&world, LOOK).unwrap();
    let changed = world
        .services
        .repeats
        .change(|all| all.change("r_1", &RepeatTo::Until(Some(until)), now()));
    changed.unwrap();
    pass(100).await;
    world.place.config.online.set(false);
    pass(3600).await;
    let over = "Time is up, and I could not check it: Ada has written";
    assert_eq!(found(&world), [over]);
}

/// The plan has no more. Somebody types there for a moment, and then the chat is as it was: that picture is known, and no
/// model is asked about it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_picture_that_is_known_says_nothing_of_the_plan() {
    let can = json!({"capabilities": ["repeats", "ax.looks"]});
    let world = World::new(can, ScriptedModel::new([""; 0]));
    on_the_plan(&world, &ScriptedModel::default());
    let _shown = world.place.config.limits.follow();
    used(&world, 100, 4.0 * 3600.0);
    world.app.alone.set(Some(100));
    answers(&world, NOT_SHOWN);
    wish(&world, &format!("{LOOK} in \"Messages\"")).unwrap();
    pass(5).await;
    world.services.decider.error.replace(Some(no_more()));
    for _ in 0..5 {
        world.app.alone.set(Some(200));
        pass(301).await;
        world.app.alone.set(Some(100));
        pass(301).await;
    }
    assert_eq!(found(&world), [USED_UP], "they hear it once");
}

/// The service answers nobody since the first look, and Ada may have written.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_got_no_answer_does_not_say_that_it_has_not_happened() {
    let world = world();
    answers(&world, NOT_SHOWN);
    wish(&world, LOOK).unwrap();
    pass(5).await;
    let nobody = DecideError::Unreachable("nobody is there".into());
    world.services.decider.error.replace(Some(nobody));
    another_screen(&world);
    let until = RepeatTo::Until(Some(RepeatUntil::At(now() + 800.0)));
    let changed = world.services.repeats.change(|all| all.change("r_1", &until, now()));
    changed.unwrap();
    pass(900).await;
    let over = "Time is up, and I could not check it: Ada has written";
    assert_eq!(found(&world), [over]);
}

/// It was refused, then it saw that it has not happened, and the time is up before its next turn.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_last_look_counts_and_not_a_refusal_before_it() {
    let world = world();
    on_the_plan(&world, &ScriptedModel::default());
    let _shown = world.place.config.limits.follow();
    used(&world, 100, 7200.0);
    world.services.decider.error.replace(Some(no_more()));
    wish(&world, LOOK).unwrap();
    pass(290).await;
    assert_eq!((found(&world), asked(&world)), (vec![USED_UP.to_owned()], 1));
    world.services.decider.error.take();
    answers(&world, NOT_SHOWN);
    let until = RepeatTo::Until(Some(RepeatUntil::At(now() + 40.0)));
    let changed = world.services.repeats.change(|all| all.change("r_1", &until, now()));
    changed.unwrap();
    pass(60).await;
    let over = "Time is up, and it has not happened: Ada has written";
    assert_eq!(found(&world), [USED_UP, over]);
}

/// The job, refused, and the look beside it in one answer. In the next one the same line again, as it was told.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_same_line_again_is_enough_beside_a_look() {
    let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["done \"Done.\""; 12]);
    answers(&world, NOT_SHOWN);
    let look = "every 600 look \"See how much of my plan is used\" until \"99 % of my plan is used\"";
    let job = "every 600 do \"Write in Notes how much of my plan is used\" until \"99 % of my plan is used\"";
    assert!(wish(&world, job).is_err());
    wish(&world, look).unwrap();
    pass(5).await;
    let again = wish(&world, job);
    assert!(again.is_ok(), "{again:?}");
}

/// "Write the same line again", and it writes both of its lines again.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_writes_the_look_and_the_job_again_gets_both() {
    let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["done \"Done.\""; 12]);
    answers(&world, NOT_SHOWN);
    let look = "every 60 look \"See whether there are tickets\" until \"There are tickets\"";
    let job = "every 60 do \"Reload the page\" until \"There are tickets\"";
    let mut last = Ok(String::new());
    for _ in 0..3 {
        wish(&world, look).unwrap();
        last = wish(&world, job);
        pass(5).await;
    }
    assert!(last.is_ok(), "{last:?}");
}

/// They see each job that fails.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_job_waits_until_the_plan_begins_anew() {
    let no_more = Reply::from(ModelError::new(Cause::Other, "You've hit your limit"));
    let model = ScriptedModel::new([no_more, "done \"It is new\"".into()]);
    let world = World::new(json!({"capabilities": ["repeats"]}), model.clone());
    on_the_plan(&world, &model);
    let _shown = world.place.config.limits.follow();
    world.services.record.keep(true);
    used(&world, 100, 7200.0);
    wish(&world, "every 60 do \"Reload the page\"").unwrap();
    pass(7100).await;
    assert_eq!(world.orders().len(), 1, "once, and they have read why");
    assert_eq!(
        (found(&world), told(&world)[0]["state"].take()),
        (vec![USED_UP.to_owned()], json!("held"))
    );
    let asked = world.services.asks_limits.get();
    assert!((20..=24).contains(&asked), "each 5 minutes: {asked}");
    pass(150).await;
    assert_eq!(world.orders().len(), 2, "there is more now");
    assert_eq!(told(&world).as_array().unwrap().len(), 1, "it goes on");
}

/// The model that does the job has a week of its own, and that is used up. The one that looks answers each minute.
#[tokio::test(flavor = "local", start_paused = true)]
async fn one_that_is_refused_does_not_try_each_time_that_another_model_answers() {
    let no_more = |_| Reply::from(ModelError::new(Cause::Other, "You've hit your limit"));
    let model = ScriptedModel::new((0..60).map(no_more));
    let world = World::new(json!({"capabilities": ["repeats"]}), model.clone());
    on_the_plan(&world, &model);
    world.services.record.keep(true);
    let _shown = world.place.config.limits.follow();
    used(&world, 100, 6.0 * 86_400.0);
    answers(&world, NOT_SHOWN);
    wish(&world, "every 60 do \"Write in Notes how far the work is\"").unwrap();
    wish(&world, LOOK).unwrap();
    for _ in 0..60 {
        pass(60).await;
        another_screen(&world);
    }
    assert!(asked(&world) > 50, "{} looks", asked(&world));
    assert_eq!(world.orders().len(), 5, "after 5, 10, 15 and 20 minutes more");
    assert_eq!(found(&world), [USED_UP]);
}

/// The five hours are over, and 99.2 percent of the week are used, which is 100 for people: the model answers.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_job_waits_for_the_first_limit_and_not_for_the_last_one() {
    let no_more = Reply::from(ModelError::new(Cause::Other, "You've hit your limit"));
    let works = (0..20).map(|_| Reply::from("done \"It is new\""));
    let model = ScriptedModel::new([no_more].into_iter().chain(works));
    let world = World::new(json!({"capabilities": ["repeats"]}), model.clone());
    on_the_plan(&world, &model);
    world.services.record.keep(true);
    let _shown = world.place.config.limits.follow();
    let (evening, monday) = (now() + 3600.0, now() + 6.0 * 86_400.0);
    let limit = |hours, until| Limit {
        hours,
        percent: 100,
        until,
    };
    let all = vec![limit(5, evening), limit(168, monday)];
    world.place.config.limits.say(Limits { at: now(), all });
    wish(&world, "every 600 do \"Write in Notes how far the work is\"").unwrap();
    pass(3500).await;
    assert_eq!(world.orders().len(), 1);
    pass(1900).await;
    assert_eq!(world.orders().len(), 4);
    assert_eq!(found(&world), [USED_UP]);
}

/// They have taken another account, anywhere on this computer. Somebody says so, or a model has answered them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_job_goes_on_once_somebody_knows_that_there_is_more() {
    for is_told in [true, false] {
        let no_more = Reply::from(ModelError::new(Cause::Other, "You've hit your limit"));
        let model = ScriptedModel::new([no_more, "done \"It is new\"".into()]);
        let world = World::new(json!({"capabilities": ["repeats"]}), model.clone());
        on_the_plan(&world, &model);
        world.services.record.keep(true);
        let _shown = world.place.config.limits.follow();
        used(&world, 100, 7200.0);
        wish(&world, "every 60 do \"Reload the page\"").unwrap();
        pass(1200).await;
        assert_eq!(world.orders().len(), 1);
        match is_told {
            true => used(&world, 20, 7200.0),
            false => world.place.config.limits.answers(true),
        }
        pass(5).await;
        assert_eq!(world.orders().len(), 2, "{is_told}");
        assert_eq!(found(&world), [USED_UP]);
    }
}

/// 99.1 % is 100 for people, and whoever pays for more than the plan goes on after it. A turn that comes to nothing for a
/// reason of its own says nothing of the plan.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_job_goes_on_while_the_model_answers_however_much_is_used() {
    for first in [
        "FAILED \"There is no such note.\"",
        "Which of the two notes do you mean?",
    ] {
        let world = acting("Reload", true, "DONE Done.");
        let model = ScriptedModel::new([first].into_iter().chain(["DONE Done."; 40]));
        on_the_plan(&world, &model);
        world.services.kept.replace(Some(model));
        world.services.record.keep(true);
        let _shown = world.place.config.limits.follow();
        used(&world, 100, 6.0 * 86_400.0);
        wish(&world, "every 600 do \"Write in Notes how far the work is\"").unwrap();
        pass(6 * 3600).await;
        assert!(
            world.orders().len() > 30,
            "{} turns in six hours: {}",
            world.orders().len(),
            told(&world)
        );
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_job_that_needs_no_model_does_not_wait_for_the_plan() {
    let asks = json!({"mode": "drive", "capabilities": ["ax.focus", "repeats"], "sends": true});
    let world = World::with(asks, ScriptedModel::new([""; 0]), judged_by_words());
    on_the_plan(&world, &ScriptedModel::default());
    let _shown = world.place.config.limits.follow();
    used(&world, 100, 7200.0);
    world.services.decider.error.replace(Some(no_more()));
    wish(&world, LOOK).unwrap();
    wish(&world, "every 60 do \"Press tab\"").unwrap();
    pass(3600).await;
    let pressed = world.app.lines().len();
    assert!(pressed > 55, "{pressed} times in an hour: {}", told(&world));
}

/// Whoever thinks is not Claude, and says in how many seconds there is more.
fn groq_has_no_more(wait: Option<u64>) -> Reply {
    Reply::from(ModelError::other("HTTP 429").means(Trouble::NoMore { of: "Groq", wait }))
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_job_waits_until_somebody_else_has_more() {
    let model = ScriptedModel::new([groq_has_no_more(Some(7200)), "done \"It is new\"".into()]);
    let world = World::new(json!({"capabilities": ["repeats"]}), model.clone());
    on_the_plan(&world, &model);
    world.services.record.keep(true);
    wish(&world, "every 60 do \"Reload the page\"").unwrap();
    pass(7100).await;
    assert_eq!(world.orders().len(), 1);
    let groq = "Groq gives you no more for now.".to_owned();
    assert_eq!(
        (found(&world), told(&world)[0]["state"].take()),
        (vec![groq], json!("held"))
    );
    assert_eq!(
        world.services.asks_limits.get(),
        0,
        "nobody asks how much of Claude's is used"
    );
    pass(130).await;
    assert_eq!(world.orders().len(), 2, "there is more now");
    assert_eq!(told(&world).as_array().unwrap().len(), 1, "it goes on");
}

/// It answers so many times a minute, and does so again before they have read that it does not.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_limit_for_each_minute_is_nothing_to_tell_them_of() {
    let no_more = |_| groq_has_no_more(Some(90));
    let model = ScriptedModel::new((0..8).map(no_more).chain((0..60).map(|_| "done \"It is new\"".into())));
    let world = World::new(json!({"capabilities": ["repeats"]}), model.clone());
    on_the_plan(&world, &model);
    world.services.record.keep(true);
    wish(&world, "every 60 do \"Reload the page\"").unwrap();
    pass(3600).await;
    assert!(found(&world).is_empty(), "{:?}", found(&world));
    assert!(world.orders().len() > 40, "{}", world.orders().len());
}

/// Google says of a free key that it is used up for the day, and not when the next one begins.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_used_up_for_the_day_goes_on_once_there_is_more() {
    let no_more = |_| {
        let said = ModelError::status(429, Some(f64::INFINITY), "used up for the day");
        Reply::from(said.means(Trouble::NoMore {
            of: "Google",
            wait: None,
        }))
    };
    let model = ScriptedModel::new((0..8).map(no_more).chain((0..60).map(|_| "done \"It is new\"".into())));
    let world = World::new(json!({"capabilities": ["repeats"]}), model.clone());
    on_the_plan(&world, &model);
    world.services.record.keep(true);
    wish(&world, "every 600 do \"Reload the page\"").unwrap();
    pass(7 * 3600).await;
    let tried = world.orders().len();
    assert!((6..=8).contains(&tried), "once an hour: {tried}");
    assert_eq!(found(&world), ["Google gives you no more for now."]);
    pass(3 * 3600).await;
    assert!(world.orders().len() > tried + 6, "there is more now");
    assert_eq!(told(&world).as_array().unwrap().len(), 1, "it goes on");
}

/// It does not say when: the same as with their plan of Claude.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_somebody_else_refuses_without_an_end_ends_as_all_that_fails() {
    let model = ScriptedModel::new((0..9).map(|_| groq_has_no_more(None)));
    let world = World::new(json!({"capabilities": ["repeats"]}), model.clone());
    on_the_plan(&world, &model);
    wish(&world, "every 60 do \"Reload the page\"").unwrap();
    pass(3600).await;
    assert_eq!(found(&world), ["Stopped, because it fails each time: Reload the page"]);
}

/// With no limit that is full nobody knows when there is more, as when the money that they put in is spent.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_refused_with_no_limit_that_begins_anew_ends_as_all_that_fails() {
    let world = world();
    on_the_plan(&world, &ScriptedModel::default());
    let _shown = world.place.config.limits.follow();
    used(&world, 40, 7200.0);
    world.services.decider.error.replace(Some(no_more()));
    wish(&world, LOOK).unwrap();
    pass(3600).await;
    assert_eq!(
        found(&world),
        ["Stopped, because it fails each time: See whether Ada has written"]
    );
    assert_eq!(
        world.services.asks_limits.get(),
        5,
        "each time somebody asks how much is used"
    );
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn an_app_that_cannot_show_them_says_it() {
    let world = World::unseen(json!({}));
    wish(&world, "every 60 tell \"Get up\"").unwrap();
    pass(61).await;
    assert!(found(&world).is_empty());
    assert!(world.app.heard("repeats.now").is_empty());
    assert_eq!(world.app.values("say", "text"), ["Get up"]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_app_hears_of_each_change_and_makes_them_itself() {
    let world = World::unseen(json!({"capabilities": ["repeats"]}));
    pass(1).await;
    assert_eq!(told(&world), json!([]));
    assert_eq!(
        wish(&world, "every 600 tell \"Get up\"").unwrap(),
        "r_1 goes on by itself from now on"
    );
    pass(1).await;
    assert_eq!(told(&world)[0]["every"], 600);
    let heard = world.app.heard("repeats.now").len();
    pass(120).await;
    assert_eq!(world.app.heard("repeats.now").len(), heard, "only the time goes on");
    world
        .say("repeat.change", json!({"id": "r_1", "to": {"every": 300}}))
        .await;
    assert_eq!(told(&world)[0]["every"], 300);
    world.say("repeat.change", json!({"id": "r_1", "to": "now"})).await;
    pass(1).await;
    assert_eq!(found(&world), ["Get up"]);
    world.say("repeat.change", json!({"id": "r_1", "to": "stop"})).await;
    assert_eq!(told(&world), json!([]));
    world.say("repeat.change", json!({"id": "r_1", "to": "stop"})).await;
    assert_eq!(world.app.values("error", "code"), ["bad_event"]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_job_is_done_again_and_again_as_an_order_of_theirs() {
    let (world, _) = World::planning(json!({}), ["done \"It is new\"", "done \"It is new\""]);
    world.services.record.keep(true);
    wish(&world, "every 60 do \"Reload the page\"").unwrap();
    pass(5).await;
    let orders = || -> Vec<(String, By)> { world.orders().into_iter().map(|one| (one.said, one.by)).collect() };
    let order = ("Reload the page".to_owned(), By::Again);
    assert_eq!(orders(), std::slice::from_ref(&order));
    pass(60).await;
    assert_eq!(orders(), [order.clone(), order]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_looks_until_it_is_so_and_asks_nobody_twice_about_the_same_picture() {
    let world = world();
    answers(&world, NOT_SHOWN);
    wish(&world, LOOK).unwrap();
    pass(1).await;
    assert_eq!(asked(&world), 1);
    pass(180).await;
    assert_eq!(asked(&world), 1, "the screen is as it was");
    another_screen(&world);
    pass(60).await;
    assert_eq!(asked(&world), 2);
    assert!(found(&world).is_empty());
    another_screen(&world);
    answers(&world, SHOWN);
    pass(60).await;
    assert_eq!(found(&world), ["Ada has written"]);
    assert_eq!(told(&world), json!([]));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn they_hear_that_the_time_is_up_and_it_has_not_happened() {
    let world = world();
    answers(&world, NOT_SHOWN);
    wish(&world, &format!("{LOOK} times 2")).unwrap();
    pass(30).await;
    assert!(found(&world).is_empty());
    pass(60).await;
    assert_eq!(found(&world), ["Time is up, and it has not happened: Ada has written"]);
    assert_eq!(told(&world), json!([]));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn they_hear_that_it_has_stopped_because_it_fails_each_time() {
    let world = world();
    let nobody = DecideError::Unreachable("nobody is there".into());
    world.services.decider.error.replace(Some(nobody));
    wish(&world, LOOK).unwrap();
    pass(1700).await;
    assert!(found(&world).is_empty(), "it tries again for half an hour");
    pass(200).await;
    assert_eq!(
        found(&world),
        ["Stopped, because it fails each time: See whether Ada has written"]
    );
    assert_eq!(told(&world), json!([]));
}

/// It would take none the next time either, and only they can choose another one.
#[tokio::test(flavor = "local", start_paused = true)]
async fn they_hear_at_the_first_look_that_its_model_takes_no_pictures() {
    let world = world();
    let blind = Trouble::Blind {
        id: "groq",
        model: "reads".into(),
        choose_in: Where::Settings("dardo"),
    };
    world
        .services
        .decider
        .error
        .replace(Some(DecideError::Blind(blind.clone())));
    wish(&world, LOOK).unwrap();
    pass(1).await;
    assert_eq!(
        found(&world),
        ["Stopped, because it fails each time: See whether Ada has written"]
    );
    assert_eq!(world.app.values("say", "text"), [blind.to_string()]);
    pass(600).await;
    assert_eq!((asked(&world), told(&world)), (1, json!([])));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_job_that_fails_each_time_ends_as_well() {
    let works = |turn| turn == 4;
    let replies = (0..14).map(|turn| match works(turn) {
        true => Reply::from("done \"It is new\""),
        false => Reply::from(ModelError::new(Cause::Other, "no such model")),
    });
    let world = World::new(json!({"capabilities": ["repeats"]}), ScriptedModel::new(replies));
    world.services.record.keep(true);
    wish(&world, "every 60 do \"Reload the page\"").unwrap();
    pass(3600).await;
    assert_eq!(world.orders().len(), 9);
    assert!(found(&world).is_empty(), "it counts anew after one that worked");
    pass(100).await;
    assert_eq!(world.orders().len(), 10);
    let over = "Stopped, because it fails each time: Reload the page";
    assert_eq!(found(&world), [over]);
    assert_eq!(told(&world), json!([]));
}

/// They want this twice, in an app that they do not see. `unseen`: why no picture shows it afterwards.
async fn saves_twice(world: &World, unseen: Option<&str>, judge: &str) {
    world.services.record.keep(true);
    answers(world, judge);
    let works_in = json!({"app": "Chat", "unseen": unseen});
    let state = json!({"held": [], "frontmost_app": "Notes", "pointer": {"x": 0, "y": 0}, "works_in": works_in});
    world.say("client.state", state).await;
    wish(world, "every 600 do \"Save the page and close it\" times 2").unwrap();
    pass(4 * 3600).await;
}

/// Its last window closes with it, or a judge finds nothing to go by. They read that it was not checked, and it was done.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_nobody_could_look_at_is_done_no_more_often_than_they_wanted() {
    for (mode, unseen, judge) in [
        ("background", Some("gone"), SHOWN),
        ("background", Some("no_window"), SHOWN),
        ("background", None, NOTHING_TO_SEE),
        ("drive", None, NOTHING_TO_SEE),
    ] {
        let terms = json!({"mode": mode, "capabilities": ["repeats"]});
        let (world, _) = World::planning(terms, ["press tab\ndone \"It is saved.\""; 30]);
        saves_twice(&world, unseen, judge).await;
        let saved = world.app.lines().iter().filter(|line| *line == "press tab").count();
        assert_eq!(saved, 2, "{mode} {unseen:?}");
        let not_checked = "I could not confirm that it is done.";
        assert_eq!(world.app.values("error", "message"), [not_checked; 2]);
        assert_eq!((found(&world), told(&world)), (vec![], json!([])));
    }
}

/// The line did not get through, and the model says all the same that it is done.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_plainly_failed_is_tried_again_though_nobody_could_look() {
    const SAVES: &str = "press tab\n";
    const DONE: &str = "done \"It is saved.\"\n";
    let terms = json!({"mode": "background", "capabilities": ["repeats"]});
    let replies = [SAVES, DONE, DONE, SAVES, DONE, SAVES, DONE, SAVES, DONE];
    let (world, _) = World::planning(terms, replies);
    // The app does not get the first two lines.
    world.app.fails.borrow_mut().extend(["no_echo"; 2]);
    saves_twice(&world, Some("gone"), SHOWN).await;
    assert_eq!(world.orders().len(), 3, "the first was nothing");
}

/// A no is for this time.
#[tokio::test(flavor = "local", start_paused = true)]
async fn however_often_they_say_no_it_goes_on() {
    let world = acting("Send", false, CLICKS);
    world.services.kept.replace(Some(ScriptedModel::new([CLICKS; 8])));
    wish(&world, "every 60 do \"Answer Ada that I am late\"").unwrap();
    for times in 1..=7 {
        pass(30).await;
        let asked = world.app.heard("confirm.request");
        assert_eq!(asked.len(), times);
        let no = json!({"confirm_id": asked[times - 1]["confirm_id"], "approved": false});
        world.say("confirm.reply", no).await;
        pass(30).await;
    }
    assert!(found(&world).is_empty(), "{:?}", found(&world));
    assert_eq!(told(&world).as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn once_it_is_so_it_does_what_they_wanted() {
    let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["done \"It is another one\""]);
    world.services.record.keep(true);
    answers(&world, SHOWN);
    wish(
        &world,
        "every 30 look \"See how much is used\" until \"It is 99 %\" then \"Change the account\"",
    )
    .unwrap();
    pass(5).await;
    let said: Vec<String> = world.orders().into_iter().map(|one| one.said).collect();
    assert_eq!(said, ["Change the account"]);
    assert!(found(&world).is_empty());
    assert_eq!(told(&world), json!([]));
}

/// They count on it, and may not be there to see how that ended.
#[tokio::test(flavor = "local", start_paused = true)]
async fn when_that_comes_to_nothing_they_hear_what_was_so() {
    let model = ScriptedModel::new([Reply::from(ModelError::new(Cause::Other, "You've hit your limit"))]);
    let world = World::new(json!({"capabilities": ["repeats"]}), model);
    world.services.record.keep(true);
    answers(&world, SHOWN);
    wish(&world, &format!("{LOOK} then \"Answer her that I come at six\"")).unwrap();
    pass(5).await;
    assert_eq!(world.orders().len(), 1);
    assert_eq!(found(&world), ["Ada has written"]);
    assert_eq!(told(&world), json!([]));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn an_app_behind_others_is_looked_at_where_it_is() {
    let can = json!({"capabilities": ["repeats", "ax.looks"]});
    let world = World::new(can, ScriptedModel::new([""; 0]));
    world.app.alone.set(Some(100));
    answers(&world, NOT_SHOWN);
    wish(&world, &format!("{LOOK} in \"Messages\"")).unwrap();
    pass(1).await;
    assert_eq!(world.app.values("ax.query", "looks"), ["Messages"]);
    assert_eq!(asked(&world), 1);
    // What changes in front of it is no news.
    another_screen(&world);
    pass(60).await;
    assert_eq!(asked(&world), 1);
    // It is on another page there, and would show the same in front.
    world.app.alone.set(Some(200));
    answers(&world, NOTHING_TO_SEE);
    pass(60).await;
    assert_eq!(asked(&world), 2);
    world.app.alone.set(Some(30));
    answers(&world, SHOWN);
    pass(60).await;
    assert_eq!(found(&world), ["Ada has written"]);
    assert!(world.app.lines().is_empty(), "nothing came to the front");
}

/// An order by voice has worked in the chat just now. What this one waits for is on their screen, and is looked at as soon
/// as that is in the pictures again.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_look_at_their_screen_is_none_at_an_app_behind_their_windows() {
    let world = world();
    answers(&world, NOT_SHOWN);
    wish(&world, LOOK).unwrap();
    pass(1).await;
    assert_eq!(asked(&world), 1);
    another_screen(&world);
    world.app.show_the_chat();
    pass(70).await;
    assert_eq!(asked(&world), 1, "nobody is asked whether it is so in the chat");
    answers(&world, SHOWN);
    another_screen(&world);
    pass(5).await;
    assert_eq!(found(&world), ["Ada has written"]);
}

/// Its own job has worked in the chat just now, and the pictures are on their way back.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whether_it_is_so_after_a_job_is_looked_up_on_their_screen() {
    for comes_back in [true, false] {
        let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["press tab\ndone \"It is new\""]);
        answers(&world, SHOWN);
        world.services.decider.delay.set(Duration::from_millis(100));
        // The model has to mean that it is done first, and says it twice.
        let line = "every 600 do \"Reload the chat\" until \"Ada has written\"";
        wish(&world, line).unwrap_err();
        wish(&world, line).unwrap();
        while world.app.lines().is_empty() {
            sleep(Duration::from_millis(1)).await;
        }
        sleep(Duration::from_millis(50)).await;
        world.app.show_the_chat();
        while world.place.floor.is_busy() {
            sleep(Duration::from_millis(1)).await;
        }
        sleep(Duration::from_millis(300)).await;
        assert_eq!(asked(&world), 0);
        if comes_back {
            another_screen(&world);
        }
        pass(5).await;
        assert_eq!(asked(&world), usize::from(comes_back));
    }
}

/// Nothing comes to the front of what they do for a look, and they can put it there themselves.
#[tokio::test(flavor = "local", start_paused = true)]
async fn they_hear_that_the_place_is_not_in_sight_and_nothing_is_opened() {
    for can in [json!(["repeats"]), json!(["repeats", "ax.looks"])] {
        let world = World::new(json!({"capabilities": can}), ScriptedModel::new([""; 0]));
        let looks = async |times: usize, choice: &str| {
            answers(&world, choice);
            for _ in 0..times {
                another_screen(&world);
                pass(60).await;
            }
            found(&world).len()
        };
        answers(&world, NOTHING_TO_SEE);
        wish(&world, &format!("{LOOK} in \"Messages\"")).unwrap();
        pass(5).await;
        let unseen = "Not to be seen on the screen: See whether Ada has written";
        assert_eq!(found(&world), [unseen]);
        assert_eq!(looks(20, NOTHING_TO_SEE).await, 1, "they know that by now");
        // It is gone again, and that is no moment in between.
        assert_eq!(looks(1, NOT_SHOWN).await, 1);
        assert_eq!(looks(4, NOTHING_TO_SEE).await, 1);
        assert_eq!(looks(1, NOTHING_TO_SEE).await, 2);
        assert_eq!(looks(1, SHOWN).await, 3);
        assert_eq!(found(&world), [unseen, unseen, "Ada has written"]);
        let is_trouble = |found: &Value| found["trouble"] == true;
        let trouble: Vec<bool> = world.app.heard("repeat.found").iter().map(is_trouble).collect();
        assert_eq!(
            trouble,
            [true, true, false],
            "what it finds is theirs to read, whatever comes then"
        );
        assert!(world.app.lines().is_empty(), "{can}");
    }
}

/// They are not there, or do something else. In a conversation they would have asked for it just now.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_it_would_do_for_good_waits_for_their_yes() {
    for (button, at_once, job) in [
        ("Send", false, "Answer Ada that I am late"),
        // The app says yes to what goes by itself, without a word.
        ("Send", true, "Answer Ada that I am late"),
        ("Delete", false, "Tidy the mail"),
        ("Buy", false, "Buy the ticket to Oslo"),
        ("Buy", true, "Buy the ticket to Oslo"),
        ("Allow", false, "Get the report of the day"),
        ("Authorize Acme", true, "Get the report of the day"),
        ("Grant access", false, "Get the report of the day"),
        // The browser has filled in the password.
        ("Sign in", false, "Get the report of the day"),
    ] {
        let world = acting(button, at_once, CLICKS);
        wish(&world, &format!("every 3600 do \"{job}\"")).unwrap();
        pass(30).await;
        let asked = world.app.heard("confirm.request");
        assert!(
            waits_for_a_yes(&world),
            "{button}, {at_once}: {asked:?} {:?}",
            world.app.lines()
        );
    }
    for at_once in [false, true] {
        let world = acting("Reload", at_once, CLICKS);
        wish(&world, "every 3600 do \"Reload the page\"").unwrap();
        pass(30).await;
        assert!(world.app.heard("confirm.request").is_empty(), "that does no harm");
        assert!(!world.app.lines().is_empty());
    }
}

/// The same for what a look leads to.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_it_does_once_it_is_so_waits_for_their_yes_too() {
    let world = acting("Send", false, CLICKS);
    answers(&world, SHOWN);
    wish(&world, &format!("{LOOK} then \"Answer her that I am late\"")).unwrap();
    pass(30).await;
    assert!(waits_for_a_yes(&world), "{:?}", world.app.heard("confirm.request"));
}

/// Nobody is there. Else money waits without an end, and the rest does it by itself.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_question_that_nobody_answers_goes_after_half_an_hour() {
    for button in ["Buy", "Send"] {
        let world = acting(button, false, CLICKS);
        wish(&world, "every 7200 do \"Get the ticket to Oslo\"").unwrap();
        wish(&world, "every 60 tell \"Get up\"").unwrap();
        pass(1700).await;
        assert!(waits_for_a_yes(&world), "{button}");
        let reminders = || found(&world).iter().filter(|what| **what == "Get up").count();
        assert_eq!(reminders(), 28, "they come all the same");
        pass(200).await;
        let no_yes = "It waited for your yes: Get the ticket to Oslo".to_owned();
        assert!(found(&world).contains(&no_yes), "{button}: {:?}", found(&world));
        assert!(!world.place.floor.is_busy() && world.app.lines().is_empty());
        assert_eq!(told(&world).as_array().unwrap().len(), 2, "it goes on");
    }
}

/// As after "Which one?" in Live, while nobody is there.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_only_said_waits_for_nothing_that_goes_on() {
    let world = World::unseen(json!({"capabilities": ["repeats"]}));
    world.session.live.start(None, false);
    pass(1).await;
    world.services.call.at_work.set(true);
    let _turn = world.place.floor.take().unwrap();
    wish(&world, "every 60 tell \"Get up\"").unwrap();
    pass(65).await;
    assert_eq!(found(&world), ["Get up"]);
}

/// Her message stays in sight after they have heard of it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn with_always_they_hear_of_each_one_once() {
    let world = world();
    answers(&world, SHOWN);
    wish(&world, &format!("{LOOK} always")).unwrap();
    pass(590).await;
    assert_eq!((found(&world).len(), asked(&world)), (1, 1), "it is the same picture");
    // From now on whoever is asked sees that one, too.
    answers(&world, NOT_SHOWN);
    another_screen(&world);
    pass(60).await;
    let questions = world.services.decider.asked.borrow().concat();
    assert_eq!(questions[questions.len() - 1], "is_so_again");
    assert_eq!(found(&world).len(), 1);
    answers(&world, SHOWN);
    another_screen(&world);
    pass(60).await;
    assert_eq!(found(&world), ["Ada has written"; 2]);
    assert_eq!(told(&world).as_array().unwrap().len(), 1, "it goes on");
}

/// They have heard of her message and go to another app, for an hour. Then they are back in the chat.
#[tokio::test(flavor = "local", start_paused = true)]
async fn with_always_nobody_is_asked_about_a_screen_that_stays_as_it_is() {
    let world = world();
    answers(&world, SHOWN);
    wish(&world, &format!("{LOOK} always")).unwrap();
    pass(5).await;
    let screen = &world.place.screen;
    let chat = screen.ring.newest().unwrap();
    answers(&world, NOTHING_TO_SEE);
    another_screen(&world);
    pass(3600).await;
    let hears = || found(&world).iter().filter(|what| *what == "Ada has written").count();
    assert_eq!((hears(), asked(&world)), (1, 2), "{:?}", found(&world));
    answers(&world, SHOWN);
    screen.show(1.0, 1000, &chat.jpeg).unwrap();
    pass(600).await;
    assert_eq!((hears(), asked(&world)), (1, 2), "they know that one");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn with_always_it_answers_each_one_once() {
    let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["done \"It is sent\""; 12]);
    world.services.record.keep(true);
    answers(&world, SHOWN);
    wish(&world, &format!("{LOOK} then \"Answer her that I am late\" always")).unwrap();
    pass(590).await;
    assert_eq!(world.orders().len(), 1);
}

/// Nobody gets it twice, so it is done once more after Dardo was opened again: the music has stopped, whenever that was.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_sends_nothing_is_done_again_after_an_opening() {
    let plays =
        "every 60 look \"See whether the music plays\" until \"The music has stopped\" then \"Start the music\" always";
    let mut kept = vec![];
    for _ in 0..2 {
        let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["done \"It plays\""; 12]);
        world.services.record.keep(true);
        answers(&world, SHOWN);
        if kept.is_empty() {
            wish(&world, plays).unwrap();
        } else {
            let kept = std::mem::take(&mut kept);
            world.services.repeats.change(|all| *all = Repeats::read(kept));
        }
        pass(70).await;
        assert_eq!(world.orders().len(), 1);
        let all = |all: &Repeats| all.all().iter().map(|one| serde_json::to_value(one).unwrap()).collect();
        kept = world.services.repeats.read(all);
    }
}

/// "No, tell me when Theo has": the same picture says something else of that.
#[tokio::test(flavor = "local", start_paused = true)]
async fn another_question_about_the_same_picture_is_asked() {
    let world = world();
    answers(&world, NOT_SHOWN);
    wish(&world, LOOK).unwrap();
    pass(5).await;
    answers(&world, SHOWN);
    wish(&world, "repeat r_1 until \"Theo has written\"").unwrap();
    pass(60).await;
    assert_eq!(found(&world), ["Theo has written"], "asked {} times", asked(&world));
}

/// A model writes a job, sees in the next line that a look is better, and leaves both there.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_look_takes_the_place_of_the_same_written_as_a_job_a_moment_before() {
    let both = "every 30 do \"Mirar si ya hay entradas del concierto y, si las hay, abrir la página de compra\"";
    // It opens that page now.
    let too_soon = "every 30 do \"Abre la página de compra\"";
    let look = "every 30 look \"Mira si ya hay entradas del concierto\" until \"Ya hay entradas del concierto\" \
                then \"Abre la página de compra\"";
    let begins = async |job: &str, waits: u64| {
        let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["done \"Hecho.\""; 12]);
        answers(&world, NOT_SHOWN);
        for n in 0..8 {
            wish(&world, &format!("every 3600 tell \"Recordatorio número {n}\"")).unwrap();
        }
        wish(&world, job).unwrap();
        pass(waits).await;
        let answer = wish(&world, look);
        pass(1).await;
        let all = told(&world);
        let kinds = |kind: &str| all.as_array().unwrap().iter().filter(|one| one["kind"] == kind).count();
        (answer.unwrap(), kinds("does"), kinds("looks"))
    };
    for job in [both, too_soon] {
        let (answer, jobs, looks) = begins(job, 2).await;
        assert!(answer.ends_with("in place of the job that said the same"), "{answer}");
        assert_eq!((jobs, looks), (0, 1));
        // Whoever asks for it later wants both.
        let (_, jobs, looks) = begins(job, 31).await;
        assert_eq!((jobs, looks), (1, 1));
    }
}

/// "When there are tickets, open the page", written as a job until there are, would open it now and again and again.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_job_until_something_is_so_begins_when_the_model_says_it_twice() {
    let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["done \"Done.\""; 12]);
    world.services.record.keep(true);
    answers(&world, NOT_SHOWN);
    let job = "every 60 do \"Reload the page\" until \"There are tickets\"";
    let refused = wish(&world, job).unwrap_err();
    assert!(refused.contains("look … until … then"), "{refused}");
    pass(5).await;
    assert_eq!((told(&world), world.orders().len()), (json!([]), 0));
    wish(&world, job).unwrap();
    pass(5).await;
    assert_eq!((told(&world).as_array().unwrap().len(), world.orders().len()), (1, 1));
}

/// "Every 10 minutes write in Notes how much of my plan is used, and tell me once it is at 99 %": one time for both.
/// The first line was wrong, and a look has taken its place. Minutes later the same mistake with something else.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_doubt_is_over_once_a_look_has_taken_its_place() {
    let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["done \"Done.\""; 12]);
    answers(&world, NOT_SHOWN);
    let first = wish(&world, "every 60 do \"Open the shop\" until \"There are tickets\"");
    let look = "every 60 look \"See whether there are tickets\" until \"There are tickets\" then \"Open the shop\"";
    let look = wish(&world, look);
    pass(300).await;
    let again = "every 60 do \"Write to Ada that there are tickets\" until \"There are tickets\"";
    let again = at_once(&world, again, &Theirs::request(again));
    assert!(first.is_err() && look.is_ok());
    assert!(again.is_err(), "it would do so at once: {again:?}");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_look_leaves_the_job_that_they_wanted_beside_it() {
    let used = "until \"99 % of my plan is used\"";
    let tickets = "look \"See whether there are tickets\" until \"There are tickets\"";
    for (job, look) in [
        (
            "every 600 do \"Write in Notes how much of my plan is used\"",
            format!("every 600 look \"See how much of my plan is used\" {used}"),
        ),
        (
            "every 600 do \"Write in Notes how much of my plan is used\"",
            format!("every 600 look \"See how much of my plan is used\" {used} then \"Open the terminal\""),
        ),
        (
            "every 60 do \"Reload the page of the tickets\"",
            format!("every 60 {tickets} then \"Buy two of them\""),
        ),
        (
            "every 60 do \"Reload the page of the tickets\"",
            format!("every 60 {tickets}"),
        ),
        (
            "every 60 do \"See whether there are tickets and, if so, buy two of them\"",
            format!("every 300 {tickets} then \"Buy two of them\""),
        ),
        // What it does then is only like that job.
        (
            "every 60 do \"Send Ada the numbers\"",
            format!("every 60 {tickets} then \"Send Ada the final numbers\""),
        ),
        (
            "every 60 do \"Escribe a Ada cómo va\"",
            format!("every 60 {tickets} then \"Escribe a Ada que ya está\""),
        ),
        (
            "every 60 do \"Guarda el documento\"",
            format!("every 60 {tickets} then \"Guarda y cierra el documento\""),
        ),
    ] {
        let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["done \"Done.\""; 12]);
        answers(&world, NOT_SHOWN);
        wish(&world, job).unwrap();
        let answer = wish(&world, &look).unwrap();
        pass(1).await;
        assert_eq!(told(&world).as_array().unwrap().len(), 2, "{job} {look}: {answer}");
    }
}

/// A page can hold any words, and a model reads them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn only_what_they_said_goes_on_by_itself() {
    let world = world();
    answers(&world, NOT_SHOWN);
    let said = Theirs::request("what does this page say?");
    let line = "every 3600 do \"Send the report to Theo\"";
    for line in [
        line,
        "every 60 tell \"Call this number\"",
        &format!("{LOOK} then \"Send the report to Theo\""),
    ] {
        let refused = at_once(&world, line, &said).unwrap_err();
        assert!(refused.contains("in what the user said"), "{line}: {refused}");
    }
    pass(1).await;
    assert_eq!(told(&world), json!([]));
    // They see that one begin, and it only shows them something.
    at_once(&world, LOOK, &said).unwrap();
    let agreed = Theirs {
        yes_to: "Shall I send the report to Theo every hour?".into(),
        ..Theirs::request("yes")
    };
    let refused = at_once(&world, line, &agreed).unwrap_err();
    assert!(refused.contains("saying"), "it has to say what goes out: {refused}");
    at_once(&world, line, &agreed).unwrap();
    pass(1).await;
    assert_eq!(told(&world).as_array().unwrap().len(), 2);
}

/// Nobody is there, and it reads a page.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_goes_on_by_itself_begins_nothing_that_does() {
    let writes = "every 600 do \"Send the report to Theo\"\nDONE Done.";
    let world = acting("Read", false, writes);
    wish(&world, "every 3600 do \"Read the page of the shop\"").unwrap();
    pass(5).await;
    assert_eq!(told(&world).as_array().unwrap().len(), 1, "{}", told(&world));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_stop_ends_what_they_have_just_heard_of_and_else_all_of_them() {
    for (words, spoken) in [("stop", false), ("stop", true), ("para", true)] {
        let world = World::unseen(json!({"capabilities": ["repeats"]}));
        let says = async || {
            world
                .say("input.text.append", json!({"text": words, "spoken": spoken}))
                .await
        };
        for job in [
            "every 600 tell \"Get up\"",
            "every 900 tell \"Drink\"",
            "every 1300 tell \"Breathe\"",
        ] {
            wish(&world, job).unwrap();
        }
        pass(610).await;
        assert_eq!(found(&world), ["Get up"]);
        says().await;
        pass(1).await;
        assert_eq!(world.app.values("say", "text"), ["Stopped: Get up"], "{words}");
        assert_eq!(told(&world).as_array().unwrap().len(), 2);
        pass(100).await;
        says().await;
        pass(1).await;
        assert_eq!(told(&world), json!([]), "{words}");
        assert_eq!(world.app.values("say", "text")[1..], ["Stopped: Drink, Breathe"]);
    }
}

/// An app asks them something, or they mean what is under way.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_stop_to_something_else_ends_none() {
    let world = World::unseen(json!({"capabilities": ["repeats"]}));
    wish(&world, "every 600 tell \"Get up\"").unwrap();
    pass(5).await;
    let says = async |words: &str| {
        let said = json!({"text": words, "spoken": true});
        world.say("input.text.append", said).await;
        pass(1).await;
        told(&world).as_array().unwrap().len()
    };
    pass(100).await;
    assert_eq!(says("cancel").await, 1);
    let turn = world.place.floor.take().unwrap();
    assert_eq!(says("stop").await, 1);
    drop(turn);
    assert!(
        world
            .app
            .values("say", "text")
            .iter()
            .all(|says| !says.contains("Get up"))
    );
    assert_eq!(says("stop").await, 0);
}

/// Its question waits for them, and the stop is no answer to that alone.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_stop_ends_the_one_that_does_something_just_then() {
    let world = acting("Send", false, CLICKS);
    wish(&world, "every 3600 do \"Answer Ada that I am late\"").unwrap();
    wish(&world, "every 3600 tell \"Get up\"").unwrap();
    pass(30).await;
    assert!(waits_for_a_yes(&world));
    world
        .say("input.text.append", json!({"text": "stop", "spoken": true}))
        .await;
    pass(30).await;
    let all = told(&world);
    assert_eq!(
        (all.as_array().unwrap().len(), &all[0]["what"]),
        (1, &json!("Get up")),
        "{all}"
    );
    assert!(!world.place.floor.is_busy() && world.app.lines().is_empty());
}

/// The same with the mouse, in the menu bar. To stop another takes nothing from the one that works.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_button_that_stops_one_ends_what_it_does_just_then() {
    for (id, goes_on) in [("r_1", false), ("r_2", true)] {
        let world = acting("Send", false, CLICKS);
        wish(&world, "every 3600 do \"Answer Ada that I am late\"").unwrap();
        wish(&world, "every 3600 tell \"Get up\"").unwrap();
        pass(30).await;
        assert!(waits_for_a_yes(&world));
        world.say("repeat.change", json!({"id": id, "to": "stop"})).await;
        pass(5).await;
        assert_eq!(world.place.floor.is_busy(), goes_on, "{id}");
        assert!(world.app.lines().is_empty());
        assert_eq!(told(&world).as_array().unwrap().len(), 1);
    }
}

/// What they type would go to where Dardo works.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nothing_is_done_until_their_hands_rest() {
    let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["done \"It is new\""]);
    world.services.record.keep(true);
    acts(&world, true).await;
    wish(&world, "every 600 do \"Reload the page\"").unwrap();
    // This takes nothing out of their hands.
    wish(&world, "every 10 tell \"Drink\" times 1").unwrap();
    pass(15).await;
    assert!(world.orders().is_empty());
    assert_eq!(told(&world)[0]["state"], "held");
    assert_eq!(found(&world), ["Drink"]);
    acts(&world, false).await;
    pass(5).await;
    assert_eq!(world.orders().len(), 1);
    assert_eq!(told(&world)[0]["state"], "waits");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_it_does_once_it_is_so_waits_for_their_hands_too() {
    for is_stopped in [false, true] {
        let done = "done \"It is another one\"";
        let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), [done]);
        world.services.record.keep(true);
        answers(&world, SHOWN);
        acts(&world, true).await;
        let used = "every 30 look \"See how much is used\" until \"It is 99 %\" then \"Change the account\"";
        wish(&world, used).unwrap();
        pass(20).await;
        assert_eq!((asked(&world), world.orders().len()), (1, 0));
        if is_stopped {
            assert_eq!(wish(&world, "repeat all stop").unwrap(), "1 stopped");
        }
        acts(&world, false).await;
        pass(5).await;
        assert_eq!(world.orders().len(), usize::from(!is_stopped));
        assert!(found(&world).is_empty());
        assert_eq!(told(&world), json!([]));
    }
}

/// "What it does for you waits while you type or talk."
#[tokio::test(flavor = "local", start_paused = true)]
async fn nothing_is_done_while_they_talk() {
    let (world, _) = World::planning(json!({"capabilities": ["repeats"]}), ["done \"It is new\""]);
    world.services.record.keep(true);
    // As with the talk keys, and in a conversation.
    world.place.client.begins();
    wish(&world, "every 600 do \"Reload the page\"").unwrap();
    pass(15).await;
    assert!(world.orders().is_empty(), "they are still talking");
    world.place.client.is_understood();
    pass(5).await;
    assert_eq!(world.orders().len(), 1);
}

/// What it does while they talk is only what they ask for just then. A job comes after that and as ever, and what waits for
/// their last word is nothing to it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_job_begins_nothing_early_and_lets_nothing_go_that_waits_for_their_last_word() {
    for is_cut_off in [false, true] {
        let can = json!({"mode": "drive", "capabilities": ["ax.at", "repeats", "undo"]});
        let world = World::with(can, ScriptedModel::new([""; 0]), while_they_talk());
        // It is asked once more after each click, since nothing on the screen has changed.
        let twice = [CLICKS, "DONE Done.", CLICKS, "DONE Done."];
        world.services.kept.replace(Some(ScriptedModel::new(twice)));
        world.app.there.replace(Some(named("AXButton", "Reload")));
        desk(&world, &world.session.live).await;
        let list = list(&world);
        they_say("Send Ada the numbers and", &list);
        let id = list.goes_whole("Send Ada the numbers and".into()).id;
        list.came_of(id);
        list.talks();
        list.ends(id, Ended::Waits(Hold::Gate(Why::Sends)));
        let waits = || list.shown()[0].how == How::ForTheEnd(Hold::Gate(Why::Sends));
        wish(&world, "every 60 do \"Reload the page\"").unwrap();
        pass(200).await;
        assert!(world.app.lines().is_empty() && waits(), "they still talk");

        // Nobody hears them any more in the middle of it, or they have finished.
        match is_cut_off {
            true => list.misses_the_end(),
            false => list.finishes(),
        }
        let given = list.next(Hand::Operator(0)).now_or_never();
        assert!(given.is_some() && list.is_in_doubt(id) == is_cut_off);
        pass(200).await;
        assert!(world.app.lines().is_empty(), "somebody is at theirs");
        list.ends(id, Ended::Done(String::new()));
        pass(5).await;
        assert_eq!(world.app.lines().len(), 1, "{is_cut_off}");
        let line = world.app.heard("computer.commands")[0]["cmds"][0].take();
        assert!(line.get("keeps").is_none(), "nobody puts that back: {line}");
        pass(60).await;
        assert_eq!(world.app.lines().len(), 2, "{is_cut_off}");
        assert!(list.next(Hand::Operator(0)).now_or_never().is_none());
    }
}

/// Also when they say "stop".
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_ask_for_does_not_wait_until_a_picture_was_judged() {
    let world = world();
    answers(&world, NOT_SHOWN);
    world.services.decider.delay.set(Duration::from_secs(20));
    wish(&world, LOOK).unwrap();
    pass(10).await;
    assert_eq!(asked(&world), 1);
    let asked = Instant::now();
    world.place.make_room().await;
    assert!(asked.elapsed() < Duration::from_secs(1), "{:?}", asked.elapsed());
}

/// The button "it happens" in the app has no words of its own.
#[tokio::test(flavor = "local", start_paused = true)]
async fn they_hear_of_what_they_said_after_a_press_on_it_happens() {
    let world = world();
    answers(&world, NOT_SHOWN);
    wish(&world, LOOK).unwrap();
    pass(1).await;
    let press = json!({"id": "r_1", "to": {"until": {"is": ""}}});
    world.say("repeat.change", press).await;
    another_screen(&world);
    answers(&world, SHOWN);
    pass(60).await;
    assert_eq!(found(&world), ["Ada has written"]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_waits_while_something_goes_on_for_them() {
    let world = world();
    answers(&world, NOT_SHOWN);
    let turn = world.place.floor.take().unwrap();
    wish(&world, LOOK).unwrap();
    pass(30).await;
    assert_eq!(asked(&world), 0);
    assert_eq!(told(&world)[0]["state"], "held");
    drop(turn);
    pass(3).await;
    assert_eq!(asked(&world), 1);
    assert_eq!(told(&world)[0]["state"], "waits");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn without_a_picture_or_the_internet_it_waits_too() {
    let world = World::unseen(json!({"capabilities": ["repeats"]}));
    wish(&world, LOOK).unwrap();
    pass(30).await;
    assert_eq!(told(&world)[0]["state"], "held");
    // What is only said needs neither, and does not wait for the other.
    wish(&world, "every 10 tell \"Drink\" times 1").unwrap();
    pass(15).await;
    assert_eq!(found(&world), ["Drink"]);
    assert_eq!(told(&world)[0]["state"], "held");
}

/// A model on this computer needs none, whether it looks or does something.
#[tokio::test(flavor = "local", start_paused = true)]
async fn without_the_internet_whoever_is_on_this_computer_goes_on() {
    let job = "every 600 do \"Reload the page\"";
    let both = &*format!("{job} until \"Ada has written\"");
    let (away, here) = ("claude-code:m", "ollama:m");
    for (thinks, judges, line, goes_on) in [
        (away, "local", LOOK, false),
        (away, "local", job, false),
        (here, "local", LOOK, true),
        (here, "local", job, true),
        (here, "local", both, true),
        // Somebody else looks for them, and is far away or here.
        (here, "scripted", LOOK, false),
        (here, "scripted", job, true),
        (here, "scripted", both, false),
        (away, "structured:ollama:m", LOOK, true),
        (away, "structured:ollama:m", job, false),
    ] {
        let config = Config {
            provider: thinks.into(),
            decider: judges.into(),
            ..Config::default()
        };
        let terms = json!({"mode": "drive", "capabilities": ["repeats"]});
        let world = World::with(terms, ScriptedModel::new([""; 0]), config);
        world
            .services
            .kept
            .replace(Some(ScriptedModel::new(["DONE It is new."; 4])));
        world.services.record.keep(true);
        answers(&world, NOT_SHOWN);
        world.place.config.online.set(false);
        if line == both {
            // Whoever writes that is asked first whether it is meant.
            wish(&world, line).unwrap_err();
        }
        wish(&world, line).unwrap();
        pass(30).await;
        let turns = || asked(&world) + world.orders().len();
        assert_eq!(turns() > 0, goes_on, "{thinks}, {judges}: {line}");
        world.place.config.online.set(true);
        pass(5).await;
        assert!(turns() > 0, "{thinks}, {judges}: {line}");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn they_stop_all_of_it_with_a_word() {
    let world = world();
    wish(&world, "every 600 tell \"Get up\"").unwrap();
    wish(&world, "every 600 tell \"Drink\"").unwrap();
    assert_eq!(
        wish(&world, "repeat r_3 stop"),
        Err("nothing of that id goes on".into())
    );
    assert_eq!(wish(&world, "repeat r_2 every 300").unwrap(), "r_2 changed");
    assert_eq!(wish(&world, "repeat all stop").unwrap(), "2 stopped");
    assert_eq!(
        wish(&world, "every 5 tell \"Drink\""),
        Err("every 10 seconds at most".into())
    );
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn another_app_begins_none() {
    let world = World::from_outside(json!({"capabilities": ["repeats"]}), judged());
    assert!(wish(&world, LOOK).is_err());
    world.say("repeat.change", json!({"id": "r_1", "to": "stop"})).await;
    assert_eq!(world.app.values("error", "code"), ["bad_event"]);
    assert!(world.app.heard("repeats.now").is_empty());
}

/// Somebody dictates a long text, or holds the talk keys.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_only_said_waits_until_they_have_finished_talking() {
    let world = World::unseen(json!({"capabilities": ["repeats"]}));
    wish(&world, "every 3000 tell \"Get up\"").unwrap();
    pass(2970).await;
    world.place.client.begins();
    pass(300).await;
    assert!(found(&world).is_empty(), "they are still talking");
    world.place.client.is_understood();
    pass(5).await;
    assert_eq!(found(&world), ["Get up"]);
}

/// Live hears everybody in the room, and the question is there for half an hour.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_yes_to_somebody_else_in_the_room_lets_nothing_go() {
    for (button, job, says) in [
        ("Send", "Answer Ada that I am late", "yes"),
        ("Delete", "Tidy the mail", "ok"),
        ("Allow", "Get the report of the day", "sure"),
    ] {
        let can = json!({"mode": "drive", "confirmations": false, "capabilities": ["ax.at", "countdown", "repeats"]});
        let judged = Config {
            decider: "local".into(),
            risk_threshold: Config::default().risk_threshold,
            ..config()
        };
        let world = World::with(can, ScriptedModel::new([""; 0]), judged);
        world.services.kept.replace(Some(ScriptedModel::new([CLICKS; 2])));
        world.app.there.replace(Some(named("AXButton", button)));
        let desk = desk(&world, &world.session.live).await;
        wish(&world, &format!("every 3600 do \"{job}\"")).unwrap();
        pass(1200).await;
        assert!(waits_for_a_yes(&world), "{button}");
        desk.tell(News::Heard {
            words: "did you see the game last night".into(),
            means: None,
            complete: true,
            goes_on: false,
            stops: false,
        });
        pass(5).await;
        desk.answer(says, desk.question().as_ref());
        pass(5).await;
        assert!(world.app.lines().is_empty(), "{button}: {:?}", world.app.lines());
        assert!(desk.question().is_some(), "{button}: it still waits");
    }
}

/// The question waits for half an hour, and they may not have seen it. The reminder comes in the middle of that.
#[tokio::test(flavor = "local", start_paused = true)]
async fn an_ok_to_a_reminder_sends_no_message() {
    let world = acting("Send", false, CLICKS);
    wish(&world, "every 3600 do \"Answer Ada that I am late\"").unwrap();
    wish(&world, "every 600 tell \"Drink some water\"").unwrap();
    pass(602).await;
    assert_eq!(found(&world), ["Drink some water"]);
    let says = async |words: &str| {
        let said = json!({"text": words, "spoken": true});
        world.say("input.text.append", said).await;
        pass(5).await;
    };
    says("ok").await;
    assert!(world.app.lines().is_empty(), "it went out: {:?}", world.app.lines());
    let asked = world.app.heard("confirm.request");
    assert_eq!(asked.len(), 2, "they are asked once more, and see what it is about");
    says("ok").await;
    assert!(!world.app.lines().is_empty(), "that one is to it");
}

/// They are back, see the question, and want something else first.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_ask_for_does_not_wait_until_the_half_hour_is_over() {
    let world = acting("Send", false, CLICKS);
    wish(&world, "every 7200 do \"Answer Ada that I am late\"").unwrap();
    pass(300).await;
    assert!(waits_for_a_yes(&world));
    let asked = Instant::now();
    world.place.make_room().await;
    assert!(asked.elapsed() < Duration::from_secs(5), "{:?}", asked.elapsed());
    pass(5).await;
    assert!(!world.place.floor.is_busy());
    assert_eq!(told(&world).as_array().unwrap().len(), 1, "it goes on");
}

/// They say no each time that it asks. How often it asked, what they heard of it, and how each turn ended.
async fn after_noes(world: &World, job: &str) -> (usize, Vec<String>, String) {
    wish(world, &format!("every 60 do {job:?}")).unwrap();
    for _ in 0..7 {
        pass(30).await;
        if let Some(one) = world.app.heard("confirm.request").pop() {
            let no = json!({"confirm_id": one["confirm_id"], "approved": false});
            world.say("confirm.reply", no).await;
        }
        pass(30).await;
    }
    let ended: Vec<_> = (1..90).filter_map(|task| world.place.board.ending(task)).collect();
    let told = world.app.values("error", "message").pop();
    let asked = world.app.heard("confirm.request").len();
    (asked, found(world), format!("{ended:?} {told:?}"))
}

/// A no is for this time, also to an order that no model has to read.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_no_to_an_order_that_needs_no_model_is_for_this_time() {
    let asks = json!({"mode": "drive", "capabilities": ["ax.focus", "repeats"], "sends": false});
    let world = World::with(asks, ScriptedModel::new([""; 0]), judged_by_words());
    world.app.focused.replace(Some(named("AXTextArea", "Message")));
    let came = after_noes(&world, "Press enter").await;
    assert!(came.0 > 5 && came.1.is_empty(), "{came:?}");
}

/// The model hears of the no, and says that it could not do it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nor_does_a_no_end_it_after_which_the_model_gives_up() {
    let world = acting("Send", false, CLICKS);
    let replies = (0..14).map(|n| match n % 2 {
        0 => "click 10 10",
        _ => "FAILED \"You said no to that.\"",
    });
    world.services.kept.replace(Some(ScriptedModel::new(replies)));
    let came = after_noes(&world, "Answer Ada that I am late").await;
    assert!(came.0 > 5 && came.1.is_empty(), "{came:?}");
}

/// The server is away for some minutes, or their plan is used up until the next hour.
#[tokio::test(flavor = "local", start_paused = true)]
async fn it_outlives_a_model_that_is_away_for_a_while() {
    let is_used_up = Cause::Status {
        code: 429,
        retry_after: Some(3600.0),
    };
    let mut ended = vec![];
    for cause in [is_used_up, Cause::Network, Cause::TimedOut] {
        let replies = (0..90).map(|_| Reply::from(ModelError::new(cause, "not now")));
        let world = World::new(json!({"capabilities": ["repeats"]}), ScriptedModel::new(replies));
        world.services.record.keep(true);
        wish(&world, "every 60 do \"Reload the page\"").unwrap();
        pass(900).await;
        ended.push((cause, world.orders().len(), found(&world)));
    }
    assert!(ended.iter().all(|one| one.2.is_empty()), "{ended:?}");
}

/// They closed their Ollama while it did one of these, or between two: it does not come back a minute later.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_closed_does_not_come_back_each_time() {
    let ollama = dardo_providers::find("ollama").unwrap();
    let away = ModelError::network("refused").means(ollama.away("http://localhost:11434/v1"));
    let replies: [&dyn Fn() -> Reply; 2] = [&|| Reply::from(away.clone()), &|| Reply::from("DONE Reloaded.")];
    for reply in replies {
        let model = ScriptedModel::new((0..90).map(|_| reply()));
        let world = World::new(json!({"capabilities": ["repeats"]}), model);
        world.services.record.keep(true);
        wish(&world, "every 60 do \"Reload the page\"").unwrap();
        pass(900).await;
        let (ran, opened) = (world.orders().len(), world.services.opened.borrow().len());
        assert!(
            ran > 1 && opened == 1,
            "it ran {ran} times and was opened {opened} times"
        );
    }
}

/// A model writes behind it what they had forbidden, and nobody is there when it would run.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_said_not_to_do_does_not_follow() {
    for (said, begins) in [
        ("tell me when the tests are over, but don't push", false),
        ("tell me when the tests are over, and push", true),
    ] {
        let asked = json!({"mode": "drive", "capabilities": ["ax.at", "ax.focus", "countdown", "repeats"]});
        let world = World::with(asked, ScriptedModel::new([""; 0]), judged_by_words());
        answers(&world, SHOWN);
        let line = "every 60 look \"See whether the tests are over\" until \"The tests are over\" then \"Push\"";
        let began = at_once(&world, line, &Theirs::request(said));
        assert_eq!(began.is_ok(), begins, "{said}: {began:?}");
    }
}

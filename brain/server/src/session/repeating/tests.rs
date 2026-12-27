use dardo_kernel::decider::{DecideError, NOTHING_TO_SEE};
use dardo_kernel::testing::ScriptedModel;
use dardo_lines::Verb;
use dardo_lines::testing::line;
use dardo_picture::Picture;
use serde_json::{Value, json};
use tokio::time::Instant;

use super::*;
use crate::session::testing::{World, judged};

const LOOK: &str = "every 60 look \"See whether Ada has written\" until \"Ada has written\"";

/// What a line of a model asks for.
fn wish(world: &World, text: &str) -> Result<String, String> {
    match line(text).verb {
        Verb::Repeat(line) => wants(&world.place, line, "in their words"),
        other => panic!("{other:?}"),
    }
}

/// An app that shows them, with a picture of its screen.
fn world() -> World {
    World::new(json!({"capabilities": ["repeats"]}), ScriptedModel::new([""; 0]))
}

async fn pass(seconds: u64) {
    sleep(Duration::from_secs(seconds)).await;
}

fn found(world: &World) -> Vec<String> {
    world.app.values("repeat.found", "what")
}

/// What the app was told of them last.
fn told(world: &World) -> Value {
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

/// So often somebody was asked whether it is so.
fn asked(world: &World) -> usize {
    let asked = world.services.decider.asked.borrow();
    asked.iter().filter(|names| names[..] == ["is_so"]).count()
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
    pass(200).await;
    assert!(found(&world).is_empty(), "it tries again for a while");
    pass(200).await;
    assert_eq!(
        found(&world),
        ["Stopped, because it fails each time: See whether Ada has written"]
    );
    assert_eq!(told(&world), json!([]));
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

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_on_another_page_is_looked_at_there_and_they_get_theirs_back() {
    let world = world();
    let state = json!({"held": [], "frontmost_app": "Notes", "pointer": {"x": 0, "y": 0}});
    world.say("client.state", state).await;
    answers(&world, NOTHING_TO_SEE);
    wish(&world, &format!("{LOOK} in \"Messages\"")).unwrap();
    pass(10).await;
    assert_eq!(world.app.lines(), ["open \"Messages\"", "open \"Notes\""]);
    assert!(found(&world).is_empty());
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

#[tokio::test(flavor = "local", start_paused = true)]
async fn an_app_without_a_window_is_opened_for_a_look() {
    let can = json!({"capabilities": ["repeats", "ax.looks"]});
    let world = World::new(can, ScriptedModel::new([""; 0]));
    answers(&world, NOTHING_TO_SEE);
    wish(&world, &format!("{LOOK} in \"Messages\"")).unwrap();
    pass(10).await;
    assert_eq!(world.app.lines(), ["open \"Messages\""]);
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

/// They would lose the window that they write in.
#[tokio::test(flavor = "local", start_paused = true)]
async fn no_app_comes_to_the_front_for_a_look_while_they_type() {
    let world = world();
    acts(&world, true).await;
    answers(&world, NOTHING_TO_SEE);
    wish(&world, &format!("{LOOK} in \"Messages\"")).unwrap();
    pass(30).await;
    assert_eq!(asked(&world), 1);
    assert!(world.app.lines().is_empty());
    acts(&world, false).await;
    pass(10).await;
    assert_eq!(world.app.lines(), ["open \"Messages\"", "open \"Notes\""]);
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

/// What they type meanwhile would go to the app that was only to be looked at.
#[tokio::test(flavor = "local", start_paused = true)]
async fn they_get_theirs_back_before_anybody_has_answered() {
    let world = world();
    let state = json!({"held": [], "frontmost_app": "Notes", "pointer": {"x": 0, "y": 0}});
    world.say("client.state", state).await;
    answers(&world, NOTHING_TO_SEE);
    world.services.decider.delay.set(Duration::from_secs(20));
    wish(&world, &format!("{LOOK} in \"Messages\"")).unwrap();
    // The first answer is that it is not in the picture, and the second one takes until 43 s.
    pass(30).await;
    assert_eq!(world.app.lines(), ["open \"Messages\"", "open \"Notes\""]);
}

/// Also when they say "stop".
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_ask_for_does_not_wait_until_a_picture_was_judged() {
    let world = world();
    answers(&world, NOTHING_TO_SEE);
    world.services.decider.delay.set(Duration::from_secs(20));
    wish(&world, &format!("{LOOK} in \"Messages\"")).unwrap();
    pass(30).await;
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

/// "When the screen is as it was at the last look, nobody is asked and it costs nothing."
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_clock_in_the_menu_bar_makes_no_other_screen() {
    let world = World::unseen(json!({"capabilities": ["repeats"]}));
    // The last digit of the clock, every other minute in another place.
    let screen = |minute: usize| {
        let (width, height) = (1440, 900);
        let mut rgb = vec![230; width * height * 3];
        for y in 8..18 {
            let digit = (y * width + 1420 + 4 * (minute % 2)) * 3;
            rgb[digit..digit + 2 * 3].fill(20);
        }
        Picture { width, height, rgb }.to_jpeg(80)
    };
    let shows = |n: u32| world.place.screen.show(f64::from(n), n, &screen(n as usize)).unwrap();
    answers(&world, NOT_SHOWN);
    shows(1);
    wish(&world, LOOK).unwrap();
    pass(1).await;
    for minute in 2..6 {
        shows(minute);
        pass(60).await;
    }
    assert_eq!(asked(&world), 1);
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

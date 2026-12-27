use std::rc::Rc;

use dardo_kernel::testing::ScriptedModel;
use dardo_live::{Desk, News, Plan, Step};
use dardo_protocol::Label;
use serde_json::{Value, json};
use tokio::time::sleep;

use super::*;
use crate::session::live::testing::{config, desk};
use crate::session::testing::World;

const OPENED: &str = "open \"Dardo steps\"";

/// The model that plans has nothing to say: whoever asks it breaks the test.
async fn world() -> (World, Rc<dyn Desk>) {
    let world = World::with(json!({"mode": "drive"}), ScriptedModel::new([""; 0]), config());
    world.services.record.keep(true);
    let live = world.session.live.clone();
    let desk = desk(&world, &live).await;
    (world, desk)
}

/// The app hears of so many steps, and so many of them are over.
fn lists(desk: &Rc<dyn Desk>, steps: usize, over: usize) {
    let step = |place: usize| Step {
        says: format!("Part {place}"),
        is_added: false,
        end: (place <= over).then_some(dardo_live::End::Done),
    };
    desk.tell(News::Plan(Plan {
        steps: (1..=steps).map(step).collect(),
        ..Plan::default()
    }));
}

async fn says(world: &World, text: &str, spoken: bool) {
    world
        .say("input.text.append", json!({"text": text, "spoken": spoken}))
        .await;
    sleep(Duration::from_secs(1)).await;
}

/// What the app was told to do with its list.
fn shown(world: &World) -> Vec<Value> {
    let told = world.app.heard("plan.show").into_iter();
    told.map(|mut told| told["open"].take()).collect()
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_list_opens_and_goes_back_while_the_work_goes_on() {
    for spoken in [false, true] {
        let (world, desk) = world().await;
        lists(&desk, 4, 1);
        let acts = world.place.floor.take().unwrap();
        world.place.show(Label::Working);
        says(&world, "Show me the list, please.", spoken).await;
        says(&world, "Close it.", spoken).await;
        says(&world, "Enséñame los pasos", spoken).await;
        says(&world, "Cierra la lista.", spoken).await;
        assert_eq!(shown(&world), [true, false, true, false]);
        assert_eq!(acts.stop(), None, "whoever works goes on");
        assert_eq!(world.app.labels().last().unwrap(), "Working");
        assert_eq!(world.app.lines(), [""; 0], "and takes no line for that");
        let states = world.app.values("task.updated", "state");
        assert_eq!(states, ["done"; 4], "whoever waits for that goes on");
        let orders = world.orders();
        let lines: Vec<&str> = orders.iter().map(|order| &*order.lines[0].line).collect();
        assert_eq!(lines, [OPENED, "clear", OPENED, "clear"]);
        assert_eq!(world.app.heard("error"), [json!(null); 0]);
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn in_a_conversation_it_takes_no_turn_either() {
    let (world, desk) = world().await;
    lists(&desk, 4, 1);
    let acts = world.place.floor.take().unwrap();
    for (words, line) in [
        ("Show me your steps.", OPENED),
        ("Hide them.", ""),
        ("Hide the steps", "clear"),
    ] {
        let order = desk.order(words).filter(|order| !order.acts);
        let came = match order {
            Some(order) => order.run.await,
            None => Ordered::Done(String::new()),
        };
        assert_eq!(came, Ordered::Done(line.into()), "{words}");
    }
    assert_eq!((shown(&world), acts.stop()), (vec![json!(true), json!(false)], None));
}

/// Without a bar it can be a list on the page that they look at.
#[tokio::test(flavor = "local", start_paused = true)]
async fn without_a_bar_the_words_are_for_the_model() {
    let words = "Enséñame la lista.";
    let (world, desk) = world().await;
    let is_one = || StepsOrder::read(words, &world.place).is_some();
    assert!(!is_one(), "there never was one");
    for (steps, over, has_a_bar) in [(2, 0, false), (3, 0, true), (4, 3, true), (4, 4, false), (0, 0, false)] {
        lists(&desk, steps, over);
        assert_eq!(is_one(), has_a_bar, "{over} of {steps}");
    }
    lists(&desk, 3, 1);
    // A step can take long.
    world.place.show(Label::Working);
    sleep(10 * STAYS).await;
    assert!(is_one());
    world.place.show(Label::Paused);
    sleep(STAYS - Duration::from_secs(1)).await;
    assert!(is_one(), "after a stop it is still there");
    sleep(Duration::from_secs(2)).await;
    assert!(!is_one(), "and then no longer");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn close_it_is_to_what_they_have_just_opened() {
    let (world, desk) = world().await;
    lists(&desk, 3, 0);
    world.place.show(Label::Working);
    let is_one = || StepsOrder::read("Ciérrala.", &world.place).is_some();
    assert!(!is_one(), "they opened nothing");
    says(&world, "Enséñame la lista", false).await;
    assert!(is_one());
    sleep(JUST).await;
    assert!(!is_one(), "by now it is to something else");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_waits_for_their_yes_waits_on() {
    let (world, desk) = world().await;
    lists(&desk, 3, 0);
    let place = world.place.clone();
    let asks = tokio::task::spawn_local(async move { place.client.confirm(Some(7), "Send it?".into(), false).await });
    sleep(Duration::from_secs(1)).await;
    for spoken in [false, true] {
        says(&world, "Show me the list.", spoken).await;
    }
    assert_eq!(shown(&world), [true, true]);
    assert!(!asks.is_finished() && world.place.client.question().is_some());
    says(&world, "Yes.", false).await;
    assert!(asks.await.unwrap().is_a_yes());
}

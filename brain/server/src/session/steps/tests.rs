use std::rc::Rc;

use dardo_kernel::testing::ScriptedModel;
use dardo_live::{Answer, Desk, News, Note, Plan, Step};
use dardo_protocol::Label;
use serde_json::{Value, json};
use tokio::time::sleep;

use super::*;
use crate::session::live::testing::{config, desk};
use crate::session::testing::{World, came};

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
        let did: Vec<String> = world.orders().iter().flat_map(came).collect();
        let [opened, closed] = [OPENED, "clear"].map(|line| format!("{line}: ok"));
        assert_eq!(did, [&opened, &closed, &opened, &closed].map(Clone::clone));
        assert!(world.app.heard("error").is_empty());
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn in_a_conversation_it_takes_no_turn_either() {
    let (world, desk) = world().await;
    lists(&desk, 4, 1);
    let acts = world.place.floor.take().unwrap();
    for (words, line) in [("Show me your steps.", OPENED), ("Hide the steps", "clear")] {
        let order = desk.order(words).unwrap();
        assert!(!order.acts, "{words}");
        assert_eq!(order.run.await, Ordered::Done(line.into()), "{words}");
    }
    sleep(Duration::from_millis(1)).await;
    assert_eq!((shown(&world), acts.stop()), (vec![json!(true), json!(false)], None));
}

/// It works while they talk, so it goes on while they say this. The order under way has nothing of it in its record.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_say_of_the_steps_is_beside_the_order_under_way() {
    let (world, desk) = world().await;
    desk.tell(News::Heard {
        words: "Close the shop.".into(),
        means: None,
        complete: true,
        goes_on: false,
        stops: false,
    });
    lists(&desk, 4, 1);
    let acts = desk.take_turn().unwrap();
    desk.tell(News::Talking(true));
    let words = "Show me the list.";
    assert!(desk.are_about_the_steps(words) && !desk.are_about_the_steps("Show me the first one."));
    desk.tell(News::Talking(false));
    assert!(world.place.client.they_talk().is_some());
    desk.tell(News::AboutTheSteps(words.into()));
    assert!(
        world.place.client.they_talk().is_none(),
        "whoever waits to know goes on"
    );
    sleep(Duration::from_millis(1)).await;
    assert_eq!(shown(&world), [true]);
    assert_eq!(world.app.heard("live.transcript").last().unwrap()["text"], words);
    let orders = world.orders();
    let its = orders
        .iter()
        .map(|order| (&*order.said, came(order)))
        .collect::<Vec<_>>();
    assert_eq!(
        its,
        [(words, vec![format!("{OPENED}: ok")])],
        "the other one is not over"
    );
    acts.act("press tab").await.unwrap();
    drop(acts);
    desk.note(Note::Answered(&Answer::Given("It is closed.".into())));
    sleep(Duration::from_secs(2)).await;
    let closed = world.orders().pop().unwrap();
    assert_eq!(
        (&*closed.said, came(&closed)),
        ("Close the shop.", vec!["press tab: ok".into()])
    );

    // Whatever they say holds back what goes by itself, so that is for whoever asks them.
    let place = world.place.clone();
    let asks = async move { place.client.confirm(Some(7), "Send it to Ada?".into(), true).await };
    let asks = tokio::task::spawn_local(asks);
    sleep(Duration::from_millis(500)).await;
    assert!(!desk.are_about_the_steps(words));
    asks.abort();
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

/// Whether a line that goes by itself still counts down after these words of theirs. They have opened the list a moment
/// before.
async fn still_goes(words: &str, spoken: bool) -> bool {
    let (world, desk) = world().await;
    lists(&desk, 3, 0);
    world.place.show(Label::Working);
    says(&world, "Show me the list.", spoken).await;
    let place = world.place.clone();
    let asks = async move { place.client.confirm(Some(7), "Send it to Ada?".into(), true).await };
    let asks = tokio::task::spawn_local(asks);
    sleep(Duration::from_millis(500)).await;
    assert!(world.place.client.question().is_some_and(|line| line.by_itself));
    says(&world, words, spoken).await;
    let goes = world.place.client.question().is_some();
    asks.abort();
    goes
}

/// As the card says: whatever they say holds it back.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_line_that_goes_by_itself_does_not_go_after_a_word_of_theirs() {
    for spoken in [false, true] {
        assert!(!still_goes("Wait, not that one.", spoken).await, "{spoken}");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn nor_after_a_word_that_is_for_the_list_too() {
    let mut goes = vec![];
    for spoken in [false, true] {
        for words in ["Dismiss it.", "Quítala.", "Show me the list."] {
            if still_goes(words, spoken).await {
                goes.push((words, spoken));
            }
        }
    }
    assert!(goes.is_empty(), "it is sent all the same after {goes:?}");
}

//! What those who make Dardo hear of how it is used: nothing before a yes. They are asked once, at
//! a good moment.

use std::process;
use std::time::SystemTime;

use dardo_http::Http;
use dardo_http::testing::{Answer, StubServer};
use dardo_system::Window;
use dardo_update::Update;
use dardo_update::testing::release;
use dardo_usage::testing::Kept;
use dardo_usage::{Consent, EVERY, Month, Number, Place};
use tokio::time::{advance, resume};

use super::letters::telling;
use super::orders::over;
use super::updating::pass;
use super::whats_new::{clear, merged, pauses};
use super::*;
use crate::app::whats_new::ALL_OF_IT;

const ASKS: &str = "Send anonymous usage data, without voice, screen or text";
const THANKS: &str = "Thank you. Change it under **See options**.";
/// Where the arrow in the menu bar ends. They are on the other display.
const ARROW: Point = Point::new(700.0, 24.0);

/// There is an address, a session is open, and nobody has asked them anything yet.
async fn there() -> (World, Kept) {
    let mut world = World::new();
    world.settings.known_news = ALL_OF_IT;
    telling(world).await
}

/// Something that they asked for is over.
async fn ended(world: &World, how: &str) {
    world.say("order.ended", over(20.0, "next tab", how)).await;
}

/// They pause, and the windows say where the arrow is once the app wants to know.
async fn pause_there(world: &World) {
    pauses(world).await;
    if world.view().seeks_icon {
        world.wish(Wish::Icon(Some(ARROW))).await;
        pass(world, 1).await;
    }
}

/// They have it in front of them.
async fn asked() -> (World, Kept) {
    let (world, kept) = there().await;
    ended(&world, "done").await;
    pause_there(&world).await;
    assert_eq!(asks(&world), Some((ASKS, false)));
    pass(&world, 1).await;
    (world, kept)
}

/// What it asks or says there, and whether that is ticked.
fn asks(world: &World) -> Option<(&'static str, bool)> {
    world.scene().consent
}

/// What they said, as the next start finds it.
fn said(world: &World) -> Consent {
    Settings::load(&settings_file(&world.places())).usage
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_asks_once_and_who_does_nothing_with_it_has_said_no() {
    let (world, kept) = there().await;
    assert_eq!(world.view().usage, Some(false));
    pause_there(&world).await;
    ended(&world, "failed").await;
    pause_there(&world).await;
    assert_eq!(asks(&world), None, "nothing went well yet");
    ended(&world, "done").await;
    assert!(!world.view().seeks_icon, "first they look at that");
    pause_there(&world).await;
    assert_eq!((asks(&world), world.scene().hangs), (Some((ASKS, false)), Some(ARROW)));
    pass(&world, 57).await;
    assert_eq!((asks(&world), said(&world)), (Some((ASKS, false)), Consent::NotAsked));
    pass(&world, 4).await;
    assert_eq!((asks(&world), said(&world)), (None, Consent::No));
    assert!(!world.view().seeks_icon);
    ended(&world, "done").await;
    pause_there(&world).await;
    assert_eq!(asks(&world), None, "once");
    sleep(2 * EVERY).await;
    assert!(kept.posts().is_empty() && world.view().sent.is_empty());
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn only_what_they_ticked_and_confirmed_is_a_yes() {
    let (world, kept) = asked().await;
    world.touch(Touch::Tick(true)).await;
    pass(&world, 90).await;
    assert_eq!((asks(&world), said(&world)), (Some((ASKS, true)), Consent::NotAsked));
    sleep(EVERY).await;
    settle().await;
    assert!(kept.posts().is_empty(), "a tick alone is none");

    world.touch(Touch::Agree(true)).await;
    assert_eq!(asks(&world), Some((THANKS, true)));
    assert!(matches!(said(&world), Consent::Yes(..)));
    assert_eq!(world.view().usage, Some(true));
    pass(&world, 6).await;
    assert_eq!(asks(&world), None);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn each_no_holds_at_once_and_from_then_on() {
    for how in ["the button", "Esc", "the switch"] {
        let (world, kept) = asked().await;
        world.touch(Touch::Tick(how == "the switch")).await;
        match how {
            "the button" => world.touch(Touch::Agree(false)).await,
            "Esc" => world.escape(None).await,
            _ => world.wish(Wish::Usage(false)).await,
        }
        assert_eq!((asks(&world), said(&world)), (None, Consent::No), "{how}");
        assert_eq!(world.view().usage, Some(false));
        ended(&world, "done").await;
        pause_there(&world).await;
        assert_eq!(asks(&world), None, "{how}: it does not ask again");
        sleep(2 * EVERY).await;
        assert!(kept.posts().is_empty(), "{how}");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn esc_that_was_on_its_way_answers_nothing() {
    let (world, _) = there().await;
    ended(&world, "done").await;
    pause_there(&world).await;
    world.escape(None).await;
    assert_eq!((asks(&world), said(&world)), (Some((ASKS, false)), Consent::NotAsked));
}

type Way = fn(&World);

/// What it makes room for: how that begins, and how it ends.
fn all_else() -> [(&'static str, Way, Way); 5] {
    const ALL: Rect = Rect::new(0.0, 0.0, 400.0, 200.0);
    fn box_of_its_own(world: &World) {
        world.mac.desk.show(Window {
            id: 7,
            pid: process::id() as i32,
            owner: String::new(),
            layer: 3,
            area: ALL,
            alpha: 1.0,
        });
    }
    [
        (
            "they are not there",
            |world| world.mac.locked.set(true),
            |world| world.mac.locked.set(false),
        ),
        (
            "they watch a film",
            |world| world.mac.desk.open_window(1, EDITOR, ALL),
            |world| world.mac.desk.close_window(1),
        ),
        (
            "it works for them",
            |world| {
                let working = json!({"label": "Working"});
                world.brain().say("computer.label.updated", working);
            },
            |world| {
                let listening = json!({"label": "Listening"});
                world.brain().say("computer.label.updated", listening);
            },
        ),
        (
            "they read an answer",
            |world| world.brain().say("say", json!({"text": "It is Tuesday. ".repeat(20)})),
            |world| world.brain().say("computer.commands", clear()),
        ),
        ("its own box is open", box_of_its_own, |world| {
            world.mac.desk.close_window(7)
        }),
    ]
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_makes_room_for_all_else_and_comes_back_as_they_left_it() {
    for (why, begins, ends) in all_else() {
        let (world, _) = there().await;
        ended(&world, "done").await;
        begins(&world);
        settle().await;
        pause_there(&world).await;
        assert_eq!(asks(&world), None, "{why}");
        ends(&world);
        settle().await;
        pause_there(&world).await;
        assert_eq!(asks(&world), Some((ASKS, false)), "{why}: it is over");

        world.touch(Touch::Tick(true)).await;
        begins(&world);
        settle().await;
        pass(&world, 1).await;
        assert_eq!(asks(&world), None, "{why}, and it was there");
        ends(&world);
        settle().await;
        pause_there(&world).await;
        assert_eq!(
            (asks(&world), said(&world)),
            (Some((ASKS, true)), Consent::NotAsked),
            "{why}"
        );
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_does_not_come_up_where_they_are_at_something() {
    let (world, _) = there().await;
    ended(&world, "done").await;
    world.mac.desk.point(ARROW.moved(-100.0, 80.0));
    pause_there(&world).await;
    assert_eq!(asks(&world), None);
    world.mac.desk.point(Point::new(5.0, 100.0));
    pause_there(&world).await;
    assert_eq!(asks(&world), Some((ASKS, false)));
    // To press something there they have to go there.
    world.mac.desk.point(ARROW.moved(-100.0, 40.0));
    pass(&world, 3).await;
    assert_eq!(asks(&world), Some((ASKS, false)));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_hangs_from_the_arrow_wherever_that_goes() {
    let (world, _) = asked().await;
    assert!(world.view().seeks_icon);
    for arrow in [Some(ARROW.moved(-30.0, 0.0)), None] {
        world.wish(Wish::Icon(arrow)).await;
        assert_eq!((asks(&world), world.scene().hangs), (Some((ASKS, false)), arrow));
    }
    world.wish(Wish::BoxOpens).await;
    assert_eq!(asks(&world), None, "at once: the box has that place");
    pause_there(&world).await;
    assert_eq!(asks(&world), Some((ASKS, false)));
}

/// They know neither Dardo nor what is new in it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn who_is_shown_something_else_first_is_not_asked() {
    for (welcomed, known_news) in [(false, 0), (true, 0)] {
        let mut world = World::new();
        (world.settings.welcomed, world.settings.known_news) = (welcomed, known_news);
        let (world, _) = telling(world).await;
        ended(&world, "done").await;
        pauses(&world).await;
        pauses(&world).await;
        assert_eq!(asks(&world), None, "{welcomed}");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn no_newer_version_takes_its_place_while_it_asks() {
    let (world, _) = asked().await;
    world.updates.tell(Update::Coming(release("1.2.3")));
    pass(&world, 50).await;
    assert_eq!((asks(&world), world.updates.installs.get()), (Some((ASKS, false)), 0));
    pass(&world, 20).await;
    assert!(world.updates.installs.get() > 0, "it does not wait for ever");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn where_nobody_can_be_told_nobody_is_asked() {
    let yes = Consent::Yes(Number::random().unwrap(), Month::of(SystemTime::now()));
    for (has_address, do_not_track, usage) in [(false, "0", None), (true, "1", None), (true, "0", Some(false))] {
        for before in [Consent::NotAsked, yes] {
            let (mut world, kept) = (World::new(), Kept::default());
            world.letterbox = has_address.then(|| Rc::new(kept.clone()) as Rc<dyn Letterbox>);
            (world.settings.known_news, world.settings.usage) = (ALL_OF_IT, before);
            let env = world.env.iter().chain([("DO_NOT_TRACK", do_not_track)]);
            world.env = env.map(|(name, value)| (name.to_owned(), value.to_owned())).collect();
            world.start();
            world.until(|view| view.doing.is_some()).await;
            ended(&world, "done").await;
            pause_there(&world).await;
            let may_ask = usage.is_some() && before == Consent::NotAsked;
            assert_eq!(asks(&world).is_some(), may_ask, "{has_address} {do_not_track}");
            let is_on = usage.map(|_| before != Consent::NotAsked);
            assert_eq!(world.view().usage, is_on, "{has_address} {do_not_track}");
            sleep(2 * EVERY).await;
            settle().await;
            assert_eq!(kept.posts().is_empty(), is_on != Some(true));
        }
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn after_a_yes_a_few_go_together_every_few_minutes() {
    let (world, kept) = there().await;
    ended(&world, "done").await;
    world.wish(Wish::Usage(true)).await;
    assert_eq!(
        (asks(&world), world.view().usage),
        (None, Some(true)),
        "in the settings"
    );
    let number = said(&world);
    ended(&world, "failed").await;
    ended(&world, "silent").await;
    assert!(kept.posts().is_empty());
    sleep(EVERY).await;
    settle().await;
    let day_and_request = (1, vec!["day".to_owned(), "request".to_owned()]);
    assert_eq!(
        (kept.posts().len(), kept.kinds()),
        day_and_request,
        "what came before it is not told"
    );
    let sent = world.view().sent;
    assert!(sent.len() == 2 && sent.iter().all(|sent| sent.arrived == Some(true)));
    sleep(3 * EVERY).await;
    settle().await;
    assert_eq!(kept.posts().len(), 1, "there is nothing more to tell");

    world.wish(Wish::Usage(true)).await;
    assert_eq!(said(&world), number, "it is still the same computer");
    // What does not arrive is gone.
    kept.online(false);
    ended(&world, "done").await;
    sleep(EVERY).await;
    settle().await;
    assert_eq!(world.view().sent.last().unwrap().arrived, Some(false));
    kept.online(true);
    ended(&world, "done").await;
    world.wish(Wish::Usage(false)).await;
    sleep(2 * EVERY).await;
    settle().await;
    assert_eq!(
        (kept.posts().len(), said(&world)),
        (1, Consent::No),
        "nor what had waited"
    );
    world.wish(Wish::Usage(true)).await;
    assert_ne!(said(&world), number, "nobody knows that it is the same one");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_number_of_another_month_never_leaves() {
    let mut world = World::new();
    let old = Number::random().unwrap();
    world.settings.known_news = ALL_OF_IT;
    world.settings.usage = Consent::Yes(old, Month::of(SystemTime::UNIX_EPOCH));
    let (world, kept) = telling(world).await;
    let mut numbers = vec![];
    for _ in 0..2 {
        ended(&world, "done").await;
        sleep(EVERY).await;
        settle().await;
        let Consent::Yes(number, month) = said(&world) else {
            panic!("they said yes")
        };
        assert_eq!(month, Month::of(SystemTime::now()));
        numbers.push(number.to_string());
    }
    let letters: Vec<Value> = kept.posts().into_iter().flatten().collect();
    assert_eq!(letters.len(), 3, "a day and two requests");
    for letter in letters {
        assert_eq!(letter["distinct_id"], *numbers[0]);
    }
    assert!(numbers[0] == numbers[1] && numbers[0] != old.to_string());
}

/// The whole way, to a server of our own on this Mac: all that arrives, letter for letter.
#[tokio::test(flavor = "local")]
async fn no_word_of_a_request_arrives() {
    let server = StubServer::start([Answer::ok(r#"{"status":"Ok"}"#)]);
    let mut world = World::new();
    world.letterbox = Some(Rc::new(Place::at(Http::new(), server.url("/batch/"))));
    world.start();
    world.until(|view| view.doing.is_some()).await;
    world.wish(Wish::Usage(true)).await;
    let did = json!([{
        "line": "click 4 5",
        "wrote": "click \"Send to Ada\"",
        "on": "Send to Ada",
        "how": "error: no_such_text: Ada",
        "after_ms": 400,
    }]);
    let more = json!({"did": did, "app": "Mail", "why": "Ada has no address"});
    let order = merged(over(20.0, "send it to Ada", "failed"), &more);
    let heard = json!({"role": "user", "text": "send it to Ada", "final": true});
    world.say("live.transcript", heard).await;
    world.say("order.ended", order).await;
    pause();
    advance(EVERY).await;
    resume();
    let has_arrived = |view: &View| view.sent.iter().any(|sent| sent.arrived == Some(true));
    world.until(has_arrived).await;

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    let body = requests[0].json();
    let Consent::Yes(number, _) = said(&world) else {
        panic!("{:?}", said(&world));
    };
    let letter = |event: &str, says: Value| {
        let of_all = json!({
            "$process_person_profile": false,
            "$geoip_disable": true,
            "version": "1.2.3",
            "system": "macos",
            "system_version": "27.0.0",
        });
        let properties = merged(of_all, &says);
        json!({"event": event, "distinct_id": number.to_string(), "properties": properties})
    };
    let request = json!({
        "ended": "failed",
        "line": "no_such_text",
        "took_s": 0.9,
        "steps": 1,
        "language": "en",
        "model": "plan",
    });
    let batch = [letter("day", json!({})), letter("request", request)];
    assert_eq!(body, json!({"api_key": "key", "batch": batch}));
    // And that is what they can read.
    let sent: Vec<Value> = world.view().sent.iter().map(|sent| sent.letter.clone()).collect();
    assert_eq!(sent, batch);
}

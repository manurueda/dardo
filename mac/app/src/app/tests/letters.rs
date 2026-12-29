//! What goes to those who make Dardo: nothing that nobody pressed, and nothing that they have not
//! read.

use dardo_http::Http;
use dardo_http::testing::{Answer, StubServer};
use dardo_usage::Place;
use dardo_usage::testing::Kept;

use super::*;

const WORDS: &str = "The list stays";
const LINE: &str = "report \"The list stays\"";
const LONG: Duration = Duration::from_secs(60);

/// There is an address, and a session is open.
pub(super) async fn telling(mut world: World) -> (World, Kept) {
    let kept = Kept::default();
    world.letterbox = Some(Rc::new(kept.clone()));
    world.start();
    world.until(|view| view.doing.is_some()).await;
    world.brain().heard();
    (world, kept)
}

/// What stands beside their pointer, and what its button says.
fn stands(world: &World) -> Option<(String, &'static str)> {
    world.scene().letter
}

fn says(world: &World) -> Option<String> {
    world.scene().bubble
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_sentence_goes_once_they_press_and_as_they_have_read_it() {
    let (world, kept) = telling(World::new()).await;
    assert!(world.line(LINE).await);
    assert_eq!(stands(&world), Some((WORDS.into(), "Send to Dardo")));
    sleep(Duration::from_secs(2)).await;
    assert!(kept.posts().is_empty(), "nobody has pressed it");
    world.touch(Touch::Send(WORDS.into())).await;
    let [letters] = &kept.posts()[..] else {
        panic!("{:?}", kept.posts());
    };
    assert_eq!(letters.len(), 1);
    assert_eq!(letters[0]["properties"]["words"], WORDS);
    assert_eq!((stands(&world), says(&world).as_deref()), (None, Some("Sent. Thanks.")));
    let sent = world.view().sent;
    assert_eq!(
        (sent.len(), &sent[0].letter, sent[0].arrived),
        (1, &letters[0], Some(true))
    );
    world.wish(Wish::Forget).await;
    assert!(world.view().sent.is_empty());
    assert!(!sent_file(&world.places()).exists());
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_nobody_presses_goes_nowhere() {
    let (world, kept) = telling(World::new()).await;
    assert!(world.line(LINE).await);
    sleep(LONG).await;
    settle().await;
    assert_eq!((stands(&world), says(&world)), (None, None));
    assert!(world.line(LINE).await);
    world.escape(None).await;
    assert_eq!(stands(&world), None);
    sleep(LONG).await;
    assert!(kept.posts().is_empty() && world.view().sent.is_empty());
    let written = world.diary.read().join("\n");
    assert!(
        written.contains("They can send 14 letters") && !written.contains("list"),
        "{written}"
    );
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_did_not_arrive_stands_there_again_for_them_to_try() {
    let (world, kept) = telling(World::new()).await;
    kept.online(false);
    assert!(world.line(LINE).await);
    world.touch(Touch::Send(WORDS.into())).await;
    assert_eq!(stands(&world), Some((WORDS.into(), "Try again")));
    assert_eq!(says(&world), None, "nobody is thanked for what is not there");
    assert_eq!(world.view().sent[0].arrived, Some(false));
    kept.online(true);
    sleep(Duration::from_secs(5)).await;
    assert!(kept.posts().is_empty(), "nor does it go by itself");
    world.touch(Touch::Send(WORDS.into())).await;
    assert_eq!(
        (kept.posts().len(), says(&world).as_deref()),
        (1, Some("Sent. Thanks."))
    );
}

/// They would wait for an answer that never comes.
#[tokio::test(flavor = "local", start_paused = true)]
async fn two_that_leave_together_both_arrive() {
    let (world, kept) = telling(World::new()).await;
    world.running().touches.send(Touch::Send(WORDS.into())).unwrap();
    world.running().touches.send(Touch::Send("It is slow".into())).unwrap();
    settle().await;
    assert_eq!(kept.kinds().len(), 2);
    assert!(world.view().sent.iter().all(|sent| sent.arrived == Some(true)));
}

/// Then it is as before: a page that they send themselves, or that there is nothing to report.
#[tokio::test(flavor = "local")]
async fn without_an_address_there_is_nothing_to_send() {
    let world = World::ready().await;
    assert!(world.line(LINE).await);
    assert_eq!(stands(&world), None);
    assert_eq!(says(&world).as_deref(), Some("Nothing failed, so I send nothing."));
    world.touch(Touch::Send(WORDS.into())).await;
    assert!(world.view().sent.is_empty());
}

/// The whole way, to a server of our own on this Mac.
#[tokio::test(flavor = "local")]
async fn all_that_arrives_is_the_sentence() {
    let server = StubServer::start([Answer::ok(r#"{"status":"Ok"}"#)]);
    let mut world = World::new();
    world.letterbox = Some(Rc::new(Place::at(Http::new(), server.url("/batch/"))));
    world.start();
    world.until(|view| view.doing.is_some()).await;
    assert!(world.line(LINE).await);
    world.touch(Touch::Send(WORDS.into())).await;
    let arrived = |view: &View| view.sent.first().is_some_and(|sent| sent.arrived == Some(true));
    world.until(arrived).await;
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    let body = requests[0].json();
    let letters = body["batch"].as_array().unwrap();
    let mut says = letters[0]["properties"].as_object().unwrap().clone();
    // Those tell the service what it must not do.
    says.retain(|name, _| !name.starts_with('$'));
    assert_eq!((letters.len(), Value::Object(says)), (1, json!({"words": WORDS})));
}

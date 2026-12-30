//! What they wait for on this Mac: the app follows it, and the brain hears what happens with it.

use dardo_protocol::ends::{AtWork, RepeatSign, Sign, WorkKind, Works};

use super::*;

const PROMISE: &str = "I tell you when it is here";

/// The brain waits for these things, and `r_0` for the first of them.
fn waits(things: &[&str]) -> Value {
    let one = |(n, thing): (usize, &&str)| {
        json!({
            "id": format!("r_{n}"), "what": PROMISE, "kind": "watches", "every": 600, "next": 900.0, "state": "waits",
            "app": "Google Chrome", "thing": thing,
        })
    };
    json!({"all": things.iter().enumerate().map(one).collect::<Vec<_>>()})
}

fn sign(id: &str, sign: Sign) -> RepeatSign {
    RepeatSign {
        id: id.into(),
        sign,
        behind: false,
        name: None,
    }
}

fn work(name: &str, app: &str) -> AtWork {
    AtWork {
        thing: name.into(),
        kind: WorkKind::Command,
        name: name.into(),
        size: None,
        app: Some(app.into()),
        near: None,
        endless: false,
    }
}

impl World {
    /// The brain says that it waits for these.
    async fn waits(&self, things: &[&str]) {
        self.say("repeats.now", waits(things)).await;
    }

    async fn signs(&self, thing: &str, sign: Sign) {
        self.mac.signs(thing, sign, false, None);
        settle().await;
    }

    /// What the brain has heard of them since the last time.
    fn heard_signs(&self) -> Vec<RepeatSign> {
        let heard = self.brain().heard().into_iter();
        let sign = |event| match event {
            ClientEvent::RepeatSign(sign) => Some(sign),
            _ => None,
        };
        heard.filter_map(sign).collect()
    }
}

#[tokio::test(flavor = "local")]
async fn what_they_wait_for_is_followed_and_the_brain_hears_of_it() {
    let world = World::ready().await;
    world.waits(&["film", "tests"]).await;
    assert_eq!(world.mac.follows(), ["film", "tests"]);
    world.signs("tests", Sign::Badly).await;
    assert_eq!(world.heard_signs(), [sign("r_1", Sign::Badly)]);
    world.mac.signs("film", Sign::Over, true, None);
    settle().await;
    let behind = RepeatSign {
        behind: true,
        ..sign("r_0", Sign::Over)
    };
    assert_eq!(world.heard_signs(), [behind]);
    // Its browser has given it a name only now.
    world.mac.signs("film", Sign::Well, false, Some("film.mp4"));
    settle().await;
    let named = RepeatSign {
        name: Some("film.mp4".into()),
        ..sign("r_0", Sign::Well)
    };
    assert_eq!(world.heard_signs(), [named]);
    // It has told them of one, and the other is followed as before.
    world.waits(&["film"]).await;
    assert_eq!(world.mac.follows(), ["film"]);
    assert_eq!(world.mac.followed(), 2, "each once");
}

#[tokio::test(flavor = "local")]
async fn what_they_stop_is_followed_no_more() {
    let world = World::ready().await;
    world.waits(&["film"]).await;
    world.waits(&[]).await;
    assert_eq!(world.mac.follows(), [""; 0]);
    world.signs("film", Sign::Well).await;
    assert_eq!(world.heard_signs(), []);
    // The next one can have the number of that one.
    world.waits(&["tests"]).await;
    world.waits(&["film"]).await;
    assert_eq!(world.mac.follows(), ["film"]);
}

/// The brain can end before it has told them.
#[tokio::test(flavor = "local")]
async fn another_session_hears_how_it_ended() {
    let world = World::ready().await;
    let both = ["film", "claude"];
    world.waits(&both).await;
    world.signs("film", Sign::Well).await;
    world.signs("claude", Sign::Rests).await;
    world.signs("claude", Sign::Moves).await;
    world.another_session().await;
    assert_eq!(world.mac.follows(), both, "it is followed meanwhile");
    assert_eq!(world.heard_signs(), [], "it does not know yet what that is");
    world.waits(&both).await;
    assert_eq!(world.heard_signs(), [sign("r_0", Sign::Well)]);
    world.waits(&both).await;
    assert_eq!(world.heard_signs(), [], "once is enough");
    assert_eq!(world.mac.followed(), 2, "each once");
}

#[tokio::test(flavor = "local")]
async fn what_happens_between_two_sessions_is_for_the_next_one() {
    let world = World::ready().await;
    world.waits(&["film"]).await;
    world.another_session().await;
    world.signs("film", Sign::Badly).await;
    assert_eq!(world.heard_signs(), []);
    world.waits(&["film"]).await;
    assert_eq!(world.heard_signs(), [sign("r_0", Sign::Badly)]);
}

/// Nobody knows when that is, so it says no time.
#[tokio::test(flavor = "local")]
async fn what_begins_says_only_what_they_wait_for() {
    let world = World::ready().await;
    world.waits(&[]).await;
    world.waits(&["film"]).await;
    let begins = Some((PROMISE.into(), Some("Google Chrome".into())));
    assert_eq!(world.scene().begins, begins);
}

/// What has a time comes before it: that is what the menu bar can say.
#[tokio::test(flavor = "local")]
async fn what_waits_comes_after_what_has_a_time() {
    let world = World::ready().await;
    let mut all = waits(&["film"]);
    let drink = json!({
        "id": "r_9", "what": "Drink", "kind": "tells", "every": 3600, "next": 4000.0, "state": "waits",
    });
    all["all"].as_array_mut().unwrap().push(drink);
    world.say("repeats.now", all).await;
    let all: Vec<_> = world.view().repeats.iter().map(|one| one.what.clone()).collect();
    assert_eq!(all, ["Drink", PROMISE]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_mac_stays_awake_while_they_wait_and_it_is_plugged_in() {
    let world = World::ready().await;
    let timed = json!({"all": [{
        "id": "r_9", "what": "Drink", "kind": "tells", "every": 3600, "next": 4000.0, "state": "waits",
    }]});
    world.say("repeats.now", timed).await;
    assert!(!world.mac.is_kept_awake(), "nothing else keeps it awake");
    world.waits(&["film"]).await;
    assert!(world.mac.is_kept_awake());
    for is_plugged_in in [false, true] {
        world.mac.is_plugged_in.set(is_plugged_in);
        sleep(Duration::from_secs(61)).await;
        settle().await;
        assert_eq!(world.mac.is_kept_awake(), is_plugged_in);
    }
    world.waits(&[]).await;
    assert!(!world.mac.is_kept_awake());
}

#[tokio::test(flavor = "local")]
async fn the_brain_hears_what_is_at_work() {
    let world = World::ready().await;
    let [film, tests] = [work("film.mp4", "Google Chrome"), work("cargo test", "Editor")];
    let works = |all: &[&AtWork], silent: &[&str]| Works {
        all: all.iter().copied().cloned().collect(),
        silent: silent.iter().map(ToString::to_string).collect(),
    };
    let all = works(&[&film, &tests], &["Ghostty", "Editor"]);
    world.mac.at_work.replace(all.clone());
    let answers = async |query: &str| {
        world.brain().heard();
        world
            .say("ax.query", json!({"query_id": query, "at_work": "the film"}))
            .await;
        let heard = world.brain().heard().into_iter();
        let mut answers = heard.filter_map(|event| match event {
            ClientEvent::AxResult(result) if result.query_id == query => result.at_work,
            _ => None,
        });
        answers.next()
    };
    assert_eq!(answers("q_1").await, Some(all));
    assert_eq!(*world.mac.called.borrow(), ["the film"]);
    // With one app shared, what the others do is nobody's business.
    world.change(|settings| settings.only_app = Some("Editor".into())).await;
    settle().await;
    assert_eq!(answers("q_2").await, Some(works(&[&tests], &["Editor"])));
}

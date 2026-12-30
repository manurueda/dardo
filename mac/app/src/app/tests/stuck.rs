//! All is there and allowed, and it cannot begin.

use dardo_update::Update;
use dardo_update::testing::release;

use super::reporting::reports;
use super::updating::pass;
use super::*;
use crate::claude::Missing;

/// What stands on the card.
fn card() -> String {
    let why = ENGLISH.notices.input_monitoring;
    format!("Dardo could not stop for you: {why} If this does not change, quit Dardo and open it again.")
}

/// Nobody could stop it, and macOS asks them nothing.
async fn stuck() -> World {
    let mut world = World::new();
    world.mac.deaf.set(true);
    world.mac.asks.set(false);
    world.start();
    world.until(|view| view.problem.is_some()).await;
    world
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn after_ten_seconds_they_are_told_and_can_report_it() {
    let world = stuck().await;
    pass(&world, 9).await;
    assert_eq!(world.scene().failed, None, "the next try may be the one");
    pass(&world, 2).await;
    assert_eq!(world.failure().await, card());

    world.reports_it().await;
    let [(title, text)] = &reports(&world)[..] else {
        panic!("one page")
    };
    assert!(title.starts_with("Dardo could not stop for you: "), "{title}");
    assert!(
        text.contains("1. I tried it again for 10 seconds, and I go on"),
        "{text}"
    );
    pass(&world, 300).await;
    assert_eq!(world.scene().failed, None, "once is enough");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_card_goes_once_it_begins_and_comes_back_another_time() {
    let world = stuck().await;
    pass(&world, 11).await;
    assert_eq!(world.failure().await, card());
    world.mac.deaf.set(false);
    // Else they would miss a picture, too.
    world.mac.asks.set(true);
    pass(&world, 60).await;
    assert_eq!((world.scene().failed, world.view().problem), (None, None));

    world.mac.deaf.set(true);
    world.mac.asks.set(false);
    // No session goes on with that.
    world.change(|settings| settings.drawings_seen ^= true).await;
    pass(&world, 11).await;
    assert_eq!(world.failure().await, card());
}

/// It thought about what they said, and that went with the session. A light that runs on
/// would say that they only have to wait.
#[tokio::test(flavor = "local", start_paused = true)]
async fn beside_the_card_its_arrow_does_not_think() {
    let world = World::hearing().await;
    world.thinks(true).await;
    assert_eq!(
        (world.view().status(), &*world.scene().pill),
        (Status::Thinking, "Thinking")
    );
    world.mac.deaf.set(true);
    world.mac.asks.set(false);
    // No session goes on with that.
    world.change(|settings| settings.drawings_seen ^= true).await;
    pass(&world, 11).await;
    assert_eq!(world.failure().await, card());
    let view = world.view();
    assert_eq!((view.status(), view.thinks), (Status::Broken, false));
    assert_ne!(world.scene().pill, "Thinking");
}

/// Live is off, and nobody tries again before they want something.
#[tokio::test(flavor = "local", start_paused = true)]
async fn of_a_brain_that_does_not_start_they_read_only_why() {
    let mut world = World::new();
    world.brains.break_with(Some("Its folder is locked."));
    world.mac.asks.set(false);
    world.start();
    pass(&world, 11).await;
    let card = "The model does not start: Its folder is locked. If this does not change, quit Dardo and open it again.";
    assert_eq!(world.failure().await, card);
    world.brains.break_with(None);
    world.wish(Wish::Again).await;
    world.until(|view| view.doing.is_some()).await;
    assert_eq!(world.scene().failed, None);
}

/// What is so, and how it comes to be.
type Way = (&'static str, fn(&mut World));

/// The first page or macOS has something for them, or the box says what to do.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_theirs_to_do_is_on_no_card() {
    let ways: [Way; 5] = [
        ("they have not agreed", |world| world.settings.agreed = None),
        ("nobody is signed in", |world| {
            let nobody = Provider {
                missing: Some(Missing::SignIn),
                ..provider("claude-code", Some(signed_out("Claude Code")))
            };
            world.brains.providers.replace(vec![nobody]);
        }),
        ("the screen is not allowed", |world| {
            world.lack(Permission::Screen, Access::Denied);
        }),
        ("macOS asks", |world| world.mac.asks.set(true)),
        ("their settings have a mistake", |world| {
            world.set("provider = 3");
        }),
    ];
    for (way, set) in ways {
        let mut world = World::new();
        world.brains.break_with(Some("Its folder is locked."));
        world.mac.asks.set(false);
        set(&mut world);
        world.start();
        pass(&world, 60).await;
        assert_eq!(world.scene().failed, None, "{way}");
    }
}

/// It may be the version that can begin.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_card_keeps_no_newer_version_away() {
    let world = stuck().await;
    pass(&world, 11).await;
    assert_eq!(world.failure().await, card());
    world.updates.is_here.set(true);
    world.updates.tell(Update::Coming(release("1.2.3")));
    pass(&world, 20).await;
    assert_eq!(world.updates.installs.get(), 0, "they may be reading it");
    pass(&world, 60).await;
    assert_eq!(world.updates.installs.get(), 1);
}

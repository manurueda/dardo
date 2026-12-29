//! Their request ends because nobody is signed in to whoever thinks. The card that says so has the button for it.

use dardo_providers::find;

use super::reporting::title;
use super::updating::{pass, tick};
use super::*;
use crate::claude::Missing;

const SAYS: &str = "Dardo thinks with Claude Code. Sign in with your Claude plan.";
const SAID_ALOUD: &str = "open \"Dardo sign in\"";

/// Claude Code thinks, and is signed out by now.
async fn signed_out() -> World {
    let world = World::ready().await;
    let nobody = Provider {
        missing: Some(Missing::SignIn),
        ..provider("claude-code", Some(super::signed_out("Claude Code")))
    };
    world.brains.providers.replace(vec![nobody]);
    world.fails_for("claude-code", SAYS).await;
    world
}

impl World {
    async fn fails_for(&self, plan: &str, says: &str) {
        let error = json!({"code": "error", "message": says, "tried": [], "sign_in": plan});
        self.say("error", error).await;
        assert_eq!(self.failure().await, says);
        assert!(self.scene().signs_in);
    }

    /// Their browser has opened so often for it, each time for this one.
    fn sign_ins(&self) -> Vec<&'static str> {
        self.brains.sign_ins.borrow().clone()
    }

    /// The last page of it is over.
    async fn page_ends(&self, how: Result<(), &str>) {
        self.brains.claude.end(how);
        settle().await;
    }
}

#[tokio::test(flavor = "local")]
async fn the_button_opens_their_browser_and_then_it_goes_on() {
    let world = signed_out().await;
    let view = world.view();
    assert!(
        view.problem.is_none() && view.brings.is_empty(),
        "no page of ours comes over theirs"
    );
    let looks = world.brains.looks.get();
    world.touch(Touch::SignIn).await;
    assert_eq!((world.sign_ins(), world.scene().failed), (vec!["claude-code"], None));
    world.brains.providers.replace(vec![provider("claude-code", None)]);
    world.page_ends(Ok(())).await;
    assert_eq!(world.brains.looks.get(), looks + 1, "it may be somebody else");
    assert_eq!((world.scene().failed, world.view().problem), (None, None));
    // That is done.
    world.touch(Touch::SignIn).await;
    assert_eq!(world.sign_ins().len(), 1);
}

#[tokio::test(flavor = "local")]
async fn whoever_says_it_needs_no_button() {
    let world = signed_out().await;
    assert!(world.line(SAID_ALOUD).await);
    assert_eq!((world.sign_ins().len(), world.scene().failed), (1, None));
    // They have closed the page, and nobody could tell.
    assert!(world.line(SAID_ALOUD).await);
    assert_eq!(world.sign_ins().len(), 2);
}

#[tokio::test(flavor = "local")]
async fn why_nobody_is_signed_in_yet_stands_before_it() {
    let world = signed_out().await;
    for times in 1..=2 {
        world.touch(Touch::SignIn).await;
        assert_eq!(world.sign_ins().len(), times);
        world.page_ends(Err("Nobody has signed in.")).await;
        assert_eq!(
            world.failure().await,
            format!("Nobody has signed in. {SAYS}"),
            "it says so once"
        );
        assert!(world.scene().signs_in);
    }
}

/// They wanted something else while the page was open, and nobody could do that either.
#[tokio::test(flavor = "local")]
async fn a_card_that_came_meanwhile_goes_once_they_are_signed_in() {
    let world = signed_out().await;
    world.touch(Touch::SignIn).await;
    world.fails_for("claude-code", SAYS).await;
    world.page_ends(Ok(())).await;
    assert_eq!(world.scene().failed, None);
}

/// Its key in the settings opens the same page. One is open at a time, and the card goes with either.
#[tokio::test(flavor = "local")]
async fn they_may_sign_in_by_its_key_as_well() {
    let world = signed_out().await;
    let key = || Wish::Bring(find("claude-code").unwrap());
    let nobody = "Nobody has signed in.";
    world.wish(key()).await;
    world.page_ends(Err(nobody)).await;
    assert_eq!(world.failure().await, SAYS, "the settings say why");
    world.touch(Touch::SignIn).await;
    world.wish(key()).await;
    world.touch(Touch::SignIn).await;
    assert_eq!((world.sign_ins().len(), world.scene().failed), (4, None));
    world.page_ends(Err(nobody)).await;
    assert_eq!(
        world.failure().await,
        format!("{nobody} {SAYS}"),
        "it was the card's page"
    );
    world.wish(key()).await;
    world.brains.providers.replace(vec![provider("claude-code", None)]);
    world.page_ends(Ok(())).await;
    assert_eq!((world.scene().failed, world.view().problem), (None, None));
}

/// Another version would end the program that waits for that page.
#[tokio::test(flavor = "local", start_paused = true)]
async fn no_update_comes_while_the_page_is_open() {
    let world = signed_out().await;
    world.updates.is_here.set(true);
    world.touch(Touch::SignIn).await;
    pass(&world, 600).await;
    assert_eq!(tick(&world).await, 0);
    world.brains.providers.replace(vec![provider("claude-code", None)]);
    world.page_ends(Ok(())).await;
    pass(&world, 10).await;
    assert_eq!(world.updates.installs.get(), 1);
}

/// It is about the one that thinks.
#[tokio::test(flavor = "local")]
async fn whoever_has_another_plan_signs_in_to_that() {
    let world = World::ready().await;
    let says = "Dardo thinks with ChatGPT. Sign in with your ChatGPT plan.";
    world.fails_for("chatgpt", says).await;
    world.touch(Touch::SignIn).await;
    assert_eq!(world.sign_ins(), ["chatgpt"]);
}

/// The button is gone from this card, and the words are not.
#[tokio::test(flavor = "local")]
async fn it_can_still_be_reported() {
    let world = signed_out().await;
    assert!(world.line("report").await);
    assert_eq!(title(&world).as_deref(), Some(SAYS));
}

/// A line of somebody else's opens no page.
#[tokio::test(flavor = "local")]
async fn nothing_opens_while_somebody_is_signed_in() {
    let world = World::ready().await;
    assert!(world.line(SAID_ALOUD).await);
    assert!(world.sign_ins().is_empty());
    // What else did not work has the button that reports it.
    let error = json!({"code": "failed", "message": "It is gone.", "tried": []});
    world.say("error", error).await;
    world.failure().await;
    assert!(!world.scene().signs_in);
}

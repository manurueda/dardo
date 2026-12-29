//! Whoever is to think lacks something, and has it from the app: a program comes, and they sign in there.

use dardo_protocol::brain::Limits;
use dardo_providers::{Pick, find};

use super::reporting::title;
use super::*;
use crate::claude::Missing;

fn plan(id: &str) -> &'static dardo_providers::Provider {
    find(id).unwrap()
}

fn claude(missing: Option<Missing>) -> Provider {
    Provider {
        missing,
        ..provider("claude-code", missing.map(|_| signed_out("Claude Code")))
    }
}

/// Somebody new, and this of it is missing.
async fn without(missing: Missing) -> World {
    let mut world = World::live();
    world.settings.agreed = None;
    world.brains.providers.replace(vec![claude(Some(missing))]);
    world.start();
    world.until(|view| view.thinker.is_some()).await;
    world
}

impl World {
    fn has(&self, missing: Option<Missing>) {
        self.brains.providers.replace(vec![claude(missing)]);
    }

    /// The last of what was wanted of it is over.
    async fn ends(&self, how: Result<(), &str>) {
        self.brains.claude.end(how);
        settle().await;
    }

    fn wanted(&self) -> Vec<Missing> {
        self.brains.claude.wanted.borrow().clone()
    }

    /// What is missing, whether it comes, and why it did not.
    fn claude(&self) -> (Option<Missing>, bool, Option<String>) {
        let View { thinker, brings, .. } = self.view();
        let brings = brings.into_iter().next();
        let comes = brings.as_ref().is_some_and(|brings| brings.trouble.is_none());
        (
            thinker.unwrap().missing,
            comes,
            brings.and_then(|brings| brings.trouble),
        )
    }
}

#[tokio::test(flavor = "local")]
async fn it_comes_and_then_they_sign_in() {
    let world = without(Missing::Program).await;
    let view = world.view();
    assert_eq!((view.status(), view.doing), (Status::NeedsYou, None));
    assert_eq!(view.problem.unwrap().fix, Fix::Bring(Missing::Program));
    assert_eq!(world.claude(), (Some(Missing::Program), false, None));
    assert!(world.wanted().is_empty(), "they want it first");

    for _ in 0..2 {
        world.wish(Wish::Bring(plan("claude-code"))).await;
        assert_eq!(world.claude(), (Some(Missing::Program), true, None));
        assert_eq!(world.wanted(), [Missing::Program], "it comes already");
    }
    world.has(Some(Missing::SignIn));
    world.ends(Ok(())).await;
    assert_eq!(world.claude(), (Some(Missing::SignIn), true, None));
    assert_eq!(world.wanted(), [Missing::Program, Missing::SignIn]);
    assert_eq!(world.brains.sign_ins.take(), ["claude-code"]);
    world.wish(Wish::Bring(plan("claude-code"))).await;
    assert_eq!(world.wanted().len(), 3, "their browser opens once more");

    world.has(None);
    world.ends(Ok(())).await;
    assert_eq!((world.claude(), world.view().problem), ((None, false, None), None));
    world.wish(Wish::Bring(plan("claude-code"))).await;
    assert_eq!(world.wanted().len(), 3, "it is here");
}

#[tokio::test(flavor = "local")]
async fn whoever_is_signed_in_already_only_waits_for_it() {
    let world = without(Missing::Program).await;
    world.wish(Wish::Bring(plan("claude-code"))).await;
    world.has(None);
    world.ends(Ok(())).await;
    assert_eq!((world.claude(), world.wanted().len()), ((None, false, None), 1));
}

#[tokio::test(flavor = "local")]
async fn why_it_did_not_come_is_there_until_they_try_again() {
    let world = without(Missing::Program).await;
    world.wish(Wish::Bring(plan("claude-code"))).await;
    world.ends(Err("There is no room.")).await;
    let why = Some("There is no room.".to_owned());
    assert_eq!(world.claude(), (Some(Missing::Program), false, why));
    assert_eq!(world.wanted().len(), 1, "it is for them to try again");
    let said = world.view().problem.unwrap().notice.full;
    assert_eq!(said, "Claude Code is not here yet. There is no room.");
    world.wish(Wish::Bring(plan("claude-code"))).await;
    assert_eq!(world.claude(), (Some(Missing::Program), true, None));
}

/// Nobody could tell us then: they had nothing to tell it with.
#[tokio::test(flavor = "local", start_paused = true)]
async fn why_it_did_not_come_can_be_reported_once_it_is_here() {
    let world = without(Missing::Program).await;
    world.wish(Wish::Bring(plan("claude-code"))).await;
    world.ends(Err("There is no room.")).await;
    world.has(None);
    sleep(Duration::from_secs(11)).await;
    world.wish(Wish::Agree(true)).await;
    world.until(|view| view.doing.is_some()).await;
    assert!(world.line("report").await);
    let what = "Claude Code is not here yet. There is no room.";
    assert_eq!(title(&world).as_deref(), Some(what));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn they_can_bring_it_by_themselves() {
    let world = without(Missing::Program).await;
    sleep(Duration::from_secs(60)).await;
    assert_eq!(world.claude(), (Some(Missing::Program), false, None));
    world.has(None);
    sleep(Duration::from_secs(11)).await;
    assert_eq!((world.claude(), world.wanted().len()), ((None, false, None), 0));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn why_it_did_not_come_is_not_why_they_have_to_sign_in() {
    let world = without(Missing::Program).await;
    world.wish(Wish::Bring(plan("claude-code"))).await;
    world.ends(Err("There is no room.")).await;
    world.has(Some(Missing::SignIn));
    sleep(Duration::from_secs(11)).await;
    assert_eq!(world.claude(), (Some(Missing::SignIn), false, None));
    world.wish(Wish::Bring(plan("claude-code"))).await;
    world.ends(Err("Nobody signed in.")).await;
    let why = Some("Nobody signed in.".to_owned());
    assert_eq!(world.claude(), (Some(Missing::SignIn), false, why));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn nobody_works_for_whoever_is_signed_out() {
    let world = World::hearing().await;
    world.has(Some(Missing::SignIn));
    world
        .say("live.state", json!({"on": false, "error": "Claude Code answered 401."}))
        .await;
    let view = world.view();
    assert_eq!(
        (view.problem.unwrap().fix, view.doing),
        (Fix::Bring(Missing::SignIn), None)
    );
    world.wish(Wish::Talk(true)).await;
    assert_eq!(world.scene().pill, "Sign in to Claude Code");
    assert_eq!(world.brain().sessions(), 1);
    world.has(None);
    sleep(Duration::from_secs(11)).await;
    assert_eq!((world.view().problem, world.brain().sessions()), (None, 2));
}

/// It would be the number of another account.
#[tokio::test(flavor = "local")]
async fn what_was_used_of_a_plan_is_forgotten_once_they_have_signed_in() {
    let world = without(Missing::SignIn).await;
    let limits = world.brains.started().last().unwrap().limits.clone();
    let known = limits.follow();
    limits.say(Limits { at: 1.0, all: vec![] });
    assert!(known.borrow().is_some());
    world.wish(Wish::Bring(plan("claude-code"))).await;
    world.has(None);
    world.ends(Ok(())).await;
    assert_eq!(*known.borrow(), None);
}

#[tokio::test(flavor = "local")]
async fn nobody_needs_it_when_somebody_else_thinks_and_talks() {
    let mut world = World::live();
    world.give_key("GEMINI_API_KEY");
    world.settings.model = None;
    world.set(&format!("provider = '{GEMINI}'\nlive_provider = '{GEMINI}'"));
    let both = [provider("gemini", None), claude(Some(Missing::Program))];
    world.brains.providers.replace(both.into());
    world.start();
    let view = world.until(|view| view.doing.is_some()).await;
    assert_eq!(view.problem, None);
}

#[tokio::test(flavor = "local")]
async fn it_is_needed_where_they_want_it_for_live() {
    let mut world = World::live();
    world.set("live_provider = 'claude-code:claude-opus-5-6'");
    world.give_key("GEMINI_API_KEY");
    world.settings.model = Some(GEMINI.into());
    let both = [provider("gemini", None), claude(Some(Missing::Program))];
    world.brains.providers.replace(both.into());
    world.start();
    let view = world.until(|view| view.problem.is_some()).await;
    assert_eq!(view.problem.unwrap().fix, Fix::Bring(Missing::Program), "Live needs it");
    world.wish(Wish::Live(false)).await;
    assert_eq!(world.view().problem, None);
}

/// Claude Code thinks. They have got Codex since the app looked, and nobody is signed in to that one.
async fn with_codex() -> World {
    let world = World::ready().await;
    world.has_codex(Some(Missing::SignIn));
    world
}

impl World {
    fn has_codex(&self, missing: Option<Missing>) {
        let chatgpt = Provider {
            missing,
            ..provider("chatgpt", missing.map(|_| signed_out("Codex")))
        };
        self.brains.providers.replace(vec![claude(None), chatgpt]);
    }

    /// For whom what comes, and why it did not.
    fn brought(&self) -> Vec<(&'static str, Missing, Option<String>)> {
        let all = self.view().brings.into_iter();
        all.map(|one| (one.provider.id, one.missing, one.trouble)).collect()
    }
}

#[tokio::test(flavor = "local")]
async fn whoever_they_want_thinks_once_they_have_signed_in() {
    let world = with_codex().await;
    world.wish(Wish::Bring(plan("chatgpt"))).await;
    assert_eq!(world.brought(), [("chatgpt", Missing::SignIn, None)]);
    assert_eq!(*world.brains.sign_ins.borrow(), ["chatgpt"]);
    assert_eq!(
        world.view().thinker.unwrap().provider.id,
        "claude-code",
        "that one goes on"
    );
    world.has_codex(None);
    world.ends(Ok(())).await;
    assert!(*world.brains.takes.wanted.borrow() == [Pick::of(plan("chatgpt"))]);
    assert_eq!((world.brought(), world.view().taken.unwrap().end), (vec![], None));
}

#[tokio::test(flavor = "local")]
async fn whoever_they_want_no_more_does_not_think_once_it_is_here() {
    for leaves in [Wish::Stay, Wish::Take(Pick::of(plan("gemini")))] {
        let world = with_codex().await;
        world.wish(Wish::Bring(plan("chatgpt"))).await;
        world.wish(leaves).await;
        let before = world.brains.takes.wanted.borrow().len();
        world.has_codex(None);
        world.ends(Ok(())).await;
        assert_eq!(world.brains.takes.wanted.borrow().len(), before);
    }
}

#[tokio::test(flavor = "local")]
async fn no_page_opens_for_a_key_that_they_have_left() {
    let world = with_codex().await;
    let (looked, late) = tokio::sync::oneshot::channel();
    world.brains.looks_late.replace(Some(late));
    world.wish(Wish::Bring(plan("chatgpt"))).await;
    world.wish(Wish::Stay).await;
    looked.send(()).unwrap();
    settle().await;
    assert!(world.brains.sign_ins.borrow().is_empty());
}

#[tokio::test(flavor = "local")]
async fn why_nobody_signed_in_is_there_until_they_try_again() {
    let world = with_codex().await;
    world.wish(Wish::Bring(plan("chatgpt"))).await;
    world.ends(Err("Nobody signed in.")).await;
    let why = Some("Nobody signed in.".to_owned());
    assert_eq!(world.brought(), [("chatgpt", Missing::SignIn, why)]);
    assert_eq!(world.view().problem, None, "another one thinks");
    world.wish(Wish::Bring(plan("chatgpt"))).await;
    assert_eq!(world.brought(), [("chatgpt", Missing::SignIn, None)]);
}

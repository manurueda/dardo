//! They look at who could think for them, and take one.

use dardo_providers::{Is, Lacks, NotTaken, Offer, Pick, SignIn, Trouble, find};

use super::*;

fn pick(spec: &str) -> Pick {
    Pick {
        spec: spec.into(),
        key: "k-typed".into(),
        ..Pick::default()
    }
}

impl World {
    /// Whom they took says a word, or why not.
    async fn answers(&self, how: Result<(), NotTaken>) {
        self.brains.takes.end(how);
        settle().await;
    }

    /// `None`: they are still asked.
    fn end(&self) -> Option<Result<(), NotTaken>> {
        self.view().taken.expect("they took somebody").end
    }
}

#[tokio::test(flavor = "local")]
async fn how_each_stands_with_them_is_known_once_they_look() {
    let world = World::ready().await;
    let chatgpt = Offer {
        provider: find("chatgpt").unwrap(),
        is: Is::Plan(SignIn::No),
    };
    world.brains.offers.replace(vec![chatgpt.clone()]);
    world.brains.models.replace(vec!["a", "b"]);
    assert_eq!((world.view().offers, world.view().models), (vec![], None));
    world.wish(Wish::SeeOffers).await;
    assert_eq!(world.view().offers, [chatgpt]);
    assert_eq!(world.view().offers[0].lacks(), Some(Lacks::SignIn));
    world.wish(Wish::SeeModels(pick("vllm"))).await;
    let found = world.view().models.unwrap().unwrap();
    assert_eq!(found.names().collect::<Vec<_>>(), ["a", "b"]);
}

#[tokio::test(flavor = "local")]
async fn whoever_says_a_word_thinks_from_then_on() {
    let world = World::ready().await;
    world.wish(Wish::Take(pick("openai"))).await;
    assert!(*world.brains.takes.wanted.borrow() == [pick("openai")]);
    assert_eq!((world.end(), world.brains.started().len()), (None, 1));
    assert!(world.view().doing.is_some(), "the one before goes on");
    // The program writes it down.
    world.set("provider = 'openai:gpt-6-luna'");
    world.answers(Ok(())).await;
    assert_eq!(world.end(), Some(Ok(())));
    assert_eq!(world.view().settings.model, None, "it would count before the file");
    let started = world.brains.started();
    assert_eq!((started.len(), &*started[1].provider), (2, "openai:gpt-6-luna"));
}

#[tokio::test(flavor = "local")]
async fn whoever_does_not_changes_nothing() {
    let world = World::ready().await;
    world.wish(Wish::Take(pick("groq"))).await;
    let no_money = NotTaken {
        trouble: Some(Trouble::Money),
        why: "Nothing is left to pay Groq with.".into(),
        models: vec![],
    };
    world.answers(Err(no_money.clone())).await;
    assert_eq!(world.end(), Some(Err(no_money)));
    assert_eq!((world.brains.started().len(), world.brain().sessions()), (1, 1));
    assert_eq!(world.view().settings.model.as_deref(), Some(CLAUDE));
}

#[tokio::test(flavor = "local")]
async fn a_key_that_they_forget_is_used_no_more() {
    let world = World::ready().await;
    world.wish(Wish::ForgetKey("openai".into())).await;
    assert_eq!(*world.brains.forgotten.borrow(), ["openai"]);
    assert_eq!(world.brains.started().len(), 2, "the settings are read once more");
}

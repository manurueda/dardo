//! They look at who could think for them, and take one.

use dardo_providers::{Is, Offer, Pick, SignIn, find};

use super::*;
use crate::claude::Missing;

fn pick(id: &str) -> Pick {
    Pick {
        key: "k-typed".into(),
        ..Pick::of(find(id).unwrap())
    }
}

impl World {
    /// Whom they took says a word, or why not.
    async fn answers(&self, how: Result<(), Trouble>) {
        self.brains.takes.end(how);
        settle().await;
    }

    /// `None`: they are still asked.
    fn end(&self) -> Option<Result<(), Trouble>> {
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
    world.wish(Wish::SeeModels(pick("vllm"))).await;
    assert_eq!(world.view().models, Some(Ok(["a", "b"].map(String::from).into())));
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
    let no_money = Trouble::NoMoney { of: "Groq" };
    world.answers(Err(no_money.clone())).await;
    assert_eq!(world.end(), Some(Err(no_money)));
    assert_eq!((world.brains.started().len(), world.brain().sessions()), (1, 1));
    assert_eq!(world.view().settings.model.as_deref(), Some(CLAUDE));
}

#[tokio::test(flavor = "local")]
async fn whoever_thinks_already_only_says_that_they_still_can() {
    let world = World::ready().await;
    let now = world.view().thinker.unwrap();
    let same = Pick {
        model: now.model,
        address: now.address,
        ..Pick::of(now.provider)
    };
    world.wish(Wish::Take(same.clone())).await;
    world.answers(Ok(())).await;
    assert_eq!(world.end(), Some(Ok(())));
    let goes_on = (world.brains.started().len(), world.brain().sessions());
    assert_eq!(goes_on, (1, 1), "nothing ends for that");
    // With another key it is as if it were another one.
    let key = "k-typed".into();
    world.wish(Wish::Take(Pick { key, ..same })).await;
    world.answers(Ok(())).await;
    assert_eq!(world.brains.started().len(), 2);
}

#[tokio::test(flavor = "local")]
async fn a_key_that_they_forget_is_used_no_more() {
    let world = World::ready().await;
    world.wish(Wish::ForgetKey(find("openai").unwrap())).await;
    assert_eq!(*world.brains.forgotten.borrow(), ["openai"]);
    assert_eq!(world.brains.started().len(), 2, "the settings are read once more");
}

impl World {
    /// They have pressed a key, and that one has answered.
    async fn takes(&self, id: &str, model: &str) {
        self.wish(Wish::Take(pick(id))).await;
        self.set(&format!("provider = '{id}:{model}'"));
        self.answers(Ok(())).await;
    }

    fn agreed(&self) -> Option<Vec<String>> {
        let agreed = self.view().settings.agreed.clone();
        agreed.map(|agreed| agreed.into_iter().collect())
    }
}

#[tokio::test(flavor = "local")]
async fn who_thinks_is_known_with_what_is_missing() {
    let world = World::ready().await;
    let now = world.view().thinker.unwrap();
    assert_eq!((now.provider.id, now.can, now.is_here), ("claude-code", true, false));
    world.takes("openai", "gpt-6-luna").await;
    let now = world.view().thinker.unwrap();
    assert_eq!((now.provider.id, &*now.model), ("openai", "gpt-6-luna"));
}

#[tokio::test(flavor = "local")]
async fn whoever_had_agreed_to_somebody_agrees_to_whom_they_take() {
    let world = World::ready().await;
    let groq = "Groq".to_owned();
    assert!(!world.agreed().unwrap().contains(&groq));
    world.takes("groq", "reads").await;
    assert!(world.agreed().unwrap().contains(&groq));
    let view = world.view();
    assert_eq!((view.asks, view.sharing.unwrap().to()), (false, &[groq][..]));
}

#[tokio::test(flavor = "local")]
async fn somebody_new_reads_first_what_is_sent_to_whom_they_take() {
    let mut world = World::live();
    world.settings.agreed = None;
    world.start();
    world.until(|view| view.thinker.is_some()).await;
    world.takes("openai", "gpt-6-luna").await;
    assert_eq!((world.agreed(), world.view().asks), (None, true));
}

#[tokio::test(flavor = "local")]
async fn whoever_they_leave_is_asked_no_more() {
    let world = World::ready().await;
    world.wish(Wish::Take(pick("openai"))).await;
    world.wish(Wish::Stay).await;
    assert_eq!(world.view().taken, None);
    world.wish(Wish::Take(pick("groq"))).await;
    assert_eq!(world.view().taken.unwrap().nth, 2, "two may end alike");
    world.answers(Ok(())).await;
    world.wish(Wish::Stay).await;
    assert_eq!(world.end(), Some(Ok(())), "that one has said its word");
}

#[tokio::test(flavor = "local")]
async fn whoever_has_just_answered_lacks_nothing_any_more() {
    let mut world = World::live();
    let chatgpt = Provider {
        missing: Some(Missing::SignIn),
        ..provider("chatgpt", Some(signed_out("Codex")))
    };
    let known = vec![provider("claude-code", None), chatgpt];
    world.brains.providers.replace(known);
    world.start();
    world.until(|view| view.thinker.is_some()).await;
    // They have signed in in a terminal since, and it takes a while to look at everybody.
    let (_looks, late) = tokio::sync::oneshot::channel();
    world.brains.looks_late.replace(Some(late));
    world.takes("chatgpt", "gpt-6-luna").await;
    let view = world.view();
    let now = view.thinker.unwrap();
    assert_eq!((now.provider.id, now.can, now.missing), ("chatgpt", true, None));
    assert_eq!(view.problem, None);
}

/// In 0.5.10 one wrote another model into the file by hand, and nobody but Claude could talk. They press the key that is
/// lit already, and it writes that model down for Live as well.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_thinks_already_hears_them_from_the_press_on() {
    let mut world = World::live();
    world.settings.model = None;
    world.set("provider = 'ollama:qwen3-vl:4b'");
    let there = ["claude-code", "ollama"].map(|vendor| provider(vendor, None));
    world.brains.providers.replace(there.into());
    world.start();
    let view = world
        .until(|view| view.live_waits.is_some() && view.thinker.is_some())
        .await;
    let now = view.thinker.unwrap();
    assert_eq!((now.provider.id, &*now.model, now.can), ("ollama", "qwen3-vl:4b", true));
    let same = Pick {
        model: now.model,
        address: now.address,
        ..Pick::of(now.provider)
    };
    world.wish(Wish::Take(same)).await;
    // The program writes it down.
    world.set("provider = 'ollama:qwen3-vl:4b'\nlive_provider = 'ollama:qwen3-vl:4b'");
    world.answers(Ok(())).await;
    settle().await;
    // And not at the next start of the app, when nobody presses anything.
    assert_eq!((world.view().live_waits, world.sound.is_open()), (None, true));
}

/// Who thinks stands in their settings file, and that has a mistake. The key turned for ever.
#[tokio::test(flavor = "local")]
async fn whoever_presses_a_key_with_a_mistake_in_their_file_reads_where_it_is() {
    let mut world = World::new();
    let file = world.set("provider = 3");
    world.start();
    world.until(|view| view.problem.is_some()).await;
    let chatgpt = find("chatgpt").unwrap();
    for (nth, wish) in [(1, Wish::Take(pick("openai"))), (2, Wish::Bring(chatgpt))] {
        world.wish(wish).await;
        let taken = world.view().taken.expect("the key hears of it");
        let Some(Err(Trouble::NotKept { why, .. })) = taken.end else {
            panic!("{:?}", taken.end);
        };
        assert!(
            taken.nth == nth && why.to_string().contains("config.toml"),
            "{nth}: {why}"
        );
    }
    // They have mended it, and press "Try again".
    fs::remove_file(&file).unwrap();
    world.wish(Wish::Take(pick("openai"))).await;
    assert!(*world.brains.takes.wanted.borrow() == [pick("openai")]);
    assert_eq!((world.view().problem, world.end()), (None, None));
}

/// Whoever thinks from then on knows nothing of what they had asked for.
#[tokio::test(flavor = "local")]
async fn whoever_takes_another_in_the_middle_of_a_job_reads_that_it_was_stopped() {
    let world = World::ready().await;
    let takes = async |id: &str, model: &str| {
        world.takes(id, model).await;
        world.until(|view| view.doing.is_some()).await;
        world.scene()
    };
    assert_eq!(takes("groq", "reads").await.bubble, None, "nothing was under way");
    for (at, said) in [(10.0, "find a train"), (20.0, "next tab")] {
        world.say("order.began", json!({"at": at, "said": said})).await;
    }
    let bubble = takes("openai", "gpt-6-luna").await.bubble;
    assert_eq!(bubble.as_deref(), Some("Stopped: find a train, next tab"));
}

/// The next session knows nothing of it either. They read what that was, and can say it once more.
#[tokio::test(flavor = "local")]
async fn whoever_changes_what_takes_another_session_reads_what_that_stopped() {
    let world = World::ready().await;
    world.another_session().await;
    assert_eq!(world.scene().bubble, None, "nothing was under way");
    let began = json!({"at": 10.0, "said": "find a train"});
    world.say("order.began", began).await;
    world.another_session().await;
    let bubble = world.scene().bubble;
    assert_eq!(bubble.as_deref(), Some("Stopped: find a train"));
}

#[tokio::test(flavor = "local")]
async fn whoever_takes_another_while_it_pays_reads_of_their_money() {
    let world = World::ready().await;
    world.say("order.began", json!({"at": 10.0, "said": "book it"})).await;
    let question = json!({"confirm_id": "q1", "summary": "41,20 €", "countdown_s": 60.0, "pays": true, "payment": {}});
    world.say("confirm.request", question).await;
    world.touch(Touch::Yes).await;
    world.say("payment.began", json!({"confirm_id": "q1"})).await;
    world.takes("openai", "gpt-6-luna").await;
    world.until(|view| view.doing.is_some()).await;
    let scene = world.scene();
    assert_eq!(
        (&*scene.pill, scene.bubble),
        ("I can't tell whether it was paid.", None)
    );
}

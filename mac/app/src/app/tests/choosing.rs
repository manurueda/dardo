//! They look at who could think for them, and take one.

use dardo_kernel::config::Refused;
use dardo_providers::{Choice, Is, Kept, Offer, Pick, SignIn, Wanted, find};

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
    world.brains.choices.replace(claude());
    assert_eq!((world.view().offers, world.view().choices), (vec![], None));
    world.wish(Wish::SeeOffers).await;
    assert_eq!(
        (world.view().offers, world.view().choices),
        (vec![chatgpt], Some(claude()))
    );
    // Of whoever thinks next there is something else to choose.
    world.brains.choices.replace(vec![choice("gemini-helium")]);
    world.set("provider = 'gemini'");
    world.change(|settings| settings.model = None).await;
    assert_eq!(world.view().choices, Some(vec![choice("gemini-helium")]));
}

const SONNET: &str = "claude-sonnet-5-6";
const OPUS: &str = "claude-opus-5-6";

fn choice(id: &str) -> Choice {
    Choice {
        id: id.into(),
        name: id.to_uppercase(),
        efforts: ["low", "high"].map(String::from).into(),
        effort: Some("low".into()),
        recommended: false,
    }
}

/// The first one thinks while they have chosen none.
fn claude() -> Vec<Choice> {
    [SONNET, OPUS].map(choice).into()
}

fn wanted(model: &str, effort: &str) -> Wish {
    Wish::Choose(Wanted {
        provider: find("claude-code").unwrap(),
        model: model.into(),
        effort: Some(effort.into()),
        is_effort_alone: false,
    })
}

/// So it was written into their settings.
fn kept(model: &str, effort: &str) -> (&'static str, Kept) {
    let (model, effort) = (Some(model.into()), effort.into());
    ("claude-code", Kept { model, effort })
}

impl World {
    /// The page is open, with the menus of Claude.
    async fn choosing() -> World {
        let world = World::ready().await;
        world.brains.choices.replace(claude());
        world.wish(Wish::SeeOffers).await;
        world
    }

    /// What the brain that runs goes by from its next order on.
    fn goes_by(&self) -> (String, Option<String>) {
        let started = self.brains.started();
        let now = started.last().expect("one began").now();
        let effort = now.effort_of(find("claude-code").unwrap());
        (now.provider.clone(), effort.map(String::from))
    }

    /// What the page says who thinks.
    fn page_says(&self) -> (String, Option<String>) {
        let now = self.view().thinker.expect("somebody thinks");
        (format!("{}:{}", now.provider.id, now.model), now.effort)
    }

    /// Nothing ends for a choice, and no brain begins.
    fn nothing_ended(&self) -> bool {
        (self.brains.started().len(), self.brain().sessions()) == (1, 1)
    }
}

fn thinks(model: &str, effort: Option<&str>) -> (String, Option<String>) {
    (format!("claude-code:{model}"), effort.map(String::from))
}

#[tokio::test(flavor = "local")]
async fn another_model_thinks_from_the_next_order_on() {
    let world = World::choosing().await;
    assert_eq!(world.page_says(), thinks(OPUS, None));
    world.wish(wanted(OPUS, "high")).await;
    assert_eq!(
        [world.goes_by(), world.page_says()],
        [thinks(OPUS, Some("high")), thinks(OPUS, Some("high"))]
    );
    world.wish(wanted(SONNET, "low")).await;
    assert_eq!(
        [world.goes_by(), world.page_says()],
        [thinks(SONNET, None), thinks(SONNET, None)]
    );
    // What is recommended is nothing chosen.
    assert_eq!(*world.brains.kept.borrow(), [kept(OPUS, "high"), kept("", "")]);
    assert_eq!(world.view().settings.model, None, "it would count before the file");
    assert!(world.nothing_ended());
}

/// Each is kept at once, so whoever closes Dardo right after has the last one, too.
#[tokio::test(flavor = "local")]
async fn of_twenty_choices_the_last_one_counts() {
    let world = World::choosing().await;
    for nth in 0..20 {
        let (model, effort) = ([OPUS, SONNET][nth % 2], ["low", "high"][nth / 2 % 2]);
        world.running().wishes.send(wanted(model, effort)).unwrap();
    }
    settle().await;
    assert_eq!(world.brains.kept.borrow().len(), 20);
    assert_eq!(world.brains.kept.borrow().last(), Some(&kept("", "high")));
    assert_eq!(
        [world.goes_by(), world.page_says()],
        [thinks(SONNET, Some("high")), thinks(SONNET, Some("high"))]
    );
    assert!(world.nothing_ended());
}

#[tokio::test(flavor = "local")]
async fn a_choice_that_cannot_be_kept_changes_nothing() {
    let world = World::choosing().await;
    world.brains.is_shut.replace(Some("the disk is full".into()));
    world.wish(wanted(SONNET, "high")).await;
    let said = world.scene();
    assert_eq!(said.pill, "Could not save your settings");
    assert!(said.bubble.is_some_and(|why| why.contains("the disk is full")));
    assert_eq!(
        [world.goes_by(), world.page_says()],
        [thinks(OPUS, None), thinks(OPUS, None)]
    );
}

/// Their plan has no Opus, or there is none any more. Whoever thinks finds that out.
#[tokio::test(flavor = "local")]
async fn of_a_refused_model_they_hear_who_goes_on() {
    let world = World::choosing().await;
    world.wish(wanted(OPUS, "high")).await;
    let config = world.brains.started().pop().unwrap();
    config.chosen.gone("claude-code", OPUS, &choice(SONNET));
    settle().await;
    let said = world.scene().bubble.unwrap_or_default();
    assert!(
        said.contains("CLAUDE-OPUS-5-6") && said.contains("CLAUDE-SONNET-5-6"),
        "{said}"
    );
    assert_eq!(
        [world.goes_by(), world.page_says()],
        [thinks(SONNET, Some("high")), thinks(SONNET, Some("high"))]
    );
    // The next start does not try it again.
    assert_eq!(world.brains.kept.borrow().last(), Some(&kept("", "high")));
    assert!(world.nothing_ended());
    // They have another plan now, and want it once more.
    world.wish(wanted(OPUS, "high")).await;
    assert_eq!(world.goes_by(), thinks(OPUS, Some("high")));
}

/// Their plan may have it tomorrow. Whoever wrote that line finds it as it was.
#[tokio::test(flavor = "local")]
async fn a_model_that_they_only_lack_stays_in_their_settings() {
    let world = World::choosing().await;
    world.wish(wanted(OPUS, "high")).await;
    let config = world.brains.started().pop().unwrap();
    config.chosen.refuse("claude-code", OPUS, &choice(SONNET));
    settle().await;
    let said = world.scene().bubble.unwrap_or_default();
    assert!(said.contains("CLAUDE-SONNET-5-6"), "{said}");
    assert_eq!(
        [world.goes_by(), world.page_says()],
        [thinks(SONNET, Some("high")), thinks(SONNET, Some("high"))]
    );
    assert_eq!(*world.brains.kept.borrow(), [kept(OPUS, "high")]);
}

/// Another one thinks in place of theirs, and they change only how much.
#[tokio::test(flavor = "local")]
async fn an_effort_for_whoever_goes_on_leaves_them_their_model() {
    let world = World::choosing().await;
    let config = world.brains.started().pop().unwrap();
    config.chosen.refuse("claude-code", OPUS, &choice(SONNET));
    settle().await;
    let spanish = |settings: &mut Settings| settings.shown_in = Some("es".into());
    world.change(spanish).await;
    let alone = Wanted {
        provider: find("claude-code").unwrap(),
        model: SONNET.into(),
        effort: Some("high".into()),
        is_effort_alone: true,
    };
    world.wish(Wish::Choose(alone)).await;
    let high = Kept {
        model: None,
        effort: "high".into(),
    };
    assert_eq!(*world.brains.kept.borrow(), [("claude-code", high)]);
    // An older version of the app wrote theirs there.
    assert_eq!(world.view().settings.model.as_deref(), Some(CLAUDE));
    assert_eq!(
        [world.goes_by(), world.page_says()],
        [thinks(SONNET, Some("high")), thinks(SONNET, Some("high"))]
    );
    let said = world.scene().bubble.unwrap_or_default();
    assert!(!said.contains("no está disponible"), "they were told: {said}");
    assert!(world.nothing_ended());
}

/// An older version of the app wrote another line, and that would count before their file.
#[tokio::test(flavor = "local")]
async fn a_model_that_is_gone_is_in_no_settings_of_theirs() {
    let world = World::choosing().await;
    assert_eq!(world.view().settings.model.as_deref(), Some(CLAUDE));
    let config = world.brains.started().pop().unwrap();
    config.chosen.gone("claude-code", OPUS, &choice(SONNET));
    settle().await;
    assert_eq!(*world.brains.kept.borrow(), [kept("", "")]);
    assert_eq!(world.view().settings.model, None);
    assert!(world.nothing_ended());
}

/// They want another language, and with it another brain begins.
#[tokio::test(flavor = "local")]
async fn a_refused_model_does_not_come_back_with_the_next_brain() {
    let world = World::choosing().await;
    world.set("provider = 'claude-code:claude-opus-5-6'");
    world.wish(wanted(OPUS, "high")).await;
    let config = world.brains.started().pop().unwrap();
    config.chosen.refuse("claude-code", OPUS, &choice(SONNET));
    settle().await;
    let spanish = |settings: &mut Settings| {
        (settings.language, settings.shown_in) = ("es".into(), Some("es".into()));
    };
    world.change(spanish).await;
    assert_eq!(world.brains.started().len(), 2);
    assert_eq!(
        [world.goes_by(), world.page_says()],
        [thinks(SONNET, None), thinks(SONNET, None)]
    );
    let said = world.scene().bubble.unwrap_or_default();
    assert!(!said.contains("no está disponible"), "they were told: {said}");
}

/// Nobody has looked at the settings, so the app has no list yet.
#[tokio::test(flavor = "local")]
async fn both_have_the_name_that_their_list_has() {
    let world = World::ready().await;
    let config = world.brains.started().pop().unwrap();
    let sonnet = Choice {
        name: "Sonnet 5.6".into(),
        ..choice(SONNET)
    };
    config.chosen.refuse("claude-code", OPUS, &sonnet);
    settle().await;
    let said = world.scene().bubble.unwrap_or_default();
    let told = "Opus 5.6 is not available to you, so Sonnet 5.6 goes on until you choose another.";
    assert_eq!(said, told);
}

/// They come back to an AI, and the model that they had there is refused.
#[tokio::test(flavor = "local")]
async fn whoever_comes_back_hears_who_goes_on_for_their_model() {
    let world = World::ready().await;
    world.brains.takes.refused.replace(Some(Refused {
        of: "groq".into(),
        model: "ada-m".into(),
        instead: choice("ada-n"),
        is_gone: false,
    }));
    world.wish(Wish::Take(pick("groq"))).await;
    world.set("provider = 'groq:ada-m'");
    world.answers(Ok(())).await;
    assert_eq!(world.page_says().0, "groq:ada-n");
    let said = world.scene().bubble.unwrap_or_default();
    assert!(said.contains("ADA-N"), "{said}");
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

/// A closed Ollama said nothing of its models when the page was opened, and their press opens it.
#[tokio::test(flavor = "local")]
async fn whoever_was_closed_is_asked_again_what_there_is() {
    let world = World::ready().await;
    world.brains.choices.replace(vec![choice(SONNET)]);
    world.wish(Wish::SeeOffers).await;
    world.brains.choices.replace(claude());
    let now = world.view().thinker.unwrap();
    let same = Pick {
        model: now.model,
        address: now.address,
        ..Pick::of(now.provider)
    };
    world.wish(Wish::Take(same)).await;
    assert_eq!(world.view().choices, Some(vec![choice(SONNET)]));
    world.answers(Ok(())).await;
    assert_eq!(world.view().choices, Some(claude()));
    assert!(world.nothing_ended());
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

/// It had a moment left to stop it, and nothing had been paid.
#[tokio::test(flavor = "local")]
async fn a_payment_that_counts_down_does_not_go_to_whom_they_take() {
    let world = World::ready().await;
    world.change(|settings| settings.pays = true).await;
    world.say("order.began", json!({"at": 10.0, "said": "book it"})).await;
    let about = json!({"confirm_id": "q1", "summary": "Pay $5", "countdown_s": 60.0, "by_itself": true, "pays": true, "payment": {}});
    world.say("confirm.request", about).await;
    after(1.0).await;
    assert_eq!(world.scene().payment, Some("counts"));
    world.takes("openai", "gpt-6-luna").await;
    world.until(|view| view.doing.is_some()).await;
    let scene = world.scene();
    assert_eq!((scene.payment, scene.notice), (Some("cancelled"), None));
    assert_eq!(scene.bubble.as_deref(), Some("Stopped: book it"));
    after(20.0).await;
    assert_eq!(answers(&world), []);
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

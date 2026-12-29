//! Who pays for the model, for the eyes of the user alone.

use std::path::Path;

use dardo_kernel::{Account, ThisPlan};
use dardo_protocol::Label;

use super::reporting::reports;
use super::*;
use crate::app::telling::since_1970;
use crate::claude::Missing;
use crate::limits::Used;

const ANA: &str = "ana@example.com";
const NORA: &str = "nora@example.com";

/// Claude Code, with whoever is signed in to it.
fn claude(address: &str) -> Provider {
    Provider {
        account: Account::new(address, ""),
        ..provider("claude-code", None)
    }
}

/// Nobody is.
fn signed_out() -> Provider {
    Provider {
        missing: Some(Missing::SignIn),
        ..provider("claude-code", Some(super::signed_out("Claude Code")))
    }
}

impl World {
    /// The first one is signed in, and a session is open.
    async fn paid_by_ana() -> World {
        let mut world = World::new();
        world.brains.providers.replace(vec![claude(ANA)]);
        world.start();
        world.until(|view| view.doing.is_some() && view.account.is_some()).await;
        world.brain().heard();
        world
    }

    fn payer(&self) -> Option<String> {
        self.view().account.map(|account| account.address().to_owned())
    }

    /// They open the box, and this is how it is by then.
    async fn sees_who_pays(&self, now: Provider) -> Option<String> {
        self.brains.providers.replace(vec![now]);
        self.wish(Wish::SeeAccount).await;
        self.payer()
    }

    /// What a program of the brain began with.
    fn plan(&self) -> ThisPlan {
        self.brains.started().last().unwrap().limits.this_plan()
    }
}

#[tokio::test(flavor = "local")]
async fn what_is_known_shows_at_once_and_then_who_it_is_now() {
    let world = World::paid_by_ana().await;
    let (plan, looks) = (world.plan(), world.brains.looks.get());
    assert_eq!((world.payer().as_deref(), looks), (Some(ANA), 1));

    let (say, later) = oneshot::channel();
    world.brains.looks_late.replace(Some(later));
    for _ in 0..2 {
        assert_eq!(world.sees_who_pays(claude(NORA)).await.as_deref(), Some(ANA));
        assert_eq!(world.brains.looks.get(), looks + 1, "one look at a time is enough");
    }
    assert!(!plan.is_over());
    say.send(()).unwrap();
    settle().await;
    assert_eq!(world.payer().as_deref(), Some(NORA));
    assert!(plan.is_over(), "what began with the other one takes no new question");
    assert_eq!(world.brain().sessions(), 1, "and all else goes on");
}

/// It comes a moment after the session has begun, and it is the one that this began with.
#[tokio::test(flavor = "local")]
async fn the_first_answer_ends_nothing() {
    let mut world = World::new();
    let (say, later) = oneshot::channel();
    world.brains.looks_late.replace(Some(later));
    world.brains.providers.replace(vec![claude(ANA)]);
    world.start();
    world.until(|view| view.doing.is_some()).await;
    let plan = world.plan();
    assert_eq!(world.payer(), None);
    say.send(()).unwrap();
    world.until(|view| view.account.is_some()).await;
    assert!(!plan.is_over());
}

#[tokio::test(flavor = "local")]
async fn the_same_account_changes_nothing() {
    let world = World::paid_by_ana().await;
    let plan = world.plan();
    assert_eq!(world.sees_who_pays(claude(ANA)).await.as_deref(), Some(ANA));
    // It gave no answer in time.
    assert_eq!(world.sees_who_pays(provider("claude-code", None)).await, None);
    assert_eq!(world.sees_who_pays(claude(ANA)).await.as_deref(), Some(ANA));
    assert!(!plan.is_over());
    world.sees_who_pays(provider("claude-code", None)).await;
    world.sees_who_pays(claude(NORA)).await;
    assert!(plan.is_over(), "it is known who it was before");
}

/// It would be how much the one before has used.
#[tokio::test(flavor = "local")]
async fn another_account_begins_without_a_number() {
    let world = World::paid_by_ana().await;
    world.change(|settings| settings.shows_limits = true).await;
    let now = since_1970();
    let week = json!({"at": now, "all": [{"hours": 168, "percent": 94, "until": now + 9000.0}]});
    world.say("limits.now", week).await;
    let used = |world: &World| matches!(world.view().used, Used::So(limit) if limit.percent == 94);
    world.sees_who_pays(claude(ANA)).await;
    assert!(used(&world));
    world.sees_who_pays(claude(NORA)).await;
    assert_eq!(world.view().used, Used::Unknown);
}

/// Some sign out before they sign in with another one. And a "no" can be wrong: the keychain is
/// locked, or `claude` is away while its next version is put in.
#[tokio::test(flavor = "local", start_paused = true)]
async fn opening_the_box_ends_nothing_that_works() {
    let away = Provider {
        missing: Some(Missing::Program),
        ..signed_out()
    };
    let cases = [
        (Label::Working, signed_out(), NORA),
        (Label::Listening, signed_out(), NORA),
        (Label::Listening, away, ANA),
    ];
    for (label, nobody, next) in cases {
        let world = World::live();
        world.brains.providers.replace(vec![claude(ANA)]);
        let world = world.hears().await;
        let plan = world.plan();
        world.label(label.as_str()).await;
        assert_eq!(world.sees_who_pays(nobody.clone()).await, None);
        let view = world.view();
        assert_eq!((view.problem, view.doing), (None, Some(label)));
        assert_eq!(world.sees_who_pays(claude(next)).await.as_deref(), Some(next));
        assert_eq!(plan.is_over(), next == NORA);
        sleep(Duration::from_secs(11)).await;
        assert_eq!(world.brain().sessions(), 1);
        // Whoever is signed out for good hears it when no model answers.
        let missing = nobody.missing.unwrap();
        world.brains.providers.replace(vec![nobody]);
        let error = json!({"code": "error", "message": "It is gone.", "tried": []});
        world.say("error", error).await;
        let view = world.view();
        assert_eq!(view.status(), Status::NeedsYou, "nobody hears them now");
        assert_eq!(view.problem.unwrap().fix, Fix::Bring(missing));
    }
}

#[tokio::test(flavor = "local")]
async fn what_was_missing_is_there_once_they_open_the_box() {
    let mut world = World::new();
    world.brains.providers.replace(vec![signed_out()]);
    world.start();
    world.until(|view| view.problem.is_some()).await;
    assert_eq!(world.sees_who_pays(claude(ANA)).await.as_deref(), Some(ANA));
    let view = world.view();
    assert_eq!((view.problem, view.doing), (None, Some(Label::Listening)));
}

#[tokio::test(flavor = "local")]
async fn it_is_looked_at_again_when_no_model_answered() {
    let world = World::paid_by_ana().await;
    world.brains.providers.replace(vec![claude(NORA)]);
    for code in ["audio", "failed", "error"] {
        assert_eq!(world.payer().as_deref(), Some(ANA), "before {code}");
        let error = json!({"code": code, "message": "It is gone.", "tried": []});
        world.say("error", error).await;
    }
    assert_eq!(world.payer().as_deref(), Some(NORA));
}

#[tokio::test(flavor = "local")]
async fn only_whoever_thinks_is_paid() {
    let mut world = World::live();
    world.set("live_provider = 'claude-code:claude-opus-5-6'");
    world.give_key("GEMINI_API_KEY");
    world.settings.model = Some(GEMINI.into());
    world
        .brains
        .providers
        .replace(vec![provider("gemini", None), claude(ANA)]);
    world.start();
    world.until(|view| view.account.is_some()).await;
    let looks = world.brains.looks.get();
    world.wish(Wish::Live(false)).await;
    assert_eq!(world.sees_who_pays(claude(NORA)).await, None);
    assert_eq!(world.brains.looks.get(), looks, "nobody wants to know it");
}

/// Everything that the app writes in this home.
fn files_in(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = vec![];
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        match path.is_dir() {
            true => found.extend(files_in(&path)),
            false => found.push((path.clone(), fs::read(path).unwrap())),
        }
    }
    found
}

/// It says and does all that is told to anybody else: to the diary, to whoever made the app, to `dardo doctor`, to the
/// brain with its record and its model.
#[tokio::test(flavor = "local")]
async fn nobody_else_gets_the_address() {
    let world = World::paid_by_ana().await;
    let whose = "The one who pays is ana@example.com.";
    world
        .change(|settings| (settings.record, settings.speaks) = (true, true))
        .await;
    world.see().await;
    world.wish(Wish::Ask("Book the train".into())).await;
    world.label("Working").await;
    world.sees_who_pays(claude(ANA)).await;
    let failed = json!({"code": "error", "message": whose, "tried": [whose]});
    world.say("error", failed).await;
    world.label("Listening").await;
    world.touch(Touch::Report).await;
    assert_eq!(world.payer().as_deref(), Some(ANA), "it was there all the time");

    let [(title, text)] = &reports(&world)[..] else {
        panic!("one page")
    };
    let report = format!("{title}\n{text}");
    assert!(report.contains("The one who pays is \"…\""), "{report}");
    let (told, diary) = (world.brain().texts().join("\n"), world.diary.read().join("\n"));
    assert!(
        told.contains("Book the train") && told.contains("client.state"),
        "{told}"
    );
    assert!(diary.contains("Did not work: error"), "{diary}");
    let files = files_in(world.home.path());
    let files: Vec<_> = files
        .iter()
        .map(|(path, text)| (path, String::from_utf8_lossy(text)))
        .collect();
    let check = files.iter().find(|(_, text)| text.contains("/Applications/Dardo.app"));
    assert!(check.is_some(), "`dardo doctor` reads one of {files:?}");

    let printed = format!("{:#?} {:?}", world.view(), world.brains.providers);
    let mut all = vec![
        ("the report".into(), report),
        ("the brain".into(), told),
        ("the diary".into(), diary),
        ("what is printed".into(), printed),
    ];
    all.extend(files.iter().map(|(path, text)| (format!("{path:?}"), text.to_string())));
    let has_it = |text: &str| text.contains("ana@") || text.contains("example.com");
    all.retain(|(_, text)| has_it(text));
    assert!(all.is_empty(), "{all:#?}");
}

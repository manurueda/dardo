//! What went wrong, for who makes the app.

use dardo_providers::find;
use url::Url;

use super::orders::over;
use super::updating::words;
use super::*;

const READ_IT: &str = "It’s public. Read it, then press Create.";
const NOTHING: &str = "Nothing failed, so I send nothing.";

async fn fails(world: &World) {
    let error = json!({"code": "failed", "message": "It is gone.", "tried": ["Look in Downloads: no"]});
    world.say("error", error).await;
    world.failure().await;
}

/// The title of each report that they have in front of them, and all that is
/// under it.
pub(super) fn reports(world: &World) -> Vec<(String, String)> {
    let pages = world.mac.pages.take();
    let written = |page: String| {
        let page = Url::parse(&page).unwrap();
        let mut parts = page.query_pairs().map(|(_, part)| part.into_owned());
        (parts.next().unwrap(), parts.next().unwrap())
    };
    pages.into_iter().map(written).collect()
}

/// Of the last one.
pub(super) fn title(world: &World) -> Option<String> {
    reports(world).pop().map(|(title, _)| title)
}

fn says(world: &World) -> Option<String> {
    world.scene().bubble
}

#[tokio::test(flavor = "local")]
async fn the_button_on_the_card_opens_the_report_and_takes_the_card_away() {
    let world = World::ready().await;
    fails(&world).await;
    world.reports_it().await;
    let [(title, text)] = &reports(&world)[..] else {
        panic!("one page")
    };
    assert_eq!(title, "It is gone.");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[..3],
        ["What it tried, in its words:", "1. Look in Downloads: no", ""]
    );
    assert!(lines[3].starts_with("Dardo 1.2.3, macOS "), "{lines:?}");
    assert_eq!((world.scene().failed, says(&world).as_deref()), (None, Some(READ_IT)));
}

/// While they read what stands on it, a line can pass.
#[tokio::test(flavor = "local")]
async fn the_button_is_about_its_card_and_not_about_what_they_were_told_since() {
    let world = World::ready().await;
    fails(&world).await;
    world.mac.see(Seen::Held(Hold::NoBounds));
    settle().await;
    assert_eq!(says(&world).as_deref(), Some(ENGLISH.unseen.in_a_password_field));
    world.reports_it().await;
    assert_eq!(title(&world).as_deref(), Some("It is gone."));
}

/// In a line that passes, or above what they can do first: there is no button.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_the_app_itself_says_does_not_work_can_be_reported_too() {
    let mut world = World::live();
    world.brains.speech_models.replace(vec![speech_model(EAR, false)]);
    world.start();
    world
        .until(|view| view.doing.is_some() && view.download.is_some())
        .await;
    let reported = async || {
        assert!(world.line("report").await);
        title(&world)
    };
    assert_eq!(reported().await, None, "it is on its way");
    world.brains.download.take().unwrap().end(Err("HTTP 503"));
    settle().await;
    let why = "The speech model did not come: HTTP 503. I try again by myself.";
    assert_eq!(reported().await.as_deref(), Some(why));
    world.mac.see(Seen::Lost {
        why: dardo_eyes::Lost::Failed,
        again: false,
    });
    settle().await;
    assert_eq!(world.scene().pill, "Dardo cannot see the screen");
    assert_eq!(reported().await.as_deref(), Some(ENGLISH.unseen.record_failed));
}

/// The line has no room for it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_report_says_why_live_lost_its_microphone() {
    let world = World::hearing().await;
    let unplug = async || {
        world.sound.tell(Heard::Lost(Lost::Gone));
        settle().await;
    };
    unplug().await;
    sleep(Duration::from_secs(2)).await;
    unplug().await;
    assert_eq!(world.scene().pill, "Live waits for the microphone");
    assert!(world.line("report").await);
    let why = "The microphone stopped: it is gone. Live goes on when it is back.";
    assert_eq!(title(&world).as_deref(), Some(why));
}

/// A judge says it in words of its own, and what was stopped was no failure.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_for_them_alone_is_in_no_report() {
    let world = World::ready().await;
    let blocked = json!({"cmd_id": "c1", "outcome": "block", "reason": "it tells Ana"});
    world.say("computer.safety.finished", blocked).await;
    assert_eq!(world.scene().pill, "it tells Ana");
    world.label("Working").await;
    world.escape(Some(Takeover::StopAll)).await;
    assert_eq!(world.scene().pill, "Stopped");
    world.label("Listening").await;
    assert!(world.line("report").await);
    assert_eq!((reports(&world), says(&world).as_deref()), (vec![], Some(NOTHING)));
}

/// Nobody can tell what is wrong with their pictures without it.
#[tokio::test(flavor = "local")]
async fn a_report_says_how_large_the_screen_is_and_whether_a_picture_ever_came() {
    let world = World::ready().await;
    let of_the_screen = async || {
        fails(&world).await;
        world.reports_it().await;
        let (_, text) = reports(&world).pop().expect("a page");
        text.lines().find(|line| line.starts_with("Screen")).map(String::from)
    };
    let none = "Screen 400 x 200 at 2x, one of 2, no picture yet";
    assert_eq!(of_the_screen().await.as_deref(), Some(none));
    world.see().await;
    let one = "Screen 400 x 200 at 2x, one of 2, picture 200 x 100";
    assert_eq!(of_the_screen().await.as_deref(), Some(one));
    world.another_session().await;
    assert_eq!(of_the_screen().await.as_deref(), Some(one), "it came before");
}

#[tokio::test(flavor = "local")]
async fn they_can_ask_for_it_when_there_is_no_card() {
    let world = World::ready().await;
    let mut order = over(20.0, "move this", "done");
    order["did"] = json!([{"line": "drag 10 10 90 90", "how": "nothing changed", "after_ms": 400}]);
    world.say("order.ended", order).await;
    assert!(world.line("report").await);
    let [(title, text)] = &reports(&world)[..] else {
        panic!("one page")
    };
    assert_eq!(title, "Dragged: nothing changed");
    assert!(text.contains("\n\nWhat it did, in 0.9 s:\n1. Dragged"), "{text}");
    assert!(!text.contains("move this"), "nobody is told what they asked for");
}

/// They say what went wrong, and the model tells it with what they had asked for.
#[tokio::test(flavor = "local")]
async fn what_they_say_went_wrong_stands_first() {
    let world = World::ready().await;
    for (at, said, line) in [
        (20.0, "Reply to Grace.", "click 1 2"),
        (60.0, "Now the music.", "press playpause"),
    ] {
        let mut order = over(at, said, "done");
        order["did"] = json!([{"line": line, "how": "ok", "after_ms": 400, "kind": "button"}]);
        world.say("order.ended", order).await;
    }
    let line = r#"report "It clicked Forward and not Reply." "Reply to a message" "reply to""#;
    assert!(world.line(line).await);
    let [(title, text)] = &reports(&world)[..] else {
        panic!("one page")
    };
    assert_eq!(title, "It clicked Forward and not Reply.");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[..4],
        [
            "I had asked, by voice: Reply to a message",
            "",
            "What it did, in 0.9 s:",
            "1. Clicked a button"
        ]
    );
    assert_eq!(says(&world).as_deref(), Some(READ_IT));
}

#[tokio::test(flavor = "local")]
async fn when_nothing_was_done_there_is_nothing_to_report() {
    let world = World::ready().await;
    assert!(world.line("report").await);
    assert_eq!((reports(&world), says(&world).as_deref()), (vec![], Some(NOTHING)));
}

/// Nobody understood what they said, not even macOS.
#[tokio::test(flavor = "local", start_paused = true)]
async fn it_is_about_the_last_failure_that_they_were_told() {
    let world = World::ready().await;
    fails(&world).await;
    world.wish(Wish::Talk(true)).await;
    world.sound.speak(&[1, 2]);
    world.let_go().await;
    let error = json!({"code": "audio", "message": "Speech service timed out.", "speech_fallback": true});
    world.say("error", error).await;
    assert_eq!(world.scene().pill, "Speech service timed out.");
    assert!(world.line("report").await);
    let [(title, _)] = &reports(&world)[..] else {
        panic!("one page")
    };
    assert_eq!(title, "Speech service timed out.");
}

#[tokio::test(flavor = "local")]
async fn what_they_have_deleted_is_in_no_report() {
    let world = World::ready().await;
    world.see().await;
    world.line("type \"see you at eight\"").await;
    let record = |on: bool| Wish::Change(Box::new(move |settings| settings.record = on));
    for deletes in [Wish::Forget, record(false)] {
        world.wish(record(true)).await;
        fails(&world).await;
        world.wish(deletes).await;
        assert!(world.line("report").await);
        assert_eq!((reports(&world), says(&world).as_deref()), (vec![], Some(NOTHING)));
    }
    // The next failure may still say what it had written before.
    let error = json!({"code": "failed", "message": "I could not send see you at eight.", "tried": []});
    world.say("error", error).await;
    assert!(world.line("report").await);
    let [(title, _)] = &reports(&world)[..] else {
        panic!("one page")
    };
    assert_eq!(title, "I could not send \"…\".");
}

/// Their words were written down wrong, or were none at all.
#[tokio::test(flavor = "local")]
async fn the_card_is_in_a_language_of_their_mac() {
    for (languages, language, card) in [
        (&["en-US"][..], "", "That did not work"),
        (&["en-US", "es-ES"], "", "Eso no ha funcionado"),
        (&["en-US", "es-US"], "", "Eso no funcionó"),
        (&["en-US"], "es", "Eso no ha funcionado"),
    ] {
        let mut world = World::live();
        let languages = languages.iter().map(|language| language.to_string()).collect();
        world.mac.languages.replace(languages);
        world.settings.language = language.into();
        let world = world.hears().await;
        for heard in ["Search Las Vegas hotels.", "Sí."] {
            words(&world, "user", heard).await;
            let error = json!({"code": "failed", "message": "", "tried": []});
            world.say("error", error).await;
            assert_eq!(world.failure().await, card, "{heard}");
        }
        let brain = world.brains.started().pop().unwrap();
        let next = brain.tongue.lock().texts().went_wrong.did_not_work;
        assert_eq!(next, card, "its next session goes on in it");
    }
}

#[tokio::test(flavor = "local")]
async fn what_it_wrote_into_an_app_is_not_in_it() {
    let world = World::ready().await;
    world.see().await;
    world.line("type \"see you at eight\"").await;
    let error = json!({"code": "failed", "message": "I could not send “see you at eight”.", "tried": []});
    world.say("error", error).await;
    world.failure().await;
    world.reports_it().await;
    let [(title, text)] = &reports(&world)[..] else {
        panic!("one page")
    };
    assert!(!title.contains("eight") && !text.contains("eight"), "{title}\n{text}");
}

/// GitHub has that page before they have read it.
#[tokio::test(flavor = "local")]
async fn what_they_told_dardo_to_keep_is_not_in_it() {
    const SENTENCES: &str = r#"{"preferences": [{"text": "I use Arc"}], "remembered": [{"text": "I take pills"}]}"#;
    let mut world = World::new();
    fs::write(memory_file(&world.places()), SENTENCES).unwrap();
    world.settings.to_do = vec!["Call the doctor".into()];
    world.start();
    world.until(|view| view.doing.is_some()).await;
    settle().await;
    // They write there by hand, and then want something.
    let card = "\n## Marta\nopens: ~/My clinic/marta\nIn hospital since March\n";
    fs::write(knows_file(&world.places()), format!("- I take pills\n{card}")).unwrap();
    world.wish(Wish::Ask("write to Marta".into())).await;
    let error = json!({
        "code": "failed",
        "message": "I take pills. I use Arc.",
        "tried": ["Call the doctor: no", "Write to Marta: In hospital since March", "Look in ~/My clinic/marta: no"],
    });
    world.say("error", error).await;
    world.failure().await;
    world.reports_it().await;
    let [(title, text)] = &reports(&world)[..] else {
        panic!("one page")
    };
    assert_eq!(title, "\"…\". \"…\".");
    for theirs in ["doctor", "Marta", "hospital", "clinic", "March"] {
        assert!(!text.contains(theirs), "{theirs}: {text}");
    }
}

#[tokio::test(flavor = "local")]
async fn to_see_what_it_would_do_opens_no_page() {
    let world = World::ready().await;
    fails(&world).await;
    let before = world.brain().sessions();
    world.wish(Wish::Rehearse("report this".into())).await;
    world.after_sessions(before).await;
    assert!(world.line("report").await);
    assert_eq!(reports(&world), []);
}

const HOST: &str = "studio.example";
const NO_KEY: &str = "OpenAI-compatible does not accept this key.";

/// A server of their own thinks, which has a name of its own only for them.
async fn with_their_server(problem: Option<Trouble>) -> World {
    let mut world = World::new();
    world.settings.model = None;
    let agreed = world.settings.agreed.get_or_insert_default();
    agreed.insert(format!("the OpenAI-compatible server at {HOST}"));
    world.set(&format!(
        "provider = 'openai-compatible:one'\nlive_provider = 'openai-compatible:one'\n\
         [base_urls]\nopenai-compatible = 'https://{HOST}:8443/v1'"
    ));
    let theirs = Provider {
        name: "OpenAI-compatible".into(),
        ..provider("openai-compatible", problem)
    };
    let known = vec![provider("claude-code", None), theirs];
    world.brains.providers.replace(known);
    world.start();
    world
}

/// They know it by the host that they typed, and whoever reads the report does not have to know where it is.
#[tokio::test(flavor = "local")]
async fn a_server_of_theirs_is_on_the_card_by_its_host_and_in_no_report() {
    let world = with_their_server(None).await;
    world.until(|view| view.doing.is_some()).await;
    let error = json!({"code": "error", "message": NO_KEY, "tried": []});
    world.say("error", error).await;
    assert_eq!(world.failure().await, format!("{HOST} does not accept this key."));
    // Its button is about its card, whatever they were told since.
    world.mac.see(Seen::Held(Hold::NoBounds));
    settle().await;
    world.reports_it().await;
    let [(title, text)] = &reports(&world)[..] else {
        panic!("one page");
    };
    assert_eq!(title, NO_KEY);
    assert!(!text.contains(HOST), "{text}");
}

/// They may have asked about such servers, and mean none of theirs.
#[tokio::test(flavor = "local")]
async fn what_a_model_says_stays_as_it_is() {
    let world = with_their_server(None).await;
    world.until(|view| view.doing.is_some()).await;
    let told = "There is no page about OpenAI-compatible servers.";
    let error = json!({"code": "failed", "message": told, "tried": []});
    world.say("error", error).await;
    assert_eq!(world.failure().await, told);
    world.say("say", json!({"text": told})).await;
    assert_eq!(says(&world).as_deref(), Some(told));
    let slow = |name: &str| ENGLISH.meanwhile.slow(name);
    world.say("say", json!({"text": slow("OpenAI-compatible")})).await;
    assert_eq!(says(&world), Some(slow(HOST)));
}

/// The doctor writes its line down, for others to read as well.
#[tokio::test(flavor = "local")]
async fn a_server_of_theirs_is_not_ready_by_its_host() {
    let gone = find("openai-compatible").unwrap().bad_key();
    let world = with_their_server(Some(gone)).await;
    let view = world.until(|view| view.problem.is_some()).await;
    let notice = view.problem.unwrap().notice;
    assert_eq!(notice.short, format!("{HOST} is not ready"));
    assert_eq!(notice.full, format!("{HOST} does not accept this key."));
    settle().await;
    let (check, _) = AppCheck::load(&world.env.home()).unwrap();
    let written = check.problem.unwrap();
    assert!(written.contains(NO_KEY) && !written.contains(HOST), "{written}");
}

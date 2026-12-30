//! Dardo works in the chat, behind the windows of the user: they have the editor in front.

use dardo_gate::AskedFor;
use dardo_planner::alone;
use dardo_protocol::Origin;
use dardo_protocol::ends::{AtWork, WorkKind};
use futures_util::future::join3;
use tokio::time::Instant;

use super::*;
use crate::session::live::testing::{config, desk};

/// How things are, with what the app says of where it works.
fn at_work(works_in: Value) -> Value {
    let mut reported = state(Some(true));
    reported["frontmost_app"] = json!("Editor");
    reported["works_in"] = works_in;
    reported
}

async fn in_the_chat(more: Value, lines: &[&str]) -> (World, Rc<ScriptedModel>) {
    let mut terms = json!({"mode": "background", "capabilities": ["ax.query", "ax.at", "ax.focus"]});
    terms.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let model = ScriptedModel::new(lines.iter().copied());
    let world = World::with(terms, model.clone(), judged_by_words());
    world.say("client.state", at_work(json!({"app": "Chat"}))).await;
    world.app.show_the_chat();
    (world, model)
}

/// Where the chat lies they see a window of the editor, and who only hears the question sees nothing at all. The same
/// lines wait for them whoever writes them: a model step by step, or one that writes the whole way at once.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_question_says_which_app_it_is_about() {
    for (line, there, asks) in [
        ("press cmd+q\n", None, "Quit Chat?"),
        ("press cmd+w\n", None, "Close the window in “Chat”?"),
        ("click 10 10\n", Some("Delete"), "Delete it in “Chat”?"),
        ("click 10 10\n", Some("Send"), "Send it in “Chat”?"),
    ] {
        for is_kept in [false, true] {
            let (world, model) = in_the_chat(json!({"sends": false}), &[line, "done \"ok\"\n"]).await;
            world.services.kept.replace(is_kept.then_some(model));
            world.app.there.replace(there.map(|name| named("AXButton", name)));
            world.types("tidy up", false).await;
            assert_eq!(
                world.app.values("confirm.request", "summary"),
                [asks],
                "{line}: {is_kept}"
            );
            assert!(world.app.lines().is_empty(), "{line}: {is_kept}");
        }
    }
}

/// They want to be asked before anything goes out, and the chat does not say what has the keys. What has the front is no
/// reason to take it for a command.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_message_is_asked_about_whatever_they_have_in_front() {
    let mut asked = vec![];
    for (front, is_kept) in [
        ("Editor", false),
        ("Terminal", false),
        ("Editor", true),
        ("Terminal", true),
    ] {
        let ends = if is_kept { "DONE Sent." } else { "done \"sent\"" };
        let writes = format!("type \"hello\"\npress return\n{ends}\n");
        let (world, model) = in_the_chat(json!({"sends": false}), &[&writes]).await;
        world.services.kept.replace(is_kept.then_some(model));
        let mut reported = at_work(json!({"app": "Chat"}));
        reported["frontmost_app"] = json!(front);
        world.say("client.state", reported).await;
        world.types("write hello to Ana", false).await;
        sleep(Duration::from_secs(5)).await;
        let mut lines = world.app.lines();
        lines.retain(|line| !line.starts_with("done"));
        asked.push((world.app.values("confirm.request", "summary"), lines));
    }
    asked.dedup();
    assert_eq!(asked.len(), 1, "{asked:?}");
}

/// In writing, with the keys held, and by another program: as in front of them, by a model that writes the whole way at
/// once and is told where it works. In one app alone it is one step after the other.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_ask_for_there_is_done_as_it_is_in_front_of_them() {
    let writes = "press cmd+n\ntype \"Hello\"\nDONE Written.";
    for (more, is_at_once) in [(json!({}), true), (json!({"target_app": "Chat"}), false)] {
        for spoken in [Some(false), Some(true), None] {
            let (world, planner) = in_the_chat(more.clone(), &["press tab\ndone \"looked\"\n"]).await;
            let kept = ScriptedModel::new([writes]);
            world.services.kept.replace(Some(kept.clone()));
            world.app.show_screen();
            match spoken {
                Some(spoken) => {
                    world.types("tidy up the chat", spoken).await;
                    sleep(Duration::from_secs(5)).await;
                }
                None => {
                    let wanted = Wanted {
                        asked: Some(AskedFor::by_a_program("Claude Code")),
                        ..Wanted::new("tidy up the chat", Origin::Model)
                    };
                    world.session.planning.start(wanted).unwrap().work.await.unwrap();
                }
            }
            let way = format!("{more} {spoken:?}");
            assert_eq!(
                (kept.turns(), planner.turns()),
                if is_at_once { (1, 0) } else { (0, 1) },
                "{way}"
            );
            if is_at_once {
                assert_eq!(world.app.lines(), ["press cmd+n", "type \"Hello\""], "{way}");
                let told = kept.prompt(0);
                assert!(told.contains("[Dardo note] Background is on"), "{way}: {told}");
                assert!(
                    told.contains("The user has \"Editor\" in front of them."),
                    "{way}: {told}"
                );
            }
        }
    }
}

/// "Every minute" and "when the download is over", and then no more of it. Step by step nobody can wait for either.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_goes_on_by_itself_begins_and_ends_there_too() {
    for (says, line) in [
        (
            "tell me every minute to look at the plan",
            "every 60 tell \"Look at the plan\"",
        ),
        ("tell me when the download is over", "watch download"),
    ] {
        let begins = format!("{line}\nDONE I tell you.");
        let kept = ScriptedModel::new([begins.as_str(), "repeat r_1 stop\nDONE No more."]);
        let can = json!({"capabilities": ["ax.query", "ax.at", "ax.focus", "ax.looks", "repeats", "ends"]});
        let (world, planner) = in_the_chat(can, &[]).await;
        world.services.kept.replace(Some(kept.clone()));
        world.app.show_screen();
        world.app.at_work.replace(vec![AtWork {
            thing: "film".into(),
            kind: WorkKind::Download,
            name: "film.mp4".into(),
            size: None,
            app: Some("Chrome".into()),
            near: None,
            endless: false,
        }]);
        let goes_on = || world.services.repeats.read(|all| all.all().len());
        for (says, are) in [(says, 1), ("no more of that", 0)] {
            world.types(says, false).await;
            sleep(Duration::from_secs(5)).await;
            assert_eq!(goes_on(), are, "{says}: {}", kept.prompt(kept.turns() - 1));
        }
        assert_eq!((kept.turns(), planner.turns()), (2, 0), "{says}");
        assert!(world.app.heard("error").is_empty(), "{says}");
    }
}

/// They mean the button that they see. A task that worked in the chat has made room for this, and the pictures are on
/// their way back to the screen, or stay away.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_name_is_not_pressed_in_the_app_behind() {
    for comes_back in [false, true] {
        let (world, _) = in_the_chat(json!({}), &["done \"looked\"\n"]).await;
        let button = json!({"role": "AXButton", "title": "Delete", "x": 40, "y": 10, "w": 20, "h": 10});
        world.app.shows.replace(vec![button]);
        let after = comes_back.then_some(300);
        join(world.types("click Delete", false), turns_back(&world, after)).await;
        let pressed = world.app.lines().iter().any(|line| line.starts_with("click"));
        assert_eq!(pressed, comes_back, "{:?}", world.app.lines());
    }
}

/// The only picture that comes is of their own windows.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_task_hears_with_each_picture_why_it_shows_nothing_of_the_app() {
    let (world, model) = in_the_chat(json!({}), &["press cmd+n\n", "press cmd+n\n", "done \"ok\"\n"]).await;
    world
        .say("client.state", at_work(json!({"app": "Chat", "unseen": "no_window"})))
        .await;
    world.types("write hello to Ana", false).await;
    let told = "\"Chat\", where you work, shows no window on this desktop";
    assert!(model.prompt(0).contains(told), "{}", model.prompt(0));
}

/// The pictures are of what they see again after so many milliseconds, or not at all.
pub(super) async fn turns_back(world: &World, after: Option<u64>) {
    if let Some(after) = after {
        sleep(Duration::from_millis(after)).await;
        world.app.show_screen();
    }
}

/// So many milliseconds, but for a few that the rest takes.
fn is_about(began: Instant, waits: u128) -> bool {
    (waits..waits + 50).contains(&began.elapsed().as_millis())
}

/// They see a window of the editor while a job works in the chat. In a picture of the chat the model would take the button
/// there for the one that they mean. Where nothing is at work nobody waits, however old the picture.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_order_meanwhile_waits_for_a_picture_of_what_they_see() {
    for (is_at_work, is_the_chats, after, waits) in [
        (true, true, Some(300), 300),
        (true, true, None, 1000),
        (true, false, None, 0),
        (false, true, None, 0),
    ] {
        let model = ScriptedModel::new(["press tab\ndone \"did it\"\n"]);
        let world = World::with(json!({"mode": "background"}), model, config());
        let desk = desk(&world, &world.session.live).await;
        world.app.takes.set(Duration::from_secs(9));
        let _job = is_at_work.then(|| desk.delegate("look in the chat").unwrap());
        sleep(Duration::from_secs(1)).await;
        if is_the_chats {
            world.app.show_the_chat();
        }
        let began = Instant::now();
        join(desk.make_room(), turns_back(&world, after)).await;
        assert!(is_about(began, waits), "{waits}: {:?}", began.elapsed());
    }
}

/// The same of a task, whoever writes its lines, and a stop does not wait for a picture.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_task_begins_with_a_picture_of_what_they_see() {
    let tidies = || json!({"text": "tidy up"});
    for is_kept in [false, true] {
        let world_of = async || {
            let (world, model) = in_the_chat(json!({}), &["done \"looked\"\n"]).await;
            world.services.kept.replace(is_kept.then(|| model.clone()));
            (world, model)
        };
        for (after, waits) in [(Some(300), 300), (None, 1000)] {
            let (world, model) = world_of().await;
            let began = Instant::now();
            let asks = async {
                while model.turns() == 0 {
                    sleep(Duration::from_millis(1)).await;
                }
                assert!(is_about(began, waits), "{is_kept} {waits}: {:?}", began.elapsed());
            };
            join3(
                world.say("input.text.append", tidies()),
                turns_back(&world, after),
                asks,
            )
            .await;
            let is_theirs = alone(&model.pictures.borrow()[0]).is_none();
            assert_eq!(is_theirs, after.is_some(), "{is_kept}");
        }
        let (world, model) = world_of().await;
        world.say("input.text.append", tidies()).await;
        sleep(Duration::from_millis(200)).await;
        assert!(world.place.floor.is_busy());
        let stop = json!({"scope": "escape", "cmd_ids": [], "released": []});
        world.say("computer.input.nack", stop).await;
        assert!(!world.place.floor.is_busy() && model.turns() == 0, "{is_kept}");
    }
}

/// So long the app says twice a second that it works in the chat. How often it was told that nothing goes on there.
async fn told_within(world: &World, seconds: u64) -> usize {
    for _ in 0..2 * seconds {
        world.say("client.state", at_work(json!({"app": "Chat"}))).await;
        sleep(Duration::from_millis(499)).await;
    }
    let nothing_goes_on = json!({"who": "agent", "active": false});
    let told = world.app.heard("live.activity");
    told.iter().filter(|told| **told == nothing_goes_on).count()
}

/// They say nothing more for hours after an order by voice. Its pictures go back to what they see, and stay there.
#[tokio::test(flavor = "local", start_paused = true)]
async fn once_nothing_goes_on_there_the_app_is_told_and_only_once() {
    let world = World::with(json!({"mode": "background"}), ScriptedModel::new([""; 0]), config());
    let desk = desk(&world, &world.session.live).await;
    let call = &world.services.call;
    let turn = desk.take_turn().unwrap();
    assert!(turn.act("press cmd+n").await.unwrap().ran());
    assert_eq!(told_within(&world, 9).await, 0, "its next line comes");
    call.at_work.set(true);
    drop(turn);
    assert_eq!(
        told_within(&world, 9).await,
        0,
        "the model writes on, or asks them something"
    );
    call.at_work.set(false);
    assert_eq!(
        told_within(&world, 2).await,
        0,
        "an app can ask something because of that line"
    );
    assert_eq!(told_within(&world, 2).await, 1);
    assert_eq!(told_within(&world, 60).await, 1, "it knows");
    let turn = desk.take_turn().unwrap();
    assert!(turn.act("press cmd+s").await.unwrap().ran());
    drop(turn);
    world.place.client.begins();
    assert_eq!(told_within(&world, 9).await, 1, "what they say now can be about that");
    world.place.client.is_understood();
    assert_eq!(told_within(&world, 4).await, 2);
}

/// With their mouse everything comes to the front, and one app that they chose has the pictures all the time.
#[tokio::test(flavor = "local", start_paused = true)]
async fn where_nothing_works_behind_their_windows_the_app_is_told_nothing() {
    for terms in [
        json!({"mode": "drive"}),
        json!({"mode": "background", "target_app": "Chat"}),
    ] {
        let world = World::with(terms, ScriptedModel::new([""; 0]), config());
        let desk = desk(&world, &world.session.live).await;
        let turn = desk.take_turn().unwrap();
        assert!(turn.act("press cmd+n").await.unwrap().ran());
        drop(turn);
        assert_eq!(told_within(&world, 9).await, 0);
    }
}

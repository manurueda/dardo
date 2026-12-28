//! Dardo works in the chat, behind the windows of the user: they have the editor in front.

use dardo_protocol::brain::FrameMeta;

use super::*;

/// How things are, with what the app says of where it works.
fn at_work(works_in: Value) -> Value {
    let mut reported = state(Some(true));
    reported["frontmost_app"] = json!("Editor");
    reported["works_in"] = works_in;
    reported
}

/// The newest picture is of the chat alone.
fn shows_the_chat(world: &World) {
    let screen = &world.place.screen;
    screen.describe(FrameMeta {
        seq: screen.ring.newest().unwrap().seq,
        windows: Some(1),
        app: Some("Chat".into()),
        ..FrameMeta::default()
    });
}

async fn in_the_chat(more: Value, lines: &[&str]) -> (World, Rc<ScriptedModel>) {
    let mut terms = json!({"mode": "background", "capabilities": ["ax.query", "ax.at", "ax.focus"]});
    terms.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let model = ScriptedModel::new(lines.iter().copied());
    let world = World::with(terms, model.clone(), judged_by_words());
    world.say("client.state", at_work(json!({"app": "Chat"}))).await;
    shows_the_chat(&world);
    (world, model)
}

/// Where the chat lies they see a window of the editor, and who only hears the question sees nothing at all.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_question_says_which_app_it_is_about() {
    for (line, there, asks) in [
        ("press cmd+q\n", None, "Quit Chat?"),
        ("press cmd+w\n", None, "Close the window in “Chat”?"),
        ("click 10 10\n", Some("Delete"), "Delete it in “Chat”?"),
    ] {
        let (world, _) = in_the_chat(json!({}), &[line, "done \"ok\"\n"]).await;
        world.app.there.replace(there.map(|name| named("AXButton", name)));
        world.types("tidy up", false).await;
        assert_eq!(world.app.values("confirm.request", "summary"), [asks]);
    }
}

/// They want to be asked before anything goes out, and the chat does not say what has the keys. What has the front is no
/// reason to take it for a command.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_message_is_asked_about_whatever_they_have_in_front() {
    let mut asked = vec![];
    for front in ["Editor", "Terminal"] {
        let lines = ["type \"hello\"\npress return\ndone \"sent\"\n"];
        let (world, _) = in_the_chat(json!({"sends": false}), &lines).await;
        let mut reported = at_work(json!({"app": "Chat"}));
        reported["frontmost_app"] = json!(front);
        world.say("client.state", reported).await;
        world.types("write hello to Ana", false).await;
        sleep(Duration::from_secs(5)).await;
        asked.push((world.app.values("confirm.request", "summary"), world.app.lines()));
    }
    assert_eq!(asked[0], asked[1]);
}

/// Many an app finds somebody by their name and Return, and then the chat has the keys. What is sent there is asked about,
/// whatever kind of field the search is.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_message_is_asked_about_after_a_search_for_who_gets_it() {
    for role in ["AXTextField", "AXTextArea"] {
        let lines = ["click 10 10\ntype \"Ana\"\npress return\ntype \"hello\"\npress return\ndone \"sent\"\n"];
        let (world, _) = in_the_chat(json!({"sends": false}), &lines).await;
        let search = named(role, "Search");
        world.app.there.replace(Some(search.clone()));
        world.app.focused.replace(Some(search));
        let opens = async {
            while !world.app.lines().contains(&"press return".into()) {
                sleep(Duration::from_millis(1)).await;
            }
            world.app.focused.replace(Some(named("AXTextArea", "Message")));
        };
        let has_opened = timeout(Duration::from_secs(5), opens);
        join(world.types("write hello to Ana", false), has_opened).await;
        sleep(Duration::from_secs(5)).await;
        let sent = world.app.lines().iter().filter(|line| *line == "press return").count();
        let asked = world.app.values("confirm.request", "summary");
        assert_eq!((sent, asked.len()), (1, 1), "{role}: {asked:?}");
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
        let types = world.types("click Delete", false);
        let shows = async {
            sleep(Duration::from_millis(300)).await;
            if comes_back {
                world.app.show_screen();
            }
        };
        join(types, shows).await;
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

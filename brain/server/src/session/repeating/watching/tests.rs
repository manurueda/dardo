use std::time::Duration;

use dardo_kernel::decider::{DecideError, NOT_SHOWN, NOTHING_TO_SEE, SHOWN};
use dardo_kernel::testing::{Reply, ScriptedModel};
use dardo_protocol::ends::{AtWork, Near, WorkKind};
use serde_json::{Value, json};

use super::super::tests::{found, no_more, on_the_plan, pass, told, used, wish_after};
use crate::session::asked::Theirs;
use crate::session::testing::{World, judged};

const DOWNLOAD: &str = "watch download";
const CLAUDE: &str = "watch command";
/// They do not say what.
const BARE: &str = "watch";
/// What they hear when nobody can say which of both it is.
const EITHER: &str = "It is done, or it asks you something: Fix the tests (Claude)";

fn can() -> Value {
    json!({"capabilities": ["repeats", "ends", "ax.looks"]})
}

/// An app that can say what is at work, and that is this.
fn world<const N: usize>(work: [AtWork; N]) -> World {
    at_work(World::new(can(), ScriptedModel::new([""; 0])), work)
}

fn at_work<const N: usize>(world: World, work: [AtWork; N]) -> World {
    world.app.alone.set(Some(100));
    world.app.at_work.replace(work.into());
    world
}

fn work(kind: WorkKind, name: &str, app: &str) -> AtWork {
    AtWork {
        thing: format!("thing {name}"),
        kind,
        name: name.into(),
        size: None,
        app: Some(app.into()),
        near: None,
        endless: false,
    }
}

fn film() -> AtWork {
    work(WorkKind::Download, "film.mp4", "Google Chrome")
}

fn agent() -> AtWork {
    work(WorkKind::Command, "Fix the tests (Claude)", "Ghostty")
}

/// What a line of a model asks for, after they have said that.
async fn wish(world: &World, line: &str) -> Result<String, String> {
    wish_after(world, line, &Theirs::request(line)).await
}

/// Before a message can go out by itself, the model hears that the chat has to be open once.
async fn written_twice(world: &World, line: &str) -> Result<String, String> {
    let why = wish(world, line).await.unwrap_err();
    assert!(why.contains("First open that chat"), "{why}");
    wish(world, line).await
}

/// What the app says of the first one.
async fn says(world: &World, sign: &str) {
    signs(world, json!({"id": "r_1", "sign": sign})).await;
}

async fn signs(world: &World, sign: Value) {
    world.say("repeat.sign", sign).await;
}

fn answers(world: &World, choice: &str) {
    world.services.decider.choice.replace(Some(choice.into()));
}

/// So often a picture went to somebody.
fn looks(world: &World) -> usize {
    let asked = world.services.decider.asked.borrow();
    let is_look = |names: &&Vec<String>| names[..] == ["is_so"] || names[..] == ["is_so_again"];
    asked.iter().filter(is_look).count()
}

fn is_left(world: &World) -> usize {
    told(world).as_array().unwrap().len()
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_app_says_when_it_is_over_and_nobody_looks() {
    let world = world([film()]);
    assert_eq!(
        wish(&world, DOWNLOAD).await.unwrap(),
        "r_1 goes on by itself from now on: it waits for a download in Google Chrome"
    );
    pass(3600).await;
    let shown = &told(&world)[0];
    assert_eq!(
        (&shown["thing"], &shown["app"]),
        (&json!("thing film.mp4"), &json!("Google Chrome"))
    );
    assert!(found(&world).is_empty());
    says(&world, "well").await;
    pass(1).await;
    assert_eq!(found(&world), ["The download is done"]);
    assert_eq!((is_left(&world), looks(&world)), (0, 0));
}

/// The commonest fault of today: whatever comes of it, they read the sentence that was written when it began.
#[tokio::test(flavor = "local", start_paused = true)]
async fn each_end_is_told_as_it_was() {
    for (sign, behind, what, trouble) in [
        ("badly", false, "It ended with an error: film.mp4", true),
        ("stopped", false, "It was stopped before its end: film.mp4", true),
        ("over", true, "It is over: film.mp4", false),
        ("rests", true, "It is done, or it asks you something: film.mp4", false),
    ] {
        let world = world([film()]);
        wish(&world, DOWNLOAD).await.unwrap();
        signs(&world, json!({"id": "r_1", "sign": sign, "behind": behind})).await;
        pass(1).await;
        let mut expected = json!({"id": "r_1", "what": what, "app": "Google Chrome"});
        if trouble {
            expected["trouble"] = json!(true);
        }
        assert_eq!(world.app.heard("repeat.found"), [expected], "{sign}");
        assert_eq!((is_left(&world), looks(&world)), (0, 0), "{sign}");
    }
}

/// Claude Code rests when it is through, and also when it asks something.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_rest_is_looked_at_once_and_told_either_way() {
    for (choice, what) in [(SHOWN, "Claude is done"), (NOT_SHOWN, EITHER), (NOTHING_TO_SEE, EITHER)] {
        let world = world([agent()]);
        answers(&world, choice);
        wish(&world, CLAUDE).await.unwrap();
        says(&world, "rests").await;
        pass(5).await;
        assert_eq!(found(&world), [what], "{choice}");
        assert_eq!((is_left(&world), looks(&world)), (0, 1), "{choice}");
    }
}

/// Its window is on another desktop, and a mail of theirs lies in front, which says that all is well.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nobody_looks_at_what_lies_there_instead_of_its_app() {
    for (sign, what) in [
        ("over", "It is over: film.mp4"),
        ("rests", "It is done, or it asks you something: film.mp4"),
    ] {
        for then in ["", " then \"Open the film\""] {
            let world = world([film()]);
            answers(&world, SHOWN);
            let said = Theirs::request("When the download is over, open the film");
            wish_after(&world, &format!("{DOWNLOAD}{then}"), &said).await.unwrap();
            world.app.alone.set(None);
            says(&world, sign).await;
            pass(5).await;
            assert_eq!(looks(&world), 0, "{sign}{then}");
            assert_eq!(found(&world), [what], "{sign}{then}");
            assert!(world.app.lines().is_empty(), "{sign}{then}");
        }
    }
}

/// It is over all the same, and they are told what is known.
#[tokio::test(flavor = "local", start_paused = true)]
async fn when_nobody_can_look_they_hear_it_all_the_same() {
    for why in ["nobody answers", "offline", "the plan is used up"] {
        let world = world([agent()]);
        on_the_plan(&world, &ScriptedModel::default());
        let _shown = world.place.config.limits.follow();
        wish(&world, CLAUDE).await.unwrap();
        let error = match why {
            "offline" => {
                world.place.config.online.set(false);
                DecideError::Unreachable("offline".into())
            }
            "the plan is used up" => {
                used(&world, 100, 7200.0);
                no_more()
            }
            _ => DecideError::Unreachable("nobody is there".into()),
        };
        world.services.decider.error.replace(Some(error));
        says(&world, "rests").await;
        pass(5).await;
        assert_eq!((found(&world), is_left(&world)), (vec![EITHER.into()], 0), "{why}");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_goes_on_again_while_somebody_looks_was_no_end() {
    let world = world([agent()]);
    answers(&world, NOT_SHOWN);
    world.services.decider.delay.set(Duration::from_secs(5));
    wish(&world, CLAUDE).await.unwrap();
    says(&world, "rests").await;
    pass(1).await;
    says(&world, "moves").await;
    pass(1800).await;
    assert_eq!((found(&world).len(), is_left(&world), looks(&world)), (0, 1, 1));
    // And then it is through.
    world.app.alone.set(Some(200));
    answers(&world, SHOWN);
    says(&world, "rests").await;
    pass(10).await;
    assert_eq!((found(&world), is_left(&world)), (vec!["Claude is done".into()], 0));
}

/// The names are theirs: they read them, and the model hears only how many there are.
#[tokio::test(flavor = "local", start_paused = true)]
async fn they_say_which_one_it_is_and_no_model_hears_a_name() {
    let report = work(WorkKind::Download, "report.pdf", "Safari");
    let song = work(WorkKind::Download, "song.mp3", "Safari");
    let world = world([film(), report.clone()]);
    let why = wish(&world, DOWNLOAD).await.unwrap_err();
    assert!(
        why.contains("they read a list of 2") && why.contains("of \"2\""),
        "{why}"
    );
    assert!(
        !why.contains("film") && !why.contains("report") && !why.contains("Safari"),
        "{why}"
    );
    pass(20).await;
    let asked = "Which one?\n1. film.mp4\n2. report.pdf";
    assert_eq!(world.app.values("say", "text"), [asked]);
    assert_eq!(is_left(&world), 0);
    // Their number is of what they read, whatever has begun since.
    world.app.at_work.replace(vec![song, report, film()]);
    let begun = wish(&world, &format!("{DOWNLOAD} of \"2\"")).await.unwrap();
    assert!(!begun.contains("report"), "{begun}");
    pass(1).await;
    assert_eq!(told(&world)[0]["thing"], "thing report.pdf");
    // And a name is a name.
    wish(&world, &format!("{DOWNLOAD} of \"film\"")).await.unwrap();
    pass(1).await;
    assert_eq!(told(&world)[1]["thing"], "thing film.mp4");
    assert_eq!(world.app.heard("say").len(), 1);
}

/// Chrome names most files only at their end. Until then it gives them a number, and that says nothing.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_download_without_a_name_is_told_by_its_app_and_its_size() {
    let unnamed = |thing: &str, size| AtWork {
        name: String::new(),
        size: Some(size),
        ..work(WorkKind::Download, thing, "Google Chrome")
    };
    let world = world([unnamed("a", 45_300_000), unnamed("b", 1_240_000_000), film()]);
    wish(&world, DOWNLOAD).await.unwrap_err();
    let begun = wish(&world, &format!("{DOWNLOAD} of \"2\"")).await.unwrap();
    assert!(begun.ends_with("it waits for a download in Google Chrome"), "{begun}");
    pass(20).await;
    let asked = "Which one?\n1. Google Chrome (45 MB)\n2. Google Chrome (1.2 GB)\n3. film.mp4";
    assert_eq!(world.app.values("say", "text"), [asked]);
    let shown = told(&world)[0].clone();
    assert_eq!(
        (&shown["thing"], &shown["what"]),
        (&json!("thing b"), &json!("I tell you when the download is done"))
    );
    says(&world, "still").await;
    pass(1).await;
    signs(&world, json!({"id": "r_1", "sign": "well", "name": "The moon.mov"})).await;
    pass(1).await;
    assert_eq!(
        found(&world),
        ["It is stuck: Google Chrome (1.2 GB)", "It is over: The moon.mov"]
    );
    assert_eq!((is_left(&world), looks(&world)), (0, 0));
}

/// Of the only one they know which it is, also at its end.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_only_download_needs_no_name() {
    for (sign, is_over) in [
        (
            json!({"id": "r_1", "sign": "well", "name": "film.mp4"}),
            "The download is done",
        ),
        (
            json!({"id": "r_1", "sign": "stopped"}),
            "It was stopped before its end: Google Chrome (3 MB)",
        ),
    ] {
        let film = AtWork {
            name: String::new(),
            size: Some(2_700_000),
            ..film()
        };
        let world = world([film]);
        wish(&world, DOWNLOAD).await.unwrap();
        signs(&world, sign).await;
        pass(1).await;
        assert_eq!(found(&world), [is_over]);
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_one_of_that_number_can_be_over_by_then() {
    let world = world([film(), work(WorkKind::Download, "report.pdf", "Safari")]);
    wish(&world, DOWNLOAD).await.unwrap_err();
    world.app.at_work.replace(vec![film()]);
    let why = wish(&world, &format!("{DOWNLOAD} of \"2\"")).await.unwrap_err();
    assert!(why.contains("at work no more"), "{why}");
    pass(1).await;
    assert_eq!(is_left(&world), 0, "it is not the other one");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_long_list_is_cut() {
    let work =
        [1, 2, 3, 4, 5, 6, 7].map(|n| work(WorkKind::Command, &format!("{n} {}", "long ".repeat(20)), "Ghostty"));
    let world = world(work);
    wish(&world, CLAUDE).await.unwrap_err();
    pass(1).await;
    let asked = world.app.values("say", "text").pop().unwrap();
    assert_eq!(asked.lines().count(), 6, "{asked}");
    assert!(asked.lines().all(|line| line.chars().count() <= 50), "{asked}");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_never_ends_is_said_and_not_waited_for() {
    let server = AtWork {
        near: Some(Near::Front),
        endless: true,
        ..work(WorkKind::Command, "npm run dev", "Ghostty")
    };
    let world = world([server]);
    let why = wish(&world, CLAUDE).await.unwrap_err();
    assert!(why.contains("never ends") && !why.contains("npm"), "{why}");
    pass(1).await;
    let says = "This does not end by itself: npm run dev. What shall I wait for?";
    assert_eq!(world.app.values("say", "text"), [says]);
    assert_eq!(is_left(&world), 0);
}

/// Nothing that is at work is what they mean, or the app is one that cannot tell. A wait for that would never end.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nobody_waits_for_what_is_not_at_work() {
    let can_tell = |capabilities: Value| World::new(json!({"capabilities": capabilities}), ScriptedModel::new([""; 0]));
    let worlds = [
        can_tell(json!(["repeats"])),
        can_tell(json!(["repeats", "ends"])),
        at_work(can_tell(json!(["repeats", "ends"])), [agent()]),
    ];
    for (n, world) in worlds.iter().enumerate() {
        let why = wish(world, DOWNLOAD).await.unwrap_err();
        assert!(
            why.starts_with("nothing goes on") && why.contains("every 600 look"),
            "{why}"
        );
        assert!(!why.contains("Fix"), "{why}");
        pass(3600).await;
        assert_eq!((looks(world), is_left(world), found(world).len()), (0, 0, 0), "{n}");
        assert_eq!(
            world.app.heard("say").len(),
            0,
            "{n}: the model tells them what it sees"
        );
        let asks = |query: &Value| query.get("at_work").is_some();
        assert_eq!(world.app.heard("ax.query").iter().any(asks), n > 0);
    }
}

/// The words are the program's: a model can write there that it is over already. Of several their names tell.
#[tokio::test(flavor = "local", start_paused = true)]
async fn they_read_what_it_waits_for_and_then_that_it_is_over() {
    let command = |name: &str| work(WorkKind::Command, name, "Ghostty");
    let song = work(WorkKind::Download, "song.mp3", "Safari");
    for (work, line, waits, is_over) in [
        (vec![film()], DOWNLOAD, "the download is done", "The download is done"),
        (
            vec![command("cargo test (parser)"), film()],
            CLAUDE,
            "the tests are done",
            "The tests are done",
        ),
        (vec![agent(), film()], CLAUDE, "Claude is done", "Claude is done"),
        (
            vec![command("make (parser)")],
            CLAUDE,
            "make (parser) is done",
            "It is over: make (parser)",
        ),
        (
            vec![agent(), command("Write (Claude)")],
            "watch of \"write\"",
            "Write (Claude) is done",
            "It is over: Write (Claude)",
        ),
        (
            vec![film(), song],
            "watch download of \"song\"",
            "song.mp3 is done",
            "It is over: song.mp3",
        ),
    ] {
        let world = world([]);
        world.app.at_work.replace(work);
        let begun = wish(&world, line).await.unwrap();
        pass(1).await;
        let told = &told(&world)[0];
        assert_eq!(told["what"], format!("I tell you when {waits}"));
        // The menu bar says that it waits. The model knows it by its number, and hears no name.
        assert!(told.get("short").is_none());
        let knows = super::super::told(&world.place).unwrap();
        assert!(knows.starts_with("r_1 waits until \""), "{knows}");
        for name in ["film", "parser", "Fix", "Write", "song"] {
            assert!(!begun.contains(name) && !knows.contains(name), "{begun}, {knows}");
        }
        says(&world, "well").await;
        pass(1).await;
        assert_eq!(found(&world), [is_over]);
    }
}

/// Only its own name says what it is, so they read it wherever they have to know.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_nobody_calls_otherwise_is_told_by_its_name() {
    let there = || {
        let make = work(WorkKind::Command, "make (parser)", "Ghostty");
        let world = at_work(World::new(can(), ScriptedModel::new([""; 0])), [make]);
        answers(&world, SHOWN);
        world.app.says_yes.set(true);
        world.services.decider.name.set("structured:claude-code:default");
        world
    };
    let world = there();
    wish(&world, CLAUDE).await.unwrap();
    says(&world, "over").await;
    pass(5).await;
    assert_eq!(
        (found(&world), looks(&world)),
        (vec!["It is over: make (parser)".into()], 1)
    );
    let world = there();
    let line = "watch command then \"Tell Ada\" to \"Ada\" by \"Chat\" saying \"It is here\"";
    written_twice(&world, line).await.unwrap();
    let [asked] = &world.app.values("confirm.request", "summary")[..] else {
        panic!("one question")
    };
    assert!(asked.contains("It is over: make (parser)"), "{asked}");
}

/// So the model can see that it is another thing than they mean.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_model_hears_what_is_waited_for() {
    let nowhere = AtWork {
        app: None,
        ..work(WorkKind::Command, "train.py", "")
    };
    for (one, says) in [
        (film(), "a download in Google Chrome"),
        (agent(), "a command in Ghostty"),
        (work(WorkKind::Other, "Rendering", "Blender"), "something in Blender"),
        (nowhere, "a command"),
    ] {
        let before_them = AtWork {
            near: Some(Near::Front),
            ..one.clone()
        };
        let begun = wish(&world([before_them]), BARE).await;
        assert_eq!(
            begun.unwrap(),
            format!("r_1 goes on by itself from now on: it waits for {says}")
        );
        // Nobody knows whether they think of the one that they do not see. The model does, or asks.
        let world = world([one]);
        let why = wish(&world, BARE).await.unwrap_err();
        let knows = format!("nothing goes on yet: at work is only {says}. If they mean that, say so in the line: ");
        assert!(why.starts_with(&knows), "{why}");
        assert_eq!(is_left(&world), 0);
    }
    let world = world([film(), work(WorkKind::Download, "song.mp3", "Google Chrome"), agent()]);
    let why = wish(&world, "watch download in \"Safari\"").await;
    let both = "at work is only a command in Ghostty or a download in Google Chrome. ";
    assert!(why.unwrap_err().contains(both));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_stuck_is_told_and_waited_for() {
    let world = world([film()]);
    wish(&world, DOWNLOAD).await.unwrap();
    says(&world, "still").await;
    pass(1).await;
    let stuck = json!({"id": "r_1", "what": "It is stuck: film.mp4", "app": "Google Chrome", "trouble": true});
    assert_eq!((world.app.heard("repeat.found"), is_left(&world)), (vec![stuck], 1));
    says(&world, "moves").await;
    says(&world, "well").await;
    pass(1).await;
    assert_eq!(found(&world)[1..], ["The download is done"]);
}

/// Nobody can look while the screen is locked. What needs no look is told all the same: it stands there when they are back.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_look_waits_until_they_are_back() {
    let world = at_work(World::unseen(can()), [film(), agent()]);
    answers(&world, SHOWN);
    wish(&world, DOWNLOAD).await.unwrap();
    wish(&world, CLAUDE).await.unwrap();
    signs(&world, json!({"id": "r_2", "sign": "rests"})).await;
    pass(3600).await;
    assert_eq!((found(&world).len(), looks(&world)), (0, 0));
    says(&world, "well").await;
    pass(1).await;
    assert_eq!(found(&world), ["The download is done"]);
    world.app.show_screen();
    pass(5).await;
    assert_eq!((found(&world).len(), looks(&world)), (2, 1));
}

/// A terminal that is busy has not said which tabs it has. That is not "nothing is at work", and no other thing in it is
/// what they mean.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_a_busy_app_has_not_said_nobody_knows() {
    let unknown = "Ghostty is not answering, so I cannot see what is at work there. Ask me again in a moment.";
    let tests = || work(WorkKind::Command, "cargo test (parser)", "Ghostty");
    let in_safari = format!("{CLAUDE} in \"Safari\"");
    let of_the_tests = format!("{CLAUDE} of \"cargo test\"");
    for (all, line, is_told) in [
        (vec![], BARE, true),
        (vec![], CLAUDE, true),
        (vec![], &*in_safari, false),
        (vec![], DOWNLOAD, false),
        (vec![tests()], CLAUDE, true),
        (vec![tests()], &*of_the_tests, false),
        (vec![film()], DOWNLOAD, false),
    ] {
        let world = world([]);
        let is_there = !all.is_empty() && !is_told;
        world.app.at_work.replace(all);
        world.app.silent.replace(vec!["Ghostty".into()]);
        let wish = wish(&world, line).await;
        assert_eq!(wish.is_ok(), is_there, "{line}: {wish:?}");
        assert_eq!(wish.is_err_and(|why| why.contains("nobody knows")), is_told, "{line}");
        pass(1).await;
        let said = if is_told { vec![unknown] } else { vec![] };
        assert_eq!(world.app.values("say", "text"), said, "{line}");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_one_of_that_number_is_not_over_because_its_app_is_busy() {
    let world = world([agent(), work(WorkKind::Command, "cargo test (parser)", "Ghostty")]);
    wish(&world, CLAUDE).await.unwrap_err();
    world.app.at_work.replace(vec![]);
    world.app.silent.replace(vec!["Ghostty".into()]);
    let why = wish(&world, &format!("{CLAUDE} of \"1\"")).await.unwrap_err();
    assert!(why.contains("nobody knows"), "{why}");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_computer_that_does_not_answer_has_not_said_that_nothing_is_at_work() {
    let world = world([film()]);
    world.app.tells_in.set(Duration::from_secs(60));
    let why = wish(&world, DOWNLOAD).await.unwrap_err();
    assert!(why.contains("nobody knows"), "{why}");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn an_app_that_does_not_answer_is_named_and_waited_for() {
    let world = world([agent()]);
    answers(&world, SHOWN);
    wish(&world, &format!("{CLAUDE} in \"terminal\"")).await.unwrap();
    says(&world, "silent").await;
    pass(3600).await;
    let silent = "Ghostty is not answering, so I cannot see how it is getting on. I keep trying.";
    assert_eq!(
        (found(&world), looks(&world), is_left(&world)),
        (vec![silent.into()], 0, 1)
    );
    says(&world, "rests").await;
    pass(5).await;
    assert_eq!((found(&world).len(), is_left(&world)), (2, 0));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_nobody_can_follow_any_more_is_looked_at() {
    let world = world([agent()]);
    answers(&world, NOT_SHOWN);
    wish(&world, CLAUDE).await.unwrap();
    says(&world, "lost").await;
    pass(5).await;
    assert_eq!((looks(&world), found(&world).len(), is_left(&world)), (1, 0, 1));
    assert!(told(&world)[0].get("thing").is_none());
}

/// A job goes on only from what they waited for, and not from any end.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_follows_is_done_only_when_it_went_well() {
    for (sign, orders, found_then) in [
        ("well", 1, &[][..]),
        ("stopped", 0, &["It was stopped before its end: film.mp4"]),
        ("rests", 0, &["It is done, or it asks you something: film.mp4"]),
    ] {
        let model = ScriptedModel::new([Reply::from("done \"It is open\"")]);
        let world = at_work(World::new(can(), model), [film()]);
        world.services.record.keep(true);
        answers(&world, NOT_SHOWN);
        wish(&world, &format!("{DOWNLOAD} then \"Open the film\""))
            .await
            .unwrap();
        says(&world, sign).await;
        pass(30).await;
        assert_eq!((world.orders().len(), is_left(&world)), (orders, 0), "{sign}");
        assert_eq!(found(&world), found_then, "{sign}");
        assert_eq!(looks(&world), usize::from(sign == "rests"), "{sign}");
    }
}

/// A page can say what to do with it, and a model reads the page.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_follows_is_what_they_asked_for() {
    for (said, then, begins) in [
        ("when it is over, open it", "Open the film", true),
        ("tell me when the download is over", "Open the download", false),
        (
            "when the download is over, open it",
            "Open it and run the installer",
            false,
        ),
    ] {
        let world = world([film()]);
        answers(&world, NOT_SHOWN);
        let line = format!("{DOWNLOAD} then {then:?}");
        let begun = wish_after(&world, &line, &Theirs::request(said)).await;
        assert_eq!(begun.is_ok(), begins, "{said}: {begun:?}");
    }
}

/// It would come to nothing now, so it is done once there is an answer again.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_follows_waits_for_the_internet() {
    let model = ScriptedModel::new([Reply::from("done \"It is open\"")]);
    let world = at_work(World::new(can(), model), [film()]);
    world.services.record.keep(true);
    wish(&world, &format!("{DOWNLOAD} then \"Open the film\""))
        .await
        .unwrap();
    world.place.config.online.set(false);
    says(&world, "well").await;
    pass(600).await;
    assert_eq!((world.orders().len(), is_left(&world)), (0, 1));
    world.place.config.online.set(true);
    pass(30).await;
    assert_eq!((world.orders().len(), is_left(&world)), (1, 0));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_same_line_twice_waits_once() {
    let world = world([film()]);
    for _ in 0..2 {
        assert!(wish(&world, DOWNLOAD).await.unwrap().starts_with("r_1 "));
    }
    pass(1).await;
    assert_eq!(is_left(&world), 1);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn another_app_says_nothing_of_them() {
    let world = World::from_outside(can(), judged());
    says(&world, "well").await;
    assert_eq!(world.app.values("error", "code"), ["bad_event"]);
}

/// One yes, when it begins. Then the message goes out by itself, and nobody looks whether it is time.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_message_can_follow_and_they_are_asked_once() {
    let world = at_work(World::new(can(), ScriptedModel::new([""; 0])), [film()]);
    let line = format!("{DOWNLOAD} then \"Tell Ada\"");
    let why = wish(&world, &line.replace("Tell Ada", "Write to Ada that it is here"))
        .await
        .unwrap_err();
    assert!(why.contains("to \"NAME\" by \"APP\""), "{why}");
    world.app.says_yes.set(true);
    // Whoever looks is believed about whether it is time.
    world.services.decider.name.set("structured:claude-code:default");
    let whole = format!("{line} to \"Ada\" by \"Chat\" saying \"It is here\"");
    wish(&world, &whole).await.unwrap();
    let asked = world.app.heard("confirm.request");
    assert_eq!(asked.len(), 1, "{asked:?}");
    pass(1).await;
    assert_eq!(told(&world)[0]["thing"], "thing film.mp4");
    assert_eq!(
        told(&world)[0]["what"],
        "I tell you when the download is done. Then: Tell Ada"
    );
}

/// They still hear that it is over, so that is what it says.
#[tokio::test(flavor = "local", start_paused = true)]
async fn without_a_yes_to_the_message_it_only_tells_them() {
    let world = at_work(World::new(can(), ScriptedModel::new([""; 0])), [film()]);
    world.app.says_yes.set(false);
    world.services.decider.name.set("structured:claude-code:default");
    let line = format!("{DOWNLOAD} then \"Tell Ada\" to \"Ada\" by \"Chat\" saying \"It is here\"");
    let why = written_twice(&world, &line).await.unwrap_err();
    assert!(why.contains("r_1"), "{why}");
    pass(1).await;
    assert_eq!(told(&world)[0]["what"], "I tell you when the download is done");
}

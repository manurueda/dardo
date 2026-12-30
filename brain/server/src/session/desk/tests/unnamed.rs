//! Clicks on places of which no app says what is there, behind a yes of the user.

use futures_util::future::join;

use super::*;

/// Six places where the page has nothing of its own.
const SIX: [&str; 6] = [
    "click 10 60",
    "click 30 70",
    "double 50 60",
    "click 70 70",
    "click 90 60",
    "click 110 70",
];

/// What the page lists, above those places.
fn shows(role: &str, title: &str, value: &str) -> Value {
    let mut shown = named(role, title);
    shown["value"] = json!(value);
    shown
}

/// Who wants no questions but the one before anything goes out.
fn asks_before_it_sends() -> Value {
    json!({
        "mode": "drive", "capabilities": ["ax.at", "ax.query", "ax.focus", "countdown"],
        "confirmations": false, "ultra_fast": true, "sends": false,
    })
}

/// Six questions came in 21 seconds, each behind their yes to the one before it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_yes_brings_no_question_for_each_of_the_clicks_behind_it() {
    let (page, message) = (("AXLink", "Theatre", ""), ("AXTextArea", "Message to Ana"));
    let (empty, begun) = ((message.0, message.1, ""), (message.0, message.1, "I am late"));
    for (says, told, shown, asked) in [
        (["open the report", "yes"], "Shall I open the one of March?", page, 0),
        (["open the report", "yes"], "Shall I open the one of March?", empty, 0),
        (["open the report", "yes"], "Shall I open the one of March?", begun, 1),
        (["send Ana the photo", "yes"], "The one of March?", page, 0),
        (["send Ana the photo", "yes"], "The one of March?", empty, 1),
        // Its app tells of nothing but the bar of its window.
        (
            ["send Ana the photo", "yes"],
            "The one of March?",
            ("AXButton", "", ""),
            1,
        ),
        (
            ["open the report", "yes"],
            "Shall I open the one of March?",
            ("AXButton", "", ""),
            0,
        ),
    ] {
        let (world, live) = world(asks_before_it_sends(), judged_by_words());
        world.app.shows.replace(vec![shows(shown.0, shown.1, shown.2)]);
        world.app.says_yes.set(true);
        let desk = desk(&world, &live).await;
        desk.tell(heard(says[0], false));
        desk.tell(News::Says(told.into()));
        desk.tell(heard(says[1], true));
        for line in SIX {
            let came = desk.take_turn().unwrap().act(line).await.unwrap();
            assert!(came.ran(), "{says:?}, {shown:?}, {line}: {came}");
        }
        let cards = world.app.values("confirm.request", "summary");
        assert_eq!(
            cards,
            vec!["Press something that may send?"; asked],
            "{says:?}, {shown:?}"
        );
    }
}

/// That yes was for one request.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_next_request_has_a_question_of_its_own() {
    let (world, live) = world(asks_before_it_sends(), judged_by_words());
    world
        .app
        .shows
        .replace(vec![shows("AXTextArea", "Message to Ana", "I am late")]);
    world.app.says_yes.set(true);
    let desk = desk(&world, &live).await;
    for (words, goes_on, asked) in [
        ("send Ana the photo", false, 1),
        ("the one of March", true, 2),
        ("yes", true, 2),
        ("send Theo the photo", false, 3),
        ("open the report", false, 3),
    ] {
        desk.tell(heard(words, goes_on));
        for line in ["click 10 60", "click 30 70"] {
            assert!(desk.take_turn().unwrap().act(line).await.unwrap().ran(), "{words}");
        }
        assert_eq!(world.app.heard("confirm.request").len(), asked, "{words}");
    }
}

/// They say that yes aloud, and from then on it stands behind their request.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_yes_to_a_card_brings_no_other_card() {
    let (world, live) = world(asks_before_it_sends(), judged_by_words());
    let begun = shows("AXTextArea", "Message to Ana", "I am late");
    world.app.shows.replace(vec![begun]);
    let desk = desk(&world, &live).await;
    desk.tell(heard("send Ana the photo", false));
    for line in SIX {
        let turn = desk.take_turn().unwrap();
        let says_yes = async {
            sleep(Duration::from_secs(1)).await;
            if let Some(question) = desk.question() {
                desk.answer("yes", Some(&question));
                desk.tell(heard("yes", true));
            }
        };
        let (came, ()) = join(turn.act(line), says_yes).await;
        assert!(came.unwrap().ran(), "{line}");
    }
    assert_eq!(world.app.heard("confirm.request").len(), 1);
}

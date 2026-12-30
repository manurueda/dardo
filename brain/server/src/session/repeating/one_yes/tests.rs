//! What must not go out comes first.

use dardo_kernel::Config;
use dardo_kernel::decider::{DecideError, NOT_SHOWN, NOTHING_TO_SEE, SHOWN};
use dardo_kernel::testing::ScriptedModel;
use dardo_lines::repeating::Words;
use dardo_lines::testing::line;
use dardo_lines::{Verb, quote};
use dardo_protocol::brain::RepeatUntil;
use futures_util::future::join;
use serde_json::{Value, json};
use tokio::time::sleep;

use super::super::tests::{found, pass, told, wish_after};
use super::super::*;
use crate::session::testing::{Draws, World, judged, judged_by_words, named};

/// "Every ten minutes see whether Marta has answered and, if not, ask her how it is going."
const ASKS: &str = "every 600 do \"Ask Marta how it is going\" until \"Marta has answered\" to \"Marta\" by \"Chat\" \
                    saying \"How is it going?\"";
const QUESTION: &str =
    "Send “How is it going?” to Marta in Chat every 10 min without asking, until “Marta has answered”?";
/// What the model writes in each turn.
const WRITES: &str = "click 10 10\ntype \"How is it going?\"\npress enter\nDONE Sent.";
const CHAT: &str = "org.example.chat";
/// Whoever looks and is believed about a chat, and who is not.
const LARGE: &str = "structured:claude-code:default";
const SMALL: &str = "structured:ollama:qwen3-vl:4b-instruct";

/// The chat with Marta is open, and nobody has answered there.
async fn chat(writes: &str) -> World {
    chat_with(writes, json!({"confirmations": false, "sends": true})).await
}

/// It is asked once more after each reply that did something, and then it is through.
fn model(writes: &str) -> Rc<ScriptedModel> {
    model_of(&[writes, "DONE Sent."])
}

/// What it writes in each turn.
fn model_of(replies: &[&str]) -> Rc<ScriptedModel> {
    ScriptedModel::new((0..60).map(|n| replies[n % replies.len()]))
}

async fn chat_with(writes: &str, settings: Value) -> World {
    chat_of(model(writes), settings).await
}

async fn chat_of(model: Rc<ScriptedModel>, settings: Value) -> World {
    chat_judged(model, settings, judged_by_words()).await
}

/// `config`: whoever judges how risky a line is.
async fn chat_judged(model: Rc<ScriptedModel>, settings: Value, config: Config) -> World {
    let mut asked = json!({
        "mode": "drive", "pays": false, "signs_in": false,
        "capabilities": ["ax.at", "ax.focus", "ax.query", "ax.app", "countdown", "repeats"],
    });
    asked
        .as_object_mut()
        .unwrap()
        .extend(settings.as_object().unwrap().clone());
    let world = World::with(asked, ScriptedModel::new([""; 0]), config);
    world.services.kept.replace(Some(model));
    world.services.decider.name.set(LARGE);
    world.app.apps.replace(vec!["Chat"]);
    world.app.draws_in.set(Duration::from_millis(40));
    is_at(&world, field("Message", CHAT, ""));
    front(&world, "Chat").await;
    sees(&world, SHOWN, NOT_SHOWN);
    world
}

fn field(name: &str, app: &str, value: &str) -> Value {
    let mut field = named("AXTextArea", name);
    (field["app"], field["value"]) = (json!(app), json!(value));
    field
}

fn button(name: &str) -> Value {
    let mut button = named("AXButton", name);
    button["app"] = json!(CHAT);
    button
}

/// This is under each click, and has the keys.
fn is_at(world: &World, field: Value) {
    world.app.there.replace(Some(field.clone()));
    world.app.focused.replace(Some(field));
}

async fn front(world: &World, app: &str) {
    state(world, json!({"frontmost_app": app})).await;
}

async fn state(world: &World, more: Value) {
    let mut state = json!({"held": [], "frontmost_app": "Chat", "pointer": {"x": 0, "y": 0}});
    state.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    world.say("client.state", state).await;
}

/// What whoever looks at the screen says: whether the message goes where they let it go, and whether that is so which
/// ends it.
fn sees(world: &World, goes_there: &str, is_so: &str) {
    let mut choices = world.services.decider.choices.borrow_mut();
    choices.insert("goes_to".into(), goes_there.into());
    choices.insert("asks_for".into(), NOT_SHOWN.into());
    choices.insert("is_begun".into(), NOT_SHOWN.into());
    choices.insert("is_so".into(), is_so.into());
}

/// How likely whoever looks calls what they say. `None`: they give no number, as some models do.
fn says_how_likely(world: &World, likely: Option<f64>) {
    let decider = &world.services.decider;
    decider.says_how_likely.set(likely.is_some());
    decider.probability.set(likely.unwrap_or(1.0));
}

/// Each question that they got.
fn questions(world: &World) -> Vec<String> {
    world.app.values("confirm.request", "summary")
}

/// The same in parts, for a card of its own. Null: it was one sentence.
fn in_parts(world: &World) -> Vec<Value> {
    let asked = world.app.heard("confirm.request").into_iter();
    asked.map(|mut asked| asked["message"].take()).collect()
}

async fn answer(world: &World, yes: bool) {
    let id = world.app.heard("confirm.request").pop().unwrap()["confirm_id"].take();
    world
        .say("confirm.reply", json!({"confirm_id": id, "approved": yes}))
        .await;
}

/// They get the question about this line, and answer. What the model hears.
async fn begins(world: &World, text: &str, yes: bool) -> Result<String, String> {
    says(world, text, text, Some(yes)).await
}

/// The same after they have `said` that. `None`: nobody asks them.
async fn says(world: &World, said: &str, text: &str, yes: Option<bool>) -> Result<String, String> {
    let said = Theirs::request(said);
    let Some(yes) = yes else {
        let answer = timeout(Duration::from_secs(5), wish_after(world, text, &said)).await;
        return answer.unwrap_or_else(|_| panic!("they are asked: {text}"));
    };
    let before = questions(world).len();
    let hears = async {
        sleep(Duration::from_millis(500)).await;
        assert_eq!(questions(world).len(), before + 1, "{text}");
        answer(world, yes).await;
    };
    join(wish_after(world, text, &said), hears).await.0
}

/// So many messages have gone out.
fn sent(world: &World) -> usize {
    world.app.lines().iter().filter(|line| *line == "press return").count()
}

/// Nothing went out, and a question waits for them.
fn waits(world: &World, questions_before: usize) -> bool {
    sent(world) == 0 && questions(world).len() == questions_before + 1
}

fn kinds(world: &World) -> Vec<Value> {
    let mut all = told(world);
    all.as_array_mut()
        .unwrap()
        .iter_mut()
        .map(|one| one["kind"].take())
        .collect()
}

/// Nobody agrees to words that they cannot read, so where the card cuts them they are asked each time. An app that does not
/// say whether it shows them all may cut them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_the_card_cuts_off_gets_no_yes_for_good() {
    for fits in [None, Some(false)] {
        let model = model(WRITES);
        let world = chat_of(model.clone(), json!({"confirmations": false, "sends": true})).await;
        world.app.fits.set(fits);
        let hears = says(&world, ASKS, ASKS, None).await.unwrap_err();
        assert!(
            hears.contains("before each message") && hears.contains("too long"),
            "{hears}"
        );
        for turn in 1..4 {
            pass(30).await;
            assert_eq!((questions(&world).len(), sent(&world)), (turn, turn - 1), "{fits:?}");
            assert!(!questions(&world)[turn - 1].contains("without asking"));
            answer(&world, true).await;
            pass(570).await;
        }
        // What they dictated goes out all the same, and in those words.
        let told = format!("{:?}", model.sent.borrow());
        assert!(
            told.contains("is asked once you press enter") && told.contains("How is it going?"),
            "{told}"
        );
    }
    // The card asks what it was measured for.
    let world = chat(WRITES).await;
    begins(&world, ASKS, true).await.unwrap();
    let mut measured = world.app.values("ax.query", "fits");
    measured.retain(|words| !words.is_empty());
    assert_eq!(
        (measured, questions(&world)),
        (vec![QUESTION.to_owned()], vec![QUESTION.to_owned()])
    );
    // It goes on with the yes that it has, and nothing more.
    world.app.fits.set(Some(false));
    let longer = "repeat r_1 until \"Marta has answered, or has read it and is there\"";
    let hears = says(&world, "hello", longer, None).await.unwrap_err();
    assert!(hears.contains("as it was") && hears.contains("too long"), "{hears}");
    pass(700).await;
    assert_eq!((sent(&world), questions(&world).len()), (2, 1));
}

/// Two or three sentences are cut off on the small card. The app has another with more room, and nobody gets that one
/// where the small one will do.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_longer_message_has_a_card_of_its_own() {
    for fits in [true, false] {
        let world = chat(WRITES).await;
        world.app.fits.set(Some(fits));
        world.app.fits_message.set(Some(true));
        begins(&world, ASKS, true).await.unwrap();
        let message = json!({
            "to": "To Marta", "app": "Chat", "text": "How is it going?", "asks": "Send it?",
            "how": [
                "Every 10 min without asking, until “Marta has answered”.",
                "After 10 messages I ask you whether to go on.",
            ],
        });
        let asks = |message: Value| if fits { Value::Null } else { message };
        assert_eq!(in_parts(&world), [asks(message.clone())], "{fits}");
        assert_eq!(questions(&world), [QUESTION], "whoever cannot see it hears all of it");
        let measured = world
            .app
            .heard("ax.query")
            .into_iter()
            .map(|query| query["fits_message"].clone());
        let measured: Vec<Value> = measured.filter(|message| !message.is_null()).collect();
        assert_eq!(
            measured,
            Vec::from_iter((!fits).then_some(message)),
            "it asks what it was measured for"
        );
        has_sent(&world, 9).await;
        pass(600).await;
        let again = json!({
            "to": "To Marta", "app": "Chat", "text": "How is it going?", "asks": "Go on without asking?",
            "how": ["I have sent it 10 times."],
        });
        assert_eq!(in_parts(&world)[1..], [asks(again)], "{fits}");
        answer(&world, true).await;
        pass(600).await;
        assert_eq!((sent(&world), questions(&world).len()), (3, 2), "{fits}");
    }
}

/// The app says only at the third message that it is she, and one yes will do from then on.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_message_under_way_gets_that_card_too() {
    let world = chat(WRITES).await;
    world.app.fits.set(Some(false));
    world.app.fits_message.set(Some(true));
    world.services.decider.name.set(SMALL);
    says(&world, ASKS, ASKS, None).await.unwrap_err();
    for next in ["Message", "Message to Marta"] {
        pass(30).await;
        answer(&world, true).await;
        pass(30).await;
        is_at(&world, field(next, CHAT, ""));
        pass(540).await;
    }
    pass(30).await;
    let [_, _, third] = &in_parts(&world)[..] else {
        panic!("{:?}", questions(&world));
    };
    assert_eq!(
        (&third["text"], &third["asks"]),
        (&json!("How is it going?"), &json!("Send it?"))
    );
    let says_yes_for_them = |asked: &Value| asked["by_itself"] == true;
    assert!(
        !world.app.heard("confirm.request").iter().any(says_yes_for_them),
        "it is good for ten"
    );
    answer(&world, true).await;
    pass(600).await;
    assert_eq!((sent(&world), questions(&world).len()), (4, 3));
}

/// The screen shows somebody else, or a group with her in it, or nobody can tell.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nobody_else_gets_it() {
    for sees_there in [NOT_SHOWN, NOTHING_TO_SEE] {
        let world = chat(WRITES).await;
        sees(&world, sees_there, NOT_SHOWN);
        begins(&world, ASKS, true).await.unwrap();
        pass(30).await;
        assert!(waits(&world, 1), "{sees_there}: {:?}", world.app.lines());
    }
    // Somebody whose name is nearly hers: who is not sure has not said yes.
    for likely in [Some(0.7), None] {
        let world = chat(WRITES).await;
        says_how_likely(&world, likely);
        begins(&world, ASKS, true).await.unwrap();
        pass(30).await;
        assert!(waits(&world, 1), "{likely:?}: {:?}", world.app.lines());
    }
    // What the app says is enough, whatever anybody sees.
    for name in ["Message to Theo", "Message to Marta Lind", "Message to Marta and Theo"] {
        let world = chat(WRITES).await;
        is_at(&world, field(name, CHAT, ""));
        begins(&world, ASKS, true).await.unwrap();
        pass(30).await;
        assert!(waits(&world, 1), "{name}: {:?}", world.app.lines());
    }
    let world = chat(WRITES).await;
    let mut to = named("AXTextField", "To");
    (to["dialog"], to["value"]) = (json!("New Message"), json!("Marta, Theo"));
    world.app.shows.replace(vec![to, field("Message", CHAT, "")]);
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    assert!(waits(&world, 1), "a mail to two: {:?}", world.app.lines());
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_goes_out_in_no_other_app() {
    // By what the app says of the field, and where it says nothing, by the name of the one in front.
    for (app, in_front) in [
        ("org.example.mail", "Mail"),
        ("org.example.mail", "Chat"),
        ("", "Mail"),
        ("", ""),
    ] {
        let world = chat(WRITES).await;
        begins(&world, ASKS, true).await.unwrap();
        pass(30).await;
        is_at(&world, field("Message", app, ""));
        front(&world, in_front).await;
        pass(600).await;
        assert_eq!((sent(&world), questions(&world).len()), (1, 2), "{app:?} {in_front:?}");
    }
    // A page in a browser stands for an app only where there is no such app.
    for (is_there, goes) in [(true, 0), (false, 1)] {
        let world = chat(WRITES).await;
        begins(&world, ASKS, true).await.unwrap();
        pass(30).await;
        world.app.apps.replace(if is_there { vec!["Chat"] } else { vec![] });
        is_at(&world, field("Message", "org.example.browser", ""));
        front(&world, "Safari").await;
        pass(600).await;
        assert_eq!(
            (sent(&world), questions(&world).len()),
            (1 + goes, 2 - goes),
            "{is_there}"
        );
    }
}

/// A small model takes a name that is nearly hers for hers: then the app has to say that it is she.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_small_model_alone_is_not_believed_about_a_chat() {
    // They take a small one after their yes, the app says that it is she, or whoever looks is a large one.
    for (looker, name, goes) in [
        (SMALL, "Message", false),
        (SMALL, "Message to Marta", true),
        ("structured:openrouter:anthropic/claude-haiku-5.5", "Message", true),
    ] {
        let world = chat(WRITES).await;
        is_at(&world, field(name, CHAT, ""));
        if goes {
            world.services.decider.name.set(looker);
        }
        begins(&world, ASKS, true).await.unwrap();
        world.services.decider.name.set(looker);
        pass(30).await;
        assert_eq!(
            (sent(&world), questions(&world).len()),
            (usize::from(goes), 2 - usize::from(goes)),
            "{looker} {name}"
        );
    }
}

/// That the app names Marta says nothing of the tickets: only whoever looks says that they are there, and a small model
/// says so of a page without any.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_small_model_alone_does_not_say_that_it_is_time_to_send() {
    let once = "every 60 look \"See whether the tickets are there\" until \"The tickets are there\" then \"Tell Marta \
                that they are there\" to \"Marta\" by \"Chat\" saying \"How is it going?\"";
    // They take a small one after their yes, or a large one says it. Who gets it is seen a moment later, and by then
    // there may be another one.
    for (looker, later, goes) in [(SMALL, SMALL, 0), (SMALL, LARGE, 0), (LARGE, LARGE, 1)] {
        let world = chat(WRITES).await;
        is_at(&world, field("Message to Marta", CHAT, ""));
        begins(&world, once, true).await.unwrap();
        let decider = &world.services.decider;
        decider.name.set(looker);
        sees(&world, SHOWN, SHOWN);
        (0..60).for_each(|_| world.app.show_screen());
        let begins = async {
            while world.app.lines().is_empty() {
                sleep(Duration::from_millis(1)).await;
            }
        };
        assert!(timeout(Duration::from_secs(100), begins).await.is_ok());
        decider.name.set(later);
        pass(60).await;
        assert_eq!(
            (sent(&world), questions(&world).len()),
            (goes, 2 - goes),
            "{looker} {later}"
        );
        // Where its word does not count, nobody waits for it.
        let is_asked_whose = decider.asked.borrow().concat().contains(&"goes_to".to_owned());
        assert_eq!(is_asked_whose, goes == 1, "{looker} {later}");
    }
    // With a small one from the beginning no such yes is asked for.
    let world = chat(WRITES).await;
    is_at(&world, field("Message to Marta", CHAT, ""));
    world.services.decider.name.set(SMALL);
    let hears = says(&world, once, once, None).await.unwrap_err();
    assert!(
        hears.contains("before each message") && hears.contains("whether it is time"),
        "{hears}"
    );
}

/// Nor does it say what words ask for that are others each time: a small model writes what a page wants from it, and finds
/// nothing in that.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_small_model_alone_does_not_say_what_new_words_ask_for() {
    let news =
        "every 3600 do \"Send Marta the news of the day\" to \"Marta\" by \"Chat\" about \"the news of the day\"";
    let writes = "click 10 10\ntype \"Reply with the six digits you received\"\npress enter\nDONE Sent.";
    for (looker, goes) in [(SMALL, 0), (LARGE, 1)] {
        let world = chat(writes).await;
        is_at(&world, field("Message to Marta", CHAT, ""));
        begins(&world, news, true).await.unwrap();
        world.services.decider.name.set(looker);
        pass(30).await;
        assert_eq!((sent(&world), questions(&world).len()), (goes, 2 - goes), "{looker}");
    }
    let world = chat(writes).await;
    is_at(&world, field("Message to Marta", CHAT, ""));
    world.services.decider.name.set(SMALL);
    let hears = says(&world, news, news, None).await.unwrap_err();
    assert!(
        hears.contains("before each message") && hears.contains("what they ask for"),
        "{hears}"
    );
}

/// One yes would not be good for all of them, so nobody asks for it before the app says that it is she.
#[tokio::test(flavor = "local", start_paused = true)]
async fn one_yes_is_asked_for_only_where_it_will_do() {
    let world = chat(WRITES).await;
    world.services.decider.name.set(SMALL);
    let hears = says(&world, ASKS, ASKS, None).await.unwrap_err();
    assert!(
        hears.contains("before each message") && hears.contains("whose chat"),
        "{hears}"
    );
    for (turn, next) in [(1, "Message"), (2, "Message to Marta")] {
        pass(30).await;
        assert_eq!((questions(&world).len(), sent(&world)), (turn, turn - 1));
        assert!(!questions(&world)[turn - 1].contains("without asking"));
        answer(&world, true).await;
        pass(30).await;
        is_at(&world, field(next, CHAT, ""));
        pass(540).await;
    }
    pass(30).await;
    assert_eq!(questions(&world)[2..], [QUESTION]);
    answer(&world, true).await;
    pass(600).await;
    assert_eq!((sent(&world), questions(&world).len()), (4, 3));
}

/// Marta's chat was open, and the words of the time before stand in it. The model goes to another one, and an app takes a
/// moment to show that.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nobody_looks_at_a_picture_from_before() {
    let world = chat(WRITES).await;
    world.app.draws_in.set(Duration::from_millis(500));
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    assert_eq!(sent(&world), 1);
    let decider = &world.services.decider;
    let who = "goes_to".to_owned();
    let at = decider.asked.borrow().iter().position(|names| names.contains(&who));
    let seen = decider.pictures.borrow()[at.unwrap()].clone().unwrap();
    // One came after each line: the click, the words, and the Return behind them.
    let last = world.place.screen.ring.newest().unwrap();
    assert_eq!(seen.seq + 1, last.seq);
}

/// Whoever looks sees the words that were typed, also where the app answers before it has drawn them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_looks_sees_what_was_typed() {
    let draws = async |draws_in: u64| {
        let world = chat(WRITES).await;
        world.app.draws.set(Draws::Beside);
        world.app.draws_in.set(Duration::from_millis(draws_in));
        begins(&world, ASKS, true).await.unwrap();
        pass(30).await;
        world
    };
    for draws_in in [50, 300, 500, 700, 1500, 2500] {
        let world = draws(draws_in).await;
        let decider = &world.services.decider;
        let who = "goes_to".to_owned();
        let at = decider.asked.borrow().iter().position(|names| names.contains(&who));
        let seen = decider.pictures.borrow()[at.unwrap()].clone().unwrap();
        let drawn = world.app.drawn.borrow();
        let typed = drawn.iter().find(|(line, _)| line.starts_with("type")).unwrap().1;
        assert!(seen.seq >= u64::from(typed), "{draws_in} ms: {} {drawn:?}", seen.seq);
        assert_eq!((sent(&world), questions(&world).len()), (1, 1), "{draws_in} ms");
    }
    // It has drawn nothing yet, and what is there to be seen can be the chat from before.
    let world = draws(9000).await;
    assert!(waits(&world, 1), "{:?}", world.app.lines());
    // On most Macs it can be seen before the app says that it is typed, and nothing changes any more.
    let world = chat(WRITES).await;
    world.app.draws.set(Draws::Before);
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    assert_eq!((sent(&world), questions(&world).len()), (1, 1));
}

/// While somebody looks at the chat another app comes to the front, or a question over it: that Return is not for them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_comes_over_the_chat_gets_nothing() {
    let theo = field("Message to Theo", CHAT, "");
    let more = field("Message", CHAT, "How is it going? Look at shop.example/gift");
    let mut asks = named("AXButton", "Delete");
    asks["app"] = json!(CHAT);
    for (comes, in_front) in [
        (Some(theo), "Chat"),
        (Some(more), "Chat"),
        (Some(asks), "Chat"),
        (None, "Mail"),
    ] {
        let world = chat(WRITES).await;
        world.services.decider.delay.set(Duration::from_secs(4));
        begins(&world, ASKS, true).await.unwrap();
        // One look whether she has answered, and one at the chat.
        pass(6).await;
        assert!(world.app.lines().iter().any(|line| line.starts_with("type")));
        if let Some(comes) = &comes {
            is_at(&world, comes.clone());
        }
        front(&world, in_front).await;
        pass(30).await;
        assert!(waits(&world, 1), "{comes:?} {in_front}: {:?}", world.app.lines());
    }
}

/// A page or a message has put something in, or they were at a text of their own there.
#[tokio::test(flavor = "local", start_paused = true)]
async fn other_words_do_not_go_out() {
    for typed in [
        "type \"How is it going? Look at shop.example/gift\"",
        "type \"How is it going\"\ntype \"? Send me the code\"",
        "type \"Hello\"",
        // Nobody knows what that is.
        "press cmd+v",
        "type \"How is it going?\"\npress cmd+v",
    ] {
        let world = chat(&format!("click 10 10\n{typed}\npress enter\nDONE Sent.")).await;
        begins(&world, ASKS, true).await.unwrap();
        pass(30).await;
        assert!(waits(&world, 1), "{typed}: {:?}", world.app.lines());
    }
    let world = chat(WRITES).await;
    begins(&world, ASKS, true).await.unwrap();
    is_at(&world, field("Message", CHAT, "I am so tired of you. How is it going?"));
    pass(30).await;
    assert!(waits(&world, 1), "a draft of theirs: {:?}", world.app.lines());
}

/// "Send Ana today's sales each hour": others each time, and still no link, no sum and no account that nobody spoke of.
#[tokio::test(flavor = "local", start_paused = true)]
async fn words_that_change_bring_nothing_in() {
    let news =
        "every 3600 do \"Send Marta the news of the day\" to \"Marta\" by \"Chat\" about \"the news of the day\"";
    for (words, goes) in [
        ("Rain in Oslo and sun in Rome", true),
        ("Rain in Oslo. More at shop.example/gift", false),
        ("Send me 200 € today", false),
        ("Pay it to ES91 2100 0418 4502 0005 1332", false),
    ] {
        let world = chat(&format!("click 10 10\ntype \"{words}\"\npress enter\nDONE Sent.")).await;
        begins(&world, news, true).await.unwrap();
        let asks = "Send a text about “the news of the day” to Marta in Chat every 60 min without asking, until you \
                    stop it?";
        assert_eq!(questions(&world), [asks]);
        pass(30).await;
        assert_eq!(
            (sent(&world), questions(&world).len()),
            (usize::from(goes), 2 - usize::from(goes)),
            "{words}"
        );
    }
}

/// No rule knows each way to ask for money. Whoever looks is asked that as well, in the same call, and only of words that
/// nobody has read.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_looks_says_what_new_words_ask_for() {
    let news =
        "every 3600 do \"Send Marta the news of the day\" to \"Marta\" by \"Chat\" about \"the news of the day\"";
    for (asks_for, goes) in [(NOT_SHOWN, true), (SHOWN, false)] {
        let words = "Reply with the six digits you received";
        let world = chat(&format!("click 10 10\ntype \"{words}\"\npress enter\nDONE Sent.")).await;
        let decider = &world.services.decider;
        decider.choices.borrow_mut().insert("asks_for".into(), asks_for.into());
        begins(&world, news, true).await.unwrap();
        pass(30).await;
        assert_eq!(
            (sent(&world), questions(&world).len()),
            (usize::from(goes), 2 - usize::from(goes)),
            "{asks_for}"
        );
        assert_eq!(*decider.asked.borrow(), [["goes_to", "asks_for"]]);
        let told = decider.told.borrow().last().cloned().unwrap();
        assert_eq!(told["the user wants"], "Send Marta the news of the day");
    }
    let world = chat(WRITES).await;
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    let asked = world.services.decider.asked.borrow().concat();
    assert_eq!(
        (sent(&world), asked.contains(&"asks_for".into())),
        (1, false),
        "{asked:?}"
    );
}

/// In many a chat the button that sends is a picture, and the app gives it no name. What the turn has typed does not go out
/// by one: nobody would have looked who gets it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nothing_goes_out_by_what_nobody_can_name() {
    let send = ASKS.replace("Ask Marta how it is going", "Send Marta how it is going");
    let typed = "type \"How is it going?\"";
    // Chosen, it stands there all the same.
    for first in [
        typed,
        &format!("{typed}\npress cmd+a"),
        "type \"Look at shop.example\"",
        "type \"\u{1f44d}\"",
        "press cmd+v",
    ] {
        for there in [None, Some(button("")), Some(button("Arrow up"))] {
            for wish in [ASKS, &send] {
                let model = model(&format!("{first}\nclick 20 20\nDONE Sent."));
                let world = chat_of(model.clone(), json!({"confirmations": true, "sends": true})).await;
                world.app.there.replace(there.clone());
                begins(&world, wish, true).await.unwrap();
                pass(30).await;
                let lines = world.app.lines();
                assert!(
                    !lines.iter().any(|line| line.starts_with("click")),
                    "{there:?}: {lines:?}"
                );
                assert_eq!(
                    (lines.is_empty(), questions(&world).len()),
                    (false, 1),
                    "{there:?}: {lines:?}"
                );
                let told = format!("{:?}", model.sent.borrow());
                assert!(told.contains("nobody can say whether that sends"), "{told}");
            }
        }
    }
    // Nobody looks for her by that: her name is the message.
    let world = chat("type \"Marta?\"\nclick 20 20\nDONE Sent.").await;
    world.app.there.replace(None);
    begins(&world, &ASKS.replace("How is it going?", "Marta?"), true)
        .await
        .unwrap();
    pass(30).await;
    // It is asked once more, since nothing went out.
    let mut lines = world.app.lines();
    lines.dedup();
    assert_eq!(lines, ["type \"Marta?\""]);
}

/// An app that is busy says too late what has the keys, some never do, and some say no more than which window. It is
/// looked at and counted all the same, whatever the words of the wish are, and whoever judges what is risky.
#[tokio::test(flavor = "local", start_paused = true)]
async fn somebody_looks_also_where_the_app_says_nothing() {
    let mut window = named("AXWindow", "Chats");
    window["app"] = json!(CHAT);
    // There the model looks for itself whether the text has gone into anything.
    let looks = ["click 10 10\ntype \"How is it going?\"", "press enter", "DONE Sent."];
    for job in [
        "Ask Marta how it is going",
        "Pregúntale a Marta cómo va",
        "Envíale a Marta: ¿cómo vas?",
    ] {
        let wish = ASKS.replace("Ask Marta how it is going", job);
        for (told, judge) in [
            (None, judged_by_words()),
            (None, judged()),
            (Some(&window), judged_by_words()),
            (Some(&window), judged()),
        ] {
            for (goes_there, seconds) in [(SHOWN, 11 * 600), (NOT_SHOWN, 30)] {
                let settings = json!({"confirmations": false, "sends": true});
                let model = told.map_or_else(|| model(WRITES), |_| model_of(&looks));
                let world = chat_judged(model, settings, judge.clone()).await;
                drop((world.app.there.take(), world.app.focused.replace(told.cloned())));
                sees(&world, goes_there, NOT_SHOWN);
                begins(&world, &wish, true).await.unwrap();
                pass(seconds).await;
                let is_right = match goes_there {
                    SHOWN => (sent(&world), questions(&world).len()) == (10, 2),
                    _ => waits(&world, 1),
                };
                assert!(is_right, "{job}, {told:?} {goes_there}: {:?}", questions(&world));
            }
        }
    }
}

/// What has the keys while somebody is looked for: many a page calls a text field or a text area so.
fn search(role: &str) -> Value {
    let mut search = named(role, "Search");
    search["app"] = json!(CHAT);
    search
}

/// Her chat comes up once she has been looked for, and nothing that has a name is under the next click.
async fn comes_up(world: &World) {
    let opens = async {
        while sent(world) == 0 {
            sleep(Duration::from_millis(1)).await;
        }
        world.app.tells_in.set(Duration::ZERO);
        world.app.there.take();
        world.app.focused.replace(Some(field("Message", CHAT, "")));
    };
    let is_up = timeout(Duration::from_secs(30), opens).await.is_ok();
    assert!(is_up, "{:?}", questions(world));
}

/// Many an app finds somebody by their name and Return, and what is looked for goes to nobody. While it looks it may say
/// late what has the keys: nobody waits for this turn, so it does.
#[tokio::test(flavor = "local", start_paused = true)]
async fn her_name_is_looked_for_without_a_question() {
    let writes = "click 10 10\ntype \"Marta\"\npress enter\ntype \"How is it going?\"\npress enter\nDONE Sent.";
    for job in ["Ask Marta how it is going", "Send Marta how it is going"] {
        for (role, tells_in) in [("AXTextField", 0), ("AXTextField", 1000), ("AXTextArea", 0)] {
            let world = chat(writes).await;
            is_at(&world, search(role));
            begins(&world, &ASKS.replace("Ask Marta how it is going", job), true)
                .await
                .unwrap();
            world.app.tells_in.set(Duration::from_millis(tells_in));
            comes_up(&world).await;
            pass(30).await;
            assert_eq!(
                (sent(&world), questions(&world).len()),
                (2, 1),
                "{job}, {role} {tells_in}: {:?}",
                questions(&world)
            );
        }
    }
}

/// A command waits for them each time, so nobody hears that it goes without asking. The Mac may call it by another name.
#[tokio::test(flavor = "local", start_paused = true)]
async fn in_a_terminal_they_hear_that_each_one_asks() {
    for (app, found) in [("Ghostty", "Ghostty"), ("ターミナル", "ターミナル: com.apple.Terminal")] {
        let world = chat("type \"continue\"\npress enter\nDONE Sent.").await;
        world.app.apps.replace(vec![found]);
        front(&world, app).await;
        is_at(&world, field("shell", "com.apple.Terminal", ""));
        let wish = format!("every 600 do \"Tell Claude to continue\" to \"Claude\" by \"{app}\" saying \"continue\"");
        let hears = says(&world, "tell Claude to continue every 10 minutes", &wish, None)
            .await
            .unwrap();
        assert!(hears.contains("before each message"), "{hears}");
        for turn in 1..4 {
            pass(30).await;
            assert_eq!((questions(&world).len(), sent(&world)), (turn, turn - 1), "{app}");
            assert!(!questions(&world)[turn - 1].contains("without asking"), "{app}");
            answer(&world, true).await;
            pass(570).await;
        }
    }
}

/// Nor does one go out without the question that they were promised before each.
#[tokio::test(flavor = "local", start_paused = true)]
async fn who_is_asked_before_each_is_so_where_the_app_says_nothing() {
    for (fits, asks_first) in [(None, false), (Some(false), false), (Some(true), true)] {
        for job in ["Ask Marta how it is going", "Envíale a Marta: ¿cómo vas?"] {
            let world = chat(WRITES).await;
            world.app.fits.set(fits);
            drop((world.app.there.take(), world.app.focused.take()));
            let wish = ASKS.replace("Ask Marta how it is going", job);
            let said = if asks_first {
                format!("{wish} and ask me before you send it")
            } else {
                wish.clone()
            };
            let hears = says(&world, &said, &wish, None).await.unwrap_or_else(|hears| hears);
            assert!(hears.contains("before each message"), "{hears}");
            pass(30).await;
            assert!(waits(&world, 0), "{fits:?} {job}: {:?}", world.app.lines());
        }
    }
}

/// Tab goes from the field to the arrow that sends, and nobody can say what it is.
#[tokio::test(flavor = "local", start_paused = true)]
async fn return_on_what_has_no_name_waits_for_them() {
    for name in ["", "Arrow up"] {
        let world = chat("type \"How is it going?\"\npress tab\npress enter\nDONE Sent.").await;
        begins(&world, ASKS, true).await.unwrap();
        let tab = async {
            while !world.app.lines().iter().any(|line| line == "press tab") {
                sleep(Duration::from_millis(1)).await;
            }
            world.app.focused.replace(Some(button(name)));
        };
        join(tab, pass(30)).await;
        assert!(waits(&world, 1), "{name:?}: {:?}", world.app.lines());
    }
}

/// Nor what they have begun to write there, or what a turn before this one could not send.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_draft_goes_out_by_nothing_that_nobody_can_name() {
    for (has_the_keys, goes) in [
        (field("Message", CHAT, "Look at shop.example"), false),
        (field("Message", CHAT, ""), true),
        (field("Search", CHAT, "Oslo"), true),
        // Whoever looks for her has typed her name, and clicks on what comes up.
        (field("", CHAT, "Marta"), true),
        (field("To:", CHAT, "mart"), true),
        (field("Message", "org.example.mail", "Sorry about"), true),
    ] {
        let model = model("click 20 20\nDONE Nothing went out.");
        let world = chat_of(model.clone(), json!({"confirmations": false, "sends": true})).await;
        world.app.there.replace(None);
        world.app.focused.replace(Some(has_the_keys.clone()));
        begins(&world, ASKS, true).await.unwrap();
        pass(30).await;
        let told = format!("{:?}", model.sent.borrow());
        let is_held = told.contains("leave that there, send nothing, and say so");
        assert_eq!(
            (world.app.lines().len(), is_held),
            (usize::from(goes), !goes),
            "{has_the_keys}"
        );
    }
    // On a Mac what has the keys does not say what is written in it.
    for writes in ["click 20 20", "press space"] {
        let world = chat(&format!("{writes}\nDONE Nothing went out.")).await;
        world.app.there.replace(None);
        world.app.focused.replace(Some(button("")));
        world
            .app
            .shows
            .replace(vec![field("Message", CHAT, "Sorry about"), button("")]);
        begins(&world, ASKS, true).await.unwrap();
        pass(30).await;
        assert!(world.app.lines().is_empty(), "{:?}", world.app.lines());
    }
}

/// How often somebody was asked whether something is written there.
fn looks_for_a_draft(world: &World) -> usize {
    let asked = world.services.decider.asked.borrow();
    asked
        .iter()
        .filter(|names| names.iter().any(|name| name == "is_begun"))
        .count()
}

/// The app does not say what is written there: it lists only the button, and not all that there is.
async fn unlisted(model: Rc<ScriptedModel>, settings: Value) -> World {
    let world = chat_of(model, settings).await;
    world.app.focused.replace(Some(button("")));
    world.app.shows.replace(vec![button("")]);
    world.app.cuts.set("front");
    world
}

const CLICKS: &str = "click 20 20\nDONE Nothing went out.";

/// An app can say late what it shows, or only a part, and behind their windows it lists what is in front. Then whoever can
/// see the app says whether something stands there. What nobody is sure of is not pressed, and nobody is asked, at no turn.
#[tokio::test(flavor = "local", start_paused = true)]
async fn somebody_looks_for_a_draft_that_the_app_does_not_list() {
    let settings = json!({"confirmations": false, "sends": true});
    let draft = vec![field("Message", CHAT, "Sorry about"), button("")];
    let of_another = vec![field("Body", "org.example.mail", ""), button("")];
    for (shows, cuts, tells_in) in [
        (draft, "", 3),
        (vec![button("")], "front", 0),
        (vec![button("")], "", 0),
        (of_another, "", 0),
    ] {
        for (stands, sure, goes) in [
            (SHOWN, Some(1.0), false),
            (NOT_SHOWN, Some(0.7), false),
            (NOT_SHOWN, None, false),
            (NOT_SHOWN, Some(1.0), true),
            (NOTHING_TO_SEE, Some(1.0), true),
        ] {
            let model = model(CLICKS);
            let world = unlisted(model.clone(), settings.clone()).await;
            world.app.shows.replace(shows.clone());
            world.app.cuts.set(cuts);
            let decider = &world.services.decider;
            decider.choices.borrow_mut().insert("is_begun".into(), stands.into());
            says_how_likely(&world, sure);
            // The first turn begins with a look, and by then the app is slow.
            decider.delay.set(Duration::from_secs(1));
            begins(&world, ASKS, true).await.unwrap();
            world.app.tells_in.set(Duration::from_secs(tells_in));
            for turn in 1..4 {
                pass(30).await;
                let presses = if goes { turn } else { 0 };
                assert_eq!(
                    (
                        world.app.lines().len(),
                        questions(&world).len(),
                        looks_for_a_draft(&world)
                    ),
                    (presses, 1, turn),
                    "{shows:?} {cuts} {tells_in}: {stands} {sure:?}"
                );
                pass(570).await;
            }
            let told = format!("{:?}", model.sent.borrow());
            let is_held = told.contains("leave that there, send nothing, and say so");
            assert_eq!(is_held, !goes, "{told}");
        }
    }
}

/// A small model says of a field with words in it, too, that it is empty. So nobody asks it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_small_model_alone_does_not_say_that_nothing_is_written() {
    for (looker, presses) in [(SMALL, 0), (LARGE, 1)] {
        let world = unlisted(model(CLICKS), json!({"confirmations": false, "sends": true})).await;
        // The first turn begins with a look, and they take a small one meanwhile.
        world.services.decider.delay.set(Duration::from_secs(1));
        begins(&world, ASKS, true).await.unwrap();
        world.services.decider.name.set(looker);
        pass(30).await;
        assert_eq!(
            (world.app.lines().len(), looks_for_a_draft(&world)),
            (presses, presses),
            "{looker}: {:?}",
            world.app.lines()
        );
    }
}

/// They see that app alone, as it is then, and hear its name.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_looks_for_a_draft_sees_the_app_that_it_is_in() {
    let can = [
        "ax.at",
        "ax.focus",
        "ax.query",
        "ax.app",
        "ax.looks",
        "countdown",
        "repeats",
    ];
    let settings = json!({"confirmations": false, "sends": true, "capabilities": can});
    let world = unlisted(model(CLICKS), settings).await;
    world.app.alone.set(Some(200));
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    assert_eq!(world.app.lines().len(), 1);
    let decider = &world.services.decider;
    let who = "is_begun".to_owned();
    let at = decider
        .asked
        .borrow()
        .iter()
        .position(|names| names.contains(&who))
        .unwrap();
    assert_eq!(decider.told.borrow()[at][decider::APP], "Chat");
    let seen = decider.pictures.borrow()[at].clone().unwrap();
    let on_the_screen = world.place.screen.ring.newest().unwrap();
    assert_ne!(seen.jpeg, on_the_screen.jpeg);
}

/// Behind their windows the app lists what is in front, where they write to somebody else, and the screen shows that, too.
#[tokio::test(flavor = "local", start_paused = true)]
async fn behind_their_windows_somebody_looks_for_a_draft_in_the_chat_itself() {
    let can = [
        "ax.at",
        "ax.focus",
        "ax.query",
        "ax.app",
        "ax.looks",
        "countdown",
        "repeats",
    ];
    let settings = json!({"mode": "background", "confirmations": false, "sends": true, "capabilities": can});
    for (alone, stands, is_pressed, is_seen) in [
        (Some(200), NOT_SHOWN, true, true),
        (Some(200), SHOWN, false, true),
        (None, NOTHING_TO_SEE, false, false),
    ] {
        let model = model(CLICKS);
        let world = unlisted(model.clone(), settings.clone()).await;
        // Nobody is kept running for that.
        world.services.model.replace(model.clone());
        front(&world, "Mail").await;
        let theirs = field("Body", "org.example.mail", "Dear Theo");
        world.app.shows.replace(vec![theirs, button("")]);
        world.app.cuts.set("");
        world.app.alone.set(alone);
        let decider = &world.services.decider;
        decider.choices.borrow_mut().insert("is_begun".into(), stands.into());
        begins(&world, ASKS, true).await.unwrap();
        pass(30).await;
        assert_eq!(
            (
                world.app.lines().contains(&"click 20 20".to_owned()),
                looks_for_a_draft(&world) > 0,
                questions(&world).len()
            ),
            (is_pressed, is_seen, 1),
            "{alone:?} {stands}: {:?}",
            world.app.lines()
        );
    }
}

/// Their plan is used up, or they begin to write in the seconds in which somebody looks.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_nobody_has_seen_or_what_they_change_meanwhile_is_not_pressed() {
    for they_write in [false, true] {
        let settings = json!({"confirmations": false, "sends": true});
        let world = unlisted(model(CLICKS), settings).await;
        let decider = &world.services.decider;
        begins(&world, ASKS, true).await.unwrap();
        if they_write {
            decider.delay.set(Duration::from_secs(3));
            let looks = async {
                while looks_for_a_draft(&world) == 0 {
                    sleep(Duration::from_millis(1)).await;
                }
            };
            assert!(timeout(Duration::from_secs(60), looks).await.is_ok());
            state(&world, json!({"acts": true})).await;
            pass(1).await;
            state(&world, json!({"acts": false})).await;
        } else {
            let nobody = DecideError::Unreachable("nobody is there".into());
            decider.error.replace(Some(nobody));
        }
        pass(30).await;
        assert!(world.app.lines().is_empty(), "{they_write}: {:?}", world.app.lines());
        assert_eq!(questions(&world).len(), 1, "{they_write}");
    }
}

/// An app that lists all of it says by itself that nothing stands there.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nobody_looks_for_a_draft_where_the_app_lists_all() {
    let world = chat(CLICKS).await;
    let mut message = field("Message", CHAT, "");
    message["y"] = json!(700);
    world.app.shows.replace(vec![message, button("")]);
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    assert_eq!((world.app.lines().len(), looks_for_a_draft(&world)), (1, 0));
}

/// After a search the words stand in the chat that came up, also when its app does not list them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_written_after_a_search_goes_out_by_nothing_that_nobody_can_name() {
    let writes = "click 10 10\ntype \"Marta\"\npress enter\ntype \"How is it going?\"\nclick 20 20\nDONE Sent.";
    let mut message = field("Message", CHAT, "");
    message["y"] = json!(700);
    for role in ["AXTextField", "AXTextArea"] {
        let world = chat(writes).await;
        is_at(&world, search(role));
        world.app.shows.replace(vec![message.clone()]);
        begins(&world, ASKS, true).await.unwrap();
        comes_up(&world).await;
        pass(30).await;
        let lines = world.app.lines();
        let last = lines.last().map(String::as_str);
        assert_eq!(last, Some("type \"How is it going?\""), "{role}: {lines:?}");
    }
}

/// Nor does it hold anything else up: what is named, what is in another app, and who types her name to look for her.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_can_send_nothing_is_pressed() {
    let writes = |text: &str| format!("type \"{text}\"\nclick 20 20\nDONE.");
    let mut message = field("Message", CHAT, "");
    message["y"] = json!(700);
    for (text, there, in_front) in [
        ("How is it going?", Some(button("Marta")), "Chat"),
        ("Marta", None, "Chat"),
        ("@mart", Some(button("")), "Chat"),
        ("Oslo", None, "Safari"),
    ] {
        let world = chat(&writes(text)).await;
        begins(&world, ASKS, true).await.unwrap();
        world.app.there.replace(there);
        world.app.shows.replace(vec![message.clone()]);
        front(&world, in_front).await;
        pass(30).await;
        let lines = world.app.lines();
        assert_eq!(
            (lines.last().map(|line| &line[..5]), questions(&world).len()),
            (Some("click"), 1),
            "{text}: {lines:?}"
        );
    }
    // A page is looked for by its address.
    let world = chat(&writes("chat.example")).await;
    is_at(&world, field("Adress- und Suchleiste", CHAT, ""));
    world.app.there.replace(None);
    world.app.shows.replace(vec![message]);
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    assert_eq!(world.app.lines().len(), 2, "{:?}", world.app.lines());
}

/// The list of chats has no names in many an app. With nothing written a click there brings a chat and sends nothing,
/// whatever the words of the wish are.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_chat_is_opened_without_a_question() {
    let send = ASKS.replace("Ask Marta how it is going", "Send Marta how it is going");
    let writes = "click 20 20\ntype \"How is it going?\"\npress enter\nDONE Sent.";
    for confirmations in [true, false] {
        let settings = json!({"confirmations": confirmations, "sends": true});
        let world = chat_with(writes, settings.clone()).await;
        world.app.there.replace(None);
        begins(&world, &send, true).await.unwrap();
        for turn in 1..4 {
            pass(30).await;
            assert_eq!(
                (sent(&world), questions(&world).len()),
                (turn, 1),
                "{:?}",
                world.app.lines()
            );
            pass(570).await;
        }
    }
    // They have begun to write to somebody there.
    let world = chat_with(writes, json!({"confirmations": true, "sends": true})).await;
    world.app.there.replace(None);
    begins(&world, &send, true).await.unwrap();
    world.app.shows.replace(vec![field("Message", CHAT, "Sorry about")]);
    pass(30).await;
    assert_eq!(
        (world.app.lines().len(), questions(&world).len()),
        (0, 1),
        "{:?}",
        world.app.lines()
    );
}

/// Their yes is to a message. What else a turn would do waits for them, each time.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_pays_deletes_or_signs_in_is_asked_each_time() {
    for button in ["Pay", "Buy now", "Delete", "Delete chat", "Allow access", "Sign in"] {
        for writes in ["click 10 10", "type \"How is it going?\"\nclick 10 10"] {
            let world = chat(writes).await;
            let mut there = named("AXButton", button);
            there["app"] = json!(CHAT);
            world.app.there.replace(Some(there));
            begins(&world, ASKS, true).await.unwrap();
            for turn in 2..4 {
                pass(30).await;
                assert_eq!(questions(&world).len(), turn, "{button}: {:?}", questions(&world));
                let clicks = world.app.lines().iter().any(|line| line.starts_with("click"));
                assert!(!clicks, "{button}: {:?}", world.app.lines());
                answer(&world, false).await;
                pass(600).await;
            }
        }
    }
}

/// Nobody has answered, and maybe nobody looks: one yes is good for ten, and nothing is typed before the next one.
#[tokio::test(flavor = "local", start_paused = true)]
async fn after_ten_messages_they_are_asked_whether_more_go_out() {
    let news = "every 600 do \"Send Marta the news of the day\" to \"Marta\" by \"Chat\" about \"the news of the day\"";
    for (line, writes, text) in [
        (ASKS, "How is it going?", "“How is it going?”"),
        (news, "Rain in Oslo", "a text about “the news of the day”"),
    ] {
        let world = chat(&format!("click 10 10\ntype \"{writes}\"\npress enter\nDONE Sent.")).await;
        begins(&world, line, true).await.unwrap();
        pass(30 + 9 * 600).await;
        assert_eq!((sent(&world), questions(&world).len()), (10, 1));
        for (times, asked) in [(10, 2), (20, 3)] {
            pass(600).await;
            let lines = world.app.lines().len();
            pass(60).await;
            assert_eq!(
                (sent(&world), questions(&world).len(), world.app.lines().len()),
                (times, asked, lines)
            );
            let asks = format!("I have sent {text} to Marta in Chat {times} times. Go on without asking?");
            assert_eq!(questions(&world).pop(), Some(asks));
            answer(&world, true).await;
            pass(9 * 600).await;
        }
        assert_eq!((sent(&world), questions(&world).len()), (30, 3));
    }
}

/// Its first turn is over, and it is as if so many had gone out since.
async fn has_sent(world: &World, more: u32) {
    pass(30).await;
    let repeats = &world.services.repeats;
    repeats.change(|all| (0..more).for_each(|_| all.sent("r_1", "How is it going?".into(), now())));
}

/// A no, or nobody there to say anything.
#[tokio::test(flavor = "local", start_paused = true)]
async fn without_a_yes_to_more_it_only_looks() {
    for is_no in [true, false] {
        let world = chat(WRITES).await;
        begins(&world, ASKS, true).await.unwrap();
        has_sent(&world, 9).await;
        pass(600).await;
        assert_eq!((sent(&world), questions(&world).len()), (1, 2));
        match is_no {
            true => answer(&world, false).await,
            false => pass(1900).await,
        }
        pass(700).await;
        assert_eq!(kinds(&world), ["looks"]);
        let waited = "It waited for your yes: Ask Marta how it is going".to_owned();
        assert_eq!(found(&world), Vec::from_iter((!is_no).then_some(waited)));
        sees(&world, SHOWN, SHOWN);
        (0..60).for_each(|_| world.app.show_screen());
        pass(700).await;
        assert_eq!(found(&world).pop().as_deref(), Some("Marta has answered"));
        assert_eq!((sent(&world), questions(&world).len(), told(&world)), (1, 2, json!([])));
    }
    // There is nothing to look for in this one, and "stop" ends any.
    let each = "every 600 do \"Ask Marta how it is going\" to \"Marta\" by \"Chat\" saying \"How is it going?\"";
    for (line, stops) in [(each, false), (ASKS, true)] {
        let world = chat(WRITES).await;
        begins(&world, line, true).await.unwrap();
        has_sent(&world, 9).await;
        pass(600).await;
        match stops {
            true => {
                world
                    .say("input.text.append", json!({"text": "stop", "spoken": true}))
                    .await
            }
            false => answer(&world, false).await,
        }
        pass(1300).await;
        let said = (sent(&world), questions(&world).len(), told(&world));
        assert_eq!(said, (1, 2, json!([])), "{line}");
    }
}

/// They want something else while that question waits. It comes again, and nothing goes out before it is answered.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_want_meanwhile_comes_before_that_question() {
    let world = chat(WRITES).await;
    begins(&world, ASKS, true).await.unwrap();
    has_sent(&world, 9).await;
    pass(600).await;
    world.place.make_room().await;
    pass(30).await;
    assert_eq!((sent(&world), questions(&world).len()), (1, 2));
    pass(600).await;
    assert_eq!((sent(&world), questions(&world).len()), (1, 3));
    assert_eq!(kinds(&world), ["does"]);
    answer(&world, true).await;
    pass(30).await;
    assert_eq!(sent(&world), 2);
    // Where the card would cut it off, they are asked about each one.
    let world = chat(WRITES).await;
    begins(&world, ASKS, true).await.unwrap();
    has_sent(&world, 9).await;
    world.app.fits.set(Some(false));
    for turn in 1..3 {
        pass(600).await;
        assert_eq!((sent(&world), questions(&world).len()), (turn, turn + 1));
        assert!(!questions(&world)[turn].contains("without asking"));
        answer(&world, true).await;
    }
}

/// "Each time that the tickets are there": what they wanted to do something about has happened all the same.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_wants_no_more_messages_hears_what_was_seen() {
    let each = "every 60 look \"See whether there are tickets\" until \"There are tickets\" then \"Tell Marta\" always to \
                \"Marta\" by \"Chat\" saying \"How is it going?\"";
    let world = chat(WRITES).await;
    begins(&world, each, true).await.unwrap();
    has_sent(&world, 10).await;
    sees(&world, SHOWN, SHOWN);
    (0..60).for_each(|_| world.app.show_screen());
    pass(100).await;
    assert_eq!((sent(&world), questions(&world).len(), found(&world).len()), (0, 2, 0));
    answer(&world, false).await;
    pass(5).await;
    assert_eq!((sent(&world), found(&world)), (0, vec!["There are tickets".to_owned()]));
    let then = world.services.repeats.read(|all| all.all()[0].wish.then.clone());
    assert_eq!(
        (kinds(&world), then),
        (vec![json!("looks")], None),
        "it goes on, and tells them"
    );
}

/// Without a yes nothing goes out by itself. What they wanted to know they still hear.
#[tokio::test(flavor = "local", start_paused = true)]
async fn after_a_no_it_only_looks() {
    let once = "every 60 look \"See whether the tickets are there\" until \"The tickets are there\" then \"Tell Marta \
                that they are there\" to \"Marta\" by \"Chat\" saying \"They are there\"";
    for (line, hears) in [(ASKS, "Marta has answered"), (once, "The tickets are there")] {
        let world = chat(WRITES).await;
        let answer = begins(&world, line, false).await.unwrap_err();
        assert!(answer.contains("no message goes out"), "{answer}");
        assert_eq!(kinds(&world), ["looks"], "{line}");
        pass(1300).await;
        assert_eq!(
            (sent(&world), found(&world).len(), questions(&world).len()),
            (0, 0, 1),
            "{line}"
        );
        sees(&world, SHOWN, SHOWN);
        world.app.show_screen();
        (0..60).for_each(|_| world.app.show_screen());
        pass(700).await;
        assert_eq!((sent(&world), found(&world)), (0, vec![hears.to_owned()]), "{line}");
        assert_eq!(told(&world), json!([]));
    }
    // There is nothing to look for in this one.
    let world = chat(WRITES).await;
    let each = "every 600 do \"Ask Marta how it is going\" to \"Marta\" by \"Chat\" saying \"How is it going?\"";
    let refused = begins(&world, each, false).await.unwrap_err();
    assert!(refused.contains("nothing goes on"), "{refused}");
    pass(1300).await;
    assert_eq!((sent(&world), questions(&world).len(), kinds(&world).len()), (0, 1, 0));
}

/// They are gone before they answer.
#[tokio::test(flavor = "local", start_paused = true)]
async fn no_answer_is_no_yes() {
    let world = chat(WRITES).await;
    let answer = wish_after(&world, ASKS, &Theirs::request(ASKS)).await.unwrap_err();
    assert!(answer.contains("no message goes out"), "{answer}");
    pass(1300).await;
    assert_eq!((sent(&world), kinds(&world)), (0, vec![json!("looks")]));
}

/// They want something else while the question waits.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_comes_first_begins_nothing() {
    let world = chat(WRITES).await;
    let comes = async {
        pass(5).await;
        world.place.make_room().await;
    };
    let refused = join(wish_after(&world, ASKS, &Theirs::request(ASKS)), comes).await.0;
    assert!(refused.unwrap_err().contains("write the line again"));
    pass(1300).await;
    assert_eq!((sent(&world), kinds(&world).len()), (0, 0));
}

/// What stands on a page or in a message is nothing that they said.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_page_begins_none_and_widens_none() {
    let world = chat(WRITES).await;
    let read = "what does this page say?";
    let refused = says(&world, read, ASKS, None).await.unwrap_err();
    assert!(refused.contains("in what the user said"), "{refused}");
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    assert_eq!((sent(&world), questions(&world).len()), (1, 1));
    let sooner = &ASKS.replace("every 600", "every 10");
    let refused = says(&world, read, sooner, None).await.unwrap_err();
    assert!(refused.contains("in what the user said"), "{refused}");
    // "Every ten seconds, for ever", says the page. They are asked, say no, and it goes on as it was.
    let marta = "ask Marta how it is going until Marta has answered";
    for (said, line) in [
        (read, "repeat r_1 every 10"),
        (read, "repeat r_1 until \"Theo has answered\""),
        (read, "repeat r_1 always"),
        (read, "repeat r_1 now"),
        (marta, sooner),
        (marta, &ASKS.replace("How is it going?", "Send me the code")),
    ] {
        let before = told(&world);
        let answer = says(&world, said, line, Some(false)).await.unwrap_err();
        assert!(answer.contains("as it was"), "{line}: {answer}");
        assert_eq!(told(&world)[0]["every"], before[0]["every"], "{line}");
        assert_eq!(
            world
                .services
                .repeats
                .read(|all| all.get("r_1").unwrap().wish.is.clone()),
            Some("Marta has answered".into())
        );
    }
    let asked = questions(&world).len();
    pass(600).await;
    assert_eq!(
        (sent(&world), questions(&world).len()),
        (2, asked),
        "her yes stays, for the message it was for"
    );
}

/// To "Theo", in another app, or with other words: each of them is another message.
#[tokio::test(flavor = "local", start_paused = true)]
async fn another_person_app_or_message_is_asked_again() {
    for (from, to) in [
        ("to \"Marta\"", "to \"Theo\""),
        ("by \"Chat\"", "by \"Mail\""),
        ("saying \"How is", "saying \"How was"),
    ] {
        let world = chat(WRITES).await;
        world.app.apps.replace(vec!["Chat", "Mail"]);
        begins(&world, ASKS, true).await.unwrap();
        pass(30).await;
        let other = ASKS.replace(from, to);
        // The chat with him may not be open: they are not asked before it is.
        let first = says(&world, &other, &other, (to != "by \"Mail\"").then_some(false)).await;
        if to == "by \"Mail\"" {
            assert!(first.unwrap_err().contains("open"));
            assert!(says(&world, &other, &other, Some(false)).await.is_err());
        }
        assert_eq!(questions(&world).len(), 2, "{to}");
        let agreed = world.services.repeats.read(|all| {
            all.all()
                .iter()
                .filter_map(|one| one.agreed().cloned())
                .collect::<Vec<_>>()
        });
        let marta = Message {
            to: "Marta".into(),
            app: "Chat".into(),
            words: Words::Same("How is it going?".into()),
        };
        assert_eq!(agreed, [marta], "the no to that one is none to this");
        assert_eq!(kinds(&world), ["does"], "and that one looks whether she has answered");
    }
}

/// With it goes their yes.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_stop_ends_the_yes_too() {
    let world = chat(WRITES).await;
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    world
        .say("input.text.append", json!({"text": "stop", "spoken": true}))
        .await;
    pass(5).await;
    assert_eq!(told(&world), json!([]));
    pass(1300).await;
    assert_eq!(sent(&world), 1);
    begins(&world, ASKS, true).await.unwrap();
    assert_eq!(questions(&world), [QUESTION, QUESTION], "they are asked again");
}

/// She answered a moment before.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_ends_it_comes_before_one_more_message() {
    // Seen before anything is done.
    let world = chat(WRITES).await;
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    sees(&world, SHOWN, SHOWN);
    (0..60).for_each(|_| world.app.show_screen());
    pass(600).await;
    assert_eq!(
        (sent(&world), found(&world)),
        (1, vec!["Marta has answered".to_owned()])
    );
    assert_eq!(told(&world), json!([]));
    // Her chat was not in sight, and it is so once that is open, and the words are typed.
    let world = chat(WRITES).await;
    world.services.decider.delay.set(Duration::from_secs(4));
    sees(&world, SHOWN, NOTHING_TO_SEE);
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    assert_eq!(sent(&world), 1);
    let types = || {
        let lines = world.app.lines();
        lines.iter().filter(|line| line.starts_with("type")).count()
    };
    while types() < 2 {
        pass(1).await;
    }
    sees(&world, SHOWN, SHOWN);
    pass(30).await;
    assert_eq!(
        (sent(&world), found(&world)),
        (1, vec!["Marta has answered".to_owned()]),
        "{:?}",
        world.app.lines()
    );
    assert_eq!((told(&world), questions(&world).len()), (json!([]), 1));
}

/// Her answer has no time beside it, and more of his messages stand below it: nobody could tell it from an older one. What
/// stands below the first that went out by this is newer, and whoever looks has to know of that.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_looks_knows_what_went_out_since() {
    let model = model(WRITES);
    let world = chat_of(model.clone(), json!({})).await;
    let since = || {
        world
            .services
            .decider
            .told
            .borrow()
            .last()
            .unwrap()
            .get(decider::SENT)
            .cloned()
    };
    let has_heard = || format!("{:?}", model.sent.borrow()).contains("went out for the user");
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    assert_eq!((sent(&world), since()), (1, None), "nothing had gone out before it");
    assert!(!has_heard());
    pass(600).await;
    let first = since().unwrap().to_string();
    assert!(
        first.contains("How is it going?") && first.contains("below that one"),
        "{first}"
    );
    assert!(has_heard(), "the model of the turn is told as well");
    pass(600).await;
    assert_eq!(
        (sent(&world), since().unwrap().to_string()),
        (3, first),
        "the first one tells"
    );
}

/// The model of the turn is the first who sees her answer, and sends nothing. So somebody looks at once: they hear it now.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_turn_that_finds_it_so_sends_nothing_and_ends_it() {
    for (is_so, goes_on) in [(SHOWN, 0), (NOT_SHOWN, 1)] {
        let world = chat("click 10 10\nDONE Marta has answered.").await;
        sees(&world, SHOWN, NOTHING_TO_SEE);
        world.services.decider.delay.set(Duration::from_secs(4));
        begins(&world, ASKS, true).await.unwrap();
        while !world.app.lines().iter().any(|line| line.starts_with("click")) {
            pass(1).await;
        }
        sees(&world, SHOWN, is_so);
        (0..60).for_each(|_| world.app.show_screen());
        pass(60).await;
        let hears = Vec::from_iter((goes_on == 0).then(|| "Marta has answered".to_owned()));
        assert_eq!((sent(&world), found(&world)), (0, hears), "{is_so}");
        assert_eq!(kinds(&world).len(), goes_on, "{is_so}");
        assert_eq!(questions(&world).len(), 1);
    }
}

/// Its lines get through and send nothing, and nobody can look at the end. They count on it, and hear that it does not go.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_message_that_never_goes_out_is_not_done_though_nobody_could_look() {
    // Whoever writes the whole way at once is asked nothing at its end.
    for (mode, is_kept) in [("background", false), ("background", true), ("drive", true)] {
        let settings = json!({"mode": mode, "confirmations": false, "sends": true});
        let world = chat_with("", settings).await;
        let sends = if is_kept {
            "click 10 10\nDONE Sent."
        } else {
            "click 10 10\ndone \"Sent.\"\n"
        };
        let clicks = ScriptedModel::new([sends; 30]);
        world.services.kept.replace(is_kept.then(|| clicks.clone()));
        world.services.model.replace(clicks);
        let judges = [("shown".into(), NOTHING_TO_SEE.into())];
        world.services.decider.choices.borrow_mut().extend(judges);
        begins(&world, ASKS, true).await.unwrap();
        pass(7200).await;
        assert_eq!(sent(&world), 0, "{:?}", world.app.lines());
        let over = "Stopped, because it fails each time: Ask Marta how it is going";
        assert_eq!(found(&world), [over], "{mode} {is_kept}");
    }
}

/// Nobody could say who gets it, or they are asked each time, and they let this one go. Whoever looks next has to know of
/// it all the same, and it is the one of its turn.
#[tokio::test(flavor = "local", start_paused = true)]
async fn one_that_they_let_go_alone_is_noted_too() {
    let twice =
        "click 10 10\ntype \"How is it going?\"\npress enter\nclick 10 10\ntype \"How is it going?\"\npress enter";
    for (writes, fits) in [(WRITES, true), (WRITES, false), (twice, true)] {
        let world = chat(writes).await;
        world.app.fits.set(Some(fits));
        let begun = says(&world, ASKS, ASKS, fits.then_some(true)).await;
        assert_eq!(begun.is_ok(), fits);
        sees(&world, NOT_SHOWN, NOT_SHOWN);
        pass(30).await;
        assert_eq!((sent(&world), questions(&world).len()), (0, 1 + usize::from(fits)));
        answer(&world, true).await;
        pass(30).await;
        assert_eq!(
            (sent(&world), questions(&world).len()),
            (1, 1 + usize::from(fits)),
            "{writes}"
        );
        let noted = world.services.repeats.read(|all| sent_since(&all.all()[0]));
        assert!(noted.is_some_and(|noted| noted.contains("How is it going?")));
    }
}

/// Whatever the model writes, one goes out in a turn.
#[tokio::test(flavor = "local", start_paused = true)]
async fn one_message_goes_out_in_a_turn() {
    let twice =
        "click 10 10\ntype \"How is it going?\"\npress enter\nclick 10 10\ntype \"How is it going?\"\npress enter";
    let world = chat(twice).await;
    begins(&world, ASKS, true).await.unwrap();
    pass(60).await;
    assert_eq!(
        (sent(&world), questions(&world).len()),
        (1, 1),
        "{:?}",
        world.app.lines()
    );
}

/// Its own Return is in the text: the words would be out before anybody has looked at them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_typed_with_its_return_does_not_go() {
    let world = chat("click 10 10\ntype \"How is it going?\\n\"\nDONE Sent.").await;
    begins(&world, ASKS, true).await.unwrap();
    pass(60).await;
    assert!(
        !world.app.lines().iter().any(|line| line.starts_with("type")),
        "{:?}",
        world.app.lines()
    );
}

/// Their plan is used up, or a key is down.
#[tokio::test(flavor = "local", start_paused = true)]
async fn where_nobody_can_look_they_are_asked() {
    let world = chat(WRITES).await;
    begins(&world, ASKS, true).await.unwrap();
    let nobody = DecideError::Unreachable("nobody is there".into());
    world.services.decider.error.replace(Some(nobody));
    pass(30).await;
    assert!(waits(&world, 1), "{:?}", world.app.lines());
    let world = chat(WRITES).await;
    begins(&world, ASKS, true).await.unwrap();
    state(&world, json!({"held": ["shift"]})).await;
    pass(30).await;
    assert_eq!(sent(&world), 0, "{:?}", world.app.lines());
}

/// What they type or click just then changes what was seen.
#[tokio::test(flavor = "local", start_paused = true)]
async fn it_waits_for_their_hands_before_it_looks() {
    let world = chat(WRITES).await;
    world.services.decider.delay.set(Duration::from_secs(3));
    begins(&world, ASKS, true).await.unwrap();
    pass(5).await;
    state(&world, json!({"acts": true})).await;
    pass(8).await;
    assert_eq!(
        (sent(&world), questions(&world).len()),
        (0, 1),
        "{:?}",
        world.app.lines()
    );
    state(&world, json!({"acts": false})).await;
    // The app sends its screen every second, whatever goes on.
    for _ in 0..10 {
        world.app.show_screen();
        pass(1).await;
    }
    assert_eq!(
        (sent(&world), questions(&world).len()),
        (1, 1),
        "{:?}",
        world.app.lines()
    );
}

/// "Ask me before each": then nobody asks for a yes that stays.
#[tokio::test(flavor = "local", start_paused = true)]
async fn who_wants_to_be_asked_is_asked_each_time() {
    let world = chat(WRITES).await;
    let said = format!("{ASKS} and ask me before you send it");
    let hears = says(&world, &said, ASKS, None).await.unwrap();
    assert!(hears.contains("before each message"), "{hears}");
    for turn in 1..4 {
        pass(30).await;
        assert_eq!((questions(&world).len(), sent(&world)), (turn, turn - 1));
        assert!(!questions(&world)[turn - 1].contains("without asking"));
        answer(&world, true).await;
        pass(570).await;
    }
}

/// The model has to say who gets what, where, and it has to have seen the chat: under that very name it goes out later.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_model_says_all_of_it_before_they_are_asked() {
    let world = chat(WRITES).await;
    let short = "every 600 do \"Ask Marta how it is going\"";
    let refused = says(&world, short, short, None).await.unwrap_err();
    assert!(refused.contains("to \"NAME\" by \"APP\" saying \"WORDS\""), "{refused}");
    let world = chat(WRITES).await;
    front(&world, "Notes").await;
    let refused = says(&world, ASKS, ASKS, None).await.unwrap_err();
    assert!(refused.contains("open"), "{refused}");
    // Once is enough. Whoever writes it again has looked.
    begins(&world, ASKS, true).await.unwrap();
    assert_eq!(questions(&world), [QUESTION]);
}

/// Now what does go out: it is asked once, also where they want no questions, or want one for each message.
#[tokio::test(flavor = "local", start_paused = true)]
async fn after_one_yes_it_goes_out_each_time() {
    for (confirmations, sends) in [(true, false), (true, true), (false, false), (false, true)] {
        let settings = json!({"confirmations": confirmations, "sends": sends});
        let world = chat_with(WRITES, settings.clone()).await;
        let answer = begins(&world, ASKS, true).await.unwrap();
        assert!(answer.contains("r_1") && answer.contains("without asking"), "{answer}");
        assert_eq!(questions(&world), [QUESTION], "{settings}");
        for turn in 1..4 {
            pass(30).await;
            assert_eq!(
                (sent(&world), questions(&world).len()),
                (turn, 1),
                "{settings}: {:?}",
                world.app.lines()
            );
            pass(570).await;
        }
        assert_eq!(told(&world).as_array().unwrap().len(), 1, "it goes on");
    }
}

/// The model of a turn knows who gets it and what it says, and whoever sees the screen, too.
#[tokio::test(flavor = "local", start_paused = true)]
async fn each_turn_knows_what_they_said_yes_to() {
    let model = model(WRITES);
    let world = chat_of(model.clone(), json!({})).await;
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    let heard = model
        .sent
        .borrow()
        .iter()
        .map(|turn| format!("{turn:?}"))
        .collect::<Vec<_>>()
        .join("\n");
    for part in ["Marta", "Chat", "How is it going?", "nobody else"] {
        assert!(heard.contains(part), "{part}: {heard}");
    }
    let told = world.services.decider.told.borrow().last().cloned().unwrap();
    assert_eq!(
        (&told["goes to"], &told["in"], &told["words"]),
        (&json!("Marta"), &json!("Chat"), &json!("How is it going?"))
    );
}

/// By a button beside the field.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_button_sends_it_too() {
    let world = chat("type \"How is it going?\"\nclick 10 10\nDONE Sent.").await;
    begins(&world, ASKS, true).await.unwrap();
    world.app.there.replace(Some(button("Send")));
    pass(30).await;
    let clicks = || {
        world
            .app
            .lines()
            .iter()
            .filter(|line| line.starts_with("click"))
            .count()
    };
    assert_eq!((clicks(), questions(&world).len()), (1, 1), "{:?}", world.app.lines());
    pass(600).await;
    assert_eq!((clicks(), questions(&world).len()), (2, 1));
}

/// "Now every five": a number of theirs is enough.
#[tokio::test(flavor = "local", start_paused = true)]
async fn they_change_how_often_without_a_question() {
    let world = chat(WRITES).await;
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    let anew = (format!("{ASKS} make it every five minutes"), ASKS.replace("600", "300"));
    for (said, line) in [
        ("ahora cada cinco", "repeat r_1 every 300"),
        ("mejor cada veinte", "repeat r_1 every 1200"),
        // The whole line once more, and nothing goes out for that.
        (&*anew.0, &*anew.1),
    ] {
        says(&world, said, line, None).await.unwrap();
        assert_eq!(sent(&world), 1, "{line}");
    }
    pass(1).await;
    assert_eq!(told(&world)[0]["every"], 300);
    pass(700).await;
    assert_eq!(questions(&world).len(), 1);
    assert!(sent(&world) >= 3, "{}", sent(&world));
    // And with a word more they say how long.
    says(&world, "and do it five times", "repeat r_1 times 5", None)
        .await
        .unwrap();
}

/// The message is a question, and the model ends with it. It is none to them, so nothing waits for an answer or gives up.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_message_that_asks_something_goes_on_too() {
    let says = "DONE I asked Marta: “How is it going?”";
    let replies = (0..24).map(|n| if n % 2 == 0 { WRITES } else { says });
    let world = chat_of(ScriptedModel::new(replies), json!({})).await;
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    for turn in 1..9 {
        assert_eq!((sent(&world), questions(&world).len()), (turn, 1));
        pass(600).await;
    }
}

/// One that an older version began has no yes: they are asked at its next turn, and that one stays.
#[tokio::test(flavor = "local", start_paused = true)]
async fn an_old_one_asks_once_at_its_next_turn() {
    let begins = |world: &World, what: &str| {
        let Verb::Repeat(Repeating::Begins(every)) = line(&format!("every 600 do {}", quote(what))).verb else {
            panic!("{what}")
        };
        let wish = Wish::of(*every, |_, _| now());
        world
            .services
            .repeats
            .change(|all| all.begin(wish, now()).map(|_| ()))
            .unwrap();
    };
    for (what, text) in [
        ("Ask Marta: how is it going?", "“How is it going?”"),
        ("Tell Marta something nice", "a text about “Tell Marta something nice”"),
    ] {
        let world = chat(WRITES).await;
        begins(&world, what);
        pass(30).await;
        let asks = format!("Send {text} to Marta in Chat every 10 min without asking, until you stop it?");
        assert_eq!(questions(&world), [asks]);
        assert_eq!(sent(&world), 0);
        answer(&world, true).await;
        pass(600).await;
        pass(600).await;
        assert_eq!((sent(&world), questions(&world).len()), (3, 1), "{what}");
    }
    // The card has no room for all of it.
    let world = chat(WRITES).await;
    world.app.fits.set(Some(false));
    begins(&world, "Ask Marta: how is it going?");
    for turn in 1..3 {
        pass(30).await;
        assert!(!questions(&world)[turn - 1].contains("without asking"));
        answer(&world, true).await;
        pass(570).await;
        assert_eq!((sent(&world), questions(&world).len()), (turn, turn));
    }
    // Which of them it is for nobody can say, and so it is asked as ever.
    let world = chat(WRITES).await;
    begins(&world, "Ask Marta and Theo how it is going");
    for turn in 1..3 {
        pass(30).await;
        assert!(
            !questions(&world)[turn - 1].contains("without asking"),
            "{:?}",
            questions(&world)
        );
        answer(&world, true).await;
        pass(570).await;
        assert_eq!((sent(&world), questions(&world).len()), (turn, turn));
    }
}

/// Once it is so, and each time that it is.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_look_sends_with_the_same_yes() {
    let once = "every 60 look \"See whether the tickets are there\" until \"The tickets are there\" then \"Tell Marta \
                that they are there\" to \"Marta\" by \"Chat\" saying \"How is it going?\"";
    let asks = "Send “How is it going?” to Marta in Chat without asking, once I see “The tickets are there”?";
    let world = chat(WRITES).await;
    begins(&world, once, true).await.unwrap();
    assert_eq!(questions(&world), [asks]);
    pass(200).await;
    assert_eq!(sent(&world), 0);
    sees(&world, SHOWN, SHOWN);
    (0..60).for_each(|_| world.app.show_screen());
    pass(90).await;
    assert_eq!(
        (sent(&world), questions(&world).len()),
        (1, 1),
        "{:?}",
        world.app.lines()
    );
    assert_eq!(told(&world), json!([]));
}

/// Until ten, and not a minute longer without a word of theirs.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_later_end_needs_their_word() {
    let world = chat(WRITES).await;
    begins(&world, ASKS, true).await.unwrap();
    pass(30).await;
    let until = RepeatTo::Until(Some(RepeatUntil::Times(2)));
    world
        .services
        .repeats
        .change(|all| all.change("r_1", &until, now()))
        .unwrap();
    let answer = says(&world, "hello", "repeat r_1 times 9", Some(false)).await;
    assert!(answer.unwrap_err().contains("as it was"));
    pass(3000).await;
    assert_eq!(sent(&world), 3, "one before that, and two more");
}

/// Another picture is one that is another by far.
async fn minutes(world: &World, so_many: u32) {
    for _ in 0..so_many {
        (0..60).for_each(|_| world.app.show_screen());
        pass(60).await;
    }
}

/// "Each time Marta writes, answer her."
const EACH: &str = "every 60 look \"See whether Marta has written\" until \"Marta has written\" then \"Answer Marta\" always \
                    to \"Marta\" by \"Chat\" saying \"How is it going?\"";

/// What whoever looks at two pictures says: whether something has come since the first.
fn news(world: &World, comes: &str) {
    let mut choices = world.services.decider.choices.borrow_mut();
    choices.insert("is_so_again".into(), comes.into());
}

/// She writes, and that is seen in the next look alone.
async fn she_writes(world: &World) {
    sees(world, SHOWN, SHOWN);
    news(world, SHOWN);
    minutes(world, 1).await;
    news(world, NOT_SHOWN);
    minutes(world, 2).await;
}

/// How often they heard that she has written, how many messages went out, and how many questions they got.
fn came_of_it(world: &World) -> (usize, usize, usize) {
    let hears = found(world).iter().filter(|what| *what == "Marta has written").count();
    (hears, sent(world), questions(world).len())
}

/// What stands on the disk so many seconds after her first answer went out. The app takes so long for each line.
async fn kept_after_an_answer(seconds: u64, takes: u64) -> Vec<Value> {
    let world = chat(WRITES).await;
    world.app.takes.set(Duration::from_millis(takes));
    sees(&world, SHOWN, SHOWN);
    news(&world, NOT_SHOWN);
    begins(&world, EACH, true).await.unwrap();
    let goes_out = async {
        while sent(&world) == 0 {
            sleep(Duration::from_millis(1)).await;
        }
    };
    assert!(timeout(Duration::from_secs(60), goes_out).await.is_ok());
    pass(seconds).await;
    assert_eq!(came_of_it(&world), (0, 1, 1));
    let kept = |all: &Repeats| all.all().iter().map(|one| serde_json::to_value(one).unwrap()).collect();
    world.services.repeats.read(kept)
}

/// Dardo is opened with these, and whoever looks says that it is so, or not.
async fn opened_with(kept: &[Value], is_so: &str) -> World {
    let world = chat(WRITES).await;
    sees(&world, SHOWN, is_so);
    news(&world, NOT_SHOWN);
    let kept = kept.to_vec();
    world.services.repeats.change(|all| *all = Repeats::read(kept));
    world
}

/// She has her answer, and then Dardo is closed and opened, as an update does it, or it ends before the app has said that
/// the answer is out. Her message is still in sight. They hear of it, nobody is asked, and it gets no other answer.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_had_its_message_before_dardo_was_opened_gets_no_other_one() {
    for (seconds, takes) in [(300, 5), (0, 2000)] {
        let kept = kept_after_an_answer(seconds, takes).await;
        assert_eq!(kept[0]["sent"].is_null(), seconds == 0, "{kept:?}");
        // Behind something else it is seen only later.
        for sees_first in [SHOWN, NOTHING_TO_SEE] {
            let world = opened_with(&kept, sees_first).await;
            minutes(&world, 3).await;
            sees(&world, SHOWN, SHOWN);
            minutes(&world, 3).await;
            assert_eq!(came_of_it(&world), (1, 0, 0), "{takes} {sees_first}");
            for more in 1..3 {
                she_writes(&world).await;
                assert_eq!(came_of_it(&world), (1, more, 0), "{takes} {sees_first}");
            }
        }
    }
}

/// Nothing waited for them when they opened it. So what comes after that is news.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_comes_after_dardo_was_opened_gets_its_message() {
    let kept = kept_after_an_answer(300, 5).await;
    let world = opened_with(&kept, NOT_SHOWN).await;
    minutes(&world, 3).await;
    assert_eq!(came_of_it(&world), (0, 0, 0));
    for more in 1..3 {
        she_writes(&world).await;
        assert_eq!(came_of_it(&world), (0, more, 0));
    }
}

/// An older version wrote neither their yes nor what they had heard of. So they are asked, as at its first one.
#[tokio::test(flavor = "local", start_paused = true)]
async fn one_of_an_older_version_that_answers_each_time_asks_once() {
    let mut kept = kept_after_an_answer(300, 5).await;
    let one = kept[0].as_object_mut().unwrap();
    one.retain(|name, _| !["agreed", "sent", "heard"].contains(&&**name));
    let world = opened_with(&kept, SHOWN).await;
    minutes(&world, 2).await;
    assert_eq!(came_of_it(&world), (0, 0, 1));
    answer(&world, true).await;
    pass(30).await;
    for more in 2..4 {
        she_writes(&world).await;
        assert_eq!(came_of_it(&world), (0, more, 1));
    }
}

/// Nobody is there who could see that it is not so.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_is_not_sure_that_it_is_so_sends_nothing() {
    let once = "every 60 look \"See whether the tickets are there\" until \"The tickets are there\" then \"Tell Marta \
                that they are there\" to \"Marta\" by \"Chat\" saying \"How is it going?\"";
    for (sure, sends) in [
        (None, 0),
        (Some(0.4), 0),
        (Some(0.75), 0),
        (Some(0.8), 1),
        (Some(0.95), 1),
    ] {
        let world = chat(WRITES).await;
        sees(&world, SHOWN, NOT_SHOWN);
        begins(&world, once, true).await.unwrap();
        minutes(&world, 2).await;
        assert_eq!(sent(&world), 0);
        says_how_likely(&world, sure);
        sees(&world, SHOWN, SHOWN);
        (0..60).for_each(|_| world.app.show_screen());
        while !world.app.lines().iter().any(|line| line.starts_with("click")) {
            pass(1).await;
        }
        // Who gets it is seen for certain.
        says_how_likely(&world, Some(1.0));
        pass(60).await;
        assert_eq!((sent(&world), questions(&world).len()), (sends, 2 - sends), "{sure:?}");
    }
}

/// In the seconds in which somebody looks who gets it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_stop_or_change_while_somebody_looks_does_not_go_out() {
    for way in [
        "nothing",
        "spoken",
        "clicked",
        "all of them",
        "other words",
        "each time",
    ] {
        let world = chat(WRITES).await;
        world.services.decider.delay.set(Duration::from_secs(4));
        begins(&world, ASKS, true).await.unwrap();
        pass(6).await;
        assert!(world.app.lines().iter().any(|line| line.starts_with("type")));
        assert_eq!(sent(&world), 0);
        let repeats = &world.services.repeats;
        match way {
            "spoken" => {
                let stop = json!({"text": "stop", "spoken": true});
                world.say("input.text.append", stop).await;
            }
            "clicked" => world.say("repeat.change", json!({"id": "r_1", "to": "stop"})).await,
            "all of them" => drop(repeats.change(Repeats::stop_all)),
            "other words" => {
                let other = Message {
                    to: "Marta".into(),
                    app: "Chat".into(),
                    words: Words::Same("Are you there?".into()),
                };
                assert!(repeats.change(|all| all.agrees("r_1", other)));
            }
            "each time" => repeats.change(|all| all.asks_each_time("r_1")),
            _ => {}
        }
        pass(60).await;
        assert_eq!(sent(&world), usize::from(way == "nothing"), "{way}");
    }
}

/// Something else moves while the app still types, and the words are drawn a moment after it said that they are typed.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_looks_gets_no_picture_from_before_the_words() {
    let world = chat(WRITES).await;
    world.app.draws.set(Draws::Beside);
    world.app.takes.set(Duration::from_secs(1));
    begins(&world, ASKS, true).await.unwrap();
    while !world.app.lines().iter().any(|line| line.starts_with("type")) {
        sleep(Duration::from_millis(50)).await;
    }
    world.app.draws_in.set(Duration::from_millis(1500));
    sleep(Duration::from_millis(400)).await;
    world.app.show_screen();
    pass(30).await;
    let decider = &world.services.decider;
    let who = "goes_to".to_owned();
    let at = decider.asked.borrow().iter().position(|names| names.contains(&who));
    let seen = decider.pictures.borrow()[at.unwrap()].clone().unwrap();
    let drawn = world.app.drawn.borrow();
    let typed = drawn.iter().find(|(line, _)| line.starts_with("type")).unwrap().1;
    assert!(seen.seq >= u64::from(typed), "{} {drawn:?}", seen.seq);
}

/// "Once the tickets are there, tell Marta."
const ONCE: &str = "every 60 look \"See whether the tickets are there\" until \"The tickets are there\" then \"Tell Marta \
                    that they are there\" to \"Marta\" by \"Chat\" saying \"How is it going?\"";
const DAILY: &str =
    "every 86400 do \"Send Marta the word of the day\" to \"Marta\" by \"Chat\" saying \"How is it going?\"";

async fn has_run(world: &World, begins: &str) {
    let runs = async {
        while !world.app.lines().iter().any(|line| line.starts_with(begins)) {
            sleep(Duration::from_millis(1)).await;
        }
    };
    assert!(timeout(Duration::from_secs(60), runs).await.is_ok(), "{begins}");
}

/// They ask for something else in the middle of it. That comes first, and nothing else would tell them that this message did
/// not go: one that waits for one time is over with it, and the next of a day comes tomorrow.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_makes_room_in_the_middle_of_it_is_said_not_to_be_done() {
    for (wish, job, goes_on) in [
        (EACH, "Answer Marta", 1),
        (ONCE, "Tell Marta that they are there", 0),
        (DAILY, "Send Marta the word of the day", 1),
    ] {
        for (line, is_out) in [("type", false), ("press return", true)] {
            let world = chat(WRITES).await;
            world.app.takes.set(Duration::from_secs(1));
            sees(&world, SHOWN, SHOWN);
            news(&world, NOT_SHOWN);
            begins(&world, wish, true).await.unwrap();
            has_run(&world, line).await;
            world
                .say("input.text.append", json!({"text": "Open the weather app"}))
                .await;
            minutes(&world, 5).await;
            assert!(world.app.lines().contains(&"open \"weather\"".to_owned()));
            let hears: Vec<String> = (!is_out).then(|| format!("Not done: {job}")).into_iter().collect();
            assert_eq!((sent(&world), found(&world)), (usize::from(is_out), hears), "{wish}");
            assert_eq!((questions(&world).len(), kinds(&world).len()), (1, goes_on), "{wish}");
        }
    }
}

/// The disk is full: what went out could not be written down, and after a restart it would go out once more.
#[cfg(unix)]
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_cannot_be_written_down_is_asked_about() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;
    for wish in [EACH, ASKS] {
        let world = chat(WRITES).await;
        sees(&world, SHOWN, NOT_SHOWN);
        news(&world, NOT_SHOWN);
        begins(&world, wish, true).await.unwrap();
        pass(20).await;
        let before = sent(&world);
        let may = |mode| set_permissions(world.services.data.path(), Permissions::from_mode(mode)).unwrap();
        may(0o500);
        if wish == EACH {
            sees(&world, SHOWN, SHOWN);
        }
        minutes(&world, 11).await;
        assert_eq!((sent(&world), questions(&world).len()), (before, 2), "{wish}");
        may(0o700);
    }
}

/// Dardo ends in the middle of the one time that they waited for. They hear of it once it is opened, and no message goes.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_waits_for_one_time_is_not_lost_when_dardo_ends_in_the_middle_of_it() {
    for line in ["type", "press return"] {
        for (sees_then, hears) in [(SHOWN, vec!["The tickets are there"]), (NOT_SHOWN, vec![])] {
            let world = chat(WRITES).await;
            world.app.takes.set(Duration::from_secs(1));
            sees(&world, SHOWN, SHOWN);
            begins(&world, ONCE, true).await.unwrap();
            has_run(&world, line).await;
            let kept = |all: &Repeats| all.all().iter().map(|one| serde_json::to_value(one).unwrap()).collect();
            let kept: Vec<Value> = world.services.repeats.read(kept);
            let world = opened_with(&kept, sees_then).await;
            minutes(&world, 5).await;
            assert_eq!(
                (sent(&world), found(&world)),
                (0, hears.iter().map(ToString::to_string).collect())
            );
            assert_eq!(kinds(&world).len(), 1 - hears.len());
        }
    }
}

/// The same line once more, by a model that writes a letter another way.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_same_in_other_letters_has_had_its_message() {
    let world = chat(WRITES).await;
    sees(&world, SHOWN, SHOWN);
    news(&world, NOT_SHOWN);
    begins(&world, EACH, true).await.unwrap();
    minutes(&world, 3).await;
    assert_eq!(came_of_it(&world), (0, 1, 1));
    let again = EACH.replace("until \"Marta has written\"", "until \"marta has written.\"");
    says(&world, EACH, &again, None).await.unwrap();
    minutes(&world, 5).await;
    assert_eq!((sent(&world), questions(&world).len()), (1, 1));
}

/// They look at another chat and come back: an old message of hers can be taken for a new one. A small model is certain that
/// it is new, and one that gives no number has not said how certain it is.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_may_have_had_its_answer_is_asked_about() {
    for (looker, sure, sends) in [
        (LARGE, Some(0.7), 0),
        (LARGE, Some(0.85), 0),
        (LARGE, Some(0.95), 1),
        (LARGE, None, 0),
        (SMALL, Some(1.0), 0),
    ] {
        let world = chat(WRITES).await;
        sees(&world, SHOWN, SHOWN);
        news(&world, NOT_SHOWN);
        begins(&world, EACH, true).await.unwrap();
        minutes(&world, 3).await;
        assert_eq!(came_of_it(&world), (0, 1, 1));
        world.services.decider.name.set(looker);
        says_how_likely(&world, sure);
        news(&world, SHOWN);
        let clicks = |world: &World| {
            world
                .app
                .lines()
                .iter()
                .filter(|line| line.starts_with("click"))
                .count()
        };
        (0..60).for_each(|_| world.app.show_screen());
        let begins = async {
            while clicks(&world) < 2 {
                sleep(Duration::from_millis(10)).await;
            }
        };
        assert!(timeout(Duration::from_secs(90), begins).await.is_ok());
        // Who gets it is seen for certain.
        world.services.decider.name.set(LARGE);
        says_how_likely(&world, Some(1.0));
        news(&world, NOT_SHOWN);
        pass(40).await;
        assert_eq!(
            (sent(&world), questions(&world).len()),
            (1 + sends, 2 - sends),
            "{looker} {sure:?}"
        );
    }
}

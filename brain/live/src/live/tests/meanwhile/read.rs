//! What the reader of the whole doubted. Each story as it happens, and what has to come of it.

use dardo_list::{Did, Work};

use super::*;

const TRAIN: &str = "then find the train";

/// All that the model was told, and what stands on the list.
fn all_of_it(call: &WithAList) -> String {
    let question = |n| format!("\n--- question {n}\n{}", call.model.prompt(n));
    let questions: String = (0..call.model.turns()).map(question).collect();
    let asked = call.director.asked.borrow();
    format!("{:?}\nthe Director: {asked:?}{questions}", call.states())
}

/// It takes a second to put something back, as a window does.
struct Slow;

impl TakesBack for Slow {
    fn take_back<'a>(&'a self, lines: &'a [LineId]) -> LocalBoxFuture<'a, Vec<Taken>> {
        Box::pin(async {
            sleep(Duration::from_secs(1)).await;
            vec![is_back(lines)]
        })
    }
}

/// Sound leads nowhere, so it may overtake what waits.
fn knows_sound(_: &str, step: &str) -> Early {
    Early::Yes(if step.contains("quieter") {
        Way::Plays
    } else {
        Way::Opens
    })
}

async fn made(said: Vec<Result<String, SpeechError>>, replies: &[&str], answers: Vec<Answer>) -> WithAList {
    let director = Rc::new(Script::default());
    director.answers.borrow_mut().extend(answers);
    let keeper = Keeper::new(Helpers::default(), Rc::new(NoScouts), Rc::new(NoNotes), knows_sound);
    let meanwhile = Meanwhile {
        list: Listed {
            keeper: keeper.clone(),
            back: Rc::new(Slow),
            sentences: Rc::default(),
        },
        director: Box::new(Scripted(director.clone())),
    };
    let (past, tongue) = (Past::default(), Tongue::default());
    let speech = ScriptedRecognizer::new(said);
    let replies = replies.to_vec();
    let call = Call::made(past, tongue, speech, replies, Some(meanwhile)).await;
    call.world.desk.list.replace(Some(keeper.clone()));
    WithAList { call, keeper, director }
}

/// The hand is at the train, and holds a line of it while they say the `third`. When nobody understands that, it asks.
async fn holds_a_line(
    third: Result<String, SpeechError>,
    rest: &[&str],
    replies: &[&str],
    answers: Vec<Answer>,
) -> WithAList {
    let mut ran = vec!["press cmd+1", "press cmd+2", "press enter"];
    ran.extend(third.is_err().then_some("asks: press enter"));
    let mut said = vec![Ok("open the mail".to_owned()), Ok(TRAIN.to_owned()), third];
    said.extend(ok(rest));
    let first = ["press cmd+1\nDONE Here.", "press cmd+2\npress enter\nDONE There."];
    let replies = [&first[..], replies].concat();
    let answers = [vec![writes([now(10, TRAIN)])], answers].concat();
    let call = made(said, &replies, answers).await;
    let desk = &call.world.desk;
    desk.takes.set(Duration::from_secs(3));
    sends_after(desk, 2);
    call.talks(600, 1_000).await;
    desk.takes.set(Duration::from_millis(100));
    call.talks(600, 800).await;
    call.talks(4_000, A_WHILE).await;
    assert_eq!(call.ran(), ran, "it is only tried: {}", all_of_it(&call));
    call
}

/// It ran once, and the model hears that, and what it had done while they talked: each once, and of the line that it was.
async fn is_pressed_once(call: &WithAList) {
    assert_eq!(call.ran(), ["press enter"], "{}", all_of_it(call));
    call.talks(600, A_WHILE).await;
    let told: String = (0..call.model.turns()).map(|n| call.model.prompt(n)).collect();
    let is_told = |line: &str| told.matches(line).count() == 1;
    let is_right = is_told("press cmd+2 (ok)") && is_told("press enter (ok)") && !told.contains(" ()");
    assert!(is_right, "{}", all_of_it(call));
    assert!(call.is_through(), "{}", all_of_it(call));
}

/// Nobody understood their last words, and they say yes to the line.
#[tokio::test(start_paused = true)]
async fn a_held_line_goes_out_once_after_words_that_nobody_understood() {
    plays(async {
        let rest = ["yes, do that", "and what time is it"];
        let third = Err(SpeechError::Status(500));
        let call = holds_a_line(third, &rest, &["DONE Ten past nine."], vec![]).await;
        call.talks(600, A_WHILE).await;
        is_pressed_once(&call).await;
    })
    .await;
}

/// They ask to wait with it, and say go a while later.
#[tokio::test(start_paused = true)]
async fn a_held_line_goes_out_once_when_they_say_go_after_a_wait() {
    plays(async {
        let replies = ["press enter\nDONE There now.", "DONE Ten past nine."];
        let rest = ["now do it", "and what time is it"];
        let third = Ok("I still have to think about that".to_owned());
        let answers = vec![writes([Line::Wait]), writes([Line::Wait]), writes([now(10, TRAIN)])];
        let call = holds_a_line(third, &rest, &replies, answers).await;
        call.talks(600, A_WHILE).await;
        is_pressed_once(&call).await;
    })
    .await;
}

/// They turn it off, and the conversation ends once all is done. It has to come to that.
async fn ends(call: &WithAList) {
    let is_over = tokio::time::timeout(Duration::from_mins(10), call.live.finishes());
    assert!(
        is_over.await.is_ok(),
        "ten minutes later it is not over: {}",
        all_of_it(call)
    );
}

/// After such a rest the hand is at it again, and they want it quieter meanwhile.
async fn adds_after_a_rest() -> WithAList {
    let replies = [
        "press cmd+3\npress enter\nDONE There now.",
        "press cmd+4\nDONE Quieter.",
    ];
    let rest = ["now do it", "and make it quieter"];
    let answers = vec![
        writes([Line::Wait]),
        writes([Line::Wait]),
        writes([now(10, TRAIN)]),
        writes([now(11, "make it quieter")]),
    ];
    let third = Ok("I still have to think about that".to_owned());
    let call = holds_a_line(third, &rest, &replies, answers).await;
    call.world.desk.takes.set(Duration::from_secs(3));
    call.talks(600, 1_500).await;
    call.talks(600, A_WHILE).await;
    call
}

#[tokio::test(start_paused = true)]
async fn what_they_add_after_a_rest_loses_nothing() {
    plays(async {
        let call = adds_after_a_rest().await;
        let ran = ["press cmd+3", "press enter", "press cmd+4"];
        assert_eq!(call.ran(), ran, "{}", all_of_it(&call));
        assert!(call.is_through(), "{}", all_of_it(&call));
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn it_ends_when_they_turn_it_off_after_such_a_rest() {
    plays(async {
        let call = adds_after_a_rest().await;
        ends(&call).await;
    })
    .await;
}

/// What goes back is of the order before, and they make a sound while it does.
async fn makes_a_sound_while_something_goes_back(sound: &str) -> WithAList {
    let said = ["open the mail", "open the map", "and close the mail again", sound];
    let replies = [
        "press cmd+1\nDONE Here.",
        "press cmd+2\nDONE The map.",
        "DONE Ten past nine.",
    ];
    let answers = vec![writes([Line::Undo(1)])];
    let call = made(ok(&said), &replies, answers).await;
    call.talks(600, 3_000).await;
    assert_eq!(call.ran(), ["press cmd+1"], "{}", all_of_it(&call));
    call.keeper.did(1, Did { line: 1, on: None });
    call.world.desk.takes.set(Duration::from_secs(3));
    call.talks(600, 1_000).await;
    call.talks(600, 2_300).await;
    assert_eq!(call.ran(), ["press cmd+2"], "{}", all_of_it(&call));
    let undoes = call.states().contains(&"1: GoesBack".to_owned());
    assert!(undoes && call.world.desk.is_acting(), "{}", all_of_it(&call));
    call.talks(400, A_WHILE).await;
    call
}

#[tokio::test(start_paused = true)]
async fn a_sound_while_something_goes_back_leaves_nothing_half_done() {
    for sound in ["(cough)", "and what time is it"] {
        plays(async {
            let call = makes_a_sound_while_something_goes_back(sound).await;
            assert!(call.is_through(), "{sound}: {}", all_of_it(&call));
        })
        .await;
    }
}

#[tokio::test(start_paused = true)]
async fn it_ends_when_they_turn_it_off_after_such_a_sound() {
    plays(async {
        let call = makes_a_sound_while_something_goes_back("(cough)").await;
        ends(&call).await;
    })
    .await;
}

/// "No, not to A—", and they press the button in the middle of it.
#[tokio::test(start_paused = true)]
async fn what_sends_asks_when_nobody_heard_their_last_words() {
    plays(async {
        let said = ["open the mail and send it"];
        let reply = ["press cmd+1\npress enter\nDONE Sent."];
        let call = WithAList::start(&said, reply, []).await;
        let desk = &call.world.desk;
        desk.takes.set(Duration::from_millis(800));
        sends_after(desk, 1);
        call.talks(600, 1_000).await;
        call.hear(speech(1_500)).await;
        let ran = ["press cmd+1", "press enter"];
        assert_eq!(call.ran(), ran, "it is only tried: {}", all_of_it(&call));
        let is_over = call.live.finishes();
        let is_over = tokio::time::timeout(Duration::from_mins(1), is_over);
        is_over.await.expect("it ends");
        assert_eq!(call.ran(), ["asks: press enter"], "{}", all_of_it(&call));
    })
    .await;
}

/// The speech model fails once in the middle of what they say, and then it understands all of it.
#[tokio::test(start_paused = true)]
async fn a_sentence_is_not_lost_when_the_speech_model_fails_once_after_it() {
    plays(async {
        let said = vec![
            Ok("open the mail".to_owned()),
            Ok("Then find the train.".to_owned()),
            Err(SpeechError::Status(500)),
            Ok("Then find the train. And book a seat. And open the map.".to_owned()),
        ];
        let replies = [
            "press cmd+1\nDONE Here.",
            "press cmd+2\nDONE",
            "press cmd+3\nDONE",
            "press cmd+4\nDONE",
        ];
        let answers = vec![writes([now(10, "find the train")])];
        let call = made(said, &replies, answers).await;
        call.world.desk.takes.set(Duration::from_secs(6));
        call.talks(600, 1_000).await;
        call.talks(600, 400).await;
        call.talks(600, 400).await;
        call.talks(600, A_WHILE).await;
        let asked = call.director.asked.borrow().last().cloned();
        let has_all = asked.is_some_and(|(said, _)| {
            ["find the train", "book a seat", "open the map"]
                .iter()
                .all(|part| said.contains(part))
        });
        assert!(has_all, "{:?}\n{}", call.ran(), all_of_it(&call));
        assert!(call.is_through(), "{}", all_of_it(&call));
    })
    .await;
}

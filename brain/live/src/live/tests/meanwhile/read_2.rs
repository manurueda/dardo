//! What a second reader doubted, with the whole conversation. A test that fails has found something.

use dardo_kernel::ModelError;

use super::*;

/// All that the model and the Director were told, and what ran.
fn all_of_it(call: &WithAList) -> String {
    let question = |n| format!("\n--- question {n}\n{}", call.model.prompt(n));
    let questions: String = (0..call.model.turns()).map(question).collect();
    let asked = call.director.asked.borrow();
    format!("{:?}\nthe Director: {asked:?}{questions}", call.states())
}

/// A: the hand is at the mail, and they say to whom it goes. With their next words the model hears another name.
#[tokio::test(start_paused = true)]
async fn a_name_that_was_heard_wrong_reaches_somebody() {
    plays(async {
        let said = [
            "open the mail",
            "And send Ada the second one.",
            "And send Adabel the second one, please.",
        ];
        let replies = [
            "press cmd+1\npress cmd+2\nDONE Here.",
            "press enter\nDONE Sent.",
            "DONE",
            "DONE",
        ];
        let line = Line::Change(1, Step::Do("open the mail and send Ada the second one".into()));
        let call = WithAList::start(&said, replies, [writes([line])]).await;
        call.world.desk.takes.set(Duration::from_secs(3));
        call.talks(600, 1_000).await;
        // As people breathe. Nobody is told a sentence that ends in a name so soon.
        call.talks(600, 200).await;
        call.talks(1_500, A_WHILE).await;
        let ran = call.ran();
        assert!(all_of_it(&call).contains("Adabel"), "{ran:?} {}", all_of_it(&call));
    })
    .await;
}

/// Claude stops in the middle of its answer, once something of it went out. `is_on`: with the list.
async fn stops_in_the_middle(is_on: bool) -> (Vec<String>, String) {
    let half = Reply {
        deltas: vec!["press cmd+1\npress enter\n".into()],
        error: Some(ModelError::other("it stopped")),
        between: Duration::from_secs(1),
        ..Reply::default()
    };
    let replies = || [half.clone(), Reply::from("press enter\npress cmd+2\nDONE Here.")];
    let said = ["open the mail and send it", "go on"];
    if is_on {
        let call = WithAList::start(&said, replies(), []).await;
        call.talks(600, A_WHILE).await;
        call.talks(600, A_WHILE).await;
        (call.ran(), format!("{:?} {}", call.told(), all_of_it(&call)))
    } else {
        let call = Call::start(ok(&said), replies()).await;
        call.hear(speech(600)).await;
        call.hear(quiet(A_WHILE)).await;
        call.hear(speech(600)).await;
        call.hear(quiet(A_WHILE)).await;
        let told: Vec<String> = (0..call.model.turns()).map(|n| call.model.prompt(n)).collect();
        (call.lines(), format!("{:?} {told:?}", call.news()))
    }
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_stops_in_the_middle_is_as_without_a_list() {
    plays(async {
        let (off, told_off) = stops_in_the_middle(false).await;
        let (on, told_on) = stops_in_the_middle(true).await;
        assert_eq!(on, off, "on: {told_on}\noff: {told_off}");
    })
    .await;
}

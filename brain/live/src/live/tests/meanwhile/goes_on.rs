//! "Go on", after they stopped everything, or Dardo says it for them after a look at the steps.

use super::*;

const MAIL: &str = "open the mail";
const TRAIN: &str = "then find the train";

/// The hand is at a long line, the train waits for its turn, and then they say these.
async fn at_the_first<R: Into<Reply>>(rest: &[&str], replies: impl IntoIterator<Item = R>) -> WithAList {
    let said = [&[MAIL, TRAIN], rest].concat();
    let call = WithAList::start(&said, replies, [writes([now(10, TRAIN)])]).await;
    call.world.desk.takes.set(Duration::from_secs(4));
    call.talks(600, 1_000).await;
    call.talks(600, 700).await;
    assert_eq!((call.ran(), call.states().len()), (vec!["press cmd+1".into()], 2));
    call
}

const BOTH: &str = "press cmd+1\npress cmd+2\nDONE Here.";

/// The model never heard of the train, so without this nobody would find it.
#[tokio::test(start_paused = true)]
async fn what_nobody_had_begun_with_comes_after_what_was_under_way() {
    for is_spoken in [true, false] {
        plays(async {
            let replies = [BOTH, "press cmd+2\nDONE Here.", "press cmd+3\nDONE There."];
            let said = if is_spoken { &["stop", "go on"][..] } else { &[] };
            let call = at_the_first(said, replies).await;
            match is_spoken {
                true => call.talks(400, 1_000).await,
                false => call.live.stop(),
            }
            call.hear(quiet(1_000)).await;
            assert!(!call.world.desk.is_acting() && call.model.turns() == 1);
            match is_spoken {
                true => call.talks(400, 700).await,
                false => call.live.go_on("go on".into()),
            }
            call.hear(quiet(A_WHILE)).await;
            assert_eq!(call.ran(), ["press cmd+2", "press cmd+3"], "{is_spoken}");
            assert!(call.model.prompt(1).contains("[the user said] go on\n"));
            let told = call.model.prompt(2);
            assert!(told.contains(&format!("Your next part: \"{TRAIN}\"")), "{told}");
            assert_eq!(call.told(), ["Here.", "There."]);
            assert!(call.is_through(), "{:?}", call.states());
        })
        .await;
    }
}

/// Then it can be about something else, like the music, and nobody finds a train all of a sudden.
#[tokio::test(start_paused = true)]
async fn after_other_words_or_much_later_nothing_of_it_comes_back() {
    for (rest, minutes) in [(&["go on"][..], 40), (&["how late is it", "go on"], 0)] {
        plays(async {
            let said = [&["stop"], rest].concat();
            let call = at_the_first(&said, [BOTH, "DONE Right.", "DONE Right."]).await;
            call.talks(400, 1_000).await;
            sleep(Duration::from_mins(minutes)).await;
            for _ in rest {
                call.talks(600, A_WHILE).await;
            }
            assert_eq!((call.ran(), call.model.turns()), (vec![], 1 + rest.len()), "{rest:?}");
            assert!(call.is_through(), "{rest:?}: {:?}", call.states());
        })
        .await;
    }
}

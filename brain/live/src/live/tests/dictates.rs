//! A text that they dictate is written at once, and goes out a moment later: many go on behind a whole sentence.

use super::*;

const TYPES: &str = "type \"I am late\"";
const WRITES: &str = "type \"I am late\"\npress enter\nDONE Sent.";
const REST: Duration = Duration::from_secs(3);

/// It stands there, and waits since half a second. Then they say this, and the model answers that.
async fn written(said: &[&str], replies: &[&'static str]) -> Call {
    let said = ok(&["write Ana that I am late"]).into_iter().chain(ok(said));
    let call = Call::start(said, [WRITES].into_iter().chain(replies.iter().copied())).await;
    call.world.desk.rests.set(REST);
    call.say().await;
    call.hear(quiet(300)).await;
    assert_eq!(call.lines(), [TYPES]);
    call.news();
    call
}

#[tokio::test(start_paused = true)]
async fn it_goes_out_by_itself_when_nothing_more_comes() {
    LocalSet::new()
        .run_until(async {
            let call = written(&[], &[]).await;
            call.hear(quiet(2000)).await;
            assert_eq!(call.lines(), [TYPES]);
            call.hear(quiet(1000)).await;
            assert_eq!(call.lines(), [TYPES, "press enter"]);
        })
        .await;
}

#[tokio::test(start_paused = true)]
async fn nothing_has_gone_out_when_they_go_on() {
    const MORE: &str = "type \" and you can begin\"\npress enter\nDONE Sent.";
    LocalSet::new()
        .run_until(async {
            let call = written(&["and that she can begin"], &[MORE]).await;
            call.say().await;
            let told = call.model.prompt(1);
            assert!(
                told.contains("press enter (not run: the user started talking over you)"),
                "{told}"
            );
            assert!(told.contains("[the user said] and that she can begin"), "{told}");
            call.hear(quiet(300)).await;
            assert_eq!(call.lines(), [TYPES, "type \" and you can begin\""]);
            call.hear(quiet(3000)).await;
            assert_eq!(call.lines().last().unwrap(), "press enter");
            assert_eq!((call.lines().len(), call.model.turns()), (3, 2));
        })
        .await;
}

#[tokio::test(start_paused = true)]
async fn it_goes_out_at_once_when_they_say_so() {
    for (words, goes) in [
        ("Send it.", true),
        ("Envíalo, por favor.", true),
        ("Yes.", true),
        ("Send it to Theo, too.", false),
        ("No, wait.", false),
    ] {
        LocalSet::new()
            .run_until(async {
                let call = written(&[words], &["DONE All right."]).await;
                call.say().await;
                let turns = if goes { 1 } else { 2 };
                let went: &[&str] = if goes { &[TYPES, "press enter"] } else { &[TYPES] };
                assert_eq!(
                    (call.lines(), call.model.turns()),
                    (went.iter().map(|it| it.to_string()).collect(), turns)
                );
                // They read what they said in any case.
                let is_shown = call.news().contains(&News::Answered(words.into()));
                assert_eq!(is_shown, goes, "{words}");
            })
            .await;
    }
}

/// "Cancel" is for the text that waits, and for no button of the app.
#[tokio::test(start_paused = true)]
async fn it_never_goes_out_after_a_no() {
    for (words, stops) in [
        ("Cancela.", true),
        ("Cancel.", true),
        ("Stop.", true),
        ("Para.", true),
        ("No.", false),
        ("Espera.", false),
    ] {
        LocalSet::new()
            .run_until(async {
                let call = written(&[words], &["DONE All right."]).await;
                call.say().await;
                call.hear(quiet(4000)).await;
                assert_eq!(call.lines(), [TYPES], "{words}");
                let turns = if stops { 1 } else { 2 };
                assert_eq!(call.model.turns(), turns, "{words}");
                assert!(call.world.desk.cancels.borrow().is_empty(), "{words}");
            })
            .await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_noise_is_no_more_of_it() {
    LocalSet::new()
        .run_until(async {
            let call = written(&["(cough)"], &[]).await;
            call.say().await;
            assert_eq!(call.lines(), [TYPES]);
            call.hear(quiet(2000)).await;
            assert_eq!((call.lines().len(), call.model.turns()), (2, 1));
        })
        .await;
}

/// Whoever turns the microphone off has said it all.
#[tokio::test(start_paused = true)]
async fn it_goes_out_when_nobody_hears_them_any_more() {
    LocalSet::new()
        .run_until(async {
            let call = written(&["and that"], &[]).await;
            assert!(call.live.may_go_on());
            let began = Instant::now();
            call.live.finishes().await;
            assert_eq!(call.lines(), [TYPES, "press enter"]);
            assert!(began.elapsed() < Duration::from_millis(100) && !call.live.may_go_on());
            // Not in the middle of what may be a "no".
            let call = written(&["and that"], &[]).await;
            call.hear(speech(600)).await;
            call.live.finishes().await;
            drop(call.live);
            sleep(REST).await;
            assert_eq!(call.world.desk.lines.borrow().len(), 1);
        })
        .await;
}

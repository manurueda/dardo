//! They go on right behind a sentence, so soon that nobody can have taken them to be through. It begins all the same,
//! unless more is known of what they want before anything has come of it: then it is as if nobody had begun.

use super::*;

const MAIL: &str = "Open the mail.";
const BOTH: &str = "Open the mail. Then find the train.";
const TRAIN: &str = "find the train";

/// So long they are silent between two sentences.
const A_BREATH: usize = 300;

/// They have said it all, in pieces with a breath between them, and nobody works before the end: what was asked last.
async fn asked_as_ever(said: &[&str], replies: [Reply; 2]) -> String {
    let ever = async {
        let call = Call::start(ok(said), replies).await;
        for silent in [A_BREATH, A_WHILE] {
            call.hear(speech(600)).await;
            call.hear(quiet(silent)).await;
        }
        call.model.prompt(1)
    };
    LocalSet::new().run_until(ever).await
}

#[tokio::test(start_paused = true)]
async fn a_sentence_is_done_while_they_say_the_next_one() {
    plays(async {
        let replies = [
            after(700, "press cmd+1\nDONE"),
            Reply::from("press cmd+2\nDONE Here it is."),
        ];
        let answers = [writes([now(10, "open the mail")]), writes([now(11, TRAIN)])];
        let call = WithAList::start(&[MAIL, BOTH], replies, answers).await;
        call.talks(600, A_BREATH).await;
        assert_eq!((call.ran(), call.model.turns()), (vec![], 1));
        call.hear(speech(1_500)).await;
        assert_eq!(call.ran(), ["press cmd+1"], "while they talk");
        call.hear(quiet(A_WHILE)).await;
        assert_eq!((call.ran(), call.model.turns()), (vec!["press cmd+2".into()], 2));
        assert_eq!(call.told(), ["Here it is."]);
        let told = call.model.prompt(1);
        assert!(told.contains(TRAIN) && !told.contains(MAIL), "{told}");
        assert!(call.is_through(), "{:?}", call.states());
    })
    .await;
}

/// Whatever the Director makes of it meanwhile, unless it says that the first one stands by itself.
#[tokio::test(start_paused = true)]
async fn when_nothing_has_come_of_it_all_is_one_question_as_ever() {
    let replies = || {
        [
            after(4_000, "press cmd+1\nDONE One."),
            Reply::from("press cmd+2\nDONE Both."),
        ]
    };
    for said in [[MAIL, BOTH], ["Open the mail.", "Open the mail of last week."]] {
        let ever = asked_as_ever(&said, replies()).await;
        for answer in [writes([Line::Wait]), writes([Line::Done]), Answer::Never, Answer::Fails] {
            plays(async {
                let call = WithAList::start(&said, replies(), [answer]).await;
                call.talks(600, A_BREATH).await;
                call.talks(600, A_WHILE).await;
                assert_eq!((call.model.turns(), call.model.prompt(1)), (2, ever.clone()));
                assert_eq!(
                    (call.ran(), call.told()),
                    (vec!["press cmd+2".into()], vec!["Both.".into()])
                );
                assert!(call.is_through(), "{:?}", call.states());
            })
            .await;
        }
    }
}

/// "Open the calendar." It is open by then, and they go on: "… of next week".
#[tokio::test(start_paused = true)]
async fn when_the_sentence_only_seemed_to_be_over_the_model_hears_the_rest_of_it() {
    for (first, words) in [
        ("press cmd+1\nDONE", "Open the calendar of next week."),
        ("press cmd+1\nDONE", "Open the calendar. Of next week."),
    ] {
        plays(async {
            let replies = [first, "press cmd+2\nDONE Here."];
            let answers = [writes([Line::Wait]), writes([now(10, "go to next week")])];
            let call = WithAList::start(&["Open the calendar.", words], replies, answers).await;
            call.talks(600, A_BREATH).await;
            call.hear(speech(900)).await;
            assert_eq!(call.ran(), ["press cmd+1"], "{words}");
            call.hear(quiet(A_WHILE)).await;
            assert_eq!(
                (call.ran(), call.told()),
                (vec!["press cmd+2".into()], vec!["Here.".into()]),
                "{words}"
            );
            let told = call.model.prompt(1);
            assert!(call.model.turns() == 2 && told.contains("next week"), "{words}: {told}");
            assert!(call.is_through(), "{words}: {:?}", call.states());
        })
        .await;
    }
}

/// They have not finished, and the gate hears that.
#[tokio::test(start_paused = true)]
async fn what_sends_waits_until_they_have_finished() {
    plays(async {
        let said = [
            "Open the mail and send it.",
            "Open the mail and send it. Then find the train.",
        ];
        let replies = ["press cmd+1\npress enter\nDONE Sent.", "press cmd+2\nDONE Here it is."];
        let answers = [writes([Line::Wait]), writes([now(10, TRAIN)])];
        let call = WithAList::start(&said, replies, answers).await;
        let desk = &call.world.desk;
        desk.takes.set(Duration::from_millis(800));
        sends_after(desk, 1);
        call.talks(600, A_BREATH).await;
        call.talks(1_500, 400).await;
        assert_eq!(call.ran(), ["press cmd+1", "press enter"], "it is only tried");
        assert_eq!(call.told(), [""; 0]);
        call.hear(quiet(A_WHILE)).await;
        assert_eq!(call.ran(), ["press enter", "press cmd+2"]);
        assert_eq!(
            (call.told(), call.model.turns()),
            (vec!["Sent.".into(), "Here it is.".into()], 2)
        );
        assert!(call.is_through(), "{:?}", call.states());
    })
    .await;
}

/// "Open the mail." And before it is over: "Stop."
#[tokio::test(start_paused = true)]
async fn a_stop_behind_it_ends_it() {
    plays(async {
        let replies = ["press cmd+1\npress cmd+2\npress cmd+3\nDONE Here."];
        let said = [MAIL, "Open the mail. Stop."];
        let call = WithAList::start(&said, replies, [writes([Line::Wait])]).await;
        call.world.desk.takes.set(Duration::from_secs(1));
        call.talks(600, A_BREATH).await;
        call.talks(500, A_WHILE).await;
        assert_eq!((call.ran(), call.told()), (vec!["press cmd+1".into()], vec![]));
        assert!(call.model.turns() == 1 && call.is_through(), "{:?}", call.states());
    })
    .await;
}

/// "Open the" … "mail". Nothing begins with half a sentence, however soon the model answers. Whoever writes down what they
/// say puts a mark behind a whole one, and hardly ever behind half of one.
#[tokio::test(start_paused = true)]
async fn nothing_begins_behind_half_a_sentence() {
    for half in [
        "Open the.",
        "Open the mail",
        "Open the mail…",
        "Open the mail...",
        "Mail.",
    ] {
        plays(async {
            let replies = ["press cmd+1\nDONE", "press cmd+2\nDONE Here."];
            let call = WithAList::start(&[half, MAIL], replies, []).await;
            call.talks(600, A_BREATH).await;
            call.hear(speech(1_500)).await;
            assert_eq!(call.ran(), [""; 0], "{half}");
            call.hear(quiet(A_WHILE)).await;
            assert_eq!(
                (call.ran(), call.told()),
                (vec!["press cmd+2".into()], vec!["Here.".into()]),
                "{half}"
            );
            assert!(call.is_through(), "{half}: {:?}", call.states());
        })
        .await;
    }
}

/// The microphone was off for a moment, in the middle of a word. So nobody knows how that sentence ended.
#[tokio::test(start_paused = true)]
async fn nothing_begins_behind_a_sentence_that_was_cut_off() {
    for (nothing, first) in [(quiet(A_BREATH), &["press cmd+1"][..]), (turned_off(A_BREATH), &[])] {
        plays(async {
            let replies = ["press cmd+1\nDONE", "press cmd+2\nDONE Here."];
            let call = WithAList::start(&[MAIL, BOTH], replies, [writes([Line::Wait]), writes([now(10, TRAIN)])]).await;
            call.hear([speech(600), nothing].concat()).await;
            call.hear(speech(1_500)).await;
            assert_eq!(call.ran(), first);
            call.hear(quiet(A_WHILE)).await;
            assert_eq!(call.ran(), ["press cmd+2"]);
            assert!(call.is_through(), "{:?}", call.states());
        })
        .await;
    }
}

/// They mute it in the middle of the second one. That is for nobody, and the first is done to its end, once.
#[tokio::test(start_paused = true)]
async fn what_has_begun_goes_on_when_nobody_hears_the_rest() {
    for first in [0, 3_000] {
        plays(async {
            let replies = [after(first, "press cmd+1\npress cmd+2\nDONE Here.")];
            let call = WithAList::start(&[MAIL, BOTH], replies, [writes([Line::Wait])]).await;
            call.talks(600, A_BREATH).await;
            call.hear(speech(500)).await;
            let is_over = tokio::time::timeout(Duration::from_mins(10), call.live.finishes());
            assert!(is_over.await.is_ok(), "{first}: {:?}", call.states());
            assert_eq!(call.ran(), ["press cmd+1", "press cmd+2"], "{first}");
            assert!(
                call.model.turns() == 1 && call.is_through(),
                "{first}: {:?}",
                call.states()
            );
        })
        .await;
    }
}

/// The model asks which one while they go on. They have not seen that, so what they say next is no answer to it: they are
/// asked at the end, and the rest waits behind their answer.
#[tokio::test(start_paused = true)]
async fn what_the_model_asks_meanwhile_they_are_asked_at_the_end() {
    plays(async {
        let replies = [
            "press cmd+1\nDONE Which one?",
            "press cmd+2\nDONE",
            "press cmd+3\nDONE There.",
        ];
        let answers = [writes([Line::Wait]), writes([now(10, TRAIN)])];
        let call = WithAList::start(&[MAIL, BOTH, "The one from work."], replies, answers).await;
        call.talks(600, A_BREATH).await;
        call.talks(1_500, 400).await;
        assert_eq!((call.ran(), call.told()), (vec!["press cmd+1".into()], vec![]));
        call.hear(quiet(A_WHILE)).await;
        assert_eq!((call.ran(), call.told()), (vec![], vec!["Which one?".into()]));
        call.talks(600, A_WHILE).await;
        assert_eq!(call.ran(), ["press cmd+2", "press cmd+3"]);
        assert_eq!((call.told(), call.model.turns()), (vec!["There.".into()], 3));
        assert!(call.is_through(), "{:?}", call.states());
    })
    .await;
}

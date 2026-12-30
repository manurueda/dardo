//! A picture that they ask for: who is told how one is painted, and what comes of its lines.

use super::*;
use crate::picture::NOTE;

const PICTURE: &str = "draw \"M100 50L200 50L200 100L100 100Z\" fill=yellow\ndraw \"M190 70L250 70\"\npour\nDONE";

#[tokio::test(start_paused = true)]
async fn who_wants_a_picture_gets_it_line_by_line_and_without_words() {
    LocalSet::new()
        .run_until(async {
            let words = ["draw me a giraffe", "draw me a cat"];
            let call = Call::start(ok(&words), [PICTURE, PICTURE]).await;
            call.world.desk.draws.set(true);
            call.say().await;
            let told = call.model.prompt(0);
            assert!(told.contains(NOTE) && told.contains("[A screenshot"), "{told}");
            let lines = [
                "drag \"M100 50L200 50L200 100L100 100L100 50\"",
                "drag \"M201 70L250 70\"",
            ];
            assert_eq!(
                (call.lines(), call.model.turns()),
                (lines.map(String::from).to_vec(), 1)
            );
            // It took no bucket, so there is none, and only that is said.
            let said: Vec<News> = call
                .news()
                .into_iter()
                .filter(|news| matches!(news, News::Says(_)))
                .collect();
            assert_eq!(said, [says(ENGLISH.meanwhile.no_colors)]);
            call.say().await;
            assert!(!call.model.prompt(1).contains(NOTE), "it has read that");
            assert_eq!(
                call.lines(),
                [lines, lines].concat(),
                "another picture hides nothing of the first"
            );
        })
        .await;
}

#[tokio::test(start_paused = true)]
async fn nobody_else_pays_for_how_to_paint() {
    LocalSet::new()
        .run_until(async {
            for (words, draws) in [("draw me a giraffe", false), ("open the mail", true)] {
                let call = Call::start(ok(&[words]), [PRESS]).await;
                call.world.desk.draws.set(draws);
                call.say().await;
                let told = call.model.prompt(0);
                assert!(!told.contains("picture"), "{told}");
            }
        })
        .await;
}

//! A picture that they ask for: who is told how one is painted, and what comes of its lines.

use dardo_kernel::model::Space;

use super::*;
use crate::picture::note;

const PICTURE: &str = "draw \"M100 50L200 50L200 100L100 100Z\" fill=yellow\ndraw \"M190 70L250 70\"\npour\nDONE";
/// Inside of that one.
const ANOTHER: &str = "draw \"M120 60L180 60L180 90L120 90Z\" fill=red\npour\nDONE";

/// What the model says of a screen that comes before the words.
const SEEN: &str = ".";

#[tokio::test(start_paused = true)]
async fn who_wants_a_picture_gets_it_line_by_line_and_without_words() {
    LocalSet::new()
        .run_until(async {
            let words = ["draw me a giraffe", "draw me a cat"];
            let call = Call::start(ok(&words), [PICTURE, SEEN, ANOTHER]).await;
            call.world.desk.draws.set(true);
            call.world.paints();
            call.say().await;
            let told = call.model.prompt(0);
            assert!(
                told.contains(&note(Space::Pixels)) && told.contains("[A screenshot"),
                "{told}"
            );
            assert!(told.contains("x 61 to 299, y 11 to 189 in #FFFFFF"), "{told}");
            let lines = [
                "drag \"M100 50L101 50\"",
                "move 283 173",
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
            let told = call.model.prompt(2);
            assert!(told.contains("draw me a cat") && !told.contains("picture"), "{told}");
            // Nothing plain is left there, and the first picture hides nothing of another one.
            let another = [
                "drag \"M120 60L121 60\"",
                "move 283 173",
                "drag \"M120 60L180 60L180 90L120 90L120 60\"",
            ];
            assert_eq!(call.lines(), [&lines[..], &another[..]].concat());
        })
        .await;
}

/// The screenshot is not sent again.
#[tokio::test(start_paused = true)]
async fn it_is_told_of_the_canvas_on_a_screen_that_it_has_seen() {
    LocalSet::new()
        .run_until(async {
            let words = ["what is this?", "draw me a giraffe"];
            let call = Call::start(ok(&words), ["DONE A canvas.", PICTURE]).await;
            call.world.desk.draws.set(true);
            call.world.paints();
            call.say().await;
            call.say().await;
            let told = call.model.prompt(1);
            assert!(told.contains("still looks as in the last screenshot"), "{told}");
            assert!(told.contains(&note(Space::Pixels)), "{told}");
            assert!(told.contains("x 61 to 299, y 11 to 189 in #FFFFFF"), "{told}");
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

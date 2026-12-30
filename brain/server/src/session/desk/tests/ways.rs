//! The buttons under what did not work, in the open conversation.

use std::rc::Rc;

use dardo_live::{Desk, Way};

use super::*;

fn says(desk: &dyn Desk, words: &str) {
    desk.tell(News::Talking(true));
    desk.tell(News::Heard {
        words: words.into(),
        means: None,
        complete: true,
        goes_on: false,
        stops: false,
    });
    desk.tell(News::Talking(false));
}

/// What they asked for does not work, and there is a button for another photo.
async fn no_photo(replies: &[&str]) -> (World, Rc<ScriptedModel>, Rc<dyn Desk>) {
    let (world, live) = world(json!({"mode": "drive"}), config());
    let kept = ScriptedModel::new(replies.iter().copied());
    world.services.kept.replace(Some(kept.clone()));
    let desk = desk(&world, &live).await;
    says(&*desk, "send the photo to Ana");
    let another = Way::Written {
        says: "Another photo".into(),
        order: "Do the same with another photo".into(),
        icon: "file".into(),
    };
    desk.tell(News::Failed(Failure {
        ways: vec![another, Way::Again],
        ..Failure::because("It is gone.")
    }));
    (world, kept, desk)
}

/// It does what a press would do, and the conversation goes on with what came of it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_words_of_a_button_begin_a_job_of_their_own() {
    for (words, order) in [
        ("another photo.", "Do the same with another photo"),
        ("Repeat", "send the photo to Ana"),
    ] {
        let (_world, kept, desk) = no_photo(&["press tab\nDONE Sent."]).await;
        says(&*desk, words);
        let Ordered::Done(done) = desk.order(words).unwrap().run.await else {
            panic!("{words}");
        };
        assert!(done.starts_with(&format!("{order} (done: Sent.")), "{done}");
        let told = kept.prompt(0);
        assert!(told.contains(&format!("[the user asks] {order}")), "{told}");
        assert!(told.contains("It is gone."), "{told}");
        assert!(desk.order(words).is_none(), "that was all of it");
    }
}

/// "Repeat" may be about anything by then.
#[tokio::test(flavor = "local", start_paused = true)]
async fn only_what_they_say_next_can_be_about_a_button() {
    let (_world, _, desk) = no_photo(&[]).await;
    // Nobody understood the first of these.
    desk.tell(News::Talking(true));
    desk.tell(News::Talking(false));
    says(&*desk, "what time is it?");
    assert!(desk.order("Repeat").is_some(), "they still talk");
    desk.tell(News::Talking(true));
    assert!(desk.order("Repeat").is_none());
}

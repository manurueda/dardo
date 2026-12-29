//! A longer message that goes out again and again is asked about on a card of its own.

use super::*;

async fn asks(world: &World, id: &str) {
    let question = json!({
        "confirm_id": id, "summary": "Send “How is the move going?” to Ada every 10 min without asking?",
        "countdown_s": 1800.0,
        "message": {
            "to": "To Ada", "app": "Chat", "text": "How is the move going? What time does the van come?",
            "how": ["Every 10 min without asking, until you stop it."], "asks": "Send it?",
        },
    });
    world.say("confirm.request", question).await;
    let scene = world.scene();
    assert_eq!((scene.payment, scene.answers), (Some("asks"), Some(["No", "Yes"])));
}

/// They may read it for as long as the brain waits, which knows best what came of it.
#[tokio::test(flavor = "local")]
async fn what_they_press_reaches_the_brain() {
    let world = World::ready().await;
    for (id, touch, yes) in [("yes", Touch::Yes, true), ("no", Touch::No, false)] {
        asks(&world, id).await;
        after(600.0).await;
        assert_eq!(answers(&world), []);
        world.touch(touch).await;
        assert_eq!(answers(&world), [(id.into(), yes)]);
        world.label("Working").await;
        after(3.0).await;
        assert_eq!((world.scene().asks, world.scene().payment), (None, None), "{id}");
    }
}

#[tokio::test(flavor = "local")]
async fn its_card_goes_once_they_have_answered_aloud() {
    let world = World::ready().await;
    asks(&world, "aloud").await;
    world.label("Working").await;
    after(1.0).await;
    assert_eq!((answers(&world), world.scene().payment), (vec![], None));
}

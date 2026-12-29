//! "Is Marta your partner?": whether to keep what they said in passing.

use dardo_protocol::brain::KnowHow;

use super::*;

const EIGHT: Duration = Duration::from_secs(8);

impl World {
    /// The brain would keep what they said of that name. What became of it before the app is told anything else?
    async fn offers(&self, id: &str, name: &str) -> Vec<(String, KnowHow)> {
        let question = format!("Is {name} your partner?");
        let offer = json!({"offer_id": id, "name": name, "question": question});
        self.say("know.offer", offer).await;
        self.became()
    }

    /// What the brain has heard of its lines since the last time.
    fn became(&self) -> Vec<(String, KnowHow)> {
        let heard = self.brain().heard().into_iter().filter_map(|event| match event {
            ClientEvent::KnowReply(reply) => Some((reply.offer_id, reply.how)),
            _ => None,
        });
        heard.collect()
    }

    fn asked(&self) -> Option<String> {
        self.scene().offer.map(|(question, _)| question)
    }

    fn offered(&self) -> PathBuf {
        self.places().folder.join("knows.offers.json")
    }

    /// It is the next day, as far as that file goes.
    fn sleeps(&self) {
        let mut there: Value = serde_json::from_slice(&fs::read(self.offered()).unwrap()).unwrap();
        there["asked"] = json!(vec!["2026-12-01"; 3]);
        fs::write(self.offered(), there.to_string()).unwrap();
    }
}

fn of(id: &str, how: KnowHow) -> Vec<(String, KnowHow)> {
    vec![(id.into(), how)]
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn they_are_asked_once_and_the_line_goes_by_itself() {
    let world = World::ready().await;
    assert_eq!(world.offers("offer_1", "Marta").await, of("offer_1", KnowHow::Shown));
    let there = Some(("Is Marta your partner?".to_owned(), "Remember it"));
    assert_eq!(world.scene().offer, there);
    sleep(EIGHT - Duration::from_millis(100)).await;
    settle().await;
    assert_eq!((world.scene().offer, world.became()), (there, vec![]));
    sleep(Duration::from_millis(200)).await;
    settle().await;
    assert_eq!((world.asked(), world.became()), (None, of("offer_1", KnowHow::Gone)));
    // However the model writes it the next time.
    assert_eq!(world.offers("offer_2", "MARTA").await, of("offer_2", KnowHow::Gone));
    assert_eq!(world.asked(), None);
    assert_eq!(world.offers("offer_3", "Nora").await, of("offer_3", KnowHow::Shown));
}

/// Neither their yes nor what comes in between is a no.
#[tokio::test(flavor = "local", start_paused = true)]
async fn only_what_they_turn_down_is_not_asked_again() {
    let press = async |world: &World| world.touch(Touch::Offer(KnowHow::Yes)).await;
    let world = World::ready().await;
    world.offers("offer_1", "Marta").await;
    press(&world).await;
    assert_eq!((world.asked(), world.became()), (None, of("offer_1", KnowHow::Yes)));
    press(&world).await;
    assert_eq!(world.became(), [], "nobody asks any more");
    world.offers("offer_2", "Marta").await;
    let over = |id: &str, again: bool| json!({"offer_id": id, "again": again});
    world.say("know.over", over("offer_1", false)).await;
    assert!(world.asked().is_some(), "that is another one");
    world.say("know.over", over("offer_2", true)).await;
    assert_eq!((world.asked(), world.became()), (None, vec![]), "the brain knows that");
    assert_eq!(world.offers("offer_3", "Marta").await, of("offer_3", KnowHow::Shown));
    world.say("know.over", over("offer_3", false)).await;
    assert_eq!(world.asked(), None);
    world.sleeps();
    assert_eq!(
        world.offers("offer_4", "Marta").await,
        of("offer_4", KnowHow::Gone),
        "they said no"
    );
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn three_times_a_day_are_enough() {
    let world = World::ready().await;
    for name in ["Marta", "Nora", "Theo"] {
        assert_eq!(world.offers(name, name).await, of(name, KnowHow::Shown));
        world.mac.touch(Takeover::Escape);
        settle().await;
        assert_eq!((world.asked(), world.became()), (None, of(name, KnowHow::Gone)));
    }
    assert_eq!(world.offers("offer_4", "Ada").await, of("offer_4", KnowHow::Gone));
    world.sleeps();
    assert_eq!(world.offers("offer_5", "Ada").await, of("offer_5", KnowHow::Shown));
    assert_eq!(world.offers("offer_6", "Marta").await, of("offer_6", KnowHow::Gone));
}

/// One thing at a time stands beside the companion, and a yes is to that.
#[tokio::test(flavor = "local", start_paused = true)]
async fn it_waits_until_nothing_else_is_there() {
    let world = World::ready().await;
    world.say("say", json!({"text": "I have written to Marta."})).await;
    assert_eq!(world.offers("offer_1", "Marta").await, []);
    assert_eq!(world.asked(), None);
    let comes = async {
        while world.asked().is_none() {
            sleep(Duration::from_millis(100)).await;
            settle().await;
        }
    };
    timeout(EIGHT, comes).await.expect("it comes");
    assert_eq!(world.scene().bubble, None);
    assert_eq!(world.became(), of("offer_1", KnowHow::Shown));
    // Whoever has not seen it has turned nothing down.
    world.say("say", json!({"text": "Done."})).await;
    world.offers("offer_2", "Nora").await;
    world.mac.touch(Takeover::Escape);
    settle().await;
    assert_eq!(world.became(), of("offer_2", KnowHow::Gone));
    sleep(Duration::from_secs(9)).await;
    settle().await;
    assert_eq!(world.offers("offer_3", "Nora").await, of("offer_3", KnowHow::Shown));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn nobody_is_asked_who_wants_no_memory_or_is_not_there() {
    let world = World::ready().await;
    world.mac.locked.set(true);
    assert_eq!(world.offers("offer_1", "Marta").await, of("offer_1", KnowHow::Gone));
    world.mac.locked.set(false);
    assert_eq!(world.offers("offer_2", "Marta").await, of("offer_2", KnowHow::Shown));
    // They have gone, and it goes without them.
    world.mac.locked.set(true);
    sleep(EIGHT).await;
    settle().await;
    assert_eq!(world.became(), of("offer_2", KnowHow::Gone));
    world.mac.locked.set(false);
    assert_eq!(world.offers("offer_3", "Marta").await, of("offer_3", KnowHow::Shown));
    // With the session goes what it asked.
    world.another_session().await;
    assert_eq!(world.asked(), None);
    assert!(world.offered().exists());
    world.wish(Wish::Forget).await;
    assert!(!world.offered().exists());
    world.change(|settings| settings.memory = false).await;
    assert_eq!(world.offers("offer_4", "Marta").await, of("offer_4", KnowHow::Gone));
}

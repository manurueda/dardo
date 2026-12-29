//! What they told Dardo to remember: they see it once it is in their file, and only then.

use dardo_kernel::config::Book;
use dardo_lines::itself::{Part, part_of};

use super::*;

impl World {
    /// The brain keeps it, and then says something.
    async fn keeps(&mut self, change: impl FnOnce(&mut Book)) -> Option<String> {
        let own = self.brains.started().last().unwrap().remembered.clone();
        own.change_book(change);
        self.say("say", json!({"text": "Noted."})).await;
        self.scene().kept
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn they_see_what_it_has_kept_and_it_goes_by_itself() {
    let mut world = World::ready().await;
    let train = "I take the train".to_owned();
    let kept = world.keeps(|book| book.sentences.push(train)).await;
    assert_eq!(kept.as_deref(), Some("Saved: I take the train"));
    sleep(Duration::from_secs(5)).await;
    assert_eq!(world.scene().kept, None);
    // Something else holds now, and later nothing does.
    let kept = world.keeps(|book| book.sentences = vec!["I walk".into()]).await;
    assert_eq!(kept.as_deref(), Some("Saved: I walk"));
    sleep(Duration::from_secs(5)).await;
    assert_eq!(world.keeps(|book| book.sentences.clear()).await, None);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_card_is_kept_by_its_name() {
    let mut world = World::ready().await;
    let kept = world
        .keeps(|book| {
            book.sentences.push("I walk".into());
            book.cards.push(marta());
        })
        .await;
    assert_eq!(kept.as_deref(), Some("Saved: I walk. Marta"));
    sleep(Duration::from_secs(5)).await;
    let kept = world.keeps(|book| book.cards[0].text = "My sister".into()).await;
    assert_eq!(kept.as_deref(), Some("Saved: Marta"), "it says something else of her");
    sleep(Duration::from_secs(5)).await;
    // They write there by hand, and that is no news to them.
    fs::write(knows_file(&world.places()), "- I run\n").unwrap();
    world.wish(Wish::Ask("open Notes".into())).await;
    assert_eq!((world.knows(), world.scene().kept), (vec!["I run".into()], None));
}

/// One thing opens where it stands, and more than one all that it knows.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_press_on_it_opens_what_it_has_kept() {
    let mut world = World::ready().await;
    let kept: [(fn(&mut Book), _); 3] = [
        (|book| book.sentences.push("I walk".into()), Some("About me")),
        (|book| book.cards.push(marta()), Some("Marta")),
        (
            |book| {
                book.sentences.push("I run".into());
                book.cards[0].text = "My sister".into();
            },
            None,
        ),
    ];
    for (change, card) in kept {
        world.keeps(change).await;
        let opens = world.scene().kept_opens.unwrap();
        let part = Part::Knows(card.map(Into::into));
        assert_eq!(part_of(&opens), Some(part), "{opens}");
    }
}

/// Its file cannot be written, so what it says is why.
#[tokio::test(flavor = "local")]
async fn what_is_not_in_their_file_is_not_said_to_be() {
    let mut world = World::ready().await;
    fs::create_dir_all(knows_file(&world.places()).join("in the way")).unwrap();
    let kept = world.keeps(|book| book.sentences.push("I walk".into())).await;
    assert_eq!(kept, None);
    assert_eq!(world.scene().pill, "Could not save what it remembers");
}

/// The file is read again before each thing that they ask for, and the next brain is given the same.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_it_has_kept_is_said_once() {
    let mut world = World::ready().await;
    let kept = world.keeps(|book| book.cards.push(marta())).await;
    assert_eq!(kept.as_deref(), Some("Saved: Marta"));
    sleep(Duration::from_secs(3)).await;
    world.wish(Wish::Ask("open Notes".into())).await;
    world.another_session().await;
    world.say("say", json!({"text": "Done."})).await;
    assert!(world.scene().kept.is_some());
    sleep(Duration::from_secs(2)).await;
    assert_eq!(world.scene().kept, None, "it goes when the first one does");
    assert_eq!(world.knows(), ["Marta: My partner"]);
}

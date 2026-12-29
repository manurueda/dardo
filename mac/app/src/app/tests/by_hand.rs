//! The page where all stands that they told Dardo to remember: they change it there themselves.

use dardo_kernel::config::Book;

use super::*;

impl World {
    async fn changes(&self, change: impl FnOnce(&mut Book) + Send + 'static) {
        self.wish(Wish::Know(Box::new(change))).await;
    }

    /// What the page shows.
    fn shows(&self) -> Vec<String> {
        let book = &self.view().known.book;
        let cards = book.cards.iter().map(Card::told);
        book.sentences.iter().cloned().chain(cards).collect()
    }

    /// What a model is told of.
    fn is_told(&self) -> Book {
        let started = self.brains.started();
        started.last().unwrap().remembered.book().unwrap()
    }
}

/// It is in their file, on the page and with the brain, and nothing tells them what they have just done.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_change_there_holds_at_once() {
    let mut world = World::ready().await;
    world
        .changes(|book| {
            book.sentences.push("I walk".into());
            book.cards.push(marta());
        })
        .await;
    assert_eq!(world.shows(), ["I walk", "Marta: My partner"]);
    assert_eq!(world.knows(), world.shows());
    assert_eq!(world.is_told(), world.view().known.book);
    assert_eq!(world.scene().kept, None);
    assert!(world.view().knows_them);
    // They write in the file by hand, and nobody has looked since.
    fs::write(
        knows_file(&world.places()),
        "- I walk\n## Marta\nMy partner\n## Nora\nMy sister\n",
    )
    .unwrap();
    world
        .changes(|book| book.cards.retain(|card| card.name != "Marta"))
        .await;
    assert_eq!(world.shows(), ["I walk", "Nora: My sister"]);
    assert_eq!(world.knows(), world.shows());
    assert_eq!(world.is_told(), world.view().known.book);
}

/// The brain was told of her a moment ago, and the app has not heard of it. They throw her away, and she stays away.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_throw_away_does_not_come_back() {
    let mut world = World::ready().await;
    let own = world.brains.started().last().unwrap().remembered.clone();
    own.change_book(|book| book.cards.push(marta()));
    world
        .changes(|book| book.cards.retain(|card| card.name != "Marta"))
        .await;
    world.say("say", json!({"text": "Noted."})).await;
    assert_eq!((world.shows(), world.knows()), (vec![], vec![]));
    assert_eq!(world.is_told(), Book::default());
}

/// Whoever goes back to an older version finds it there, too.
#[tokio::test(flavor = "local", start_paused = true)]
async fn an_older_version_has_what_they_changed_there() {
    let mut world = World::ready().await;
    world.changes(|book| book.cards.push(marta())).await;
    let file = memory_file(&world.places());
    let mirror = fs::read_to_string(&file).unwrap();
    assert!(mirror.contains("Marta: My partner"), "{mirror}");
    world.changes(|book| book.cards.clear()).await;
    let mirror = fs::read_to_string(&file).unwrap();
    assert!(!mirror.contains("Marta"), "{mirror}");
}

/// The page still has it, and they hear why it is nowhere else.
#[tokio::test(flavor = "local")]
async fn what_could_not_be_written_is_said() {
    let mut world = World::ready().await;
    fs::create_dir_all(knows_file(&world.places()).join("in the way")).unwrap();
    world.changes(|book| book.sentences.push("I walk".into())).await;
    assert_eq!(world.scene().pill, "Could not save what it remembers");
    assert_eq!(world.shows(), ["I walk"]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_wants_no_memory_has_nothing_there() {
    let mut world = World::ready().await;
    world.changes(|book| book.cards.push(marta())).await;
    world.change(|settings| settings.memory = false).await;
    assert_eq!(world.view().known, Arc::default());
    world.changes(|book| book.sentences.push("I walk".into())).await;
    assert_eq!(world.view().known, Arc::default());
    // It is all there once they want one again.
    world.change(|settings| settings.memory = true).await;
    assert_eq!(world.shows(), ["Marta: My partner"]);
}

/// When she was needed last, for the page.
#[tokio::test(flavor = "local", start_paused = true)]
async fn it_shows_when_a_card_was_needed_last() {
    let mut world = World::ready().await;
    world.changes(|book| book.cards.push(marta())).await;
    let last = |world: &World| world.view().known.last["Marta"];
    assert_eq!(last(&world).used, None, "nobody has named her");
    let own = world.brains.started().last().unwrap().remembered.clone();
    own.need(|_| vec!["Marta".into()]);
    world.say("say", json!({"text": "Done."})).await;
    assert!(last(&world).used.is_some_and(|used| used >= last(&world).kept));
    assert!(world.view().known.asleep.is_empty());
}

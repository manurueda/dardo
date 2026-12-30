//! What did not work, and the buttons to go on.

use dardo_stage::{Icon, Way};

use super::reporting::title;
use super::*;

const LOCKED: &str = "The budget is locked. Where do I put the total?";

impl World {
    async fn fails_with(&self, what: &str, ways: Value) {
        let error = json!({"code": "failed", "message": what, "tried": [format!("Open it: {what}")], "ways": ways});
        self.say("error", error).await;
    }

    /// What stands on each card, and the words of its buttons.
    fn cards(&self) -> Vec<(String, Vec<String>)> {
        let words = |ways: Vec<Way>| ways.into_iter().map(|way| way.says).collect();
        let cards = self.scene().failures.into_iter();
        cards.map(|(what, ways)| (what, words(ways))).collect()
    }
}

fn proposed() -> Value {
    json!([
        {"says": "Another file", "order": "Write the total in another file", "icon": "file"},
        {"says": "Repeat", "order": "write the total in the budget", "icon": "again"},
        {"says": "A third one", "order": "write it on paper", "icon": "umbrella"}
    ])
}

/// Whoever thinks may have written it, and nobody may take it for something that they typed.
#[tokio::test(flavor = "local")]
async fn a_button_sends_its_order_as_no_words_of_theirs() {
    let world = World::ready().await;
    world.fails_with(LOCKED, proposed()).await;
    let button = |says: &str, icon, order: &str| Way {
        says: says.into(),
        icon,
        press: Touch::GoesOn(order.into()),
    };
    let ways = vec![
        button("Another file", Icon::File, "Write the total in another file"),
        button("Repeat", Icon::Again, "write the total in the budget"),
    ];
    let press = ways[0].press.clone();
    assert_eq!(world.scene().failures, [(LOCKED.into(), ways)], "there is room for two");
    world.fails_with("The copy is locked, too.", json!([])).await;
    assert_eq!(world.cards().len(), 2);

    world.brain().heard();
    world.touch(press).await;
    assert!(world.cards().is_empty(), "they want something new");
    let heard = world.brain().heard();
    let orders: Vec<_> = (heard.iter())
        .filter_map(|event| match event {
            ClientEvent::InputTextAppend(said) => Some((&*said.text, said.replay)),
            _ => None,
        })
        .collect();
    assert_eq!(orders, [("Write the total in another file", Some(true))]);
}

#[tokio::test(flavor = "local")]
async fn each_card_reports_what_it_is_about() {
    let world = World::ready().await;
    world.fails_with("It is gone.", json!([])).await;
    world.fails_with(LOCKED, proposed()).await;
    world.touch(Touch::Report("It is gone.".into())).await;
    assert_eq!(title(&world).as_deref(), Some("It is gone."), "not the last one");
    assert_eq!(world.cards().len(), 1, "nobody has read the other one yet");
    world.touch(Touch::Report(LOCKED.into())).await;
    assert_eq!(title(&world).as_deref(), Some(LOCKED));
    assert!(world.cards().is_empty());
}

/// The words of a model say nothing of it, and to repeat it would not help.
#[tokio::test(flavor = "local")]
async fn while_macos_keeps_the_apps_from_dardo_the_button_leads_to_its_settings() {
    let world = World::ready().await;
    world.mac.see(Seen::Held(Hold::NoAccess));
    settle().await;
    world.fails_with(LOCKED, proposed()).await;
    let opens = Way {
        says: ENGLISH.first_steps.open_system_settings.into(),
        icon: Icon::Settings,
        press: Touch::OpenSettings,
    };
    assert_eq!(world.scene().failures, [(LOCKED.into(), vec![opens])]);
    world.touch(Touch::OpenSettings).await;
    assert_eq!(*world.mac.opened.borrow(), [Permission::Accessibility]);
}

/// They are at something else by then, and all that they had asked for has ended.
#[tokio::test(flavor = "local")]
async fn when_macos_takes_the_screen_away_they_read_it_and_get_there() {
    let world = World::ready().await;
    let begins = async || {
        let began = json!({"at": 10.0, "said": "write the total in the budget"});
        world.say("order.began", began).await;
    };
    let lose = async || {
        world.lack(Permission::Screen, Access::Denied);
        let why = dardo_eyes::Lost::NotAllowed;
        world.mac.see(Seen::Lost { why, again: false });
        settle().await;
    };
    let give_back = async || {
        world.lack(Permission::Screen, Access::Allowed);
        world.wish(Wish::SeePermissions).await;
        settle().await;
    };
    lose().await;
    assert!(
        world.view().problem.is_some() && world.cards().is_empty(),
        "it was at nothing"
    );
    give_back().await;
    begins().await;
    lose().await;
    let opens = ENGLISH.first_steps.open_system_settings.to_owned();
    let card = [("Dardo cannot see the screen.".into(), vec![opens])];
    assert_eq!(world.cards(), card);
    give_back().await;
    assert!(
        world.cards().is_empty() && world.view().problem.is_none(),
        "it is no longer so"
    );

    begins().await;
    lose().await;
    assert_eq!(world.cards(), card);
    world.touch(Touch::OpenSettings).await;
    assert_eq!(*world.mac.opened.borrow(), [Permission::Screen]);
    assert!(world.cards().is_empty(), "it would lie over them");
}

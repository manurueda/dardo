//! They look at the list of a long request. On the way there their hand stops the work, and once they have looked it
//! goes on by itself.

use dardo_gate::AskedFor;

use super::*;

const ASKS: &str = "read the mail and write it down";
/// It is at the second part when they stop it.
const BEGINS: &str = "plan \"Read the mail\" \"Write it down\"\npress tab\ntick\nshow 9000";
const ENDS: &str = "press escape\ntick\nDONE Both.";

impl World {
    /// The app can say what is in front, and the model that is kept running plays `replies`.
    fn with_lists<const M: usize>(replies: [&str; M]) -> (World, Rc<ScriptedModel>) {
        let config = Config {
            live_provider: "claude-code:m".into(),
            ..judged_by_words()
        };
        let terms = json!({"mode": "drive", "capabilities": ["ax.query", "ax.at"]});
        let world = World::with(terms, ScriptedModel::new([""; 0]), config);
        let model = ScriptedModel::new(replies);
        world.services.kept.replace(Some(model.clone()));
        (world, model)
    }

    async fn is_at_the_list(&self) {
        self.types(ASKS, false).await;
        sleep(Duration::from_secs(1)).await;
        assert_eq!(self.done(), [0, 1]);
    }

    /// How far each list got that they were told of.
    fn done(&self) -> Vec<u64> {
        let lists = self.app.heard("plan.updated");
        lists.iter().map(|list| list["done"].as_u64().unwrap()).collect()
    }

    /// Their hand stops it.
    async fn stops(&self) {
        let nack = json!({"scope": "user-input", "cmd_ids": [], "released": []});
        self.say("computer.input.nack", nack).await;
        sleep(Duration::from_secs(1)).await;
    }

    async fn have_looked(&self) {
        self.say("input.go_on", json!({})).await;
        sleep(Duration::from_secs(2)).await;
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_stopped_for_a_look_at_its_list_goes_on() {
    let (world, model) = World::with_lists([BEGINS, ENDS]);
    world.services.record.keep(true);
    world.is_at_the_list().await;
    world.stops().await;
    assert_eq!(world.states(), [ACTIVE, STOPPED]);
    // Once for each stop.
    for _ in 0..2 {
        world.have_looked().await;
    }
    assert_eq!(world.states(), [ACTIVE, STOPPED, ACTIVE, "done"]);
    assert_eq!((model.turns(), world.done()), (2, vec![0, 1, 1, 2]));
    let told = model.prompt(1);
    let list = "They stopped this in the middle, and want you to go on with it. They had asked: \"read the mail and \
                write it down\". 1 of 2 are over. Next: \"Write it down\".";
    assert!(told.contains("[the user asks] go on") && told.contains(list), "{told}");
    let orders = world.orders();
    let said = |at: usize| (&*orders[at].said, orders[at].by);
    assert_eq!([said(0), said(1)], [(ASKS, By::Typed), ("go on", By::Again)]);
}

/// They may have looked at the list while a page says "Continue".
#[tokio::test(flavor = "local", start_paused = true)]
async fn it_presses_no_button_of_that_name() {
    let (world, _) = World::with_lists([BEGINS, ENDS]);
    world.is_at_the_list().await;
    let names = ["Go on", "Continue"];
    world
        .app
        .shows
        .replace(names.map(|name| named("AXButton", name)).into());
    world.stops().await;
    world.have_looked().await;
    assert_eq!(world.app.lines(), ["press tab", "press escape"]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn nothing_goes_on_after_anything_else() {
    // They asked for something else since.
    let (world, model) = World::with_lists([BEGINS, "DONE It is three.", ENDS]);
    world.is_at_the_list().await;
    world.stops().await;
    world.types("how late is it in Rome?", false).await;
    world.have_looked().await;
    assert_eq!((model.turns(), world.done()), (2, vec![0, 1]));
    // Something of theirs waits for a yes.
    let (world, model) = World::with_lists([BEGINS, ENDS]);
    world.is_at_the_list().await;
    world.stops().await;
    let asks = world.place.client.agrees("Shall I send them?".into(), "Still?".into());
    let (reply, ()) = join(asks, async {
        world.have_looked().await;
        assert_eq!(model.turns(), 1);
        world.types("no", false).await;
    })
    .await;
    assert_eq!(reply, dardo_gate::Reply::No);
    // It was done already.
    let (world, model) = World::with_lists(["plan \"Read it\" \"Write it\"\npress tab\ntick\ntick\nDONE Both."]);
    world.types(ASKS, false).await;
    world.stops().await;
    world.have_looked().await;
    assert_eq!(model.turns(), 1);
}

/// Whoever asked for it now is there. Another program says by itself what is left to do, and a job that repeats comes
/// again.
#[tokio::test(flavor = "local", start_paused = true)]
async fn only_what_they_have_asked_for_themselves_goes_on() {
    for (asked, turns) in [
        (AskedFor::default(), 2),
        (AskedFor::by_a_program("Claude Code"), 1),
        (AskedFor::by_itself(), 1),
    ] {
        let (world, model) = World::with_lists([BEGINS, ENDS]);
        let what = format!("{asked:?}");
        let wanted = Wanted {
            asked: Some(asked),
            ..Wanted::new(ASKS, Origin::Model)
        };
        world.session.planning.begin(wanted).await.unwrap();
        sleep(Duration::from_secs(2)).await;
        assert_eq!(world.done(), [0, 1], "{what}");
        world.stops().await;
        world.have_looked().await;
        assert_eq!(model.turns(), turns, "{what}");
    }
}

/// The conversation knows what it was at. When it only listened, the model of the request goes on.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_was_at_it_takes_it_up() {
    for is_live in [true, false] {
        let (world, model) = World::with_lists([BEGINS, ENDS]);
        world.say("live.start", json!({})).await;
        world.is_at_the_list().await;
        let call = &world.services.call;
        call.at_work.set(is_live);
        world.stops().await;
        call.at_work.set(false);
        world.have_looked().await;
        let went_on = call.goes_on.borrow().clone();
        assert_eq!(
            (went_on.concat(), model.turns()),
            match is_live {
                true => ("go on".to_owned(), 1),
                false => (String::new(), 2),
            }
        );
    }
}

/// The conversation was at something, too, when their hand stopped what somebody else had asked for.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_somebody_else_asked_for_does_not_go_on_as_theirs_while_they_talk_to_it() {
    let mut went_on = vec![];
    for asked in [AskedFor::by_a_program("Claude Code"), AskedFor::by_itself()] {
        let (world, model) = World::with_lists([BEGINS, ENDS]);
        world.say("live.start", json!({})).await;
        let wanted = Wanted {
            asked: Some(asked),
            ..Wanted::new(ASKS, Origin::Model)
        };
        world.session.planning.begin(wanted).await.unwrap();
        sleep(Duration::from_secs(2)).await;
        assert_eq!(world.done(), [0, 1]);
        let call = &world.services.call;
        call.at_work.set(true);
        world.stops().await;
        call.at_work.set(false);
        world.have_looked().await;
        went_on.push((call.goes_on.borrow().concat(), model.turns()));
    }
    assert_eq!(went_on, [(String::new(), 1), (String::new(), 1)]);
}

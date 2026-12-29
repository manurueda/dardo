//! "¿Marta es tu socia?": one line that comes when all is done, for a yes that is to nothing else.

use dardo_live::{Answer, News, Note, Ordered};

use super::remembered::{has_cards, known, plays, says, typed};
use super::*;
use crate::session::live::testing::desk;

/// Nobody asks to remember that.
const PARTNER: &str = "Escribe a Marta, que es mi socia";
const OFFERED: &str = "offer \"Marta\" \"mi socia\" \"ask: ¿Marta es tu socia?\"\nDONE Hecho.";
const MARTA: &str = "Marta: mi socia";
const SECOND: Duration = Duration::from_secs(1);

/// An app that can ask them, with this in their file.
fn asking(page: &str) -> World {
    let terms = json!({"mode": "drive", "capabilities": ["ax.at", "ax.focus", "offers"]});
    let world = World::with(terms, ScriptedModel::new([""; 0]), judged_by_words());
    has_cards(&world, page);
    world
}

impl World {
    /// What they were asked, and is not over.
    fn offer(&self) -> Option<String> {
        let id = self.app.values("know.offer", "offer_id").pop()?;
        let is_over = self.app.values("know.over", "offer_id").contains(&id);
        (!is_over).then_some(id)
    }

    /// They see that line from now on.
    async fn sees_it(&self) -> String {
        let id = self.offer().unwrap();
        self.say("know.reply", json!({"offer_id": id, "how": "shown"})).await;
        id
    }

    /// They ask for something, and see the line behind it. `then`: what the model writes after that.
    async fn is_asked(&self, then: &[&str]) -> (String, Rc<ScriptedModel>) {
        let model = plays(self, &[&[OFFERED], then].concat());
        self.types(PARTNER, false).await;
        (self.sees_it().await, model)
    }

    /// They hold the keys, say this and let them go. What comes `between`?
    async fn holds(&self, words: &str, between: impl AsyncFnOnce()) {
        self.services.speech.texts.borrow_mut().push_back(Ok(words.into()));
        self.session.take(&voice());
        between().await;
        self.say("input.audio.end", json!({})).await;
        sleep(SECOND).await;
    }
}

/// A line of somebody else begins to wait while they answer the offer. Then it is a yes to neither of them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_yes_to_an_offer_is_no_yes_to_anything_else() {
    let world = asking("");
    let (id, _) = world.is_asked(&["press cmd+q\nDONE Done."]).await;
    world
        .holds("Sí.", async || {
            world.session.planning.start(typed("tidy up")).unwrap();
            sleep(SECOND).await;
            assert!(world.waits().is_some());
            let over = json!({"offer_id": id, "again": true});
            assert_eq!(
                world.app.heard("know.over"),
                [over],
                "they may be asked this another time"
            );
        })
        .await;
    assert!(known(&world).is_empty() && world.app.lines().is_empty());
    assert!(world.waits().is_some(), "and it still waits");
    // Now it is to that line, and nothing is on a card.
    world.holds("Sí.", async || {}).await;
    assert_eq!(world.app.lines(), ["press cmd+q"]);
    assert!(known(&world).is_empty());
}

/// Whoever waits for a yes has it for itself, and an offer that falls due then is left.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_yes_to_anything_else_keeps_nothing() {
    let world = asking("");
    let desk = desk(&world, &world.session.live).await;
    let another = ScriptedModel::new(["press cmd+q\nDONE Done."]);
    world.services.kept.replace(Some(another));
    world.types("tidy up", false).await;
    assert!(world.waits().is_some());
    desk.tell(says("Marta es mi socia"));
    desk.offer("Marta", &["mi socia".into()]).unwrap();
    desk.note(Note::Answered(&Answer::Given(String::new())));
    desk.tell(News::Through);
    world.types("Sí", false).await;
    assert_eq!(world.app.lines(), ["press cmd+q"]);
    assert!(world.app.heard("know.offer").is_empty() && known(&world).is_empty());
}

/// However they say it. No model is asked for that, and the next request knows it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_yes_keeps_what_they_read() {
    for yes in ["typed", "heard by the app", "with the keys held", "pressed"] {
        let world = asking("");
        let (id, model) = world.is_asked(&["DONE"]).await;
        let asked = json!({"offer_id": id, "name": "Marta", "question": "¿Marta es tu socia?"});
        assert_eq!(world.app.heard("know.offer"), [asked]);
        assert!(known(&world).is_empty(), "nobody has said yes");
        match yes {
            "typed" => world.types("sí", false).await,
            "heard by the app" => world.types("Vale.", true).await,
            "pressed" => world.say("know.reply", json!({"offer_id": id, "how": "yes"})).await,
            _ => world.holds("Sí, apúntalo.", async || {}).await,
        }
        assert_eq!(known(&world), [MARTA], "{yes}");
        assert_eq!(model.turns(), 1, "{yes}");
        assert!(world.app.heard("error").is_empty() && world.app.lines().is_empty());
        world.types("escribe a mi socia", false).await;
        assert!(model.prompt(1).contains("\n- Marta: mi socia\n"), "{}", model.prompt(1));
    }
}

/// The line is for the end of what they asked for: until then something of that can still ask them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn in_a_conversation_it_comes_once_that_is_through() {
    let world = asking("");
    let desk = desk(&world, &world.session.live).await;
    let talks = |words: &str| {
        desk.tell(News::Talking(true));
        desk.tell(says(words));
        desk.tell(News::Talking(false));
    };
    talks("Marta es mi socia");
    desk.offer("Marta", &["mi socia".into()]).unwrap();
    desk.note(Note::Answered(&Answer::Given("Vale.".into())));
    sleep(SECOND).await;
    assert_eq!(world.offer(), None);
    desk.tell(News::Through);
    sleep(SECOND).await;
    assert_eq!(world.app.values("know.offer", "question"), [MARTA]);
    // They began before it was there.
    assert!(desk.order("Sí").is_none());
    world.sees_it().await;
    assert!(desk.order("Sí").is_none());
    desk.tell(News::Talking(true));
    assert!(desk.order("Sí, pero mañana").is_none());
    let order = desk.order("Sí").unwrap();
    assert!(!order.is_harmless && !order.acts);
    let line = "remember \"Marta\" \"mi socia\"";
    assert_eq!(order.run.await, Ordered::Done(line.into()));
    assert_eq!(known(&world), [MARTA]);
    assert!(desk.order("Sí").is_none(), "they said that once");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_goes_on_with_something_else_is_left_alone() {
    // A no is one, and nothing more: no app is told to cancel, and no model is asked.
    for no in ["no", "No, gracias.", "cancela"] {
        let world = asking("");
        let (id, model) = world.is_asked(&["DONE"]).await;
        world.types(no, false).await;
        assert_eq!(world.app.heard("know.over"), [json!({"offer_id": id})], "{no}");
        assert_eq!(model.turns(), 1, "{no}");
        assert!(world.app.heard("error").is_empty() && world.app.lines().is_empty());
        world.types("sí", false).await;
        assert!(known(&world).is_empty(), "{no}");
    }
    // Whoever wants the next thing has not answered, and is not asked the same again. Thanks are no such answer.
    for (words, over) in [
        ("escribe a Nora", json!({"offer_id": "offer_1"})),
        ("gracias", json!({"offer_id": "offer_1", "again": true})),
    ] {
        let world = asking("");
        let (_, model) = world.is_asked(&["DONE", "DONE"]).await;
        world.types(words, false).await;
        assert_eq!(world.app.heard("know.over"), [over], "{words}");
        assert_eq!(model.turns(), 2, "{words}");
        world.types("sí", false).await;
        assert!(known(&world).is_empty(), "{words}");
    }
}

/// They talk again, something asks them, or what they wanted is not done.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nothing_is_offered_while_something_is_open() {
    for reply in [
        "offer \"Marta\" \"mi socia\"\n¿Le escribo por WhatsApp?",
        "offer \"Marta\" \"mi socia\"\nfailed \"No encuentro a Marta.\" \"Mirar en Slack: no está\"",
    ] {
        let world = asking("");
        plays(&world, &[reply, "DONE"]);
        world.types(PARTNER, false).await;
        assert!(world.app.heard("know.offer").is_empty(), "{reply}");
        // Nor behind the next one, which has nothing to do with it.
        world.types("abre la agenda", false).await;
        assert!(world.app.heard("know.offer").is_empty(), "{reply}");
    }
    let world = asking("");
    let slow = Reply {
        before_first: 5 * SECOND,
        ..Reply::from(OFFERED)
    };
    world.services.kept.replace(Some(ScriptedModel::new([slow])));
    world.types(PARTNER, false).await;
    world.session.take(&voice());
    sleep(5 * SECOND).await;
    assert_eq!(world.states().last().unwrap(), "done");
    assert!(world.app.heard("know.offer").is_empty());
}

/// They begin to talk before they can have read it, and it goes at once: nobody answers what they do not see.
#[tokio::test(flavor = "local", start_paused = true)]
async fn it_goes_when_they_talk_before_it_is_there() {
    let world = asking("");
    plays(&world, &[OFFERED]);
    world.types(PARTNER, false).await;
    let id = world.offer().unwrap();
    world.holds("Sí.", async || {}).await;
    assert_eq!(world.app.heard("know.over"), [json!({"offer_id": id, "again": true})]);
    // The app may say so a moment too late.
    world.say("know.reply", json!({"offer_id": id, "how": "shown"})).await;
    world.types("sí", false).await;
    assert!(known(&world).is_empty());
}

/// Its time is over while they say yes to it. With their button they have answered, whatever the brain has done meanwhile.
#[tokio::test(flavor = "local", start_paused = true)]
async fn an_answer_that_comes_as_it_goes_counts() {
    let world = asking("");
    let (id, _) = world.is_asked(&[]).await;
    let gone = json!({"offer_id": id, "how": "gone"});
    world
        .holds("Sí.", async || world.say("know.reply", gone.clone()).await)
        .await;
    assert_eq!(known(&world), [MARTA]);

    let world = asking("");
    let (id, _) = world.is_asked(&[]).await;
    world.say("know.reply", gone).await;
    world.types("sí", false).await;
    assert!(known(&world).is_empty(), "it was no longer there");
    let presses = async |id: &str| world.say("know.reply", json!({"offer_id": id, "how": "yes"})).await;
    presses("offer_7").await;
    assert!(known(&world).is_empty(), "nobody has asked that");
    presses(&id).await;
    assert_eq!(known(&world), [MARTA]);
    has_cards(&world, "");
    presses(&id).await;
    assert!(known(&world).is_empty(), "and it counts once");
}

/// Another card of that name came while the line was there. Nothing of theirs goes, and they hear that it was not kept.
#[tokio::test(flavor = "local", start_paused = true)]
async fn they_hear_it_when_their_yes_keeps_nothing() {
    for is_typed in [true, false] {
        let world = asking("");
        let (id, _) = world.is_asked(&[]).await;
        has_cards(&world, "## Marta\nMi hermana");
        match is_typed {
            true => world.types("sí", false).await,
            false => world.say("know.reply", json!({"offer_id": id, "how": "yes"})).await,
        }
        assert_eq!(known(&world), ["Marta: Mi hermana"]);
        let told = world.app.values("say", "text");
        assert_eq!(told.last().unwrap(), world.place.texts().knows.not_kept);
    }
}

/// Once for each request, only by an app that can, and nobody is asked who wants no questions.
#[tokio::test(flavor = "local", start_paused = true)]
async fn it_is_asked_where_that_can_be() {
    let world = asking("");
    let desk = desk(&world, &world.session.live).await;
    desk.tell(says("Marta es mi socia y Nora es mi hermana"));
    let offers = |name: &str, what: &str| desk.offer(name, &[what.into()]);
    assert_eq!(offers("Marta", "mi socia"), Ok(()));
    let why = offers("Nora", "mi hermana").unwrap_err();
    assert!(why.contains("one thing for each request"), "{why}");

    for (terms, asks) in [
        (json!({"mode": "drive"}), false),
        (json!({"mode": "drive", "capabilities": ["offers"]}), true),
        (
            json!({"mode": "drive", "capabilities": ["offers"], "ultra_fast": true}),
            false,
        ),
    ] {
        let world = World::with(terms, ScriptedModel::new([""; 0]), judged_by_words());
        has_cards(&world, "");
        let model = plays(&world, &[OFFERED]);
        world.types(PARTNER, false).await;
        assert_eq!(world.app.heard("know.offer").len(), usize::from(asks));
        assert_eq!(model.turns(), 1, "it is nothing to try again");
        assert_eq!(world.states().last().unwrap(), "done");
    }
}

/// A model that writes down what nobody asked it to hears how it is done here.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_nobody_asked_to_keep_is_to_be_offered() {
    let world = asking("");
    let kept = "remember \"Marta\" \"mi socia\"\nDONE Hecho.";
    let model = plays(&world, &[kept, OFFERED]);
    world.types(PARTNER, false).await;
    assert!(model.prompt(1).contains("write it as offer"), "{}", model.prompt(1));
    assert!(known(&world).is_empty());
    world.sees_it().await;
    world.types("vale", false).await;
    assert_eq!(known(&world), [MARTA]);
}

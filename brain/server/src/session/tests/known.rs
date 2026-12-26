//! What was pressed to pay and may be paid already is known to whoever carries out the next request: a task, a job that was
//! handed over, an order by the name of a button, the conversation.

use dardo_gate::AskedFor;
use dardo_live::{Desk, News};
use dardo_protocol::Origin;

use super::pays::{at, clicks_yes, shows, slowly};
use super::*;
use crate::session::live::testing::{config, desk};

const PRESSES: &str = "click 10 10\n";
const DONE: &str = "done \"hecho\"\n";
/// As Claude says it.
const SAYS_DONE: &str = "DONE Hecho.";
const FIRST: &str = "Pagar 41,20 €";
const LISTS: [&str; 5] = ["countdown", "cancel", "ax.query", "ax.at", "ax.kept"];

/// In front of the first button. What they type or hand over is done by a model that plays this. In Drive that is Claude.
fn shop<R: Into<Reply>>(terms: Value, replies: impl IntoIterator<Item = R>) -> (World, Rc<ScriptedModel>) {
    let mut all = json!({"mode": "background", "capabilities": ["countdown", "cancel", "ax.at", "ax.kept"]});
    all.as_object_mut().unwrap().extend(terms.as_object().unwrap().clone());
    let by_words = Config {
        decider: "local".into(),
        risk_threshold: Config::default().risk_threshold,
        ..config()
    };
    let model = ScriptedModel::new(replies);
    let world = World::with(all, model.clone(), by_words);
    let is_claude = world.place.terms.mode() == Mode::Drive;
    world.services.kept.replace(is_claude.then(|| model.clone()));
    shows(&world, FIRST);
    (world, model)
}

/// They type it and say yes, and the page does not say what came of it.
async fn pays_the_bill(world: &World) {
    world.types("paga la factura", false).await;
    clicks_yes(world).await;
    sleep(Duration::from_secs(5)).await;
    assert_eq!((clicks(world), world.place.floor.is_busy()), (1, false));
}

/// How often something was pressed.
fn clicks(world: &World) -> usize {
    let lines = world.app.lines();
    lines.iter().filter(|line| line.starts_with("click ")).count()
}

/// The card that says that this was pressed before, and waits for "sí, paga".
fn waits_after(pressed: &str, asks: &str) -> Option<(String, bool)> {
    let first = format!("Ya he pulsado «{pressed}» y no sé si se ha pagado.");
    Some((format!("{first} {asks} Di «sí, paga»"), false))
}

fn another_try() -> Option<(String, bool)> {
    waits_after(FIRST, "¿Pulso «Reintentar»?")
}

fn heard(words: &str) -> News {
    News::Heard {
        words: words.into(),
        means: None,
        complete: true,
        goes_on: false,
        stops: false,
    }
}

/// The conversation presses what is there. What they are asked then, and whether they `agree`.
async fn presses(world: &World, desk: &Rc<dyn Desk>, agree: bool) -> Option<(String, bool)> {
    let turn = desk.take_turn().unwrap();
    let mut press = turn.act("click 10 10");
    let is_asked = timeout(Duration::from_secs(1), &mut press).await.is_err();
    let asks = world.waits().filter(|_| is_asked);
    match agree {
        true => {
            clicks_yes(world).await;
            assert!(press.await.unwrap().ran());
        }
        false => drop(press),
    }
    drop(turn);
    sleep(Duration::from_secs(1)).await;
    asks
}

/// "Reintentar" says no word of money, and it can pay the bill a second time.
#[tokio::test(flavor = "local", start_paused = true)]
async fn another_try_that_they_type_waits() {
    for (mode, done) in [("background", DONE), ("drive", SAYS_DONE)] {
        for pays in [false, true] {
            let (world, _) = shop(json!({"mode": mode, "pays": pays}), [PRESSES, done, PRESSES]);
            pays_the_bill(&world).await;
            shows(&world, "Reintentar");
            world.types("reinténtalo", false).await;
            assert_eq!(world.waits(), another_try(), "{mode}, {pays}");
            assert_eq!(clicks(&world), 1);
        }
    }
}

/// Where it is called as the first one was, the model hears once that it has to look at the page.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_next_bill_does_not_go_by_itself() {
    for (next, asks, looks_first) in [
        ("Pagar 30,00 €", "¿Pago 30,00 €?", true),
        ("Pagar el gas", "¿Pulso «Pagar el gas»?", false),
    ] {
        let (world, model) = shop(json!({"pays": true}), [PRESSES, DONE, PRESSES, PRESSES]);
        pays_the_bill(&world).await;
        shows(&world, next);
        world.types("paga las que faltan", false).await;
        sleep(Duration::from_secs(5)).await;
        assert_eq!(world.waits(), waits_after(FIRST, asks));
        let told = model.prompt(model.turns() - 1);
        assert_eq!(told.contains("it may be paid"), looks_first, "{told}");
        assert_eq!(clicks(&world), 1);
    }
}

/// The page is slow, and they type something else. The first request goes on after that, or whoever does the new one takes
/// it along.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_request_that_made_room_goes_on_with_what_it_knows() {
    for mode in ["background", "drive"] {
        for (words, button, asks) in [
            ("siguiente pestaña", "Reintentar", "¿Pulso «Reintentar»?"),
            ("mira si ha llegado el correo", FIRST, "¿Pago 41,20 €?"),
        ] {
            let replies = [PRESSES.into(), endless(), PRESSES.into(), PRESSES.into()];
            let (world, _) = shop(json!({"mode": mode, "pays": true}), replies);
            world.types("paga la factura", false).await;
            clicks_yes(&world).await;
            // The model looks at the page by then, and does not get there.
            sleep(Duration::from_secs(5)).await;
            shows(&world, button);
            world.types(words, false).await;
            sleep(Duration::from_secs(5)).await;
            assert_eq!(world.waits(), waits_after(FIRST, asks), "{mode}, {words}");
            assert_eq!(clicks(&world), 1);
        }
    }
}

/// No model writes that line, so nobody looks at the page first, and they are asked each time.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_button_by_its_name_waits_as_well() {
    let terms = json!({"pays": true, "capabilities": LISTS});
    let (world, model) = shop(terms, [PRESSES, DONE, "done \"ya está pagado\"\n"]);
    pays_the_bill(&world).await;
    world.app.shows.replace(vec![at("Reintentar", 0)]);
    let turns = model.turns();
    for before in [FIRST, "Reintentar"] {
        world.types("pulsa Reintentar", false).await;
        assert_eq!(world.waits(), waits_after(before, "¿Pulso «Reintentar»?"));
        clicks_yes(&world).await;
    }
    assert_eq!((clicks(&world), model.turns()), (3, turns));
    // While it waits once more the page goes on by itself. Now somebody has to look what it says.
    world.types("pulsa Reintentar", false).await;
    world.app.gone.set(true);
    world.app.shows.take();
    world.app.there.take();
    sleep(Duration::from_secs(10)).await;
    assert_eq!((world.waits(), clicks(&world), model.turns()), (None, 3, turns + 1));
    let told = model.prompt(turns);
    assert!(told.contains("look at the page whether that was paid"), "{told}");
    assert_eq!(world.app.values("error", "message"), [""; 0]);
}

/// The same with no model there that could look.
#[tokio::test(flavor = "local", start_paused = true)]
async fn they_read_that_nobody_knows_when_nobody_can_look() {
    let nobody = Config {
        provider: "openai:x".into(),
        ..judged_by_words()
    };
    let terms = json!({"mode": "background", "capabilities": LISTS});
    let world = World::with(terms, ScriptedModel::new([""; 0]), nobody);
    for title in ["Pagar", "Reintentar"] {
        world.app.shows.replace(vec![at(title, 0)]);
        world.types(&format!("pulsa {title}"), false).await;
        assert!(world.waits().is_some(), "{title}");
        if title == "Pagar" {
            clicks_yes(&world).await;
        }
    }
    world.app.gone.set(true);
    world.app.shows.take();
    world.app.there.take();
    sleep(Duration::from_secs(10)).await;
    assert_eq!(world.app.values("error", "message"), ["No sé si se ha pagado."]);
    assert_eq!(clicks(&world), 1);
}

/// In the same request, in the next one, and when an order needs no model.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_conversation_knows_what_a_job_has_pressed() {
    let terms = json!({"pays": true, "capabilities": LISTS});
    let (world, _) = shop(terms, [PRESSES, DONE]);
    let desk = desk(&world, &world.session.live).await;
    desk.tell(heard("paga la factura"));
    let job = desk.delegate("pay the bill").unwrap();
    sleep(Duration::from_secs(1)).await;
    assert_eq!(world.waits(), Some(("Pago 41,20 €".into(), true)));
    clicks_yes(&world).await;
    assert!(job.ended.await.starts_with("done"));
    world.app.shows.replace(vec![at("Reintentar", 0)]);
    assert_eq!(presses(&world, &desk, false).await, another_try());
    desk.tell(heard("reinténtalo"));
    assert_eq!(presses(&world, &desk, false).await, another_try());
    desk.tell(heard("Pulsa Reintentar."));
    let mut order = desk.named("Pulsa Reintentar.").await.unwrap().run;
    assert!(timeout(Duration::from_secs(1), &mut order).await.is_err());
    assert_eq!((world.waits(), clicks(&world)), (another_try(), 1));
}

/// The conversation is switched on after they have typed that, or they type after it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_type_and_what_they_say_is_about_the_same_payment() {
    let (world, _) = shop(json!({}), [PRESSES, DONE]);
    pays_the_bill(&world).await;
    let talks = desk(&world, &world.session.live).await;
    shows(&world, "Reintentar");
    talks.tell(heard("reinténtalo"));
    assert_eq!(presses(&world, &talks, false).await, another_try());

    let (world, _) = shop(json!({}), [PRESSES]);
    let talks = desk(&world, &world.session.live).await;
    talks.tell(heard("paga la factura"));
    let asks = ("¿Pago 41,20 €? Di «sí, paga»".to_owned(), false);
    assert_eq!(presses(&world, &talks, true).await, Some(asks));
    shows(&world, "Reintentar");
    world.types("reinténtalo", false).await;
    assert_eq!((world.waits(), clicks(&world)), (another_try(), 1));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_the_page_said_is_known_to_the_next_request() {
    let can = ["payments", "countdown", "cancel", "ax.at", "ax.kept"];
    for (came, words, button, asks) in [
        ("paid", "reinténtalo", "Reintentar", None),
        (
            "paid",
            "paga las que faltan",
            "Pagar 30,00 €",
            Some(("Pago 30,00 €", true)),
        ),
        (
            "not paid \"sin saldo\"",
            "reinténtalo",
            "Reintentar",
            Some(("¿Pulso «Reintentar»? Di «sí, paga»", false)),
        ),
    ] {
        let looks = format!("{came}\n{SAYS_DONE}");
        let terms = json!({"mode": "drive", "pays": true, "capabilities": can});
        let (world, _) = shop(terms, [PRESSES, looks.as_str(), PRESSES, SAYS_DONE]);
        pays_the_bill(&world).await;
        shows(&world, button);
        world.types(words, false).await;
        let asks = asks.map(|(says, by_itself)| (says.to_owned(), by_itself));
        assert_eq!(clicks(&world), if asks.is_none() { 2 } else { 1 }, "{came}, {button}");
        assert_eq!(world.waits(), asks, "{came}, {button}");
    }
}

/// They read their mail, and the picture there did not load. That is no payment, unless they only had something read to them
/// since.
#[tokio::test(flavor = "local", start_paused = true)]
async fn something_else_ends_it_once_it_is_done() {
    for (between, asks) in [
        ("click 20 20\ndone \"abierto\"\n", None),
        ("say \"Hay dos.\"\ndone \"leído\"\n", another_try()),
        ("scroll 10 10 0 300\ndone \"leído\"\n", another_try()),
    ] {
        let (world, _) = shop(json!({"pays": true}), [PRESSES, DONE, between, PRESSES, DONE]);
        pays_the_bill(&world).await;
        shows(&world, "Recibidos");
        world.types("lee mi correo", false).await;
        sleep(Duration::from_secs(5)).await;
        shows(&world, "Reintentar");
        world.types("descarga la foto", false).await;
        assert_eq!(world.waits(), asks, "{between}");
        assert_eq!(
            world.app.heard("confirm.request").len(),
            1 + usize::from(asks.is_some())
        );
    }
}

/// "What does it say?", and then they go on with the payment. The page can also have fallen back to where they were.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_question_about_the_page_is_no_new_subject() {
    let (world, _) = shop(json!({"pays": true}), [""; 0]);
    let desk = desk(&world, &world.session.live).await;
    desk.tell(heard("Paga la factura"));
    assert_eq!(presses(&world, &desk, true).await, Some(("Pago 41,20 €".into(), true)));
    desk.tell(heard("¿Qué pone?"));
    desk.tell(News::Says("No se ha podido confirmar el pago.".into()));
    desk.tell(heard("Pues inténtalo"));
    shows(&world, "Reintentar");
    assert_eq!(presses(&world, &desk, false).await, another_try());
    shows(&world, FIRST);
    assert_eq!(presses(&world, &desk, false).await, None, "the model looks first");
    let again = waits_after(FIRST, "¿Pago 41,20 €?");
    assert_eq!(presses(&world, &desk, false).await, again);
    assert_eq!(clicks(&world), 1);
}

/// It works beside the conversation, and what they say there is about something else.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_say_while_a_job_pays_takes_nothing_from_it() {
    let (world, _) = shop(json!({}), [PRESSES.into(), slowly(PRESSES)]);
    let desk = desk(&world, &world.session.live).await;
    desk.tell(heard("paga la factura"));
    let job = desk.delegate("pay the bill").unwrap();
    sleep(Duration::from_secs(1)).await;
    desk.tell(heard("¿qué hora es?"));
    clicks_yes(&world).await;
    desk.tell(heard("¿y en Lima?"));
    shows(&world, "Reintentar");
    sleep(Duration::from_secs(9)).await;
    assert_eq!(world.waits(), another_try(), "the job knows it");
    let asked = world.app.heard("confirm.request").pop().unwrap();
    let no = json!({"confirm_id": asked["confirm_id"], "approved": false});
    world.say("confirm.reply", no).await;
    assert!(job.ended.await.starts_with("stopped"));
    assert_eq!(presses(&world, &desk, false).await, another_try(), "and so do they");
    assert_eq!(clicks(&world), 1);
}

/// Only their own words say that they want something else.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_another_program_asks_for_ends_nothing() {
    let (world, _) = shop(
        json!({"pays": true}),
        [PRESSES, DONE, "click 20 20\ndone \"abierto\"\n", PRESSES, PRESSES],
    );
    pays_the_bill(&world).await;
    shows(&world, "Documentos");
    let by_a_program = Wanted {
        asked: Some(AskedFor::by_a_program("Claude Code")),
        ..Wanted::new("open the documents", Origin::Model)
    };
    let started = world.session.planning.start(by_a_program).unwrap();
    started.work.await.unwrap();
    shows(&world, "Pagar 30,00 €");
    world.types("paga las que faltan", false).await;
    sleep(Duration::from_secs(5)).await;
    assert_eq!(world.waits(), waits_after(FIRST, "¿Pago 30,00 €?"));
}

/// They click on it in the list of what they have asked for. It was done, or it was stopped in the middle for something else.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_task_that_runs_once_more_knows_what_was_pressed_for_it() {
    let (world, _) = shop(json!({"pays": true}), [PRESSES, DONE, PRESSES]);
    pays_the_bill(&world).await;
    shows(&world, "Reintentar");
    world.say("task.activate", json!({"task_id": world.task()})).await;
    sleep(Duration::from_secs(5)).await;
    assert_eq!((world.waits(), clicks(&world)), (another_try(), 1));

    let replies = [PRESSES.into(), endless(), DONE.into(), PRESSES.into(), PRESSES.into()];
    let (world, _) = shop(json!({"pays": true}), replies);
    world.types("paga la factura", false).await;
    clicks_yes(&world).await;
    sleep(Duration::from_secs(5)).await;
    let task = world.task();
    world.types("apaga el wifi", false).await;
    sleep(Duration::from_secs(5)).await;
    world.say("task.activate", json!({"task_id": task})).await;
    sleep(Duration::from_secs(5)).await;
    assert_eq!(world.waits(), waits_after(FIRST, "¿Pago 41,20 €?"));
    assert_eq!(clicks(&world), 1);
}

/// They type something while a job pays, and the conversation hands over what is left of that.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_left_of_a_job_is_handed_over_with_what_it_pressed() {
    let replies = [PRESSES.into(), endless(), PRESSES.into(), PRESSES.into()];
    let (world, _) = shop(json!({"pays": true}), replies);
    let desk = desk(&world, &world.session.live).await;
    desk.tell(heard("paga la factura"));
    let job = desk.delegate("pay the bill").unwrap();
    sleep(Duration::from_secs(1)).await;
    clicks_yes(&world).await;
    sleep(Duration::from_secs(5)).await;
    world.types("siguiente pestaña", false).await;
    assert!(job.ended.await.starts_with("stopped"));
    let _rest = desk.delegate("pay the bill").unwrap();
    sleep(Duration::from_secs(5)).await;
    assert_eq!(world.waits(), waits_after(FIRST, "¿Pago 41,20 €?"));
    assert_eq!(clicks(&world), 1);
}

/// It was done, and a moment later the page asks something. Another mind goes on with that.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_goes_on_with_what_an_app_asks_knows_it() {
    let (world, model) = shop(json!({"mode": "drive"}), [PRESSES, SAYS_DONE, PRESSES]);
    world.types("paga la factura", false).await;
    clicks_yes(&world).await;
    world.place.floor.is_free().await;
    assert_eq!(model.turns(), 2, "it has said that it is done");
    shows(&world, "Reintentar");
    let mut asks = state(Some(true));
    asks["app_asks"] = json!("¿Lo intento otra vez?");
    world.say("client.state", asks).await;
    sleep(Duration::from_secs(5)).await;
    assert_eq!((world.waits(), clicks(&world)), (another_try(), 1));
}

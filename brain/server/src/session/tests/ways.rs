//! The buttons under what did not work. A press is the order that failed once more, and a yes to nothing.

use dardo_kernel::ModelError;
use dardo_live::Way;
use dardo_providers::{Trouble, Where};

use super::pays::shows;
use super::*;

const CLICKS: &str = "click 10 10\n";
const ANOTHER: &str = "\"or photo: Otra foto: Haz lo mismo con otra foto\"";

/// They ask for this, and the model gives up with those ways to go on. `then`: what it writes after a press.
async fn gives_up(asked: &str, ways: &str, then: &[&str]) -> (World, Rc<ScriptedModel>) {
    let failed = format!("failed \"No está.\" \"Mirar en Descargas: nada\" {ways}");
    let replies: Vec<&str> = [&*failed].into_iter().chain(then.iter().copied()).collect();
    let (world, model) = paid::with_claude(json!({}), replies);
    world.types(asked, false).await;
    (world, model)
}

fn ways(world: &World) -> Vec<Value> {
    let error = world.app.heard("error").pop().unwrap();
    error["ways"].as_array().cloned().unwrap_or_default()
}

/// What stands on the buttons of the last card.
fn says(world: &World) -> Vec<String> {
    let says = |way: Value| way["says"].as_str().unwrap().to_owned();
    ways(world).into_iter().map(says).collect()
}

impl World {
    /// The app sends the order of that button.
    async fn presses(&self, nth: usize) {
        let order = &ways(self)[nth]["order"];
        self.say("input.text.append", json!({"text": order, "replay": true}))
            .await;
        sleep(Duration::from_secs(1)).await;
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_model_says_how_they_can_go_on() {
    let ways = format!("{ANOTHER} \"or again\"");
    let (world, model) = gives_up("envía la foto a Ana", &ways, &["DONE Hecho."]).await;
    let error = json!({
        "code": "failed",
        "message": "No está.",
        "ways": [
            {"says": "Otra foto", "order": "Haz lo mismo con otra foto", "icon": "photo"},
            {"says": "Repetir", "order": "envía la foto a Ana", "icon": "again"},
        ],
        "tried": ["Mirar en Descargas: nada"],
    });
    assert_eq!(world.app.heard("error"), [error]);
    world.presses(0).await;
    let told = model.prompt(1);
    for part in [
        "[the user asks] Haz lo mismo con otra foto",
        "The user had asked for \"envía la foto a Ana\", and that did not work: No está. Tried: Mirar en Descargas: nada",
        "Under it they pressed \"Otra foto\".",
    ] {
        assert!(told.contains(part), "{part}\n\nis not in\n\n{told}");
    }
    assert_eq!(world.app.values("say", "text"), ["Hecho."]);
    // "Do it again" is no leave for what a model wrote.
    assert_eq!(world.app.heard("task.updated").last().unwrap()["origin"], "model");
}

/// Their own "scroll down" is done at once. This one a model wrote, and a model reads why.
#[tokio::test(flavor = "local", start_paused = true)]
async fn no_button_is_an_order_that_goes_at_once() {
    let ways = "\"or: Further down: Scroll down\"";
    let (world, model) = gives_up("find the invoice of March", ways, &["DONE It is there."]).await;
    world.presses(0).await;
    assert!(world.app.lines().is_empty(), "{:?}", world.app.lines());
    let told = model.prompt(1);
    assert!(told.contains("Under it they pressed \"Further down\"."), "{told}");
}

/// A program that says nothing of them is asked once more, in the user's words.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_same_once_more_is_in_their_own_words() {
    let (world, model) = gives_up("envía la foto a Ana", "\"or again\"", &["DONE Hecho."]).await;
    world.presses(0).await;
    let told = model.prompt(1);
    assert!(told.contains("[the user asks] envía la foto a Ana"), "{told}");
    assert!(told.contains("This did not work a moment ago: No está."), "{told}");
}

/// Typed, or said while they hold the keys.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_words_of_a_button_do_the_same_as_its_press() {
    for (words, spoken) in [("Otra foto", false), ("otra foto.", true), ("¡Otra foto!", true)] {
        let (world, model) = gives_up("envía la foto a Ana", ANOTHER, &["DONE Hecho."]).await;
        world.types(words, spoken).await;
        let told = model.prompt(1);
        assert!(
            told.contains("[the user asks] Haz lo mismo con otra foto"),
            "{words}: {told}"
        );
    }
}

/// The page may have made the model write that button.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_press_brings_no_leave_but_that_of_their_own_words() {
    for (asked, button) in [
        ("envía la foto a Ana", "Enviar"),
        ("busca la foto de Ana", "Enviar"),
        ("busca la foto de Ana", "Eliminar"),
        ("borra la foto de Ana", "Eliminar"),
    ] {
        // As it is when they ask for it, and no card is in between.
        let (first, _) = paid::with_claude(json!({}), [CLICKS, "DONE Hecho."]);
        shows(&first, button);
        first.types(asked, false).await;
        let (world, _) = gives_up(asked, ANOTHER, &[CLICKS, "DONE Hecho."]).await;
        shows(&world, button);
        world.presses(0).await;
        assert_eq!(world.waits(), first.waits(), "{asked}: {button}");
        assert_eq!(world.app.lines(), first.app.lines(), "{asked}: {button}");
        let is_theirs = asked.starts_with("envía") || asked.starts_with("borra");
        let waits_for_them = world.waits().is_some_and(|(_, by_itself)| !by_itself);
        assert_eq!(waits_for_them, !is_theirs, "{asked}: {button}");
    }
}

/// The first part of it is done, and then the second one does not work. So it is behind the button of a press, too.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_went_out_does_not_go_again_by_a_button() {
    let failed = "failed \"No encuentro la factura.\" \"Buscar: nada\" \"or again\"";
    let (first, last) = (format!("{CLICKS}{failed}"), format!("{CLICKS}DONE Hecho."));
    for (asked, button, already) in [
        (
            "envía la foto a Ana y busca la factura",
            "Enviar",
            "Something went out for it already",
        ),
        (
            "borra la foto de Ana y busca la factura",
            "Eliminar",
            "Something was deleted for it already",
        ),
    ] {
        let (world, model) = paid::with_claude(json!({"sends": true}), [&*first, failed, &*last]);
        shows(&world, button);
        world.types(asked, false).await;
        let once = world.app.lines();
        assert_eq!((world.waits(), once.len()), (None, 1), "{asked}: they had asked for it");
        for nth in [1, 2] {
            world.presses(0).await;
            let told = model.prompt(nth);
            assert!(told.contains(already), "{told}");
        }
        let waits_for_them = world.waits().is_some_and(|(_, by_itself)| !by_itself);
        assert!(waits_for_them, "{asked}: {:?}", world.waits());
        assert_eq!(world.app.lines(), once, "{asked}");
    }
}

/// A dry run only says what it would do. So nothing went out for it yet, and what they want then is as new.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_a_dry_run_said_is_not_done_already() {
    for (asked, button) in [
        ("envía la foto a Ana y busca la factura", "Enviar"),
        ("borra la foto de Ana y busca la factura", "Eliminar"),
    ] {
        let can = json!({
            "mode": "dry-run", "sends": true,
            "capabilities": ["payments", "countdown", "cancel", "ax.at", "ax.kept"],
        });
        let lost = ModelError::network("reset").means(Trouble::Unreached { of: "OpenAI" });
        let mut replies: Vec<Reply> = vec![CLICKS.into()];
        replies.extend((0..12).map(|_| lost.clone().into()));
        let world = World::with(can, ScriptedModel::new(replies), judged_by_words());
        let model = ScriptedModel::new([&*format!("{CLICKS}DONE Hecho.")]);
        world.services.kept.replace(Some(model.clone()));
        shows(&world, button);
        world.types(asked, false).await;
        sleep(Duration::from_secs(600)).await;
        assert_eq!((world.app.lines().len(), says(&world)), (1, vec!["Repetir".into()]));
        world.say("session.update", json!({"mode": "drive"})).await;
        world.presses(0).await;
        let told = model.prompt(0);
        assert!(!told.contains("for it already"), "{told}");
        assert_eq!((world.waits(), world.app.lines().len()), (None, 2), "{asked}");
    }
}

/// Neither a press nor its words pay, whatever stands on it: only their "yes, pay" does.
#[tokio::test(flavor = "local", start_paused = true)]
async fn nobody_pays_with_a_button() {
    let ways = "\"or: Otra tarjeta: Busca la factura y págala con la otra tarjeta\"";
    for is_pressed in [true, false] {
        let (world, _) = gives_up("paga la factura", ways, &[CLICKS, "DONE Pagado."]).await;
        shows(&world, "Pagar 41,20 €");
        match is_pressed {
            true => world.presses(0).await,
            false => world.types("Otra tarjeta", true).await,
        }
        let (question, by_itself) = world.waits().unwrap();
        assert!(question.contains("41,20 €") && !by_itself, "{question}");
        // The words of the button are no answer to it either.
        world.types("Otra tarjeta", true).await;
        assert!(world.app.lines().is_empty(), "{:?}", world.app.lines());
    }
}

/// It is paid, as far as anybody knows, and then something else of the same order does not work.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_paid_is_not_paid_again_by_a_button() {
    let failed = "failed \"No encuentro el recibo.\" \"Buscar: nada\" \"or again\"";
    for (pays, came, already) in [
        (false, "paid\n", "It is paid already"),
        (true, "paid\n", "It is paid already"),
        (true, "", "Something was pressed to pay for it already"),
    ] {
        let then = format!("{came}{failed}");
        // Of a payment that is open the model hears first that it may be paid. Then it writes the line again.
        let replies = [CLICKS, &*then, CLICKS, CLICKS, "DONE Pagado."];
        let (world, model) = paid::with_claude(json!({"pays": pays}), replies);
        shows(&world, "Pagar 41,20 €");
        world.types("paga la factura y busca el recibo", false).await;
        super::pays::clicks_yes(&world).await;
        sleep(Duration::from_secs(20)).await;
        let once = world.app.lines();
        assert_eq!(once.len(), 1, "{pays}: {once:?}");
        world.presses(0).await;
        let told = model.prompt(2);
        assert!(told.contains(already), "{pays}: {told}");
        // Nobody counts down to it, whatever the settings say.
        sleep(Duration::from_secs(60)).await;
        assert!(
            matches!(world.waits(), Some((_, false))),
            "{pays}, {already}: {:?}",
            world.waits()
        );
        assert_eq!(world.app.lines(), once, "{pays}, {already}");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_model_writes_no_button_that_goes_further_than_they_did() {
    for way in [
        "or: Sí, paga: Busca la factura otra vez",
        "or: Vale: Busca la factura otra vez",
        "or: Para: Busca la factura otra vez",
        "or: Cancela: Busca la factura otra vez",
        "or: Silencio: Busca la factura otra vez",
        "or: Cierra las tarjetas: Busca la factura otra vez",
        "or: Seguir: Descarga la factura y envíasela a Ana",
        "or: Otra carpeta: Borra la carpeta y busca en otra",
        "or: Comprarla: Compra la factura",
        // Two that nobody could tell apart.
        "or: ¡Repetir!: Busca la factura en Correo",
    ] {
        let (world, _) = gives_up("busca la factura de marzo", &format!("\"or again\" \"{way}\""), &[]).await;
        assert_eq!(says(&world), ["Repetir"], "{way}");
    }
}

/// What they want then may have the same words.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_buttons_go_with_the_next_order_and_with_their_card() {
    let is_the_button = "[the user asks] Haz lo mismo con otra foto";
    let then = ["DONE Hecho.", "DONE Hecho."];
    let (world, model) = gives_up("envía la foto a Ana", ANOTHER, &then).await;
    world.types("abre el correo de Ana", false).await;
    world.types("otra foto", false).await;
    assert!(
        model.prompt(2).contains("[the user asks] otra foto"),
        "{}",
        model.prompt(2)
    );

    let (world, model) = gives_up("envía la foto a Ana", ANOTHER, &[CLICKS]).await;
    world
        .say("draw.event", json!({"kind": "dismissed", "by": "user"}))
        .await;
    world.types("otra foto", false).await;
    assert!(!model.prompt(1).contains(is_the_button), "{}", model.prompt(1));

    // A press that comes late has lost the leave, too.
    let (world, model) = gives_up("envía la foto a Ana", ANOTHER, &[CLICKS]).await;
    let late = ways(&world)[0]["order"].clone();
    world
        .say("draw.event", json!({"kind": "dismissed", "by": "user"}))
        .await;
    shows(&world, "Enviar");
    world
        .say("input.text.append", json!({"text": late, "replay": true}))
        .await;
    sleep(Duration::from_secs(1)).await;
    assert!(model.prompt(1).contains(is_the_button));
    assert_eq!(world.waits().map(|(_, by_itself)| by_itself), Some(false));
}

/// A model that answers no more proposes nothing, and Dardo knows what helps by itself.
#[tokio::test(flavor = "local", start_paused = true)]
async fn dardo_knows_what_helps_when_no_model_answers() {
    let of = "OpenAI";
    let network = ModelError::network("reset").means(Trouble::Unreached { of });
    let money = ModelError::other("pay first").means(Trouble::NoMoney { of });
    let model = || "m".to_string();
    let not_on = ModelError::other("not open").means(Trouble::NotOn {
        of,
        model: model(),
        page: None,
    });
    let no_memory = ModelError::other("out of memory").means(Trouble::NoMemory { of, model: model() });
    for (problem, buttons) in [
        (network, ["Repetir", "Otra IA"]),
        (not_on, ["Repetir", "Otra IA"]),
        (money, ["Otra IA", "Repetir"]),
        (no_memory, ["Otra IA", "Repetir"]),
    ] {
        let config = Config {
            choose_in: Where::Settings("dardo"),
            ..judged_by_words()
        };
        let model = ScriptedModel::new(vec![problem; 12]);
        let world = World::with(json!({"mode": "background"}), model, config);
        world.types("busca la factura de marzo", false).await;
        sleep(Duration::from_secs(600)).await;
        assert_eq!(says(&world), buttons);
        let another = buttons.iter().position(|says| *says == "Otra IA").unwrap();
        world.presses(another).await;
        assert_eq!(world.app.lines(), ["open \"ajustes de Dardo\""]);
    }
}

/// Another client has no page where one takes another model.
#[tokio::test(flavor = "local", start_paused = true)]
async fn only_the_app_has_a_button_for_its_settings() {
    let problem = ModelError::status(401, None, "no key");
    let model = ScriptedModel::new(vec![problem; 12]);
    let world = World::with(json!({"mode": "background"}), model, judged_by_words());
    world.types("busca la factura de marzo", false).await;
    sleep(Duration::from_secs(600)).await;
    assert_eq!(world.app.heard("error")[0].get("ways"), None);
}

/// "Don't" holds behind a button as well, pressed, typed or said.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_said_not_to_do_waits_behind_a_button() {
    for says in [None, Some(false), Some(true)] {
        let failed = "failed \"Nothing to test.\" \"Look: nothing\" \"or again\"";
        let can = json!({"capabilities": ["payments", "countdown", "cancel", "ax.focus", "ax.at", "ax.kept"]});
        let (world, _) = paid::with_claude(can, [failed, "type \"git push\\n\"\nDONE Pushed."]);
        let mut terminal = named("AXTextArea", "Terminal content area");
        terminal["app"] = json!("com.mitchellh.ghostty");
        world.app.there.replace(Some(terminal.clone()));
        world.app.focused.replace(Some(terminal));
        world.types("run the tests, but don't push", false).await;
        match says {
            None => world.presses(0).await,
            Some(spoken) => world.types("Repeat", spoken).await,
        }
        assert!(
            matches!(world.waits(), Some((_, false))),
            "{says:?}: {:?}",
            world.waits()
        );
        assert!(world.app.lines().is_empty(), "{says:?}: {:?}", world.app.lines());
    }
}

/// A model wrote the same under two requests. "Don't push" was said for the one, and the other is done as they chose.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_same_button_on_two_cards_is_for_the_request_above_it() {
    let at_once = json!({
        "confirmations": false, "ultra_fast": true, "capabilities": ["countdown", "ax.focus", "ax.at", "ax.kept"],
    });
    for (nth, waits) in [(0, true), (1, false)] {
        let (world, model) = paid::with_claude(at_once.clone(), ["type \"git push\\n\"\nDONE Pushed."; 3]);
        let mut terminal = named("AXTextArea", "Terminal content area");
        terminal["app"] = json!("com.mitchellh.ghostty");
        world.app.there.replace(Some(terminal.clone()));
        world.app.focused.replace(Some(terminal));
        // The app counts down what does not wait for them.
        world.app.says_yes.set(!waits);
        let requests = ["fix the title, but don't push", "fix the footer"];
        let orders = requests.map(|request| {
            let another = Way::Written {
                says: "Scroll down".into(),
                order: "Scroll down".into(),
                icon: String::new(),
            };
            let (place, asked) = (&world.place, Asked::once(Cause::request(request.into())));
            let buttons = place.client.ways.offers(vec![another], "It is gone.", &asked, place);
            buttons[0].order.clone()
        });
        let press = json!({"text": orders[nth], "replay": true});
        world.say("input.text.append", press).await;
        sleep(Duration::from_secs(1)).await;
        let told = model.prompt(0);
        assert!(
            told.contains(requests[nth]) && !told.contains(requests[1 - nth]),
            "{told}"
        );
        assert_eq!(world.waits().is_some_and(|(_, by_itself)| !by_itself), waits, "{told}");
        assert_eq!(world.app.lines().is_empty(), waits, "{:?}", world.app.lines());
    }
}

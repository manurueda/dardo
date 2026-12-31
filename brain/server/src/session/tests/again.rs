//! What is paid is not paid once more by itself, with "Payments" on, however they come back to it.

use super::paid::{LISTS, page, with_claude};
use super::pays::{clicks_yes, shows};
use super::*;

const CLICKS: &str = "click 10 10";
const TICKET: &str = "compra el billete de tren a Lugo y guarda el justificante";
const SEEMS: &str = "Ya he pulsado «Pagar 62,50 €» y parece que se ha pagado.";

/// They wanted that ticket. It went by itself, and the page says that it is paid. `then`: what the model writes next, and
/// after each other thing that they say.
async fn has_paid(then: &[&str]) -> World {
    let first = format!("paid\n{}", then[0]);
    let replies = [CLICKS, first.as_str()].into_iter().chain(then[1..].iter().copied());
    let (world, _) = with_claude(json!({"pays": true}), replies);
    shows(&world, "Pagar 62,50 €");
    world.types(TICKET, false).await;
    let (_, is_by_itself) = world.waits().unwrap();
    assert!(is_by_itself);
    clicks_yes(&world).await;
    sleep(Duration::from_secs(20)).await;
    world
}

/// What waits for them says that it seems to be paid, without a sum that would look like the first one. Nothing else was
/// pressed.
fn waits_for_their_yes(world: &World, case: &str) {
    let (says, is_by_itself) = world.waits().expect(case);
    assert!(!is_by_itself && says.starts_with(SEEMS), "{case}: {says}");
    let asked = world.app.heard("confirm.request").pop().unwrap();
    assert_eq!(asked["payment"], json!({}), "{case}");
    assert_eq!(world.app.lines(), [CLICKS], "{case}");
}

/// The receipt was not there, or they are not sure that it went.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_paid_waits_when_they_say_it_all_once_more() {
    let lost = "failed \"No encuentro el justificante.\" \"Mirar en la página: nada\"";
    for (then, says) in [
        (lost, &[TICKET][..]),
        (lost, &["cómprame el billete a Lugo"]),
        (lost, &["prueba otra vez"]),
        ("DONE Comprado.", &[TICKET]),
        // They wanted something else between the two.
        ("DONE Comprado.", &["busca dónde comer en Lugo", TICKET]),
    ] {
        let mut replies = vec![then];
        replies.extend(says[1..].iter().map(|_| "DONE Hecho."));
        replies.extend([CLICKS, "DONE Comprado."]);
        let world = has_paid(&replies).await;
        for words in says {
            world.types(words, false).await;
            sleep(Duration::from_secs(20)).await;
        }
        waits_for_their_yes(&world, &format!("{then}, {says:?}"));
    }
}

/// "Repeat", under what did not work, is the same order once more. By then the page can have another price.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_is_paid_waits_when_they_press_repeat() {
    let lost = "failed \"No encuentro el justificante.\" \"Mirar en la página: nada\" \"or again\"";
    for button in ["Pagar 62,50 €", "Pagar 64,10 €"] {
        let world = has_paid(&[lost, CLICKS, "DONE Comprado."]).await;
        shows(&world, button);
        let error = world.app.heard("error").pop().unwrap();
        let repeats = json!({"text": error["ways"][0]["order"], "replay": true});
        world.say("input.text.append", repeats).await;
        sleep(Duration::from_secs(1)).await;
        waits_for_their_yes(&world, button);
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_model_that_presses_twice_waits_for_their_yes() {
    let world = has_paid(&[CLICKS, "DONE Comprado."]).await;
    waits_for_their_yes(&world, "twice");
    world.types("sí, paga", false).await;
    assert_eq!(world.app.lines(), [CLICKS, CLICKS], "they want one more");
}

/// Another bill, and the same words when nobody can still mean the first one.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_buy_next_goes_by_itself_as_ever() {
    for (says, button, after) in [
        ("paga el recibo del gimnasio", "Pagar 18 €", Duration::from_secs(60)),
        (TICKET, "Pagar 62,50 €", Duration::from_secs(61 * 60)),
    ] {
        let world = has_paid(&["DONE Comprado.", CLICKS, "DONE Comprado."]).await;
        sleep(after).await;
        shows(&world, button);
        world.types(says, false).await;
        let (summary, is_by_itself) = world.waits().unwrap();
        assert!(is_by_itself && !summary.contains("Ya he pulsado"), "{says}: {summary}");
    }
}

/// The first shop was sold out, or nobody knows, and the model finds it in another one, where it costs something else.
/// Nearly the same words can be for another thing.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_same_order_waits_in_another_shop_too() {
    for came in [
        "paid\nDONE Comprado.",
        "DONE No veo si ha ido.",
        "not paid \"Agotado.\"\nDONE No ha ido.",
    ] {
        for (then, goes) in [
            (TICKET, false),
            ("compra el billete de tren a Vigo y guarda el justificante", true),
        ] {
            let can = json!({"pays": true, "capabilities": LISTS});
            let (world, _) = with_claude(can, [CLICKS, came, CLICKS, "DONE Comprado."]);
            for (says, shop, sum, goes) in [(TICKET, "Tostado", "62,50 €", true), (then, "Molido", "64,10 €", goes)]
            {
                world.app.shows.replace(page(shop, sum));
                world.types(says, false).await;
                sleep(Duration::from_secs(1)).await;
                let (summary, is_by_itself) = world.waits().unwrap();
                assert_eq!(is_by_itself, goes, "{came}, {says}: {summary}");
                clicks_yes(&world).await;
                sleep(Duration::from_secs(20)).await;
            }
        }
    }
}

fn can(mode: &str) -> Value {
    json!({
        "mode": mode, "pays": true,
        "capabilities": ["payments", "countdown", "cancel", "ax.at", "ax.kept"],
    })
}

/// Nobody knows what came of it, so they start Dardo anew or choose another AI for it, and say it all once more. By then
/// nobody knows either what it was, and the next bill waits, too.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_buy_waits_after_a_new_start() {
    let before = has_paid(&["DONE Comprado."]).await;
    for (says, button) in [(TICKET, "Pagar 62,50 €"), ("paga el recibo del gimnasio", "Pagar 18 €")] {
        let world = World::after(&before, can("drive"), judged_by_words());
        let model = ScriptedModel::new([CLICKS, "DONE Comprado."]);
        world.services.kept.replace(Some(model));
        shows(&world, button);
        world.types(says, false).await;
        let (summary, is_by_itself) = world.waits().unwrap();
        let unsure = "Ya he pulsado algo y no sé si se ha pagado.";
        assert!(!is_by_itself && summary.starts_with(unsure), "{says}: {summary}");
        assert_eq!(world.app.lines(), [""; 0]);
    }
}

/// A dry run only says what it would do, whatever its model says of it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_dry_run_has_paid_nothing() {
    let world = World::with(
        can("dry-run"),
        ScriptedModel::new([super::pays::PAYS]),
        judged_by_words(),
    );
    world
        .services
        .kept
        .replace(Some(ScriptedModel::new([CLICKS, "DONE Comprado."])));
    shows(&world, "Pagar 62,50 €");
    world.types(TICKET, false).await;
    sleep(Duration::from_secs(20)).await;
    assert_eq!(world.waits(), None);
    assert!(
        world.app.lines().contains(&CLICKS.to_owned()),
        "{:?}",
        world.app.lines()
    );
    assert_eq!(world.services.last_payment().age(), None);
    world.say("session.update", json!({"mode": "drive"})).await;
    world.types(TICKET, false).await;
    let (summary, is_by_itself) = world.waits().unwrap();
    assert!(is_by_itself && !summary.contains("Ya he pulsado"), "{summary}");
}

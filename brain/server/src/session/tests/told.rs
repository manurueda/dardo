//! What they tell a program in a terminal, from their words to the Return that sends it.

use super::*;

const SENDS: &str = "press return";

/// A program in a terminal has the keys.
fn in_a_terminal<R: Into<Reply>>(replies: impl IntoIterator<Item = R>) -> World {
    in_a_terminal_that(false, replies)
}

/// `pays`: payments may go by themselves there.
fn in_a_terminal_that<R: Into<Reply>>(pays: bool, replies: impl IntoIterator<Item = R>) -> World {
    let can = ["payments", "countdown", "cancel", "ax.focus", "ax.at", "ax.kept"];
    let (world, _) = paid::with_claude(json!({"capabilities": can, "pays": pays}), replies);
    let mut terminal = named("AXTextArea", "Terminal content area");
    terminal["app"] = json!("com.mitchellh.ghostty");
    world.app.focused.replace(Some(terminal));
    world
}

/// It speaks of money and pays nothing: nobody waits for "yes, pay". It goes out too where a command has paid before.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_tell_a_program_pays_nothing_also_after_a_payment() {
    let told = "dile a Claude que mire si compré los vuelos a Lugo";
    let writes = "type \"Mira si compré los vuelos a Lugo.\"";
    let tells = format!("{writes}\n{SENDS}\nDONE Dicho.");
    let world = in_a_terminal([&*tells]);
    world.types(told, false).await;
    assert_eq!(world.app.lines(), [writes, SENDS]);
    assert!(world.app.heard("confirm.request").is_empty());

    let pays = "type \"stripe payouts create --amount 20\"";
    let world = in_a_terminal([&*format!("{pays}\n{SENDS}\n"), "paid\nDONE Pagado.", &*tells]);
    world.types("paga la factura con stripe", false).await;
    assert!(world.waits().is_some());
    world.types("sí, paga", false).await;
    sleep(Duration::from_secs(20)).await;
    assert_eq!(world.app.lines(), [pays, SENDS]);
    world.types(told, false).await;
    assert_eq!(world.app.lines(), [pays, SENDS, writes, SENDS]);
    assert_eq!(world.app.heard("confirm.request").len(), 1);
}

/// Whoever reads "buy the domain" may pay. It takes the same yes as a payment and is none: nobody looks afterwards whether it is
/// paid, and what is written behind it still asks.
#[tokio::test(flavor = "local", start_paused = true)]
async fn an_order_to_buy_that_nobody_gave_is_asked_about_and_has_no_payment() {
    let (writes, answers) = ("type \"Compra el dominio ada.example para la página.\"", "type \"1\"");
    let tells = format!("{writes}\n{SENDS}\n");
    let world = in_a_terminal([&*tells, &*format!("{answers}\n{SENDS}\n"), "DONE Dicho."]);
    world.types("mira si compré el dominio de la página", false).await;
    let asked = || world.app.heard("confirm.request");
    let asks = |nth: usize| (asked()[nth]["pays"] == true, asked()[nth]["payment"].is_null());
    assert_eq!((asked().len(), asks(0)), (1, (true, true)));
    world.types("sí", false).await;
    assert_eq!((asked().len(), asks(1)), (2, (true, true)), "that is no yes to money");
    assert_eq!(world.app.lines(), [writes]);
    world.types("sí, confirma el pago", false).await;
    sleep(Duration::from_secs(20)).await;
    assert_eq!(world.app.lines()[..2], [writes, SENDS]);
    let last = asked().pop().unwrap();
    assert!(asked().len() > 2 && last["pays"] == true, "{last}");
    let says = last["summary"].as_str().unwrap();
    assert!(!says.contains("no sé si se ha pagado"), "{says}");
    says_nothing_of_a_payment(&world);
}

/// Nothing about "paid" for as long as they went on.
fn says_nothing_of_a_payment(world: &World) {
    for kind in ["payment.began", "payment.seen", "payment.ended"] {
        assert!(world.app.heard(kind).is_empty(), "{kind}");
    }
    for asked in world.app.heard("confirm.request") {
        let says = asked["summary"].as_str().unwrap();
        assert!(!says.contains("no sé si se ha pagado"), "{says}");
    }
}

/// They said at length what they think of a page with its price, and payments may go by themselves. In their words it is a
/// line like any other. Where the model has put some of its own the button that they speak of is the one of that page: it
/// counts down as ever and has the look of any line that is sent. Nobody asks later whether it is paid.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_think_of_a_page_with_its_price_has_no_card() {
    let said = "en el móvil el botón de comprar tapa la foto, y debajo del precio de 20 euros, eh, di qué les dan";
    for (rest, counts_down) in [
        ("Debajo del precio de 20 euros di qué les dan.", false),
        ("Debajo del precio de 20 euros falta decir qué les dan.", true),
    ] {
        let writes = format!("type \"En el móvil el botón de comprar tapa la foto. {rest}\"");
        let tells = format!("{writes}\n{SENDS}\nDONE Dicho.");
        let world = in_a_terminal_that(true, [&*tells]);
        world.types(said, false).await;
        let asked = world.app.heard("confirm.request");
        let how = |it: &Value| (it["by_itself"] == true, it["pays"] == true, it["payment"].is_null());
        assert_eq!(
            asked.iter().map(how).collect::<Vec<_>>(),
            [(counts_down, counts_down, true)],
            "{asked:?}"
        );
        pays::clicks_yes(&world).await;
        sleep(Duration::from_secs(20)).await;
        assert_eq!(world.app.lines(), [&*writes, SENDS]);
        says_nothing_of_a_payment(&world);
    }
}

/// The app sees whether the box of Claude Code takes it. In a shell a list can be a command that pays.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_list_in_the_box_of_claude_code_has_no_card() {
    let writes = r#"type "- El botón de comprar tapa la foto.\n- Nadie ve lo que cuestan las clases.""#;
    let tells = format!("{writes}\n{SENDS}\nDONE Dicho.");
    for is_in_its_box in [true, false] {
        let world = in_a_terminal([&*tells]);
        world.app.has_a_box.set(is_in_its_box);
        let said = "el botón de comprar tapa la foto, eh, y nadie ve lo que cuestan las clases";
        world.types(said, false).await;
        let asked = world.app.heard("confirm.request");
        assert!(!asked.is_empty(), "{is_in_its_box}");
        assert_eq!(
            asked.iter().any(|it| it["pays"] == true && !it["payment"].is_null()),
            !is_in_its_box,
            "{asked:?}"
        );
    }
}

/// The first text went by itself, and whoever read it may have paid. So the next one waits for its yes, as behind any payment.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_pays_behind_a_text_that_told_to_waits_for_its_yes() {
    let writes = "type \"Compra el dominio ada.example para la página de Nora con la tarjeta guardada.\"";
    for next in [writes, "type \"1\"", "type \"Sí, paga.\""] {
        let then = format!("{next}\n{SENDS}\n");
        let world = in_a_terminal_that(true, [&*format!("{writes}\n{SENDS}\n"), &*then, "DONE Dicho."]);
        world.types("compra el dominio de la página", false).await;
        assert_eq!(world.waits().map(|(_, by_itself)| by_itself), Some(true), "{next}");
        // Their app says so once it has counted down.
        pays::clicks_yes(&world).await;
        sleep(Duration::from_secs(20)).await;
        assert_eq!(world.waits().map(|(_, by_itself)| by_itself), Some(false), "{next}");
        assert_eq!(world.app.lines(), [writes, SENDS, next], "{next}");
    }
}

/// Nobody ordered a payment, and no sum says that this command is one. It may have paid all the same, so the same one waits
/// until somebody has looked.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_command_that_may_have_paid_does_not_run_again_unseen() {
    let pays = "type \"stripe payouts create --amount 20\"";
    let line = format!("{pays}\n{SENDS}\n");
    let world = in_a_terminal([&*line, &*line, "DONE Hecho."]);
    world.types("mira si compré el dominio de la página", false).await;
    assert!(world.waits().is_some());
    world.types("sí, paga", false).await;
    sleep(Duration::from_secs(20)).await;
    assert_eq!(
        world.app.heard("confirm.request").len(),
        1,
        "the second one waits for a look"
    );
    assert_eq!(world.app.lines().iter().filter(|it| **it == SENDS).count(), 1);
}

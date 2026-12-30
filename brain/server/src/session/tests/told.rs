//! What they tell a program in a terminal, from their words to the Return that sends it.

use super::*;

const SENDS: &str = "press return";

/// A program in a terminal has the keys.
fn in_a_terminal<R: Into<Reply>>(replies: impl IntoIterator<Item = R>) -> World {
    let can = ["payments", "countdown", "cancel", "ax.focus", "ax.at", "ax.kept"];
    let (world, _) = paid::with_claude(json!({"capabilities": can}), replies);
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

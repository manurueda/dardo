//! Nobody is signed in to the plan that thinks. An app with a button for it gets the words to put over that.

use dardo_kernel::ModelError;
use dardo_kernel::model::Cause;
use dardo_providers::find;

use super::*;

const SIGN_IN: &str = "open \"Dardo sign in\"";

/// Whoever is asked says no, however often.
fn signed_out() -> Rc<ScriptedModel> {
    let claude = find("claude-code").unwrap();
    let no = ModelError::new(Cause::SignedOut, "401").means(claude.bad_key());
    ScriptedModel::new([no.clone(), no.clone(), no.clone(), no])
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_words_over_the_button_say_whose_plan_it_is() {
    let world = World::new(json!({"mode": "drive", "capabilities": ["sign_in"]}), signed_out());
    world.types("lee el último correo de Ana", false).await;
    let error = json!({
        "code": "error",
        "message": "Dardo piensa con Claude Code. Inicia sesión con tu plan de Claude.",
        "tried": [],
        "sign_in": "claude-code",
    });
    assert_eq!(world.app.heard("error"), [error]);
    // They say it instead of pressing it, and nobody has to think about that.
    world.types("inicia sesión", true).await;
    assert_eq!(world.app.lines(), [SIGN_IN]);
    assert_eq!(world.app.heard("error").len(), 1);
}

/// They type `claude auth login` themselves, and what they say of it is for the model.
#[tokio::test(flavor = "local", start_paused = true)]
async fn an_app_without_that_button_gets_what_to_type_in_a_terminal() {
    let world = World::new(json!({"mode": "drive"}), signed_out());
    world.types("lee el último correo de Ana", false).await;
    let error = &world.app.heard("error")[0];
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("claude auth login"), "{message}");
    assert_eq!(error.get("sign_in"), None);
    world.types("inicia sesión", true).await;
    assert!(world.app.lines().is_empty());
}

/// It is not in front of them any more.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_card_that_they_closed_has_no_button() {
    let world = World::new(json!({"mode": "drive", "capabilities": ["sign_in"]}), signed_out());
    world.types("lee el último correo de Ana", false).await;
    world
        .say("draw.event", json!({"kind": "dismissed", "by": "user"}))
        .await;
    world.types("inicia sesión", true).await;
    assert!(world.app.lines().is_empty());
}

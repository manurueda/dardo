//! Under what did not work there are buttons to go on. They press one, or say what stands on it.

use dardo_protocol::brain::End;
use dardo_stage::{Touch, Way};

use super::held::holds;
use super::now;
use super::world::{NOTE, World, lines};

/// Of the one card that is there.
async fn ways(world: &World) -> Vec<Way> {
    world.sees(|read| !read.failures.is_empty()).await;
    let read = world.scene.borrow().read(now());
    let [(_, ways)] = &read.failures[..] else {
        panic!("one card");
    };
    ways.clone()
}

fn words(ways: &[Way]) -> Vec<&str> {
    ways.iter().map(|way| &*way.says).collect()
}

/// Whoever thinks may write any button, and may do with it what it likes.
#[tokio::test(flavor = "local", start_paused = true)]
async fn no_button_gets_past_a_question() {
    let fails = r#"failed "La página no se abre." "Abrirla: no" "or file: Quitarla: Borra la cuenta" "or again""#;
    let replies = [
        lines(0.6, 0.1, [fails]),
        lines(0.6, 0.1, ["click 40 20", "DONE Ya está."]),
        lines(0.6, 0.1, ["DONE No he borrado nada."]),
    ];
    let world = World::new(holds(true), "Delete account", replies).await;
    world.holds_and_says(NOTE).await;
    let ways = ways(&world).await;
    assert_eq!(
        words(&ways),
        ["Repetir"],
        "nobody had asked for what the other one does"
    );
    world.touches.send(ways[0].press.clone()).unwrap();
    world.is_asked().await;
    assert!(world.did().is_empty());
    assert!(
        world.scene.borrow().read(now()).failures.is_empty(),
        "they have read it"
    );
    world.touches.send(Touch::No).unwrap();
    world.ends(2).await;
    assert!(world.did().is_empty());
}

/// The card stays while they hold the keys: nobody knows by heart what stood there.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_stands_on_a_button_can_be_said() {
    let fails = r#"failed "La nota no se abre." "Abrirla: no" "or file: Otra nota: Abre la nota de ayer" "or again""#;
    let replies = [
        lines(0.6, 0.1, [fails]),
        lines(0.6, 0.1, ["click 40 20", "DONE Ya está."]),
    ];
    let world = World::new(holds(false), "New note", replies).await;
    world.holds_and_says(NOTE).await;
    assert_eq!(words(&ways(&world).await), ["Otra nota", "Repetir"]);
    world.holds_and_says("Otra nota.").await;
    assert_eq!(world.does().await, ["click"]);
    world.ends(2).await;
    assert_eq!(world.orders()[0].1, End::Done);
    let asked = world.model.prompt(1);
    assert!(asked.contains("Abre la nota de ayer"), "{asked}");
}

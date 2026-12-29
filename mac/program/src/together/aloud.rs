//! It says its answer in the voice of this Mac, and no yes counts that is said over that.

use dardo_app::Settings;
use dardo_protocol::Mode;
use dardo_protocol::brain::End;
use dardo_voice::Heard;

use super::typed::in_editor;
use super::world::{World, lines};

const BUTTON: &str = "Delete account";
const SAID: &str = "Pulsa ese botón de ahí.";

fn speaks(settings: Settings) -> Settings {
    Settings {
        speaks: true,
        ..settings
    }
}

fn asks_first() -> Settings {
    speaks(Settings {
        ask_first: true,
        ..Settings::default()
    })
}

impl World {
    /// They begin while it still speaks, and the ear knows them from its voice.
    async fn says_over_it(&self, words: &str) {
        self.sound.speaks.set(true);
        self.sound.tell(Heard::Over { is_heard: true });
        self.says(words).await;
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn who_asks_aloud_hears_the_answer() {
    let knows = lines(0.6, 0.3, ["Ada comes at **nine**.", "She brings the plans."]);
    let looks_first = lines(0.6, 0.3, ["click 40 20", "DONE Ada comes at **nine**."]);
    for (reply, does, hears) in [
        (knows, &[][..], "Ada comes at nine. She brings the plans."),
        (looks_first, &["click"], "Ada comes at nine."),
    ] {
        let world = World::new(speaks(Settings::default()), "New note", [reply]).await;
        world.says("Mira en el correo cuándo viene Ada.").await;
        world.ends(1).await;
        world.pass(1.0).await;
        assert_eq!(world.did(), does);
        assert_eq!(world.sound.read.take(), [hears]);
    }
}

/// With a model that is asked step by step. Muted, it is silent as well.
#[tokio::test(flavor = "local", start_paused = true)]
async fn who_types_hears_it_too_and_nothing_of_the_way_to_it() {
    for (is_muted, hears) in [(false, &["Ada comes at nine."][..]), (true, &[])] {
        let replies = [
            "say \"I look for it.\"\nclick 40 20\n",
            "say \"Ada comes at **nine**.\"\ndone \"answered\"\n",
        ];
        let mut settings = speaks(in_editor(Mode::Drive, "vllm:editor"));
        settings.hold_to_talk(!is_muted);
        settings.live = false;
        let world = World::new(settings, "New note", replies.map(Into::into)).await;
        world.types("when does Ada come");
        world.ends(1).await;
        world.pass(1.0).await;
        assert_eq!(world.did(), ["click"]);
        assert_eq!(world.sound.read.take(), hears);
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_yes_over_the_question_lets_nothing_go_and_one_after_it_does() {
    let reply = lines(0.6, 0.0, ["click 40 20", "DONE It is gone."]);
    let world = World::new(asks_first(), BUTTON, [reply]).await;
    world.says(SAID).await;
    world.is_asked().await;
    assert_eq!(world.sound.read.take().len(), 1, "it says the question");
    world.says_over_it("Sí.").await;
    assert!(!world.sound.speaks.get(), "it is silent at once");
    world.pass(2.0).await;
    assert!(world.did().is_empty());
    world.is_asked().await;
    world.says("Sí.").await;
    assert_eq!(world.does().await, ["click"]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_no_over_the_question_counts() {
    let replies = [
        lines(0.6, 0.0, ["click 40 20", "DONE It is gone."]),
        lines(0.6, 0.0, ["DONE Nothing was done."]),
    ];
    let world = World::new(asks_first(), BUTTON, replies).await;
    world.says(SAID).await;
    world.is_asked().await;
    world.says_over_it("No.").await;
    world.ends(1).await;
    world.pass(10.0).await;
    assert!(world.did().is_empty());
    assert_ne!(world.orders(), [(SAID.into(), End::Failed)]);
}

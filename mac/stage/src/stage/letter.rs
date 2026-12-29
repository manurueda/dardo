//! What they say is wrong, as it would go to who makes the app: it goes when they press its
//! button, and never by itself.

use std::time::{Duration, Instant};

use super::Stage;
use crate::question::{Asks, Question};
use crate::stay::reads;

/// A moment to think about it, besides the time that its words take to be read.
const THINKS: Duration = Duration::from_secs(10);

impl Stage {
    /// Every letter of `words` can be read. [`Touch::Send`](crate::Touch::Send) says that they
    /// pressed `button`. After a while it is gone, and nobody has sent it.
    pub fn letter(&mut self, words: &str, button: &'static str, now: Instant) {
        let asks = Asks {
            about: words.to_owned(),
            no: "",
            yes: button,
            is_theirs: false,
        };
        let letter = Question::new(asks, THINKS + reads(words), now);
        self.change(|scene| scene.letter = Some(letter));
    }
}

#[cfg(test)]
mod tests {
    use dardo_protocol::Label;

    use super::super::tests::World;
    use super::*;
    use crate::mood::Mood;
    use crate::touch::{Touch, Waits};

    const WORDS: &str = "The arrow is too small";
    /// So many milliseconds it is there.
    const LASTS: u64 = 10_000 + 22 * 60;

    fn world() -> World {
        let mut world = World::new();
        world.stage.letter(WORDS, "Send to Dardo", world.start);
        world
    }

    fn reads(world: &World, ms: u64) -> Option<String> {
        world.scene().read(world.at(ms)).letter.map(|(words, _)| words)
    }

    #[test]
    fn it_waits_until_it_can_be_read_and_goes_by_itself() {
        let world = world();
        let read = world.scene().read(world.at(LASTS - 1));
        assert_eq!(read.letter, Some((WORDS.into(), "Send to Dardo")));
        assert!(world.stage.is_read(world.at(LASTS - 1)) && !world.stage.is_read(world.at(LASTS)));
        assert_eq!(reads(&world, LASTS), None);
        assert_eq!(
            world.stage.question_left(world.start),
            None,
            "the agent waits for nothing"
        );
        assert!(!world.stage.waits());
    }

    #[test]
    fn it_stands_still_while_the_pointer_is_on_it_and_while_somebody_talks() {
        let mut world = world();
        let up = world.scene().letter.unwrap().wait.since;
        world
            .stage
            .touched(&Touch::Over(Some(Waits::Question(up))), world.at(1000));
        assert_eq!(reads(&world, LASTS * 9).as_deref(), Some(WORDS));
        world.stage.hold(true, world.at(61_000));
        world.stage.touched(&Touch::Over(None), world.at(62_000));
        assert_eq!(reads(&world, LASTS * 9).as_deref(), Some(WORDS), "they talk still");
        world.stage.hold(false, world.at(71_000));
        assert_eq!(reads(&world, 70_000 + LASTS - 1).as_deref(), Some(WORDS));
        assert_eq!(reads(&world, 70_000 + LASTS), None);
    }

    /// It is not in the way of what they want next.
    #[test]
    fn it_goes_with_esc_and_with_what_they_say_next() {
        let mut world = world();
        world.stage.escaped(world.at(1000));
        assert_eq!(reads(&world, 1000), None);
        world.stage.transcript("Tell them it is small", world.at(2000));
        world.stage.letter(WORDS, "Send to Dardo", world.at(3000));
        world.stage.transcript("Tell them, it is small.", world.at(3100));
        assert_eq!(
            reads(&world, 3100).as_deref(),
            Some(WORDS),
            "all of it was heard once more"
        );
        world.stage.transcript("Open the mail", world.at(4000));
        assert_eq!(reads(&world, 4000), None);
    }

    /// The agent waits for an answer, and nobody hurries to send.
    #[test]
    fn a_question_comes_before_it_and_does_not_answer_it() {
        let mut world = world();
        world.stage.ask("Quit Mail", Duration::from_secs(3), world.at(100));
        let read = world.scene().read(world.at(200));
        assert_eq!(read.pill, "Quit Mail");
        world.stage.answered(false, world.at(1000));
        assert_eq!(reads(&world, 1000).as_deref(), Some(WORDS));
    }

    #[test]
    fn the_companion_waits_beside_it_and_the_agent_can_be_stopped() {
        let mut world = world();
        let now = world.at(1000);
        assert_eq!(world.scene().mood(now), Mood::Asking);
        assert!(!world.scene().follows_pointer(Mood::Idle, now));
        world.stage.label(Label::Working, world.at(100));
        assert!(world.scene().stops().is_some());
        let late = world.at(LASTS);
        assert_eq!(world.scene().mood(late), Mood::Working);
        world.stage.label(Label::Listening, late);
        assert!(world.scene().follows_pointer(Mood::Idle, late));
    }

    #[test]
    fn once_it_is_sent_it_is_gone() {
        let mut world = world();
        world.stage.touched(&Touch::Send(WORDS.into()), world.at(2000));
        assert_eq!(reads(&world, 2000), None);
    }
}

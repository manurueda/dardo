//! The one time that they are asked whether those who make Dardo may know how it is used.

use std::time::Instant;

use dardo_system::Point;

use super::Stage;
use crate::consent::Consent;

/// What has become of that so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// They see it.
    Seen,
    /// Something else is there, or nobody asks them.
    Hidden,
    /// It was there for as long as it may be, and they did nothing with it.
    Over,
}

impl Stage {
    /// Whether there is nothing to read or to answer.
    pub fn is_free(&self, now: Instant) -> bool {
        !self.scene.borrow().is_in_use(now)
    }

    /// `says` stands beside a check, and [`Touch::Agree`](crate::Touch::Agree) tells which answer
    /// they gave with `button`. `hangs`: the middle of the lower edge of what it hangs from.
    /// `None`: nobody sees that. It comes back as they left it.
    pub fn ask_consent(&mut self, says: &'static str, button: &'static str, hangs: Option<Point>, now: Instant) {
        self.change(|scene| {
            let consent = scene.consent.get_or_insert_with(|| Consent::new(says, button, now));
            (consent.says, consent.button, consent.hangs) = (says, Some(button), hangs);
            consent.come(now);
        });
    }

    /// Not now.
    pub fn rest_consent(&mut self) {
        self.change(|scene| scene.consent.iter_mut().for_each(Consent::rest));
    }

    /// They have answered, there or elsewhere. `thanks`: for their yes, in its place.
    pub fn end_consent(&mut self, thanks: Option<&'static str>, now: Instant) {
        self.change(|scene| {
            let asked = scene.consent.take().zip(thanks);
            scene.consent = asked.map(|(consent, thanks)| consent.thank(thanks, now));
        });
    }

    /// They see it, and have had the time to see what it is.
    pub fn takes_answer(&self, now: Instant) -> bool {
        let scene = self.scene.borrow();
        scene.consent(now).is_some_and(|consent| consent.takes_press(now))
    }

    pub fn asks_consent(&self, now: Instant) -> Asked {
        let scene = self.scene.borrow();
        let asked = scene.consent.as_ref().filter(|consent| consent.button.is_some());
        match asked {
            Some(_) if scene.consent(now).is_some() => Asked::Seen,
            Some(consent) if consent.is_over(now) => Asked::Over,
            _ => Asked::Hidden,
        }
    }
}

// What a press does is only there on a Mac.
#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::time::Duration;

    use dardo_protocol::brain::KnowHow;
    use tokio::sync::watch::Receiver;

    use super::*;
    use crate::choices::Choices;
    use crate::press::{Press, Target};
    use crate::scene::Scene;
    use crate::testing::SAY_CANCEL;
    use crate::touch::{Touch, Waits};

    const SAYS: &str = "Send how it is used, without a word";
    const ARROW: Point = Point::new(1200.0, 24.0);

    struct World {
        stage: Stage,
        scene: Receiver<Scene>,
        start: Instant,
    }

    impl World {
        /// They are asked from the start.
        fn new() -> World {
            let start = Instant::now();
            let (stage, scene) = Stage::new(Choices::default(), start);
            let mut world = World { stage, scene, start };
            world.ask(0);
            world
        }

        fn at(&self, milliseconds: u64) -> Instant {
            self.start + Duration::from_millis(milliseconds)
        }

        fn ask(&mut self, at: u64) {
            self.stage.ask_consent(SAYS, "Done", Some(ARROW), self.at(at));
        }

        /// What it says at that moment, and whether it is ticked. `None`: one does not see it.
        fn reads(&self, at: u64) -> Option<(&'static str, bool)> {
            let scene = self.scene.borrow();
            scene.consent(self.at(at)).map(|consent| (consent.says, consent.is_on))
        }

        fn touch(&mut self, touch: &Touch, at: u64) {
            self.stage.touched(touch, self.at(at));
        }

        /// What a press there does. `posting`: Dardo presses something at that moment.
        fn presses(&self, on: Target, posting: bool, at: u64) -> Option<Touch> {
            let (scene, at) = (self.scene.borrow().clone(), self.at(at));
            Press::new(on, &scene, posting, at)?.end(Some(on), &scene, posting, at)
        }
    }

    #[test]
    fn only_a_tick_and_the_button_are_a_yes() {
        let mut world = World::new();
        assert_eq!(world.reads(0), Some((SAYS, false)), "nobody has ticked it for them");
        assert_eq!(world.presses(Target::Done, false, 1000), Some(Touch::Agree(false)));
        assert_eq!(world.presses(Target::Check, false, 1000), Some(Touch::Tick(true)));
        world.touch(&Touch::Tick(true), 1000);
        assert_eq!(world.reads(1000), Some((SAYS, true)));
        assert_eq!(world.presses(Target::Done, false, 1000), Some(Touch::Agree(true)));
        assert_eq!(world.presses(Target::Check, false, 1000), Some(Touch::Tick(false)));
    }

    /// Else it would go away while they read it.
    #[test]
    fn whether_to_keep_something_is_asked_after_it() {
        let mut world = World::new();
        world.stage.offer("Is Marta your partner?", "Remember it");
        assert_eq!(world.stage.offer_goes_on(world.at(1000)), None);
        assert_eq!(world.reads(1000), Some((SAYS, false)));
        world.stage.end_consent(None, world.at(2000));
        assert_eq!(world.stage.offer_goes_on(world.at(2000)), Some(KnowHow::Shown));
    }

    #[test]
    fn nothing_that_was_meant_for_something_else_counts() {
        let world = World::new();
        for on in [Target::Check, Target::Done] {
            assert_eq!(world.presses(on, false, 499), None, "it was on its way");
            let takes = |at: u64| world.stage.takes_answer(world.at(at));
            assert_eq!([499, 500].map(takes), [false, true], "nor does Esc");
            assert_eq!(world.presses(on, true, 1000), None, "Dardo presses something");
            assert!(world.presses(on, false, 500).is_some());
        }
    }

    #[test]
    fn who_does_nothing_with_it_has_said_no() {
        let mut world = World::new();
        assert_eq!(world.stage.asks_consent(world.at(59_000)), Asked::Seen);
        assert_eq!(world.stage.asks_consent(world.at(60_000)), Asked::Over);
        assert_eq!(world.reads(60_000), None);
        // Who has ticked it may be reading, and has not said yes.
        world.touch(&Touch::Tick(true), 30_000);
        assert_eq!(world.stage.asks_consent(world.at(629_000)), Asked::Seen);
        assert_eq!(world.stage.asks_consent(world.at(630_000)), Asked::Over);
    }

    #[test]
    fn it_waits_for_the_pointer() {
        let mut world = World::new();
        world.touch(&Touch::Over(Some(Waits::Consent)), 50_000);
        assert_eq!(world.stage.asks_consent(world.at(300_000)), Asked::Seen);
        world.touch(&Touch::Over(None), 300_000);
        assert_eq!(world.stage.asks_consent(world.at(302_000)), Asked::Seen);
        assert_eq!(world.stage.asks_consent(world.at(304_000)), Asked::Over);
    }

    #[test]
    fn it_is_in_the_way_of_nothing_else_and_comes_back_as_they_left_it() {
        type Show<'a> = &'a dyn Fn(&mut Stage, Instant);
        let shows: [Show; 6] = [
            &|stage, now| stage.say("It is Tuesday.", now),
            &|stage, now| stage.ask("Press Send", None, now),
            &|stage, now| stage.notice("Send “Hi” to Ana", SAY_CANCEL, Duration::from_secs(3), now),
            &|stage, now| stage.letter("The list stays", "Send to Dardo", now),
            &|stage, now| stage.error("No connection", now),
            &|stage, now| stage.found("mail", "Theo has written", Some("Mail"), false, now),
        ];
        for (n, show) in shows.iter().enumerate() {
            let mut world = World::new();
            assert!(world.stage.is_free(world.at(1000)), "it is not in its own way");
            world.touch(&Touch::Tick(true), 1000);
            let now = world.at(2000);
            show(&mut world.stage, now);
            assert!(!world.stage.is_free(world.at(2000)), "{n}");
            assert_eq!(world.reads(2000), None, "{n}: at once");
            assert_eq!(world.stage.asks_consent(world.at(2000)), Asked::Hidden, "{n}");
            assert_eq!(world.presses(Target::Done, false, 2000), None, "{n}");
        }
        let mut world = World::new();
        world.touch(&Touch::Tick(true), 1000);
        world.stage.rest_consent();
        assert_eq!(world.reads(2000), None);
        assert_eq!(world.stage.asks_consent(world.at(2000)), Asked::Hidden);
        world.ask(9_000_000);
        assert_eq!(world.reads(9_000_000), Some((SAYS, true)));
        assert_eq!(
            world.presses(Target::Done, false, 9_000_400),
            None,
            "it has just come up"
        );
        assert_eq!(
            world.stage.asks_consent(world.at(9_599_000)),
            Asked::Seen,
            "all of its time"
        );
    }

    #[test]
    fn a_yes_is_thanked_for_in_its_place() {
        let mut world = World::new();
        world.touch(&Touch::Tick(true), 1000);
        world.stage.end_consent(Some("Thank you."), world.at(2000));
        assert_eq!(world.reads(2000), Some(("Thank you.", true)));
        let hangs = world
            .scene
            .borrow()
            .consent(world.at(2000))
            .and_then(|consent| consent.hangs);
        assert_eq!(hangs, Some(ARROW));
        assert_eq!(world.presses(Target::Done, false, 3000), None, "it asks nothing");
        assert_eq!(world.stage.asks_consent(world.at(3000)), Asked::Hidden);
        assert_eq!(world.reads(7800), None, "it goes by itself");
        let mut world = World::new();
        world.stage.end_consent(None, world.at(1000));
        assert_eq!(world.reads(1000), None, "nobody is thanked for a no");
    }

    #[test]
    fn what_clears_the_screen_is_no_answer() {
        let mut world = World::new();
        world.stage.clear(world.at(1000));
        assert_eq!(world.reads(1000), Some((SAYS, false)));
    }
}

//! What the user presses, and whether that counts.

use std::time::Instant;

use dardo_language::on_screen::Texts;
use dardo_protocol::brain::KnowHow;

use crate::board::Mark;
use crate::offer::Offer;
use crate::paint::Button;
use crate::scene::Scene;
use crate::touch::Touch;

/// What the pointer is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Target {
    /// `None`: between its buttons.
    Pill(Option<Button>),
    /// By its number.
    Drawing(u64),
    /// On the card that asks for their data: its check, and its button.
    Check,
    Done,
}

/// From the button of the mouse going down until it comes up.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Press {
    does: Touch,
    /// Which question or notice it answers, by when that came up.
    asked: Option<Instant>,
}

impl Press {
    /// `None`: nothing happens there. `posting`: whether Dardo itself
    /// presses something now.
    pub fn new(on: Target, scene: &Scene, posting: bool, now: Instant) -> Option<Press> {
        let button = match on {
            Target::Pill(button) => button?,
            Target::Drawing(number) => return Some(Press::plain(Touch::Dismiss(number))),
            Target::Check | Target::Done => return Press::on_consent(on, scene, posting, now),
        };
        let question = scene.question.as_ref();
        let does = match button {
            Button::Stop => return Some(Press::plain(Touch::Stop)),
            Button::Send => return Press::sends(scene, posting, now),
            Button::No | Button::Cancel => Touch::No,
            Button::Yes => Touch::Yes,
            Button::Keep => Touch::Offer(KnowHow::Yes),
        };
        let offer = scene.offer.as_ref().filter(|_| button == Button::Keep);
        let takes_yes = || match offer {
            Some(offer) => offer.takes_yes(now),
            None => question.is_some_and(|question| question.takes_yes(now)),
        };
        let counts = does == Touch::No || !posting && takes_yes();
        let asked = offer.and_then(Offer::since);
        counts.then(|| Press {
            does,
            asked: asked.or_else(|| Some(scene.wait()?.since)),
        })
    }

    /// The words that they have read, and nothing else.
    fn sends(scene: &Scene, posting: bool, now: Instant) -> Option<Press> {
        let letter = scene.letter(now).filter(|letter| !posting && letter.takes_yes(now))?;
        Some(Press {
            does: Touch::Send(letter.asks.about.clone()),
            asked: Some(letter.wait.since),
        })
    }

    /// Only they can say yes to that, and nothing that was meant for something else is an answer.
    fn on_consent(on: Target, scene: &Scene, posting: bool, now: Instant) -> Option<Press> {
        let consent = scene
            .consent(now)
            .filter(|consent| !posting && consent.takes_press(now))?;
        Some(Press::plain(match on {
            Target::Check => Touch::Tick(!consent.is_on),
            _ => Touch::Agree(consent.is_on),
        }))
    }

    fn plain(does: Touch) -> Press {
        Press { does, asked: None }
    }

    /// It does something only where it began.
    pub fn end(self, on: Option<Target>, scene: &Scene, posting: bool, now: Instant) -> Option<Touch> {
        let end = Press::new(on?, scene, posting, now)?;
        (end == self).then_some(self.does)
    }
}

/// What a right click on a drawing offers.
pub(crate) fn menu(mark: &Mark, says: &Texts) -> Vec<(&'static str, Touch)> {
    let others = mark
        .is_on_window
        .then_some((says.erase_in_window, Touch::DismissWindow(mark.number)));
    [(says.erase, Touch::Dismiss(mark.number))]
        .into_iter()
        .chain(others)
        .chain([(says.erase_all, Touch::Clear)])
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use dardo_language::ENGLISH;

    use super::*;
    use crate::choices::Choices;
    use crate::payment::tests::{WORDS, coffee};
    use crate::stage::Stage;
    use crate::testing::{SAY_CANCEL, drawn};

    const YES: Target = Target::Pill(Some(Button::Yes));
    const NO: Target = Target::Pill(Some(Button::No));
    const CANCEL: Target = Target::Pill(Some(Button::Cancel));
    const SEND: Target = Target::Pill(Some(Button::Send));

    struct World {
        stage: Stage,
        start: Instant,
        scene: tokio::sync::watch::Receiver<Scene>,
    }

    impl World {
        fn new() -> World {
            let start = Instant::now();
            let (stage, scene) = Stage::new(Choices::default(), start);
            World { stage, start, scene }
        }

        fn at(&self, ms: u64) -> Instant {
            self.start + Duration::from_millis(ms)
        }

        fn ask(&mut self, ms: u64) {
            let now = self.at(ms);
            self.stage.ask("Press Send", Duration::from_secs(5), now);
        }

        fn notice(&mut self, ms: u64) {
            let now = self.at(ms);
            self.stage.notice("Press Send", SAY_CANCEL, Duration::from_secs(3), now);
        }

        /// Pressed at one moment and let go at the other.
        fn press(&self, on: Target, down: u64, up: u64, posting: bool) -> Option<Touch> {
            let scene = self.scene.borrow();
            let press = Press::new(on, &scene, posting, self.at(down))?;
            press.end(Some(on), &scene, posting, self.at(up))
        }
    }

    #[test]
    fn a_yes_counts_only_when_the_user_had_time_to_read() {
        let mut world = World::new();
        assert_eq!(world.press(YES, 0, 0, false), None, "nobody asks");
        world.ask(0);
        assert_eq!(world.press(YES, 499, 499, false), None);
        assert_eq!(world.press(YES, 499, 700, false), None, "it was on its way before");
        assert_eq!(world.press(YES, 500, 600, false), Some(Touch::Yes));
        assert_eq!(world.press(NO, 0, 0, false), Some(Touch::No), "a no always counts");
    }

    #[test]
    fn the_yes_to_a_payment_counts_when_its_card_has_stood_there() {
        let mut world = World::new();
        world.stage.ask_to_pay(coffee(), "Pay?".into(), WORDS, world.at(0));
        for (down, up) in [(300, 400), (759, 759), (759, 900)] {
            assert_eq!(world.press(YES, down, up, false), None, "{down} to {up}");
        }
        assert_eq!(world.press(YES, 760, 900, false), Some(Touch::Yes));
        assert_eq!(world.press(NO, 0, 0, false), Some(Touch::No), "a no always counts");
        world.stage.touched(&Touch::Yes, world.at(1000));
        assert_eq!(world.press(YES, 1100, 1200, false), None, "nobody asks any more");
    }

    /// Nothing that Dardo presses keeps anything: a page could have it do that.
    #[test]
    fn only_the_user_says_yes_to_keep_something() {
        const KEEP: Target = Target::Pill(Some(Button::Keep));
        let mut world = World::new();
        assert_eq!(world.press(KEEP, 0, 0, false), None, "nobody asks");
        world.stage.offer("Is Marta your partner?", "Remember it");
        world.stage.offer_goes_on(world.at(1000));
        assert_eq!(world.press(KEEP, 1499, 1700, false), None, "it was on its way before");
        assert_eq!(world.press(KEEP, 1500, 1600, true), None);
        let yes = Some(Touch::Offer(KnowHow::Yes));
        assert_eq!(world.press(KEEP, 1500, 1600, false), yes);
        assert_eq!(world.press(YES, 1500, 1600, false), None, "that is for a question");
        // One is gone and another there by the time that they let go.
        let press = Press::new(KEEP, &world.scene.borrow(), false, world.at(1600)).unwrap();
        world.stage.offer("Is Nora your sister?", "Remember it");
        world.stage.offer_goes_on(world.at(1700));
        let ends = press.end(Some(KEEP), &world.scene.borrow(), false, world.at(2300));
        assert_eq!(ends, None);
    }

    #[test]
    fn what_goes_by_itself_is_stopped_at_any_time() {
        let mut world = World::new();
        world.notice(0);
        assert_eq!(world.press(CANCEL, 0, 0, false), Some(Touch::No), "at once");
        assert_eq!(world.press(CANCEL, 2900, 2999, true), Some(Touch::No));
        let press = Press::new(CANCEL, &world.scene.borrow(), false, world.at(1000)).unwrap();
        world.notice(1200);
        let on_the_next = press.end(Some(CANCEL), &world.scene.borrow(), false, world.at(1300));
        assert_eq!(on_the_next, None, "that is another one");
    }

    #[test]
    fn no_yes_counts_while_dardo_itself_presses_something() {
        let mut world = World::new();
        world.ask(0);
        assert_eq!(world.press(YES, 1000, 1100, true), None);
        assert_eq!(world.press(NO, 1000, 1100, true), Some(Touch::No));
        let scene = world.scene.borrow();
        let press = Press::new(YES, &scene, false, world.at(1000)).unwrap();
        assert_eq!(press.end(Some(YES), &scene, true, world.at(1100)), None);
    }

    /// They read it first, and Dardo cannot send it for them.
    #[test]
    fn only_they_send_and_only_what_they_have_read() {
        let mut world = World::new();
        let sent = |words: &str| Some(Touch::Send(words.into()));
        world.stage.letter("The arrow is small", "Send to Dardo", world.start);
        assert_eq!(world.press(SEND, 499, 499, false), None);
        assert_eq!(world.press(SEND, 1000, 1100, true), None, "Dardo presses something now");
        assert_eq!(world.press(SEND, 1000, 1100, false), sent("The arrow is small"));
        let press = Press::new(SEND, &world.scene.borrow(), false, world.at(2000)).unwrap();
        world.stage.letter("The list stays", "Send to Dardo", world.at(2100));
        let end = |press: Press, ms: u64| press.end(Some(SEND), &world.scene.borrow(), false, world.at(ms));
        assert_eq!(end(press, 3000), None, "that is another one");
        assert_eq!(world.press(SEND, 3000, 3100, false), sent("The list stays"));
        assert_eq!(world.press(SEND, 60_000, 60_100, false), None, "it is gone");
    }

    #[test]
    fn a_press_ends_where_it_began() {
        let world = World::new();
        let scene = world.scene.borrow();
        let press = |on: Target| Press::new(on, &scene, false, world.start).unwrap();
        let end = |press: Press, on: Option<Target>| press.end(on, &scene, false, world.start);
        let stop = Target::Pill(Some(Button::Stop));
        assert_eq!(end(press(stop), Some(stop)), Some(Touch::Stop));
        assert_eq!(end(press(stop), Some(Target::Pill(None))), None);
        assert_eq!(end(press(stop), None), None);
        assert_eq!(
            end(press(Target::Drawing(3)), Some(Target::Drawing(3))),
            Some(Touch::Dismiss(3))
        );
        assert_eq!(end(press(Target::Drawing(3)), Some(Target::Drawing(4))), None);
        assert_eq!(Press::new(Target::Pill(None), &scene, false, world.start), None);
    }

    #[test]
    fn it_does_not_answer_the_question_after() {
        let mut world = World::new();
        world.ask(0);
        let press = Press::new(YES, &world.scene.borrow(), false, world.at(1000)).unwrap();
        world.ask(1200);
        assert_eq!(press.end(Some(YES), &world.scene.borrow(), false, world.at(3000)), None);
    }

    #[test]
    fn a_menu_speaks_of_a_window_only_when_there_is_one() {
        let (scene, _) = drawn(&["box 100 100 200 80"], Instant::now());
        let mut mark = (*scene.marks[0]).clone();
        let mut titles = |is_on_window| {
            mark.is_on_window = is_on_window;
            let items = menu(&mark, &ENGLISH.on_screen).into_iter();
            items.map(|(title, _)| title).collect::<Vec<_>>()
        };
        let all = [
            "Erase this drawing",
            "Erase drawings in this window",
            "Erase all drawings",
        ];
        assert_eq!(titles(true), all);
        assert_eq!(titles(false), [all[0], all[2]]);
    }
}

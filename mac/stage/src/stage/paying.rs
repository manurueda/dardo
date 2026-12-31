//! Money is about to go out.

use std::time::{Duration, Instant};

use dardo_protocol::{Payment, ToSend};

use super::Stage;
use crate::notice::{Notice, Stops};
use crate::payment::{PayWords, Paying, STANDS};
use crate::question::{Asks, Question};
use crate::wait::Wait;

impl Stage {
    /// It waits for a yes to a payment, without an end.
    pub fn ask_to_pay(&mut self, payment: Payment, about: String, words: PayWords, now: Instant) {
        let PayWords { no, yes, .. } = words;
        let asks = Asks {
            about: about.clone(),
            no,
            yes,
            is_theirs: false,
        };
        self.change(|scene| {
            let paying = Paying::new((payment, about), words, None, scene.paying.as_ref(), now);
            scene.paying = Some(paying);
            scene.question = Some(Question::on_its_way(asks, STANDS, None, now));
            scene.notice = None;
            scene.tell_plan(now);
        });
    }

    /// The same for a message that goes out again and again by one yes. Nobody has to be there: `lasts` is how long it
    /// waits.
    pub fn ask_to_send(
        &mut self,
        (message, about): (ToSend, String),
        words: PayWords,
        lasts: Option<Duration>,
        now: Instant,
    ) {
        let asks = Asks {
            about: about.clone(),
            no: words.no,
            yes: words.yes,
            is_theirs: false,
        };
        self.change(|scene| {
            let paying = Paying::new((message, about), words, None, scene.paying.as_ref(), now);
            scene.paying = Some(paying);
            scene.question = Some(Question::on_its_way(asks, STANDS, lasts, now));
            scene.notice = None;
            scene.tell_plan(now);
        });
    }

    /// It pays in a moment unless they stop it.
    pub fn pays_soon(
        &mut self,
        payment: Payment,
        about: String,
        words: PayWords,
        stops: Stops,
        lasts: Duration,
        now: Instant,
    ) {
        let notice = Notice {
            about: about.clone(),
            stops: stops.clone(),
            wait: Wait::new(lasts, now),
        };
        self.change(|scene| {
            let paying = Paying::new((payment, about), words, Some(stops), scene.paying.as_ref(), now);
            scene.paying = Some(paying);
            scene.notice = Some(notice);
            scene.question = None;
            scene.tell_plan(now);
        });
    }

    /// They said something that is no yes to money: the words to say nod.
    pub fn nods(&mut self, now: Instant) {
        self.tell_payment(|paying| paying.nod(now), now);
    }

    /// Their yes came, or the time is over: Dardo presses the shop's button.
    pub fn pays(&mut self, now: Instant) {
        self.tell_payment(|paying| paying.pays(now), now);
        self.waits_no_more(true, now);
    }

    /// The page says that it has the order.
    pub fn paid(&mut self, now: Instant) {
        self.tell_payment(|paying| paying.paid(now), now);
        self.waits_no_more(true, now);
        self.done(now);
    }

    /// Dardo has seen the page since it pressed the shop's button, and nothing is on it any more:
    /// they may have to do something there.
    pub fn sees_the_page(&mut self, now: Instant) {
        self.tell_payment(|paying| paying.is_seen(now), now);
    }

    /// It came to nothing: they said no (`why` is `None`), also after their yes, or the shop did.
    pub fn not_paid(&mut self, why: Option<&str>, now: Instant) {
        self.tell_payment(
            |paying| match why {
                Some(why) => paying.failed(why, now),
                None => paying.cancelled(now),
            },
            now,
        );
        self.waits_no_more(false, now);
        if let Some(why) = why {
            self.error(why, now);
        }
    }

    /// The shop's button was pressed, and there is nothing to say of what came of it.
    pub fn nothing_is_known(&mut self, now: Instant) {
        self.tell_payment(|paying| paying.leaves(now), now);
        self.waits_no_more(false, now);
    }

    /// Whether Dardo has begun to pay, and nobody has said yet what came of it.
    pub fn is_paying(&self) -> bool {
        self.scene.borrow().paying.as_ref().is_some_and(Paying::is_paying)
    }

    /// The last one, until all is said of it. Of a message nobody says anything.
    fn tell_payment(&mut self, what: impl FnOnce(&mut Paying), now: Instant) {
        self.change(|scene| {
            if let Some(paying) = scene
                .paying
                .as_mut()
                .filter(|paying| paying.message().is_none() && !paying.is_over(now))
            {
                what(paying);
            }
        });
    }

    /// Only while it asks.
    pub(super) fn answer_payment(&mut self, what: fn(&mut Paying, Instant), now: Instant) {
        self.change(|scene| {
            if let Some(paying) = scene.paying.as_mut().filter(|paying| paying.asks()) {
                what(paying, now);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::World;
    use super::*;
    use crate::payment::Came;
    use crate::payment::tests::{SEND_WORDS, WORDS, coffee, moving};
    use crate::scene::Says;
    use crate::testing::{SAY_CANCEL, press_esc};
    use crate::touch::{Touch, Waits};

    const ABOUT: &str = "Pay 18,40 € to Tostado?";

    fn asked() -> World {
        let mut world = World::new();
        world.stage.ask_to_pay(coffee(), ABOUT.into(), WORDS, world.start);
        world
    }

    fn counting() -> World {
        let mut world = World::new();
        let lasts = Duration::from_secs(3);
        world
            .stage
            .pays_soon(coffee(), ABOUT.into(), WORDS, SAY_CANCEL, lasts, world.start);
        world
    }

    /// What one sees of it then. `None`: there is no card.
    fn came(world: &World, ms: u64) -> Option<Option<Came>> {
        let (scene, now) = (world.scene(), world.at(ms));
        let paying = scene.paying(now)?;
        Some(paying.end(now).map(|(came, _)| came))
    }

    /// The word below its card, or what is said there by somebody else.
    fn word(world: &World, ms: u64) -> Option<String> {
        match world.scene().says(world.at(ms)) {
            Some(Says::Bubble(bubble)) => Some(bubble.text.clone()),
            Some(Says::Payment(paying, _)) => paying.says(world.at(ms)).map(|(word, _)| word.into()),
            _ => None,
        }
    }

    #[test]
    fn a_payment_waits_for_its_yes_without_an_end() {
        let world = asked();
        let late = world.at(24 * 60 * 60 * 1000);
        assert!(world.stage.waits());
        assert_eq!(world.stage.question_left(late), None, "its time never runs out");
        let scene = world.scene();
        assert!(matches!(scene.says(late), Some(Says::Payment(..))));
        assert!(scene.asks_to_pay() && !scene.question.unwrap().takes_yes(world.at(759)));
    }

    #[test]
    fn a_press_on_its_yes_pays_and_only_the_page_makes_it_paid() {
        let mut world = asked();
        world.stage.touched(&Touch::Yes, world.at(2000));
        world.stage.pays(world.at(2300));
        assert!(!world.stage.waits(), "nobody is asked any more");
        assert_eq!(world.scene().paying.unwrap().beat(world.at(3700)).pays, Some(1.0));
        world.stage.done(world.at(5000));
        assert_eq!(came(&world, 5000), Some(None), "that a task is done says nothing of it");
        world.stage.sees_the_page(world.at(5000));
        assert_eq!(came(&world, 5320), None, "it is off the page");
        assert!(world.stage.is_paying());
        world.stage.paid(world.at(90_000));
        assert_eq!(came(&world, 90_260), Some(Some(Came::Paid)));
        assert_eq!(came(&world, 92_780), None);
    }

    /// They may be away for a while. What is told of a payment is about another one.
    #[test]
    fn a_message_waits_for_its_yes_until_its_time_is_over() {
        let half_an_hour = Duration::from_secs(1800);
        let asked = || {
            let mut world = World::new();
            let about = (moving(), "Send it?".to_owned());
            world
                .stage
                .ask_to_send(about, SEND_WORDS, Some(half_an_hour), world.start);
            world
        };
        let mut world = asked();
        assert_eq!(
            world.stage.question_left(world.at(60_000)),
            Some(half_an_hour - Duration::from_secs(60))
        );
        let scene = world.scene();
        assert!(matches!(scene.says(world.at(60_000)), Some(Says::Payment(..))));
        assert!(
            !scene.question.unwrap().takes_yes(world.at(759)),
            "nobody has read it by then"
        );
        world.stage.paid(world.at(60_000));
        world
            .stage
            .not_paid(Some("The shop refused the card"), world.at(60_000));
        assert_eq!(came(&world, 60_500), Some(None));
        world.stage.touched(&Touch::Yes, world.at(61_000));
        assert!(!world.stage.waits() && !world.stage.is_paying());
        assert_eq!((came(&world, 61_600), came(&world, 62_100)), (Some(None), None));
        // Aloud, or since the brain gave up: whoever heard it says so.
        let mut world = asked();
        world.stage.answered_aloud(world.at(1000));
        assert_eq!((world.stage.waits(), came(&world, 1320)), (false, None));
    }

    #[test]
    fn a_no_says_so_on_its_card_and_nowhere_else() {
        let no: [&dyn Fn(&mut World); 3] = [
            &|world| drop(world.stage.touched(&Touch::No, world.at(1000))),
            &|world| world.stage.not_paid(None, world.at(1000)),
            // "Yes" is no yes to money: it was heard, and then it is told what it was.
            &|world| {
                world.stage.answered_aloud(world.at(900));
                world.stage.not_paid(None, world.at(1000));
            },
        ];
        for say_no in no {
            let mut world = asked();
            say_no(&mut world);
            assert!(!world.stage.waits());
            assert_eq!(word(&world, 1600), None, "first its word fills");
            assert_eq!(word(&world, 1650).as_deref(), Some("Canceled"));
            assert_eq!((word(&world, 2650), came(&world, 2970)), (None, None));
        }
    }

    #[test]
    fn what_the_shop_says_stays_like_any_failure() {
        let mut world = asked();
        world.stage.pays(world.at(1000));
        world.stage.not_paid(Some("The shop refused the card"), world.at(4000));
        assert_eq!(came(&world, 4000), Some(Some(Came::Failed)));
        assert_eq!(word(&world, 8000).as_deref(), Some("The shop refused the card"));
        assert_eq!((word(&world, 8500), came(&world, 9000)), (None, None));
    }

    #[test]
    fn what_nobody_knows_is_not_said() {
        let mut world = asked();
        world.stage.pays(world.at(1000));
        world.stage.nothing_is_known(world.at(4000));
        assert_eq!(came(&world, 4000), Some(Some(Came::Unknown)));
        assert_eq!((word(&world, 4000), came(&world, 4320)), (None, None));
    }

    #[test]
    fn a_no_that_comes_in_time_is_said_and_another_price_is_not() {
        let mut world = asked();
        world.stage.pays(world.at(1000));
        world.stage.not_paid(None, world.at(1500));
        assert_eq!(word(&world, 2150).as_deref(), Some("Canceled"));

        let mut world = asked();
        world.stage.pays(world.at(1000));
        world.stage.not_paid(None, world.at(1500));
        world.stage.ask_to_pay(coffee(), ABOUT.into(), WORDS, world.at(1501));
        for ms in [1501, 2150, 9000] {
            assert_eq!((word(&world, ms), came(&world, ms)), (None, Some(None)));
        }
        assert!(world.stage.waits());
    }

    #[test]
    fn with_pay_on_it_goes_by_itself_unless_they_are_at_it() {
        let mut world = counting();
        let left = |world: &World, ms: u64| world.stage.question_left(world.at(ms)).map(|left| left.as_millis());
        assert_eq!((left(&world, 1000), world.stage.in_silence()), (Some(2300), Touch::Yes));
        let on_it = Touch::Over(Some(Waits::Question(world.start)));
        world.stage.touched(&on_it, world.at(1000));
        assert_eq!(left(&world, 60_000), None, "the pointer is on it");
        world.stage.hold(true, world.at(60_000));
        world.stage.touched(&Touch::Over(None), world.at(60_000));
        assert_eq!(left(&world, 90_000), None, "they talk");
        world.stage.hold(false, world.at(90_000));
        assert_eq!(left(&world, 90_000), Some(2300));
        world.stage.answered(true, world.at(92_300));
        assert_eq!(world.scene().paying.unwrap().beat(world.at(92_300)).pays, Some(0.0));
    }

    #[test]
    fn it_begins_its_time_again_on_the_same_card() {
        let mut world = counting();
        let (up, now) = (world.scene().paying.unwrap().up, world.at(2000));
        world.stage.begins_again(press_esc(), Duration::from_secs(10), now);
        let scene = world.scene();
        let paying = scene.paying.unwrap();
        assert_eq!((paying.up, paying.since), (up, now));
        assert_eq!(paying.stops, Some(press_esc()));
        assert_eq!(scene.notice.unwrap().stops, press_esc());
        let left = world.stage.question_left(now);
        assert_eq!(left, Some(Duration::from_millis(10_300)));
    }

    #[test]
    fn what_is_stopped_in_time_says_it_once() {
        let mut world = counting();
        world.stage.answered(false, world.at(1000));
        assert_eq!(word(&world, 1000).as_deref(), Some("Canceled"));
        assert!(
            world.scene().bubble.is_none(),
            "it is not said beside the companion too"
        );
        assert_eq!((word(&world, 2000), came(&world, 2320)), (None, None));
    }

    #[test]
    fn another_question_takes_its_place_and_nothing_is_paid() {
        let mut world = asked();
        world.stage.ask("Press Send", Duration::from_secs(5), world.at(1000));
        assert!(matches!(world.scene().says(world.at(1000)), Some(Says::Question(_))));
        assert_eq!(came(&world, 1320), None);
        world.stage.touched(&Touch::Yes, world.at(2000));
        assert_eq!(came(&world, 2000), None, "that yes was for the other one");
    }

    #[test]
    fn what_is_said_while_it_pays_is_below_its_card() {
        let mut world = asked();
        world.stage.pays(world.at(1000));
        world
            .stage
            .say("Your bank wants to know that it is you", world.at(5000));
        assert_eq!(
            word(&world, 5000).as_deref(),
            Some("Your bank wants to know that it is you")
        );
        assert!(world.scene().paying.unwrap().is_paying());
    }
}

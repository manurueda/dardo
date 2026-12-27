//! When the list of all steps comes out from under the bar, and when it goes back. It
//! knows that by itself: whoever looks later sees what has happened until then.

use std::time::{Duration, Instant};

use crate::life::{ease_out, share};
use crate::theme::Look;

/// To read it at the start: a moment to find it, and a little for each step.
const FINDS: Duration = Duration::from_millis(1500);
const STEP: Duration = Duration::from_millis(120);
const LONGEST: Duration = Duration::from_secs(5);
/// What is another on it is seen for so long.
const NEWS: Duration = Duration::from_millis(2200);
/// Whoever only passes over the bar with the pointer opens nothing.
const RESTS: Duration = Duration::from_millis(250);
/// Once the pointer has left it, which may come back, or is on its way from the bar to the list.
const AFTER: Duration = Duration::from_millis(400);
/// How long it takes to come out, and to go back.
const OPENS: Duration = Duration::from_millis(240);
const FOLDS: Duration = Duration::from_millis(220);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Unfolding {
    /// The last one that somebody made, or something new on it.
    turn: Turn,
    /// It folds by itself then, unless something holds it.
    until: Instant,
    /// Whether they have opened it or folded it. `None`: they have left it alone.
    theirs: Option<bool>,
    /// They have to agree to all that is on it.
    is_asked_about: bool,
    /// The pointer is on the bar, or on the list.
    is_pointed: bool,
    /// Since when, for as long as that may open it: who folds it there wants to see no more of it.
    opens_for: Option<Instant>,
    /// All is over: it goes together with the bar.
    is_over: bool,
}

/// It opens or folds, from where it was then.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Turn {
    opens: bool,
    since: Instant,
    from: f64,
}

impl Unfolding {
    /// It has so many steps, and is out for as long as it takes to read them.
    pub fn new(steps: usize, now: Instant) -> Unfolding {
        Unfolding {
            turn: Turn {
                opens: true,
                since: now,
                from: 0.0,
            },
            until: now + to_read(steps),
            theirs: None,
            is_asked_about: false,
            is_pointed: false,
            opens_for: None,
            is_over: false,
        }
    }

    /// How much of it is out, from 0 to 1.
    pub fn share(&self, now: Instant) -> f64 {
        self.turned(now).share(now)
    }

    /// Whether it is out, or comes out.
    pub fn is_open(&self, now: Instant) -> bool {
        self.turned(now).opens
    }

    /// When it opened or folded the last time.
    pub fn since(&self, now: Instant) -> Instant {
        self.turned(now).since
    }

    /// It stays out until they fold it.
    pub fn is_kept(&self) -> bool {
        self.theirs == Some(true)
    }

    /// They have folded it, and it comes out by itself no more.
    pub fn is_put_away(&self) -> bool {
        self.theirs == Some(false)
    }

    /// They have to agree to all that is on it.
    pub fn is_asked_about(&self) -> bool {
        self.is_asked_about
    }

    /// When it opens or folds by itself. While it moves: now.
    pub fn changes(&self, now: Instant) -> Option<Instant> {
        let turn = self.turned(now);
        if now < turn.rests() {
            return Some(now);
        }
        self.turns(turn)
    }

    /// By them: it stays so, but for one that they have to agree to.
    pub fn unfold(&mut self, opens: bool, now: Instant) {
        self.turn(opens, now);
        self.theirs = Some(opens);
        self.opens_for.take_if(|_| !opens);
    }

    /// Other steps are on it than before.
    pub fn has_news(&mut self, now: Instant) {
        if !self.is_over && !self.is_put_away() {
            self.turn(true, now);
            self.until = self.until.max(now + NEWS);
        }
    }

    /// Whether they have to agree to all of it. It has so many `steps`.
    pub fn ask(&mut self, is_asked_about: bool, steps: usize, now: Instant) {
        if !is_asked_about && !self.is_asked_about {
            return;
        }
        self.hold(now, |it| it.is_asked_about = is_asked_about);
        if is_asked_about && !self.turn.opens {
            self.turn(true, now);
            self.until = now + to_read(steps);
        }
    }

    /// Whether the pointer is on the bar or on the list now. Once it rests there the list is out, also one that they
    /// have folded, and goes back when the pointer has left both.
    pub fn point(&mut self, is_on: bool, now: Instant) {
        if self.is_pointed == is_on {
            return;
        }
        self.hold(now, |it| (it.is_pointed, it.opens_for) = (is_on, is_on.then_some(now)));
        if !is_on {
            self.until = self.until.max(now + AFTER);
        } else if !self.is_over && !self.is_put_away() && self.turn.share(now) > 0.0 {
            // It was about to go by itself.
            self.turn(true, now);
        }
    }

    /// Whether all is over. There can be more to do after that.
    pub fn end(&mut self, is_over: bool, now: Instant) {
        if self.is_over != is_over {
            self.hold(now, |it| it.is_over = is_over);
        }
    }

    /// Something else holds it from now on. What has folded by then stays so, and what was
    /// held until now does not fold in the past.
    fn hold(&mut self, now: Instant, change: impl FnOnce(&mut Unfolding)) {
        self.turn = self.turned(now);
        if self.turn.opens {
            self.until = self.until.max(now);
        }
        change(self);
    }

    fn turn(&mut self, opens: bool, now: Instant) {
        let turn = self.turned(now);
        self.turn = if turn.opens == opens {
            turn
        } else {
            Turn {
                opens,
                since: now,
                from: turn.share(now),
            }
        };
    }

    /// The last one until now, also when it opened or folded by itself.
    fn turned(&self, now: Instant) -> Turn {
        match self.turns(self.turn).filter(|since| *since <= now) {
            Some(since) => Turn {
                opens: !self.turn.opens,
                since,
                from: self.turn.share(since),
            },
            None => self.turn,
        }
    }

    /// When the next one comes by itself, after this one.
    fn turns(&self, turn: Turn) -> Option<Instant> {
        match turn.opens {
            true => self.folds(),
            false => self.opens_for.map(|since| since + RESTS),
        }
    }

    /// When it folds by itself, once it is out. `None`: something holds it.
    fn folds(&self) -> Option<Instant> {
        let is_held = self.is_kept() || self.is_asked_about || self.is_pointed || self.is_over;
        (!is_held).then_some(self.until)
    }
}

impl Turn {
    /// How much is out then, from 0 to 1.
    fn share(self, now: Instant) -> f64 {
        let goal = if self.opens { 1.0 } else { 0.0 };
        self.from + (goal - self.from) * ease_out(share(self.since, self.lasts(), now))
    }

    fn rests(self) -> Instant {
        self.since + self.lasts()
    }

    fn lasts(self) -> Duration {
        if self.opens { OPENS } else { FOLDS }
    }
}

/// Who wants no motion sees all of it, or nothing.
pub(crate) fn seen_with(look: Look, share: f64) -> f64 {
    if look.is_still { share.round() } else { share }
}

fn to_read(steps: usize) -> Duration {
    let steps = u32::try_from(steps).unwrap_or(u32::MAX);
    FINDS.saturating_add(STEP.saturating_mul(steps)).min(LONGEST)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct World {
        list: Unfolding,
        start: Instant,
    }

    impl World {
        fn of(steps: usize) -> World {
            let start = Instant::now();
            World {
                list: Unfolding::new(steps, start),
                start,
            }
        }

        fn at(&self, ms: u64) -> Instant {
            self.start + Duration::from_millis(ms)
        }

        /// How much of it is out at each of these moments.
        fn shares<const N: usize>(&self, ms: [u64; N]) -> [f64; N] {
            ms.map(|ms| self.list.share(self.at(ms)))
        }

        /// All of it is out until then, and from then on it folds.
        fn folds_at(&self, ms: u64, why: &str) {
            assert_eq!(self.shares([ms - 1, ms, ms + 220]), [1.0, 1.0, 0.0], "{why}");
            assert!(self.shares([ms + 1])[0] < 1.0, "{why}");
            for (at, next) in [
                (ms - 1, Some(ms)),
                (ms, Some(ms)),
                (ms + 219, Some(ms + 219)),
                (ms + 220, None),
            ] {
                let next = next.map(|next| self.at(next));
                assert_eq!(self.list.changes(self.at(at)), next, "{why}, after {at} ms");
            }
        }
    }

    const HOUR: u64 = 60 * 60 * 1000;

    #[test]
    fn it_begins_open_for_as_long_as_it_takes_to_read_it() {
        for (steps, ms) in [(1, 1620), (3, 1860), (17, 3540), (29, 4980), (30, 5000), (40, 5000)] {
            let world = World::of(steps);
            assert_eq!(world.shares([0, 240]), [0.0, 1.0]);
            assert!(world.list.is_open(world.start), "from the first moment");
            world.folds_at(ms, &format!("with {steps} steps"));
            assert_eq!(world.shares([HOUR]), [0.0], "whoever asks later");
            let last = (world.list.is_open(world.at(HOUR)), world.list.since(world.at(HOUR)));
            assert_eq!(last, (false, world.at(ms)));
        }
    }

    #[test]
    fn it_comes_out_and_goes_back_softly() {
        let mut world = World::of(3);
        assert_eq!(world.shares([120, 1970]), [0.875, 0.125], "half of each");
        for (ms, next) in [(0, 0), (239, 239), (240, 1860), (1859, 1860)] {
            let next = Some(world.at(next));
            assert_eq!(world.list.changes(world.at(ms)), next, "after {ms} ms");
        }
        world.list.unfold(false, world.at(120));
        let from = 0.875 * 0.125;
        assert_eq!(world.shares([120, 230, 340]), [0.875, from, 0.0], "from there");
        world.list.unfold(true, world.at(230));
        let half = from + (1.0 - from) * 0.875;
        assert_eq!(world.shares([230, 350, 470]), [from, half, 1.0]);
    }

    #[test]
    fn who_wants_no_motion_sees_all_of_it_or_nothing() {
        let still = Look {
            is_still: true,
            ..Look::default()
        };
        let world = World::of(3);
        for ms in (0..2200).step_by(7) {
            let [share] = world.shares([ms]);
            assert_eq!(seen_with(Look::default(), share), share);
            assert!([0.0, 1.0].contains(&seen_with(still, share)), "after {ms} ms");
        }
        let seen = world.shares([60, 1860, 1920]).map(|share| seen_with(still, share));
        assert_eq!(seen, [1.0, 1.0, 0.0], "some frames after it turns");
    }

    #[test]
    fn it_opens_for_what_is_another_on_it() {
        let mut world = World::of(3);
        world.list.has_news(world.at(1000));
        world.folds_at(3200, "it was open");
        world.list.has_news(world.at(HOUR));
        assert_eq!(world.shares([HOUR, HOUR + 120]), [0.0, 0.875]);
        world.folds_at(HOUR + 2200, "it was folded");

        let mut world = World::of(17);
        world.list.has_news(world.at(1000));
        world.folds_at(3540, "it is out for longer already");
    }

    #[test]
    fn what_they_open_stays_until_they_fold_it() {
        let mut world = World::of(3);
        assert!(!world.list.is_kept());
        world.list.unfold(true, world.at(1000));
        assert!(world.list.is_kept());
        assert_eq!(world.shares([HOUR]), [1.0]);
        assert_eq!(world.list.changes(world.at(HOUR)), None);
        world.list.has_news(world.at(HOUR));
        assert_eq!(world.shares([2 * HOUR]), [1.0], "nor does that take it away");
        world.list.unfold(false, world.at(2 * HOUR));
        assert!(!world.list.is_kept());
        assert_eq!(world.shares([2 * HOUR + 110, 2 * HOUR + 220]), [0.125, 0.0]);
    }

    #[test]
    fn what_they_fold_comes_out_again_only_for_them_to_agree_to_it() {
        let mut world = World::of(3);
        world.list.unfold(false, world.at(500));
        world.list.has_news(world.at(1000));
        world.list.point(true, world.at(1000));
        world.list.point(false, world.at(1100));
        assert_eq!(world.shares([1000, 1240, 3000]), [0.0; 3], "it stays folded");
        world.list.ask(true, 3, world.at(5000));
        assert_eq!(world.shares([5000, 5240, HOUR]), [0.0, 1.0, 1.0]);
        world.list.ask(false, 3, world.at(HOUR));
        world.folds_at(HOUR, "they have agreed");
        world.list.has_news(world.at(2 * HOUR));
        assert_eq!(world.shares([2 * HOUR + 240]), [0.0], "it is not they who opened it");
    }

    #[test]
    fn it_is_out_while_they_have_to_agree_to_it() {
        let mut world = World::of(3);
        world.list.ask(true, 3, world.at(0));
        assert_eq!(world.shares([1860, HOUR]), [1.0; 2]);
        assert_eq!(world.list.changes(world.at(HOUR)), None);
        world.list.ask(false, 3, world.at(1000));
        world.folds_at(1860, "they can read it to its end");
        world.list.ask(true, 3, world.at(9000));
        world.list.ask(false, 3, world.at(9500));
        world.folds_at(9000 + 1860, "also when it was folded");

        // They fold it, and it asks once more.
        world.list.ask(true, 3, world.at(20_000));
        world.list.unfold(false, world.at(21_000));
        assert_eq!(world.shares([21_220, 22_000]), [0.0; 2]);
        world.list.ask(true, 3, world.at(22_000));
        assert_eq!(world.shares([22_240, HOUR]), [1.0; 2]);
    }

    #[test]
    fn it_waits_for_the_pointer_and_a_moment_more() {
        let mut world = World::of(3);
        world.list.point(true, world.at(1500));
        assert_eq!(world.shares([1860, 9000]), [1.0; 2]);
        assert_eq!(world.list.changes(world.at(9000)), None);
        world.list.point(false, world.at(9000));
        world.folds_at(9400, "the pointer has left it");

        let mut world = World::of(17);
        world.list.point(true, world.at(1000));
        world.list.point(false, world.at(1100));
        world.folds_at(3540, "that takes nothing away");

        let mut world = World::of(3);
        world.list.point(true, world.at(1970));
        assert_eq!(
            world.shares([1970, 2210, HOUR]),
            [0.125, 1.0, 1.0],
            "it was about to go"
        );
    }

    /// From then on it opens, and not before.
    fn opens_at(world: &World, ms: u64, why: &str) {
        assert_eq!(world.shares([ms - 1, ms, ms + 240]), [0.0, 0.0, 1.0], "{why}");
        assert!(world.shares([ms + 1])[0] > 0.0, "{why}");
        for (at, next) in [
            (ms - 1, Some(ms)),
            (ms, Some(ms)),
            (ms + 239, Some(ms + 239)),
            (ms + 240, None),
        ] {
            let next = next.map(|next| world.at(next));
            assert_eq!(world.list.changes(world.at(at)), next, "{why}, after {at} ms");
        }
    }

    /// It has folded by itself, or they have folded it.
    fn folded(by_them: bool) -> World {
        let mut world = World::of(3);
        if by_them {
            world.list.unfold(false, world.at(1000));
        }
        assert_eq!(world.shares([9000]), [0.0]);
        world
    }

    #[test]
    fn it_opens_once_the_pointer_rests_on_the_bar() {
        for by_them in [false, true] {
            let mut world = folded(by_them);
            world.list.point(true, world.at(10_000));
            opens_at(&world, 10_250, "they look");
            // On the way to the list there is a gap.
            world.list.point(false, world.at(11_000));
            world.list.point(true, world.at(11_300));
            assert_eq!(world.shares([11_300, 11_500, HOUR]), [1.0; 3]);
            world.list.point(false, world.at(15_000));
            world.folds_at(15_400, "it has left both");
            assert!(!world.list.is_kept());
            assert_eq!(world.list.is_put_away(), by_them, "they have changed nothing");
        }
    }

    #[test]
    fn who_only_passes_over_the_bar_opens_nothing() {
        let mut world = folded(false);
        world.list.point(true, world.at(10_000));
        world.list.point(false, world.at(10_240));
        assert_eq!(world.shares([10_240, 10_250, 10_500, HOUR]), [0.0; 4]);
        assert_eq!(world.list.changes(world.at(10_240)), None);
        // Each time counts for itself.
        world.list.point(true, world.at(10_300));
        opens_at(&world, 10_550, "they are back");
    }

    #[test]
    fn who_folds_it_under_the_pointer_has_to_come_back_to_open_it_with_that() {
        let mut world = World::of(3);
        world.list.point(true, world.at(0));
        world.list.unfold(false, world.at(2000));
        assert_eq!(world.shares([2220, 10_000]), [0.0; 2]);
        assert_eq!(world.list.changes(world.at(10_000)), None);
        world.list.point(false, world.at(10_000));
        world.list.point(true, world.at(11_000));
        opens_at(&world, 11_250, "they have come back");
        world.list.unfold(true, world.at(12_000));
        world.list.point(false, world.at(13_000));
        assert_eq!(world.shares([HOUR]), [1.0], "a press keeps it");
    }

    #[test]
    fn once_all_is_over_it_goes_with_the_bar() {
        let mut world = World::of(3);
        world.list.end(true, world.at(1000));
        assert_eq!(world.shares([HOUR]), [1.0]);
        assert_eq!(world.list.changes(world.at(HOUR)), None);
        world.list.end(false, world.at(HOUR));
        world.folds_at(HOUR, "there is more to do");
        world.list.end(true, world.at(HOUR + 1000));
        world.list.has_news(world.at(HOUR + 1000));
        assert_eq!(world.shares([HOUR + 1240]), [0.0], "nor does it open then");
        world.list.unfold(true, world.at(HOUR + 2000));
        assert_eq!(world.shares([HOUR + 2240]), [1.0], "but for them it does");
    }
}

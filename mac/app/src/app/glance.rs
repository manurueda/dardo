//! They look at the steps of a long request while Dardo works in front of them. On the way to the bar their hand stops
//! the work, as each move of theirs does. Once they have looked, it goes on by itself.

use std::time::{Duration, SystemTime};

use dardo_protocol::Label;
use dardo_system::Point;
use futures_util::stream::unfold;
use tokio::time::{Instant, sleep};

use super::{App, Errand, then};

/// So close to each other the stop and the pointer on the bar are one thing that they do.
const TOGETHER: Duration = Duration::from_secs(1);
/// The bar tells of a press, and the hands tell of its click: so close to each other it is one finger. Whoever clicks
/// elsewhere, and then on the bar, takes longer than this to get there.
const ONE_CLICK: Duration = Duration::from_millis(400);
/// Whoever only passes over the bar with the pointer has not looked. The list takes as long to open.
const LOOKS: Duration = Duration::from_millis(250);
/// So long the pointer lies still before the work goes on: a hand on its way would stop it at once.
const STILL: Duration = Duration::from_millis(600);
/// By then they have left it stopped.
const FORGOTTEN: Duration = Duration::from_secs(60);
/// Nobody tells that a pointer lies still. While they look, it is asked for so often.
const OFTEN: Duration = Duration::from_millis(200);
/// The hands stop before the brain has said that it did, and it has by then.
const SAYS_SO: Duration = Duration::from_secs(2);

/// What their hand did, at the bar and to the work.
#[derive(Debug, Default)]
pub(super) struct Glance {
    /// Since when the pointer is on the bar or on its list. `None`: it is on neither.
    came: Option<Instant>,
    /// When it left them the last time, and whether they had looked by then.
    left: Option<(Instant, bool)>,
    /// When they pressed the bar, or closed its list, and nobody has told of the click yet.
    pressed: Option<Instant>,
    /// When they pressed Esc the last time.
    escaped: Option<Instant>,
    /// The last time that their hand stopped the work, until something comes of that.
    stop: Option<Stop>,
}

#[derive(Debug)]
struct Stop {
    at: Instant,
    /// The same on the clock on the wall, which goes on while the computer sleeps.
    clock: SystemTime,
    /// They did nothing but move the pointer.
    is_a_move: bool,
    /// It was on its way to the bar, or from there.
    looks: bool,
    has_looked: bool,
    /// Where the pointer lies, on neither of them, and since when.
    lies: Option<(Point, Instant)>,
    /// They pressed there, and it does not wait for the pointer.
    pressed: Option<Instant>,
}

impl Glance {
    /// The pointer moved, and that stopped the work.
    pub fn moves(&mut self, now: Instant) {
        let has_looked = self.left.is_some_and(|(left, looked)| looked && is_just(left, now));
        self.stop = (!self.has_escaped(now)).then(|| Stop {
            is_a_move: true,
            looks: self.came.is_some() || has_looked,
            has_looked,
            ..Stop::new(now)
        });
    }

    /// Another touch did: a key, the wheel or a click. While they look it is for something else, which they do now,
    /// unless it was their press on the bar.
    pub fn touches(&mut self, now: Instant) {
        // One click goes with each press. The next touch is for something else.
        let pressed = self.pressed.take();
        let pressed = pressed.filter(|pressed| now.duration_since(*pressed) < ONE_CLICK);
        self.stop = (!self.has_escaped(now)).then(|| Stop {
            pressed: pressed.map(|_| now),
            ..Stop::new(now)
        });
    }

    /// Whoever presses Esc wants it stopped, whatever their hand does just before that or after it. The key is told as a
    /// touch, too, and until the brain has said that it stopped, so is all else.
    pub fn escapes(&mut self, now: Instant) {
        (self.stop, self.pressed, self.escaped) = (None, None, Some(now));
    }

    fn has_escaped(&self, now: Instant) -> bool {
        self.escaped.is_some_and(|escaped| is_just(escaped, now))
    }

    /// Whether the pointer is on the bar or on its list now.
    pub fn over(&mut self, is_on: bool, now: Instant) {
        match (self.came, is_on) {
            (None, true) => {
                self.came = Some(now);
                // Between the bar and its list there is a gap.
                let is_back = self.left.is_some_and(|(left, _)| is_just(left, now));
                if let Some(stop) = &mut self.stop {
                    let comes = stop.is_a_move && is_just(stop.at, now);
                    stop.looks = comes || stop.looks && (is_back || stop.has_looked);
                    stop.lies = None;
                }
            }
            (Some(came), false) => {
                let has_looked = now.duration_since(came) >= LOOKS;
                (self.came, self.pressed, self.left) = (None, None, Some((now, has_looked)));
                if let Some(stop) = &mut self.stop {
                    stop.has_looked |= stop.looks && has_looked;
                }
            }
            _ => {}
        }
    }

    /// They press the bar, or the X of its list: that is no stop.
    pub fn presses(&mut self, now: Instant) {
        self.pressed = Some(now);
        let came = self.came;
        let is_its_own = |stop: &Stop| {
            // The hands tell of a click as the button goes down, the bar as it comes up. When the pointer was there already it was
            // no click elsewhere, however long they hold it.
            let was_there = came.is_some_and(|came| came <= stop.at);
            let together = if stop.is_a_move || was_there {
                TOGETHER
            } else {
                ONE_CLICK
            };
            stop.looks || now.duration_since(stop.at) < together
        };
        if let Some(stop) = self.stop.as_mut().filter(|stop| is_its_own(stop)) {
            stop.pressed.get_or_insert(now);
            // Its click has been told already.
            self.pressed.take_if(|_| !stop.is_a_move);
        }
    }

    /// Where the pointer is now. `drift`: so far it goes by itself.
    pub fn sees(&mut self, pointer: Point, drift: f64, now: Instant) {
        let is_away = self.came.is_none();
        if let Some(stop) = self.stop.as_mut().filter(|_| is_away)
            && stop.lies.is_none_or(|(lay, _)| lay.distance(pointer) > drift)
        {
            stop.lies = Some((pointer, now));
        }
    }

    /// It has gone on, or it stays stopped: they want something else.
    pub fn is_over(&mut self) {
        self.stop = None;
    }

    /// Since when the work is to go on. `None`: it stays as it is, at least for now.
    pub fn goes_on(&self, now: Instant) -> Option<Instant> {
        let stop = self.stop.as_ref().filter(|stop| !stop.is_forgotten(now))?;
        let lies = stop.lies.filter(|_| stop.has_looked && self.came.is_none());
        let is_still = lies.map(|(_, since)| since + STILL);
        stop.pressed.or(is_still).filter(|since| *since <= now)
    }

    /// Whether that can come. Until it is settled somebody has to look where the pointer is, and hear of whatever else
    /// they do.
    pub fn is_open(&self, now: Instant) -> bool {
        let Some(stop) = self.stop.as_ref().filter(|stop| !stop.is_forgotten(now)) else {
            return false;
        };
        let may_come = stop.is_a_move && is_just(stop.at, now);
        let is_there = self.came.is_some() || self.left.is_some_and(|(left, _)| is_just(left, now));
        stop.pressed.is_some() || stop.has_looked || may_come || stop.looks && is_there
    }
}

impl Stop {
    fn new(at: Instant) -> Stop {
        Stop {
            at,
            clock: SystemTime::now(),
            is_a_move: false,
            looks: false,
            has_looked: false,
            lies: None,
            pressed: None,
        }
    }

    /// Whoever comes back the next day and takes the pointer away does not want to go on with what they looked at.
    fn is_forgotten(&self, now: Instant) -> bool {
        let has_slept = self.clock.elapsed().is_ok_and(|gone| gone >= FORGOTTEN);
        has_slept || now.duration_since(self.at) >= FORGOTTEN
    }
}

fn is_just(at: Instant, now: Instant) -> bool {
    now.duration_since(at) < TOGETHER
}

impl App {
    pub(super) fn follow_glance(&mut self) {
        let now = Instant::now();
        if let Some(since) = self.glance.goes_on(now) {
            if self.is_only_stopped()
                && let Some(open) = &self.open
            {
                self.glance.is_over();
                open.session.go_on();
            } else if now >= since + SAYS_SO {
                self.glance.is_over();
            }
        }
        let is_open = self.glance.is_open(now);
        if let Some(open) = &self.open {
            open.session.they_look(is_open);
        }
        if !is_open {
            self.errands.cancel(&Errand::Glance);
        } else if !self.errands.is_under_way(&Errand::Glance) {
            let looks = unfold((), |()| async {
                sleep(OFTEN).await;
                Some((then(App::sees_the_pointer), ()))
            });
            self.errands.start(Errand::Glance, looks);
        }
    }

    /// Nothing is at work, and they have neither asked for something else nor to answer first.
    fn is_only_stopped(&self) -> bool {
        let talks = self.is_unheard || self.wants_anything() || self.wants.pressed.is_some();
        self.view.doing == Some(Label::Paused) && !talks && !self.show.stage.waits()
    }

    /// The pointer came to the bar or to its list, or left them.
    pub(super) fn looks_at_the_steps(&mut self, is_on: bool) {
        self.glance.over(is_on, Instant::now());
        if !is_on {
            self.sees_the_pointer();
        }
    }

    fn sees_the_pointer(&mut self) {
        let pointer = self.ports.mac.desk().pointer();
        let drift = self.view.settings.tolerance.drift();
        self.glance.sees(pointer, drift, Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct World {
        glance: Glance,
        start: Instant,
    }

    impl World {
        fn new() -> World {
            World {
                glance: Glance::default(),
                start: Instant::now(),
            }
        }

        /// Their hand has stopped it, and so long after that the pointer comes to the bar.
        fn stopped_on_the_way(ms: u64) -> World {
            let mut world = World::new();
            world.glance.moves(world.at(0));
            world.glance.over(true, world.at(ms));
            world
        }

        fn at(&self, ms: u64) -> Instant {
            self.start + Duration::from_millis(ms)
        }

        fn comes(&mut self, ms: u64) {
            self.glance.over(true, self.at(ms));
        }

        fn leaves(&mut self, ms: u64) {
            self.glance.over(false, self.at(ms));
            self.lies(1.0, ms);
        }

        /// The pointer is so far to the right then.
        fn lies(&mut self, x: f64, ms: u64) {
            self.glance.sees(Point::new(x, 500.0), 0.0, self.at(ms));
        }

        /// Whether the work is to go on at each of these moments.
        fn goes_on<const N: usize>(&self, ms: [u64; N]) -> [bool; N] {
            ms.map(|ms| self.glance.goes_on(self.at(ms)).is_some())
        }

        fn is_open<const N: usize>(&self, ms: [u64; N]) -> [bool; N] {
            ms.map(|ms| self.glance.is_open(self.at(ms)))
        }
    }

    /// The hands tell of the button as it goes down, the bar of its press as it comes up.
    #[test]
    fn whoever_holds_the_button_on_the_bar_for_longer_has_pressed_it_too() {
        for (comes, goes_on) in [(0, true), (1100, false)] {
            let mut world = World::new();
            if comes < 1000 {
                world.comes(comes);
            }
            world.glance.touches(world.at(1000));
            if comes > 1000 {
                world.comes(comes);
            }
            world.glance.presses(world.at(1500));
            assert_eq!(world.goes_on([1500]), [goes_on], "the pointer came at {comes}");
        }
    }

    #[test]
    fn it_goes_on_once_they_have_looked_and_the_pointer_lies_still() {
        let mut world = World::stopped_on_the_way(400);
        world.leaves(3000);
        assert_eq!(world.goes_on([3000, 3599, 3600, 9000]), [false, false, true, true]);
        world.glance.is_over();
        assert_eq!(world.goes_on([3600, 9000]), [false; 2], "once for each stop");
        assert_eq!(world.is_open([3600]), [false]);
    }

    #[test]
    fn only_a_pointer_that_comes_within_a_second_was_on_its_way_there() {
        for (comes, goes_on) in [(0, true), (999, true), (1000, false), (1100, false)] {
            let mut world = World::stopped_on_the_way(comes);
            world.leaves(5000);
            assert_eq!(world.goes_on([6000]), [goes_on], "after {comes} ms");
            assert_eq!(world.is_open([6000]), [goes_on], "after {comes} ms");
        }
    }

    /// It was on its way to the menu bar.
    #[test]
    fn whoever_only_passes_over_the_bar_has_not_looked() {
        for (stays, goes_on) in [(249, false), (250, true)] {
            let mut world = World::stopped_on_the_way(100);
            world.leaves(100 + stays);
            assert_eq!(world.goes_on([9000]), [goes_on], "for {stays} ms");
            assert_eq!(world.is_open([100 + stays]), [true], "it can be on its way to the list");
            assert_eq!(world.is_open([1100 + stays]), [goes_on]);
        }
        // Over the bar to its list, and the stop was long ago by then.
        let mut world = World::stopped_on_the_way(900);
        world.leaves(1000);
        world.comes(1200);
        world.leaves(4000);
        assert_eq!(world.goes_on([4599, 4600]), [false, true]);
    }

    #[test]
    fn a_hand_that_leaves_the_bar_stops_it_too() {
        // The list was open, and the pointer lay on it.
        let mut world = World::new();
        world.comes(0);
        world.glance.moves(world.at(5000));
        world.leaves(5100);
        assert_eq!(world.goes_on([5699, 5700]), [false, true]);
        for (moves, goes_on) in [(6099, true), (6100, false)] {
            let mut world = World::new();
            world.comes(0);
            world.leaves(5100);
            world.glance.moves(world.at(moves));
            world.lies(1.0, moves);
            assert_eq!(world.goes_on([moves + 599, moves + 600]), [false, goes_on]);
        }
    }

    #[test]
    fn a_pointer_that_still_moves_has_to_come_to_rest() {
        let mut world = World::stopped_on_the_way(100);
        world.leaves(2000);
        for (x, ms) in [(1.0, 2200), (1.0, 2400), (2.0, 2600), (3.0, 2800), (3.0, 3000)] {
            world.lies(x, ms);
        }
        assert_eq!(world.goes_on([2600, 3399, 3400]), [false, false, true]);
        // They come back for one more look.
        world.comes(3300);
        assert_eq!(world.goes_on([3400, 9000]), [false; 2]);
        world.leaves(9000);
        assert_eq!(world.goes_on([9599, 9600]), [false, true]);
    }

    /// A head pointer never lies still.
    #[test]
    fn a_pointer_that_drifts_by_itself_lies_still_all_the_same() {
        let drifts = |drift: f64| {
            let mut world = World::stopped_on_the_way(100);
            world.leaves(2000);
            for ms in [2200, 2400, 2600] {
                let x = 1.0 + (ms - 2000) as f64 / 20.0;
                world.glance.sees(Point::new(x, 500.0), drift, world.at(ms));
            }
            world.goes_on([2600])
        };
        assert_eq!([drifts(48.0), drifts(0.0)], [[true], [false]]);
    }

    #[test]
    fn a_press_on_the_bar_is_no_stop() {
        // The click stops it before the bar knows of the press, or the other way round.
        let mut world = World::new();
        world.glance.touches(world.at(0));
        world.glance.presses(world.at(80));
        assert_eq!(world.goes_on([79, 80]), [false, true]);
        let mut world = World::new();
        world.glance.presses(world.at(0));
        world.glance.touches(world.at(80));
        assert_eq!(world.goes_on([80]), [true]);
        // Their hand stopped it on the way there.
        for presses in [500, 20_000] {
            let mut world = World::stopped_on_the_way(100);
            world.glance.presses(world.at(presses));
            assert_eq!(world.goes_on([presses]), [true], "after {presses} ms");
        }
        // It was stopped long ago, and they want to see how far it is.
        let mut world = World::new();
        world.glance.moves(world.at(0));
        world.glance.presses(world.at(1000));
        assert_eq!((world.goes_on([1000]), world.is_open([1000])), ([false], [false]));
    }

    /// They stop it with a click, or a key, and then want to see how far it is.
    #[test]
    fn a_press_on_the_bar_after_a_click_elsewhere_lets_nothing_go_on() {
        for (after, goes_on) in [(399, true), (400, false), (700, false)] {
            let mut world = World::new();
            world.glance.touches(world.at(0));
            world.glance.presses(world.at(after));
            assert_eq!(
                world.goes_on([after, 9000]),
                [goes_on; 2],
                "a press {after} ms after a touch"
            );
            // The click of that press comes last, and is told by the other one.
            let mut world = World::new();
            world.glance.presses(world.at(0));
            world.glance.touches(world.at(after));
            assert_eq!(
                world.goes_on([after, 9000]),
                [goes_on; 2],
                "a touch {after} ms after a press"
            );
        }
    }

    /// They see what it is about to do, and want it stopped.
    #[test]
    fn a_press_on_the_bar_goes_with_one_touch_and_no_other() {
        for click_first in [true, false] {
            let mut world = World::new();
            if click_first {
                world.glance.touches(world.at(0));
                world.glance.presses(world.at(80));
            } else {
                world.glance.presses(world.at(0));
                world.glance.touches(world.at(80));
            }
            assert_eq!(world.goes_on([80]), [true]);
            world.glance.is_over();
            world.glance.touches(world.at(600));
            assert_eq!(world.goes_on([600, 9000]), [false; 2], "a key, or a click elsewhere");
        }
    }

    /// Esc is told as itself first, and then as a touch.
    #[test]
    fn a_press_on_the_bar_lets_nothing_go_on_that_they_stop_with_esc() {
        for presses in [200, 1400] {
            let mut world = World::new();
            if presses < 900 {
                world.glance.presses(world.at(presses));
            }
            world.glance.escapes(world.at(900));
            world.glance.touches(world.at(900));
            if presses > 900 {
                world.glance.presses(world.at(presses));
            }
            assert_eq!(world.goes_on([900, 1400, 9000]), [false; 3], "at {presses}");
        }
    }

    /// The pointer was on its way when they pressed Esc, and the brain has not said yet that it stopped.
    #[test]
    fn nor_does_a_look_at_what_it_did_right_after_esc() {
        let mut world = World::new();
        world.glance.escapes(world.at(0));
        world.glance.touches(world.at(0));
        world.glance.moves(world.at(40));
        world.comes(700);
        world.leaves(2700);
        assert_eq!(
            (world.goes_on([3400, 9000]), world.is_open([2700])),
            ([false; 2], [false])
        );
        // They have told it to go on, and look once more.
        world.glance.moves(world.at(20_000));
        world.comes(20_500);
        world.leaves(22_000);
        assert_eq!(world.goes_on([22_500, 22_700]), [false, true]);
    }

    /// They shut the lid with the pointer on the list. The other clocks stand still then.
    #[test]
    fn what_they_looked_at_yesterday_stays_stopped() {
        let mut world = World::stopped_on_the_way(300);
        world.leaves(2000);
        assert_eq!(world.goes_on([2700]), [true]);
        let stop = world.glance.stop.as_mut().unwrap();
        stop.clock -= Duration::from_secs(12 * 60 * 60);
        assert_eq!((world.goes_on([2700]), world.is_open([2700])), ([false], [false]));
    }

    #[test]
    fn the_way_off_the_bar_after_a_press_stops_it_once_more_and_then_it_goes_on() {
        let mut world = World::new();
        world.comes(0);
        world.glance.touches(world.at(500));
        world.glance.presses(world.at(580));
        world.glance.is_over();
        world.glance.moves(world.at(1200));
        assert_eq!(
            world.goes_on([1200]),
            [false],
            "a hand that moves would stop it at once"
        );
        world.leaves(1400);
        assert_eq!(world.goes_on([1999, 2000]), [false, true]);
    }

    #[test]
    fn after_another_touch_it_stays_stopped() {
        // Before they are there, while they look, and once they have.
        for touches in [200, 1500, 3100] {
            let mut world = World::stopped_on_the_way(400);
            if touches < 400 {
                world = World::new();
                world.glance.moves(world.at(0));
                assert_eq!(world.is_open([touches]), [true], "somebody has to hear of it");
                world.glance.touches(world.at(touches));
                world.comes(400);
            }
            if touches == 1500 {
                world.glance.touches(world.at(touches));
            }
            world.leaves(3000);
            if touches == 3100 {
                world.glance.touches(world.at(touches));
            }
            world.lies(1.0, 3200);
            assert_eq!(world.goes_on([3900, 9000]), [false; 2], "at {touches}");
            assert_eq!(world.is_open([3900]), [false], "at {touches}");
        }
    }

    #[test]
    fn after_a_minute_it_stays_stopped() {
        for (leaves, goes_on) in [(59_399, true), (59_400, false), (90_000, false)] {
            let mut world = World::stopped_on_the_way(400);
            world.leaves(leaves);
            assert_eq!(world.goes_on([leaves + 600]), [goes_on], "{leaves}");
        }
        assert_eq!(World::stopped_on_the_way(400).is_open([59_999, 60_000]), [true, false]);
    }
}

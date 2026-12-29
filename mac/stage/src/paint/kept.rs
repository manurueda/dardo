//! What Dardo keeps for the user, on a capsule that says it at two moments: a ring that turns around the dart, and then a
//! tick and what it has kept. The glass grows with the words, and its right end stays where it is.

use std::time::{Duration, Instant};

use dardo_system::{Point, Rect};
use objc2::rc::Retained;
use objc2_quartz_core::{CALayer, CAShapeLayer};

use super::again::{AFTER, AROUND, DART};
use super::band::{Band, TOP, words};
use super::canvas::Canvas;
use super::far::Light;
use super::outline::Outline;
use super::parts::sign;
use super::place::point;
use crate::again::KEEPS;
use crate::geometry::{Size, side};
use crate::layout::{LINE, WIDE};
use crate::life::{ease_out, share};

/// The middle of the ring, and where the words begin.
const RING: Point = Point::new(23.5, LINE / 2.0);
const FROM: f64 = 47.0;
/// While it turns one sees so much of the ring, and of the light on the edge.
const TURNS: f64 = 0.30;
const LIT: f64 = 0.45;
/// How long the light takes to get there, and then all around.
const GOES: Duration = Duration::from_millis(900);
/// The glass grows, and the ring closes.
const GROWS: Duration = Duration::from_millis(380);
const CLOSES: Duration = Duration::from_millis(500);
/// The tick comes a little later. It is so large, and so thick.
const WAITS: Duration = Duration::from_millis(180);
const TICKS: Duration = Duration::from_millis(320);
const TICK: f64 = 17.0;
const THICK: f64 = 2.0;

pub(super) struct Kept {
    canvas: Canvas,
    since: Instant,
    light: Light,
    /// The sign in the ring and the words, at each of the moments. So wide is the glass then.
    said: [(Retained<CALayer>, f64); 2],
    tick: Retained<CAShapeLayer>,
    is_from_right: bool,
    /// Not all of the words of what it is fit.
    pub is_cut: bool,
}

impl Kept {
    /// And the glass for it, as wide as it gets. `said`: the words at each of the moments.
    pub fn new(canvas: Canvas, said: [&str; 2], since: Instant) -> (Band, Kept) {
        let (large, zoom, look) = (canvas.zoomed(), canvas.zoom(), canvas.look);
        let said = said.map(|said| words(said, look.stressed()));
        let lines = said.each_ref().map(|words| words.line(WIDE - FROM - AFTER));
        let is_cut = said[1].line(f64::MAX).w > lines[1].w;
        // Its window is on whole points, also when they want it larger.
        let wide = lines.map(|line| ((FROM + line.w + AFTER) * zoom).ceil() / zoom);
        let is_from_right = said[0].stand_right();
        let place = |area: Rect| side(area, wide[1], is_from_right);
        let ring = place(Rect::at(RING)).center();
        // Around the ring its light is at the right, as on the edge.
        let edge = look.kept();
        let around = [edge[3], edge[2], edge[1], edge[0]];
        let green = edge[0];
        let at = |x: f64, y: f64| ring.moved(x - TICK / 2.0, y - TICK / 2.0);
        let tick = Outline::new()
            .start(at(4.2, 8.9))
            .line(at(7.2, 11.9))
            .line(at(12.9, 5.4));
        let tick = large.stroke(tick.path(), green, THICK);
        let dart = sign(large, Size::new(DART, DART).around(ring), look.pen(Some(green)));

        let band = Band::new(canvas, Size::new(wide[1], LINE));
        let on = [0, 1].map(|n| {
            let on = large.group();
            on.addSublayer(&large.line(&said[n], place(lines[n].at(FROM, TOP))));
            band.held.addSublayer(&on);
            on
        });
        on[0].addSublayer(&dart);
        on[1].addSublayer(&tick);
        let light = band.light((ring, AROUND), is_from_right);
        light.colour(around, edge);
        let [first, last] = on;
        let kept = Kept {
            canvas,
            since,
            light,
            said: [(first, wide[0]), (last, wide[1])],
            tick,
            is_from_right,
            is_cut,
        };
        (band, kept)
    }

    /// As wide as it gets.
    pub fn size(&self) -> Size {
        Size::new(self.said[1].1, LINE).times(self.canvas.zoom())
    }

    /// `area`: where it is once it is as wide as that. Returns whether it looks different in a moment.
    pub fn show(&self, band: &mut Band, area: Rect, seen: f64, now: Instant) -> bool {
        let (kept, is_still) = (self.since + KEEPS, self.canvas.look.is_still);
        // Who wants no motion reads what it has kept from the first moment.
        let now = if is_still { kept + GOES } else { now };
        let way = |since: Instant, lasts: Duration| ease_out(share(since, lasts, now));
        let [(first, from), (last, to)] = &self.said;
        first.setHidden(now >= kept);
        last.setHidden(now < kept);
        let size = Size::new(from + (to - from) * way(kept, GROWS), LINE);
        band.fit(size);
        self.light.fit(size);
        let zoom = self.canvas.zoom();
        if self.is_from_right {
            band.held.setPosition(point(Point::new((size.w - to) * zoom, 0.0)));
        }
        let wide = size.w * zoom;
        let area = Rect {
            x: area.right() - wide,
            w: wide,
            ..area
        };
        band.show(area, seen);
        // It is upright by the time it closes.
        self.light.turn(-kept.saturating_duration_since(now).as_secs_f64());
        let ring = TURNS + (1.0 - TURNS) * way(kept, CLOSES);
        self.light
            .lay(ring, LIT * way(self.since, GOES) + (1.0 - LIT) * way(kept, GOES));
        let ticks = way(kept + WAITS, TICKS);
        self.tick.setHidden(ticks <= 0.0);
        self.tick.setStrokeEnd(ticks);
        now < kept + GOES
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::choices::TextSize;
    use crate::theme::Look;

    /// Where its right end is, and how high it stands.
    const PLACE: Point = Point::new(1496.0, 40.0);

    struct World {
        band: Band,
        kept: Kept,
    }

    impl World {
        fn new(look: Look, said: [&str; 2]) -> World {
            let canvas = Canvas {
                look,
                scale: 2.0,
                still_at: None,
            };
            let (band, kept) = Kept::new(canvas, said, Instant::now());
            World { band, kept }
        }

        /// So long after it came: where the glass is, and whether it goes on by itself.
        fn at(&mut self, ms: u64) -> (Rect, bool) {
            let size = self.kept.size();
            let area = size.at(PLACE.x - size.w, PLACE.y);
            let now = self.kept.since + Duration::from_millis(ms);
            let goes_on = self.kept.show(&mut self.band, area, 1.0, now);
            (self.band.area(), goes_on)
        }

        /// Which of the two one reads.
        fn reads(&self) -> usize {
            let seen = self.kept.said.each_ref().map(|(said, _)| !said.isHidden());
            assert_ne!(seen[0], seen[1]);
            usize::from(seen[1])
        }
    }

    const TRAIN: [&str; 2] = ["Saving", "Saved: I take the train"];

    #[test]
    fn the_glass_grows_with_the_words_and_its_right_end_stays() {
        for text_size in [TextSize::Standard, TextSize::ExtraLarge] {
            let look = Look {
                text_size,
                ..Look::default()
            };
            let mut world = World::new(look, TRAIN);
            let (first, goes_on) = world.at(1299);
            assert!(goes_on && world.reads() == 0);
            assert_eq!(world.at(0).0, first, "it does not grow before");
            let (grows, _) = world.at(1400);
            assert!(world.reads() == 1 && first.w < grows.w, "{grows:?}");
            let (last, goes_on) = world.at(1680);
            assert!(grows.w < last.w && goes_on, "its light still goes on");
            assert_eq!(world.at(2200), (last, false));
            assert_eq!(Size::new(last.w, last.h), world.kept.size());
            for area in [first, grows, last] {
                assert!((area.right() - PLACE.x).abs() < 1e-9, "{area:?}");
            }
            assert_eq!([first.x, last.x].map(f64::fract), [0.0; 2], "sharp while it rests");
        }
    }

    #[test]
    fn the_ring_turns_and_then_it_closes_around_a_tick() {
        let mut world = World::new(Look::default(), TRAIN);
        // Of the ring, of the light on the edge and of the tick, in hundredths.
        let mut seen = |ms: u64| {
            world.at(ms);
            let ([ring, edge], tick) = (world.kept.light.lit(), &world.kept.tick);
            let tick = if tick.isHidden() { 0.0 } else { tick.strokeEnd() };
            [ring, edge, tick].map(|share| (share * 100.0).round())
        };
        assert_eq!(seen(0), [30.0, 0.0, 0.0]);
        assert_eq!(seen(1000), [30.0, 45.0, 0.0]);
        let on_its_way = seen(1600);
        for (share, from) in on_its_way.into_iter().zip([30.0, 45.0, 0.0]) {
            assert!(share > from && share < 100.0, "{on_its_way:?}");
        }
        assert_eq!(seen(2200), [100.0; 3]);
    }

    #[test]
    fn who_wants_no_motion_reads_at_once_what_it_has_kept() {
        let look = Look {
            is_still: true,
            ..Look::default()
        };
        let mut world = World::new(look, TRAIN);
        let (first, goes_on) = world.at(0);
        assert!(!goes_on && world.reads() == 1);
        assert_eq!(Size::new(first.w, first.h), world.kept.size());
        assert_eq!(world.kept.light.lit(), [1.0; 2]);
    }

    #[test]
    fn where_one_reads_from_the_right_the_ring_is_at_the_end_that_stays() {
        let hebrew = [
            "\u{5e9}\u{5d5}\u{5de}\u{5e8}",
            "\u{5e0}\u{5e9}\u{5de}\u{5e8}: I take the train",
        ];
        for (said, is_from_right) in [(TRAIN, false), (hebrew, true)] {
            let mut world = World::new(Look::default(), said);
            let mut ring = |ms: u64| {
                let (area, _) = world.at(ms);
                let place = side(Rect::at(RING), world.kept.size().w, is_from_right);
                area.x + world.band.held.position().x + place.x
            };
            let (first, last) = (ring(1000), ring(2200));
            assert_eq!(first == last, is_from_right, "{first} {last}");
            assert_eq!(world.kept.is_from_right, is_from_right);
        }
    }

    #[test]
    fn a_long_one_is_cut_off() {
        let long = "Saved: My sister Marta is a vegetarian and comes for lunch on Thursdays";
        let world = World::new(Look::default(), ["Saving", long]);
        assert!(world.kept.is_cut && world.kept.size().w == WIDE);
        assert!(!World::new(Look::default(), TRAIN).kept.is_cut);
    }
}

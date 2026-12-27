//! How far all of a long request is, on its bar: a ring that closes around the sign, and a light
//! along the edge, which goes on above and below until both of its ends meet.

use std::f64::consts::{FRAC_PI_2, TAU};
use std::time::{Duration, Instant};

use dardo_system::{Point, Rect};
use objc2::rc::Retained;
use objc2_quartz_core::{CAGradientLayer, CALayer, CAShapeLayer};

use super::canvas::{Canvas, cut, dye, shade};
use super::outline::Outline;
use super::place::mirrored;
use crate::colour::Colour;
use crate::far::Far;
use crate::geometry::Size;
use crate::life::share;
use crate::strip::{Piece, State};
use crate::theme::{Glow, Look, WHITE};

/// How wide the line of the ring is.
const LINE: f64 = 2.0;
/// The same of the light on the edge, how far it lies inside of that, and what shines around it.
const EDGE: f64 = 2.0;
const INSET: f64 = 1.0;
const SHINES: f64 = 5.0;
const SHINE: f64 = 0.9;
/// Another colour.
const DYES: Duration = Duration::from_millis(180);

pub(super) struct Light {
    /// Its places are those of the bar.
    pub layer: Retained<CALayer>,
    look: Look,
    ring: Lit,
    edge: Lit,
    far: Option<Far>,
    /// How all of it is, how it was before, and until when one saw that.
    state: Option<(State, State, Instant)>,
}

/// A line of light, and as much of it as one sees.
struct Lit {
    on: Retained<CALayer>,
    light: Retained<CAGradientLayer>,
    seen: Retained<CAShapeLayer>,
}

impl Light {
    /// `around`: the middle of the ring, and how far it is from there to the middle of its line. `is_from_right`: one
    /// begins to read at the right end.
    pub fn new(canvas: Canvas, size: Size, around: (Point, f64), is_from_right: bool) -> Light {
        let layer = canvas.group();
        let (ring, edge) = (ring(canvas, around), edge(canvas, size));
        if is_from_right {
            edge.on.setAffineTransform(mirrored(size.w));
        }
        layer.addSublayer(&edge.on);
        layer.addSublayer(&ring.on);
        Light {
            layer,
            look: canvas.look,
            ring,
            edge,
            far: None,
            state: None,
        }
    }

    /// Returns whether it looks different in a moment.
    pub fn show(&mut self, pieces: &[Piece], state: State, now: Instant) -> bool {
        let far = self.far.get_or_insert_with(|| Far::new(pieces));
        far.go_on(pieces, self.look.is_still, now);
        let there = far.share(now);
        self.ring.seen.setStrokeEnd(there);
        self.edge.seen.setStrokeStart(0.5 - there / 2.0);
        self.edge.seen.setStrokeEnd(0.5 + there / 2.0);
        for lit in [&self.ring, &self.edge] {
            // The round ends of a line without a length are a dot.
            lit.light.setHidden(there <= 0.0);
        }

        let (is, was, since) = self.state.unwrap_or((state, state, now - DYES));
        let (is, was, since) = if is == state {
            (is, was, since)
        } else {
            (state, is, now)
        };
        self.state = Some((is, was, since));
        let dyes = share(since, DYES, now);
        let [before, after] = [was, is].map(|state| inks(self.look, state));
        let inks = [0, 1, 2, 3].map(|n| mixed(before[n], after[n], dyes));
        dye(&self.ring.light, &inks);
        dye(&self.edge.light, &inks);
        shade(&self.edge.on, Glow::new(inks[1].faded(SHINE), SHINES, 0.0));
        far.moves(now) || dyes < 1.0
    }
}

/// From the top and clockwise, over a pale one that is whole.
fn ring(canvas: Canvas, (middle, far): (Point, f64)) -> Lit {
    let on = canvas.group();
    let whole = |middle: Point| Outline::new().arc(middle, far, -FRAC_PI_2, TAU);
    on.addSublayer(&canvas.stroke(whole(middle).path(), canvas.look.ink().faded(0.20), LINE));
    let wide = 2.0 * (far + LINE);
    let area = Size::new(wide, wide).around(middle);
    let light = canvas.gradient(area, &[WHITE; 4], (1.0, 0.0), (0.0, 1.0));
    lit(canvas, on, light, whole(middle.moved(-area.x, -area.y)), LINE)
}

/// Its middle is where one begins to read: at the left end, or else all of it is turned around.
fn edge(canvas: Canvas, size: Size) -> Lit {
    let area = size.at(0.0, 0.0);
    let light = canvas.gradient(area.grown(EDGE), &[WHITE; 4], (0.0, 0.5), (1.0, 0.5));
    let way = area.grown(-INSET);
    let way = Rect {
        x: way.x + EDGE,
        y: way.y + EDGE,
        ..way
    };
    let way = Outline::new().around(way, size.h / 2.0 - INSET, true);
    lit(canvas, canvas.group(), light, way, EDGE)
}

/// The line lets the light through.
fn lit(canvas: Canvas, on: Retained<CALayer>, light: Retained<CAGradientLayer>, way: Outline, wide: f64) -> Lit {
    let seen = canvas.stroke(way.path(), WHITE, wide);
    cut(&light, &seen);
    on.addSublayer(&light);
    Lit { on, light, seen }
}

fn inks(look: Look, state: State) -> [Colour; 4] {
    match state {
        State::Works | State::Done => look.underline(),
        State::Waits => [look.amber(); 4],
        State::Failed => [look.wrong(); 4],
        State::Stopped => [look.pale(); 4],
    }
}

fn mixed(from: Colour, to: Colour, way: f64) -> Colour {
    let mix = |from: f64, to: f64| from + (to - from) * way;
    Colour {
        r: mix(from.r, to.r),
        g: mix(from.g, to.g),
        b: mix(from.b, to.b),
        a: mix(from.a, to.a),
    }
}

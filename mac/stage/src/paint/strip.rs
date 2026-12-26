//! The strip at the top of a display. Its words roll by, one line of them at a
//! time, and a step that is done is crossed off there.

use std::time::{Duration, Instant};

use dardo_system::{Point, Rect};
use objc2::rc::Retained;
use objc2_quartz_core::{CAGradientLayer, CALayer};

use super::canvas::{Canvas, colour};
use super::entry::{SIGN, THROUGH, WORDS, mark};
use super::glass::{Around, Glass, Pane};
use super::place::{grown, point, rect};
use super::runner::Runner;
use super::words::{Style, Words};
use crate::answer::Run;
use crate::brand;
use crate::colour::Colour;
use crate::crossing::{Crossing, crossed, is_through};
use crate::geometry::Size;
use crate::layout::{SIDE, WIDE};
use crate::lettering::BODY;
use crate::life::{ease_out, share};
use crate::list::{Part, Sign};
use crate::strip::{Piece, State, Strip as Says};
use crate::theme::{Look, WHITE};

/// As wide as the list that comes out from under it: the signs and the words of
/// both stand in one line.
pub(crate) const STRIP: Size = Size::new(WIDE, 36.0);
const ROUND: f64 = STRIP.h / 2.0;
/// From its top to the line of words, and to the row at its lower edge.
const LINE: f64 = 3.0;
const ROW: f64 = 25.0;
/// How high a piece of that is, one that nobody did, and between two of them.
const PIECE: f64 = 3.0;
const THIN: f64 = 1.0;
const BETWEEN: f64 = 3.0;
/// From the words to how many there are.
const NEAR: f64 = 9.0;
/// The upper part of it is lit from above, as what one presses.
const LIT: f64 = 5.0;
const THICK: f64 = 1.5;

/// One line of words goes up, and the next one comes from below.
const LEAVES: Duration = Duration::from_millis(120);
const WAITS: Duration = Duration::from_millis(100);
const COMES: Duration = Duration::from_millis(200);
const ROLLS: f64 = 7.0;
/// Another colour, the tick, and a piece that lights up.
const DYES: Duration = Duration::from_millis(180);
const TICKS: Duration = Duration::from_millis(150);
const LIGHTS: (Duration, Duration) = (Duration::from_millis(200), Duration::from_millis(180));

/// What it is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dress {
    /// The light of the dart, and a colour for each state.
    Light,
    /// The glass of the cards.
    Glass,
}

pub(crate) struct Strip {
    pub layer: Retained<CALayer>,
    /// Its shadow and its edge, which never change.
    pub around: Retained<CALayer>,
    canvas: Canvas,
    dress: Dress,
    /// It ends where the strip does.
    on: Retained<CALayer>,
    /// The newest colour is the last one, and those under it are gone soon.
    grounds: Vec<(State, Instant, Retained<CAGradientLayer>)>,
    held: Retained<CALayer>,
    lines: Vec<Line>,
    count: Option<(String, Instant, [Retained<CALayer>; 2])>,
    pieces: Vec<Retained<CALayer>>,
    runner: Runner,
    area: Rect,
}

/// Some words, with the sign before them.
struct Line {
    says: String,
    sign: Option<Sign>,
    state: State,
    /// When it came, and when it went.
    since: Instant,
    left: Option<Instant>,
    /// Since when it is crossed off.
    ended: Option<Instant>,
    layer: Retained<CALayer>,
    mark: Option<Retained<CALayer>>,
    tick: Option<Retained<CALayer>>,
    through: Retained<CALayer>,
    /// How long its words are.
    long: f64,
}

impl Strip {
    pub fn new(canvas: Canvas, dress: Dress) -> Strip {
        let large = canvas.zoomed();
        let zoom = canvas.zoom();
        let (size, round) = (STRIP.times(zoom), ROUND * zoom);
        let layer = canvas.group();
        layer.setBounds(rect(size.at(0.0, 0.0)));
        let around = Around::new(canvas);
        around.fit(size, round);
        let around = around.layer;
        layer.addSublayer(&around);
        let on = canvas.group();
        on.setFrame(rect(size.at(0.0, 0.0)));
        on.setCornerRadius(round);
        on.setMasksToBounds(true);
        layer.addSublayer(&on);
        let tint = match dress {
            Dress::Light => [WHITE.faded(0.0); 2],
            Dress::Glass => canvas.look.glass(),
        };
        let glass = Glass::alone(canvas, tint);
        glass.fit(size, round);
        if dress == Dress::Glass {
            on.addSublayer(&glass.layer);
        }
        let held = canvas.group();
        held.setAffineTransform(grown(zoom));
        let runner = {
            let light = |shares: [f64; 4]| match dress {
                Dress::Light => shares.map(|share| WHITE.faded(share)),
                Dress::Glass => {
                    let pen = large.look.pen(None);
                    [0, 1, 2, 3].map(|n| pen[n].faded(shares[n]))
                }
            };
            Runner::new(large, light([1.0; 4]), light([0.9, 0.6, 0.3, 0.0]))
        };
        held.addSublayer(&runner.layer);
        on.addSublayer(&held);
        if dress == Dress::Light {
            // The light from above, and on its edge.
            let lit = canvas.gradient(
                Rect::new(0.0, 0.0, size.w, LIT * zoom),
                &[WHITE.faded(0.22), WHITE.faded(0.0)],
                (0.5, 0.0),
                (0.5, 1.0),
            );
            on.insertSublayer_atIndex(&lit, 0);
            on.addSublayer(&glass.layer);
        }
        Strip {
            layer,
            around,
            canvas: large,
            dress,
            on,
            grounds: Vec::new(),
            held,
            lines: Vec::new(),
            count: None,
            pieces: Vec::new(),
            runner,
            area: Rect::default(),
        }
    }

    /// There, so much of it. Returns whether it looks different in a moment.
    pub fn show(&mut self, says: &Says, area: Rect, seen: f64, now: Instant) -> bool {
        self.area = area;
        self.layer.setPosition(point(area.center()));
        self.layer.setOpacity(seen as f32);
        let dyes = self.dye(says.state, now);
        let rolls = self.roll(says, now);
        let counts = self.count(says.count.as_deref(), says.state, now);
        let lights = self.light(&says.pieces, says.state, now);
        dyes || rolls || counts || lights
    }

    /// Where it is now.
    pub fn area(&self) -> Rect {
        self.area
    }

    /// Where the screen is seen through it.
    pub fn pane(&self) -> Option<Pane> {
        (self.dress == Dress::Glass).then(|| Pane {
            area: self.area,
            round: ROUND * self.canvas.zoom(),
            opacity: f64::from(self.layer.opacity()),
        })
    }

    fn dye(&mut self, state: State, now: Instant) -> bool {
        if self.dress == Dress::Glass {
            return false;
        }
        if self.grounds.last().is_none_or(|(last, ..)| *last != state) {
            let size = self.on.bounds().size;
            let area = Rect::new(0.0, 0.0, size.width, size.height);
            let ground = self.canvas.gradient(area, &fill(state), (0.0, 0.5), (1.0, 0.5));
            self.on.insertSublayer_atIndex(&ground, self.grounds.len() as u32);
            self.grounds.push((state, now, ground));
        }
        let is_alone = self.grounds.len() == 1;
        let way = |since: Instant| if is_alone { 1.0 } else { share(since, DYES, now) };
        for (_, since, ground) in &self.grounds {
            ground.setOpacity(way(*since) as f32);
        }
        // Nobody sees what is under one that is all there.
        let first = self.grounds.iter().rposition(|(_, since, _)| way(*since) >= 1.0);
        for (_, _, gone) in self.grounds.drain(..first.unwrap_or(0)) {
            gone.removeFromSuperlayer();
        }
        self.grounds.len() > 1
    }

    fn roll(&mut self, says: &Says, now: Instant) -> bool {
        let canvas = self.canvas;
        let is_still = canvas.look.is_still;
        let last = self.lines.last();
        let is_same =
            last.is_some_and(|line| line.says == says.says && line.state == says.state && line.sign == says.sign);
        // The step that one sees there ends, and its words stay.
        let ends = says.is_crossed_off && last.is_some_and(|line| line.says == says.says && line.ended.is_none());
        if ends {
            let line = self.lines.last_mut().expect("it is there");
            line.end(canvas, self.dress, says.since);
        } else if !is_same && !last.is_some_and(|line| line.ended == Some(says.since)) {
            let is_first = last.is_none();
            // They count up where they stand.
            let counts = says.sign == Some(Sign::Check)
                && !says.is_crossed_off
                && last.is_some_and(|line| line.sign == Some(Sign::Check) && line.ended.is_none());
            let from = if is_first || counts {
                now - LEAVES - WAITS - COMES
            } else {
                now
            };
            let line = Line::new(canvas, self.dress, says, from, self.room(says));
            if let Some(last) = self.lines.last_mut() {
                last.left = Some(if counts { now - LEAVES } else { now });
            }
            self.held.insertSublayer_below(&line.layer, Some(&self.runner.layer));
            self.lines.push(line);
        }
        let mut moves = false;
        self.lines.retain(|line| {
            let goes = line.left.map_or(0.0, |left| share(left, LEAVES, now));
            if goes >= 1.0 {
                line.layer.removeFromSuperlayer();
                return false;
            }
            let comes = ease_out(share(line.since + WAITS, COMES, now));
            let down = if is_still {
                0.0
            } else {
                ROLLS * (1.0 - comes) - ROLLS * goes * goes
            };
            line.layer.setPosition(point(Point::new(0.0, down)));
            line.layer.setOpacity((comes * (1.0 - goes)) as f32);
            moves |= comes < 1.0 || line.left.is_some();
            moves |= line.cross_off(now);
            true
        });
        let crossing = self.lines.last().and_then(|line| line.crossing());
        let crossing = crossing.filter(|_| !is_still);
        self.runner.show(crossing.as_ref(), now) || moves
    }

    /// So long are the words at most.
    fn room(&self, says: &Says) -> f64 {
        let count = says
            .count
            .as_deref()
            .map_or(0.0, |count| NEAR + Words::new(count, Style::Body, WHITE).line(WIDE).w);
        let from = if says.sign.is_some() { SIDE + WORDS } else { SIDE };
        STRIP.w - SIDE - count - from
    }

    fn count(&mut self, count: Option<&str>, state: State, now: Instant) -> bool {
        let there = self.count.as_ref().map(|(there, ..)| there.as_str());
        if there != count {
            let since = if self.count.is_none() { now - DYES } else { now };
            if let Some((_, _, layers)) = self.count.take() {
                layers.iter().for_each(|layer| layer.removeFromSuperlayer());
            }
            self.count = count.map(|count| {
                // Both inks lie there, and one sees that of the ground.
                let layers = [State::Works, State::Waits].map(|state| {
                    let words = Words::new(count, Style::Body, self.paler(state));
                    let line = words.line(WIDE);
                    let layer = self.canvas.line(&words, line.at(STRIP.w - SIDE - line.w, LINE));
                    self.held.addSublayer(&layer);
                    layer
                });
                (count.to_owned(), since, layers)
            });
        }
        let Some((_, since, layers)) = &self.count else {
            return false;
        };
        let seen = share(*since, DYES, now);
        let is_dark = usize::from(state == State::Waits);
        for (n, layer) in layers.iter().enumerate() {
            layer.setOpacity(if n == is_dark { seen as f32 } else { 0.0 });
        }
        seen < 1.0
    }

    /// Of how many there are.
    fn paler(&self, state: State) -> Colour {
        match self.dress {
            Dress::Light => ink(state),
            Dress::Glass => self.canvas.look.pale(),
        }
    }

    fn light(&mut self, pieces: &[Piece], state: State, now: Instant) -> bool {
        if self.pieces.len() != pieces.len() {
            self.pieces.drain(..).for_each(|piece| piece.removeFromSuperlayer());
            self.pieces = pieces.iter().map(|_| self.canvas.group()).collect();
            self.pieces.iter().for_each(|piece| self.held.addSublayer(piece));
        }
        let count = pieces.len() as f64;
        let room = STRIP.w - 2.0 * SIDE;
        let wide = (room - BETWEEN * (count - 1.0)) / count;
        let mut lights = false;
        for (n, (layer, Piece { part, was })) in self.pieces.iter().zip(pieces).enumerate() {
            let way = was.map_or(1.0, |(_, until)| share(until + LIGHTS.0, LIGHTS.1, now));
            lights |= way < 1.0;
            let part = match was {
                Some((was, _)) if way < 0.5 => *was,
                _ => *part,
            };
            let x = SIDE + n as f64 * (wide + BETWEEN);
            let (from, to) = (self.canvas.pixel(x), self.canvas.pixel(x + wide));
            let is_thin = matches!(part, Part::Skipped | Part::Failed);
            let high = if is_thin { THIN } else { PIECE };
            let area = Rect::new(from, ROW + (PIECE - high) / 2.0, to - from, high);
            layer.setFrame(rect(self.canvas.sharp(area)));
            layer.setCornerRadius(high / 2.0);
            let share = (n as f64 + 0.5) / count;
            let from_to = |(was, _): (Part, Instant)| self.piece(was, state, share);
            let ink = self.piece(part, state, share);
            let ink = was.map_or(ink, |was| {
                mixed(from_to(was), self.piece(pieces[n].part, state, share), way)
            });
            layer.setBackgroundColor(Some(&colour(ink)));
        }
        lights
    }

    /// How a piece looks at that share of the row.
    fn piece(&self, part: Part, state: State, share: f64) -> Colour {
        let look = self.canvas.look;
        let (done, rest) = match self.dress {
            Dress::Light => (ink(state), ink(state)),
            Dress::Glass => (along(&look.underline(), share), look.ink()),
        };
        match part {
            Part::Done => done,
            Part::Now | Part::Waits | Part::Loads => match self.dress {
                Dress::Light => done.faded(0.66),
                Dress::Glass => done.faded(0.55),
            },
            Part::Skipped | Part::Failed => rest.faded(0.66),
            _ => match self.dress {
                Dress::Light => rest.faded(0.32),
                Dress::Glass => rest.faded(0.20),
            },
        }
    }
}

impl Line {
    fn new(canvas: Canvas, dress: Dress, says: &Says, since: Instant, room: f64) -> Line {
        let ink = words_ink(canvas.look, dress, says.state);
        let run = Run {
            text: says.says.to_string(),
            bold: true,
            ..Run::default()
        };
        let words = Words::marked(&[run], Style::Body, ink, ink);
        let line = words.line(room);
        let from = if says.sign.is_some() { SIDE + WORDS } else { SIDE };
        let layer = canvas.group();
        layer.addSublayer(&canvas.line(&words, line.at(from, LINE)));
        let through = canvas.group();
        through.setBackgroundColor(Some(&colour(ink)));
        through.setCornerRadius(THICK / 2.0);
        layer.addSublayer(&through);
        let mark = says.sign.map(|sign| {
            let mark = sign_of(canvas, dress, sign, says.state);
            layer.addSublayer(&mark);
            mark
        });
        let mut line = Line {
            says: says.says.to_string(),
            sign: says.sign,
            state: says.state,
            since,
            left: None,
            ended: None,
            layer,
            mark,
            tick: None,
            through,
            long: line.w,
        };
        if says.is_crossed_off {
            line.end(canvas, dress, says.since);
        }
        line
    }

    fn end(&mut self, canvas: Canvas, dress: Dress, since: Instant) {
        self.ended = Some(since);
        let tick = sign_of(canvas, dress, Sign::Check, State::Done);
        // It grows around its middle.
        let area = place();
        let grows = canvas.group();
        grows.setBounds(rect(area));
        grows.setPosition(point(area.center()));
        grows.addSublayer(&tick);
        self.layer.addSublayer(&grows);
        self.tick = Some(grows);
        self.sign = Some(Sign::Check);
        self.state = State::Done;
    }

    /// As far as it is by now. Returns whether that goes on.
    fn cross_off(&self, now: Instant) -> bool {
        let Some(since) = self.ended else {
            self.through.setHidden(true);
            return false;
        };
        let way = crossed(since, now);
        let y = LINE + BODY.base() - THROUGH * BODY.points - THICK / 2.0;
        self.through.setHidden(way <= 0.0);
        self.through
            .setFrame(rect(Rect::new(SIDE + WORDS, y, way * self.long, THICK)));
        if let Some(mark) = &self.mark {
            mark.setHidden(now >= since);
        }
        let ticks = share(is_through(since), TICKS, now);
        if let Some(tick) = &self.tick {
            tick.setHidden(ticks <= 0.0);
            tick.setAffineTransform(grown(0.5 + 0.5 * over(ticks)));
        }
        ticks < 1.0
    }

    /// The dart that does it.
    fn crossing(&self) -> Option<Crossing> {
        let y = LINE + BODY.base() - THROUGH * BODY.points;
        let x = SIDE + WORDS;
        Some(Crossing {
            since: self.ended?,
            from: place().center(),
            lines: vec![(Point::new(x, y), Point::new(x + self.long, y))],
            next: None,
        })
    }
}

/// Where the sign is.
fn place() -> Rect {
    Rect::new(SIDE, LINE + SIGN.y, SIGN.w, SIGN.h)
}

fn sign_of(canvas: Canvas, dress: Dress, sign: Sign, state: State) -> Retained<CALayer> {
    let ink = match (dress, state) {
        (Dress::Light, _) => ink(state),
        (Dress::Glass, State::Failed) => canvas.look.wrong(),
        (Dress::Glass, State::Waits) => canvas.look.amber(),
        (Dress::Glass, _) => canvas.look.stressed(),
    };
    let pen = match (dress, state) {
        (Dress::Glass, State::Works | State::Done) => canvas.look.pen(None),
        _ => [ink; 4],
    };
    mark(canvas, sign, place(), ink, pen)
}

/// Under white words, but for the one that waits.
fn fill(state: State) -> [Colour; 2] {
    match state {
        State::Works => brand::FILL,
        State::Done => [brand::FILL[1], brand::UNDER[3][0]],
        State::Waits => [brand::AMBER[1], brand::WAITS[2]],
        State::Failed => [brand::WRONG[0], brand::FAILED[4]],
        State::Stopped => [brand::OFF[4], brand::PALE_INK[0]],
    }
    .map(Colour::hex)
}

fn ink(state: State) -> Colour {
    match state {
        State::Waits => Colour::hex(brand::INK[0]),
        _ => WHITE,
    }
}

fn words_ink(look: Look, dress: Dress, state: State) -> Colour {
    match dress {
        Dress::Light => ink(state),
        Dress::Glass if state == State::Failed => look.wrong(),
        Dress::Glass => look.stressed(),
    }
}

/// The colour at that share of the way through all of them.
fn along(colours: &[Colour], share: f64) -> Colour {
    let at = share.clamp(0.0, 1.0) * (colours.len() - 1) as f64;
    let first = (at as usize).min(colours.len() - 2);
    mixed(colours[first], colours[first + 1], at - first as f64)
}

fn mixed(from: Colour, to: Colour, way: f64) -> Colour {
    let mix = |from: f64, to: f64| from + (to - from) * way;
    // What cannot be seen has no colour of its own.
    let from = if from.a == 0.0 { Colour { a: 0.0, ..to } } else { from };
    Colour {
        r: mix(from.r, to.r),
        g: mix(from.g, to.g),
        b: mix(from.b, to.b),
        a: mix(from.a, to.a),
    }
}

/// A little too far, and back.
fn over(share: f64) -> f64 {
    let left = share - 1.0;
    1.0 + 2.2 * left.powi(3) + 1.2 * left.powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colour::contrast;

    #[test]
    fn its_words_can_be_read_in_every_colour() {
        for state in [State::Works, State::Done, State::Waits, State::Failed, State::Stopped] {
            for ground in fill(state) {
                let contrast = contrast(ink(state), ground);
                assert!(contrast >= 4.5, "{state:?}: {contrast}");
            }
        }
    }
}

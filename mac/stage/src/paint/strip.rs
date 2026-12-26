//! The strip at the top of a display. Its words roll by, one line of them at a
//! time, and a step that is done is crossed off there. How far all of it is, is a light
//! around the sign and along the edge.

use std::time::{Duration, Instant};

use dardo_system::{Point, Rect};
use objc2::rc::Retained;
use objc2_quartz_core::CALayer;

use super::canvas::{Canvas, colour};
use super::entry::{SIGN, THROUGH, WORDS, mark};
use super::far::Light;
use super::glass::{Around, Glass, Pane};
use super::place::{grown, point, rect};
use super::runner::Runner;
use super::words::{Style, Words};
use crate::answer::Run;
use crate::colour::Colour;
use crate::crossing::{Crossing, crossed, is_through};
use crate::geometry::{Size, side};
use crate::layout::{LINE as HIGH, SIDE, WIDE};
use crate::lettering::BODY;
use crate::life::{ease_out, share};
use crate::list::Sign;
use crate::strip::{State, Strip as Says};
use crate::theme::{Look, WHITE};

/// As wide as the list that comes out from under it: the signs and the words of
/// both stand in one line.
pub(crate) const STRIP: Size = Size::new(WIDE, HIGH);
const ROUND: f64 = STRIP.h / 2.0;
/// From its top to the line of words.
const LINE: f64 = (STRIP.h - BODY.pitch) / 2.0;
/// The words begin there. In the ring the sign is smaller, and they have a little more air.
const FROM: f64 = SIDE + WORDS + 3.0;
const IN_THE_RING: f64 = 0.66;
/// From the words to how many there are.
const NEAR: f64 = 9.0;
const THICK: f64 = 1.5;

/// One line of words goes up, and the next one comes from below.
const LEAVES: Duration = Duration::from_millis(120);
const WAITS: Duration = Duration::from_millis(100);
const COMES: Duration = Duration::from_millis(200);
const ROLLS: f64 = 7.0;
/// Another count, and the tick.
const COUNTS: Duration = Duration::from_millis(180);
const TICKS: Duration = Duration::from_millis(150);

/// On the glass of the cards.
pub(crate) struct Strip {
    pub layer: Retained<CALayer>,
    /// Its shadow and its edge, which never change.
    #[cfg(any(test, feature = "testing"))]
    pub around: Retained<CALayer>,
    canvas: Canvas,
    held: Retained<CALayer>,
    lines: Vec<Line>,
    count: Option<(String, Instant, Retained<CALayer>)>,
    /// For words that begin at the left or, if that is so, at the right.
    light: Option<(bool, Light)>,
    runner: Runner,
    area: Rect,
}

/// Some words, with the sign before them.
struct Line {
    says: String,
    sign: Sign,
    state: State,
    /// One begins to read it at the right end.
    is_from_right: bool,
    /// When it came, and when it went.
    since: Instant,
    left: Option<Instant>,
    /// Since when it is crossed off.
    ended: Option<Instant>,
    layer: Retained<CALayer>,
    mark: Retained<CALayer>,
    tick: Option<Retained<CALayer>>,
    through: Retained<CALayer>,
    /// How long its words are.
    long: f64,
}

impl Strip {
    pub fn new(canvas: Canvas) -> Strip {
        let large = canvas.zoomed();
        let zoom = canvas.zoom();
        let (size, round) = (STRIP.times(zoom), ROUND * zoom);
        let layer = canvas.group();
        layer.setBounds(rect(size.at(0.0, 0.0)));
        let around = Around::new(canvas);
        around.fit(size, round);
        let around = around.layer;
        layer.addSublayer(&around);
        // What is on it ends where it does.
        let on = canvas.group();
        on.setFrame(rect(size.at(0.0, 0.0)));
        on.setCornerRadius(round);
        on.setMasksToBounds(true);
        layer.addSublayer(&on);
        let glass = Glass::alone(canvas, canvas.look.glass());
        glass.fit(size, round);
        on.addSublayer(&glass.layer);
        let held = canvas.group();
        held.setAffineTransform(grown(zoom));
        let pen = large.look.pen(None);
        let light = |shares: [f64; 4]| [0, 1, 2, 3].map(|n| pen[n].faded(shares[n]));
        let runner = Runner::new(large, light([1.0; 4]), light([0.9, 0.6, 0.3, 0.0]));
        held.addSublayer(&runner.layer);
        on.addSublayer(&held);
        Strip {
            layer,
            #[cfg(any(test, feature = "testing"))]
            around,
            canvas: large,
            held,
            lines: Vec::new(),
            count: None,
            light: None,
            runner,
            area: Rect::default(),
        }
    }

    /// There, so much of it. Returns whether it looks different in a moment.
    pub fn show(&mut self, says: &Says, area: Rect, seen: f64, now: Instant) -> bool {
        self.area = area;
        self.layer.setPosition(point(area.center()));
        self.layer.setOpacity(seen as f32);
        let light = match self.light.take() {
            Some((is_from_right, light)) if is_from_right == says.is_from_right => light,
            before => self.turn(before.map(|(_, light)| light), says.is_from_right),
        };
        let (_, light) = self.light.insert((says.is_from_right, light));
        let lights = light.show(&says.pieces, says.state, now);
        let rolls = self.roll(says, now);
        let counts = self.count(says, now);
        rolls || counts || lights
    }

    /// Where it is now.
    #[cfg(any(test, feature = "testing"))]
    pub fn area(&self) -> Rect {
        self.area
    }

    /// Where the screen is seen through it.
    pub fn pane(&self) -> Option<Pane> {
        Some(Pane {
            area: self.area,
            round: ROUND * self.canvas.zoom(),
            opacity: f64::from(self.layer.opacity()),
        })
    }

    /// Another list is read from the other end, and so is all that is on it.
    fn turn(&mut self, before: Option<Light>, is_from_right: bool) -> Light {
        if let Some(before) = before {
            before.layer.removeFromSuperlayer();
        }
        if let Some((_, _, layer)) = self.count.take() {
            layer.removeFromSuperlayer();
        }
        self.lines.drain(..).for_each(|line| line.layer.removeFromSuperlayer());
        let light = Light::new(self.canvas, STRIP, place(is_from_right).center(), is_from_right);
        light.layer.setAffineTransform(grown(self.canvas.zoom()));
        self.layer.addSublayer(&light.layer);
        light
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
            line.end(canvas, says.since);
        } else if !is_same && last.is_none_or(|line| line.ended != Some(says.since)) {
            let is_first = last.is_none();
            // They count up where they stand.
            let counts = says.sign == Sign::Check
                && !says.is_crossed_off
                && last.is_some_and(|line| line.sign == Sign::Check && line.ended.is_none());
            let from = if is_first || counts {
                now - LEAVES - WAITS - COMES
            } else {
                now
            };
            let line = Line::new(canvas, says, from, self.room(says));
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
        STRIP.w - SIDE - count - FROM
    }

    /// Of how many there are.
    fn count(&mut self, says: &Says, now: Instant) -> bool {
        let count = says.count.as_deref();
        let there = self.count.as_ref().map(|(there, ..)| there.as_str());
        if there != count {
            let since = if self.count.is_none() { now - COUNTS } else { now };
            if let Some((_, _, layer)) = self.count.take() {
                layer.removeFromSuperlayer();
            }
            self.count = count.map(|count| {
                let words = Words::new(count, Style::Body, self.canvas.look.pale());
                let line = words.line(WIDE);
                let area = line.at(STRIP.w - SIDE - line.w, LINE);
                let layer = self.canvas.line(&words, side(area, STRIP.w, says.is_from_right));
                self.held.addSublayer(&layer);
                (count.to_owned(), since, layer)
            });
        }
        let Some((_, since, layer)) = &self.count else {
            return false;
        };
        let seen = share(*since, COUNTS, now);
        layer.setOpacity(seen as f32);
        seen < 1.0
    }
}

impl Line {
    fn new(canvas: Canvas, says: &Says, since: Instant, room: f64) -> Line {
        let ink = words_ink(canvas.look, says.state);
        let run = Run {
            text: says.says.to_string(),
            bold: true,
            ..Run::default()
        };
        let words = Words::marked(&[run], Style::Body, ink, ink);
        let line = words.line(room);
        let layer = canvas.group();
        let area = side(line.at(FROM, LINE), STRIP.w, says.is_from_right);
        layer.addSublayer(&canvas.line(&words, area));
        let through = canvas.group();
        through.setBackgroundColor(Some(&colour(ink)));
        through.setCornerRadius(THICK / 2.0);
        layer.addSublayer(&through);
        let mark = sign_of(canvas, says.sign, says.state, says.is_from_right);
        layer.addSublayer(&mark);
        let mut line = Line {
            says: says.says.to_string(),
            sign: says.sign,
            state: says.state,
            is_from_right: says.is_from_right,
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
            line.end(canvas, says.since);
        }
        line
    }

    fn end(&mut self, canvas: Canvas, since: Instant) {
        self.ended = Some(since);
        let tick = sign_of(canvas, Sign::Check, State::Done, self.is_from_right);
        // It grows around its middle.
        let area = place(self.is_from_right);
        let grows = canvas.group();
        grows.setBounds(rect(area));
        grows.setPosition(point(area.center()));
        grows.addSublayer(&tick);
        self.layer.addSublayer(&grows);
        self.tick = Some(grows);
        self.sign = Sign::Check;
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
        let through = Rect::new(FROM, y, way * self.long, THICK);
        self.through.setHidden(way <= 0.0);
        self.through.setFrame(rect(side(through, STRIP.w, self.is_from_right)));
        self.mark.setHidden(now >= since);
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
        let words = side(Rect::new(FROM, y, self.long, 0.0), STRIP.w, self.is_from_right);
        let (left, right) = (Point::new(words.x, y), Point::new(words.right(), y));
        Some(Crossing {
            since: self.ended?,
            from: place(self.is_from_right).center(),
            lines: vec![if self.is_from_right {
                (right, left)
            } else {
                (left, right)
            }],
            next: None,
        })
    }
}

/// Where the sign is. The ring is around the middle of that.
fn place(is_from_right: bool) -> Rect {
    side(Rect::new(SIDE, LINE + SIGN.y, SIGN.w, SIGN.h), STRIP.w, is_from_right)
}

fn sign_of(canvas: Canvas, sign: Sign, state: State, is_from_right: bool) -> Retained<CALayer> {
    let ink = match state {
        State::Failed => canvas.look.wrong(),
        State::Waits => canvas.look.amber(),
        _ => canvas.look.stressed(),
    };
    let pen = match state {
        State::Works | State::Done => canvas.look.pen(None),
        _ => [ink; 4],
    };
    let area = place(is_from_right);
    let small = canvas.group();
    small.setBounds(rect(area));
    small.setPosition(point(area.center()));
    small.setAffineTransform(grown(IN_THE_RING));
    small.addSublayer(&mark(canvas, sign, area, ink, pen));
    small
}

fn words_ink(look: Look, state: State) -> Colour {
    match state {
        State::Failed => look.wrong(),
        _ => look.stressed(),
    }
}

/// A little too far, and back.
fn over(share: f64) -> f64 {
    let left = share - 1.0;
    1.0 + 2.2 * left.powi(3) + 1.2 * left.powi(2)
}

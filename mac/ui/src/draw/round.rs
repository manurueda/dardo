//! An app in its ring, as in the menu bar and in the glass that opens from there.

use std::cell::RefCell;
use std::collections::BTreeMap;

use objc2::rc::Retained;
use objc2_app_kit::{NSBezierPath, NSImage, NSWindingRule, NSWorkspace};
use objc2_foundation::{NSPoint, NSRect, NSString};

use super::icon;
use super::look::{INK, lit};
use super::shapes::{area, blend_over, fill, within};
use crate::page::Round;

pub const SIDE: f64 = 22.0;
const LINE: f64 = 1.9;
/// Of the app in it, and of the dart when there is none.
const APP: f64 = 13.0;
const DART: f64 = 11.0;
/// How strong the part is that is not full yet.
const TRACK: f64 = 0.22;
/// So much of the ring goes around.
const PIECE: f64 = 0.28;

pub fn draw(round: &Round, whole: NSRect) {
    let ring = in_the_middle(whole, SIDE);
    fill(&arc(ring, 0.0, 1.0), INK.faded(TRACK));
    let (from, share) = match round.turns {
        Some(turns) => (f64::from(turns) / f64::from(Round::TURN), PIECE),
        None => (0.0, f64::from(round.filled) / f64::from(Round::STEPS)),
    };
    if share > 0.0 {
        blend_over(&arc(ring, from, share), ring, &lit()[..3], 90.0);
    }
    match round.app.as_deref().and_then(picture) {
        Some(app) => app.drawInRect(in_the_middle(ring, APP)),
        None => fill(&icon::body(in_the_middle(ring, DART)), INK),
    }
}

fn in_the_middle(whole: NSRect, side: f64) -> NSRect {
    let middle = whole.mid();
    area(middle.x - side / 2.0, middle.y - side / 2.0, side, side)
}

/// A piece of a ring with round ends. `from` and `share`: of a whole turn, from the top and as a clock goes, where y goes
/// down.
fn arc(ring: NSRect, from: f64, share: f64) -> Retained<NSBezierPath> {
    if share >= 1.0 {
        let whole = NSBezierPath::bezierPathWithOvalInRect(ring);
        whole.appendBezierPathWithOvalInRect(within(ring, LINE));
        whole.setWindingRule(NSWindingRule::EvenOdd);
        return whole;
    }
    let (middle, outer) = (ring.mid(), ring.size.width / 2.0);
    let on_the_line = |turn: f64| {
        let (sin, cos) = turn.to_radians().sin_cos();
        let radius = outer - LINE / 2.0;
        NSPoint::new(middle.x + radius * cos, middle.y + radius * sin)
    };
    let [begins, ends] = [from, from + share].map(|turn| turn * 360.0 - 90.0);
    let path = NSBezierPath::bezierPath();
    let goes = |middle: NSPoint, radius: f64, from: f64, to: f64, back: bool| {
        path.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle_clockwise(middle, radius, from, to, back);
    };
    goes(middle, outer, begins, ends, false);
    goes(on_the_line(ends), LINE / 2.0, ends, ends + 180.0, false);
    goes(middle, outer - LINE, ends, begins, true);
    goes(on_the_line(begins), LINE / 2.0, begins + 180.0, begins + 360.0, false);
    path.closePath();
    path
}

/// As macOS shows the app everywhere. `None`: there is none of that name here.
fn picture(app: &str) -> Option<Retained<NSImage>> {
    thread_local! {
        /// It is drawn many times, and looked for once.
        static FOUND: RefCell<BTreeMap<String, Retained<NSImage>>> = const { RefCell::new(BTreeMap::new()) };
    }
    let known = FOUND.with_borrow(|found| found.get(app).cloned());
    known.or_else(|| {
        let new = look_for(app)?;
        FOUND.with_borrow_mut(|found| found.insert(app.to_owned(), new.clone()));
        Some(new)
    })
}

fn look_for(app: &str) -> Option<Retained<NSImage>> {
    let mac = NSWorkspace::sharedWorkspace();
    let name = NSString::from_str(app);
    // In their language it is called so only while it runs.
    let running = mac.runningApplications();
    let its = running
        .iter()
        .find(|one| one.localizedName().is_some_and(|its| *its == *name));
    its.and_then(|its| its.icon()).or_else(|| {
        // What came in its place wants the name that programs have for it.
        #[allow(deprecated)]
        let path = mac.fullPathForApplication(&name)?;
        Some(mac.iconForFile(&path))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring() -> NSRect {
        area(0.0, 0.0, SIDE, SIDE)
    }

    /// Whether there is ink at the middle of the line, so far around from the top.
    fn is_inked(path: &NSBezierPath, turn: f64) -> bool {
        let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
        let radius = (SIDE - LINE) / 2.0;
        path.containsPoint(NSPoint::new(SIDE / 2.0 + radius * sin, SIDE / 2.0 - radius * cos))
    }

    #[test]
    fn it_fills_from_the_top_as_a_clock_goes() {
        let quarter = arc(ring(), 0.0, 0.25);
        assert_eq!(
            [0.05, 0.2, 0.35, 0.75, 0.95].map(|turn| is_inked(&quarter, turn)),
            [true, true, false, false, false]
        );
        let all = arc(ring(), 0.0, 1.0);
        assert!([0.0, 0.25, 0.5, 0.75].iter().all(|turn| is_inked(&all, *turn)));
        assert!(!all.containsPoint(ring().mid()), "the app is in it");
    }

    #[test]
    fn a_piece_of_it_goes_around() {
        let piece = arc(ring(), 0.5, PIECE);
        assert_eq!(
            [0.45, 0.55, 0.75, 0.85].map(|turn| is_inked(&piece, turn)),
            [false, true, true, false]
        );
        let bounds = piece.bounds();
        assert!(
            bounds.min().x >= -0.01 && bounds.max().y <= SIDE + 0.01,
            "nothing of it stands out: {bounds:?}"
        );
    }
}

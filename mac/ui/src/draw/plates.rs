//! The plates that rows lie on, and the lines between those.

use objc2::rc::Retained;
use objc2_app_kit::NSBezierPath;
use objc2_foundation::NSRect;

use super::look::{INK, LINE, PLATE, PLATE_RIM};
use super::shapes::{area, blend, fill, plate, rim};

/// Of its corners.
pub const ROUND: f64 = 16.0;

/// `is_strong`: Increase Contrast.
pub fn draw_plate(whole: NSRect, round: f64, is_strong: bool) {
    let shape = |area: NSRect| plate(area, round);
    blend(&shape(whole), &PLATE, 90.0);
    if is_strong {
        return edged(whole, shape);
    }
    rim(whole, shape, &PLATE_RIM, 90.0, 1.0);
}

/// Whatever has an edge has this one with Increase Contrast.
pub fn edged(whole: NSRect, shape: impl Fn(NSRect) -> Retained<NSBezierPath>) {
    rim(whole, shape, &[INK, INK], 0.0, 1.0);
}

/// `at`: how far down it begins. `high`: how much of that it takes.
pub fn draw_line(from: f64, to: f64, [at, high]: [f64; 2], is_strong: bool) {
    let line = area(from, at, to - from, high);
    let shade = if is_strong { INK } else { LINE };
    fill(&NSBezierPath::bezierPathWithRect(line), shade);
}

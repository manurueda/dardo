//! What one presses on the glass: a word or a sign, on a ground of its own.

use dardo_system::Rect;
use objc2::rc::Retained;
use objc2_quartz_core::CAShapeLayer;

use super::canvas::Canvas;
use super::outline::Outline;
use super::words::Words;
use crate::colour::Colour;
use crate::geometry::Size;
use crate::layout::WIDEST;

/// It is as far from the end of the glass as from its sides.
pub(super) const HIGH: f64 = 30.0;

/// As wide as its word, and never too small to be found.
pub(super) fn size(word: &Words) -> Size {
    Size::new((word.line(WIDEST).w + 30.0).max(52.0), HIGH)
}

pub(super) fn ground(canvas: Canvas, area: Rect, ink: Colour) -> Retained<CAShapeLayer> {
    canvas.fill(Outline::new().rounded(area, HIGH / 2.0).path(), ink)
}

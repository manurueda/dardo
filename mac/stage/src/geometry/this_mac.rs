//! A place in the numbers of AppKit.

use dardo_system::{Point, Rect};
use objc2_core_foundation::CGPoint;

/// AppKit's place, as the system counts them.
pub(crate) fn place_of(place: CGPoint, main: Rect) -> Point {
    Point::new(place.x, main.h - place.y)
}

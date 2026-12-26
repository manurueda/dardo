//! The dart that Dardo is: over the screen, in its windows, in the menu bar
//! and on its icon.

#[cfg(target_os = "macos")]
mod this_mac;

use std::iter::once;

use dardo_system::Point;

use crate::curve::on;
#[cfg(target_os = "macos")]
pub(crate) use this_mac::head;
#[cfg(target_os = "macos")]
pub use this_mac::{dart, mark, needle};

/// The square that it is drawn in, from its top left.
pub const SIDE: f64 = 28.0;
pub(crate) const TIP: Point = Point::new(3.0, 3.0);
/// It turns and grows around this.
pub(crate) const MIDDLE: Point = Point::new(14.0, 14.0);

/// Two places that a curve bends to, and where it ends.
type Piece = [(f64, f64); 3];

/// One half of it, from the tip around a wing to the notch. The other one is
/// its image in the line that goes down from the tip to the right.
const HALF: [Piece; 6] = [
    [(3.26, 2.74), (3.62, 2.63), (3.98, 2.70)],
    [(12.16, 4.24), (19.86, 7.65), (26.50, 12.67)],
    [(27.16, 13.17), (27.40, 14.06), (27.07, 14.82)],
    [(26.73, 15.58), (25.92, 16.02), (25.10, 15.87)],
    [(22.21, 15.37), (19.29, 15.04), (16.36, 14.90)],
    [(15.97, 14.88), (15.58, 15.02), (15.30, 15.30)],
];

/// Places all along the dart, close together: from its tip along one half, and then along the
/// other one.
pub(crate) fn places() -> Vec<Point> {
    const PARTS: u32 = 24;
    let begins = once((TIP.x, TIP.y)).chain(HALF.iter().map(|piece| piece[2]));
    let pieces = begins.zip(&HALF).map(|(from, &[by, then, to])| [from, by, then, to]);
    let half = pieces.flat_map(|piece| {
        let piece = piece.map(|(x, y)| Point::new(x, y));
        (0..PARTS).map(move |part| on(piece, f64::from(part) / f64::from(PARTS)))
    });
    let half: Vec<Point> = half.collect();
    let image = half.iter().map(|place| Point::new(place.y, place.x));
    half.iter().copied().chain(image).collect()
}

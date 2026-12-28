//! The signs of the services that think for Dardo, as their owners draw them: full, and each in a
//! colour of its own.

use objc2_foundation::NSRect;

use super::look::{self, Shade};
use super::shapes::fill;
use super::signs::placed;
use crate::page::Service;

/// The square that they are drawn in.
const SQUARE: f64 = 24.0;

/// As large as this area, which is a square.
pub fn draw(service: Service, area: NSRect) {
    let (written, colour) = sign(service);
    fill(&placed(written, area, area.size.width, SQUARE), colour);
}

fn sign(service: Service) -> (&'static str, Shade) {
    match service {
        Service::Claude => (CLAUDE, look::CLAUDE),
    }
}

/// `docs/readme/pictures/ais/claude.svg`, with each place counted from the corner.
const CLAUDE: &str = "M4.71 15.96L9.43 13.31L9.51 13.08L9.43 12.95L9.2 12.95L8.41 12.9L5.72 12.83L3.38 12.73\
     L1.11 12.61L0.54 12.49L0.01 11.78L0.06 11.43L0.54 11.11L1.23 11.17L2.75 11.27L5.02 11.43\
     L6.68 11.53L9.12 11.78L9.51 11.78L9.57 11.63L9.43 11.53L9.33 11.43L6.97 9.84L4.42 8.15\
     L3.09 7.18L2.36 6.68L2 6.22L1.84 5.22L2.5 4.49L3.38 4.55L3.6 4.61L4.5 5.3L6.4 6.78\
     L8.89 8.61L9.26 8.91L9.4 8.81L9.42 8.74L9.26 8.46L7.9 6.02L6.46 3.53L5.81 2.5L5.64 1.88\
     C5.58 1.62 5.54 1.41 5.54 1.15L6.29 0.13L6.7 0L7.7 0.13L8.11 0.5L8.73 1.91L9.74 4.14\
     L11.29 7.17L11.74 8.07L11.99 8.9L12.08 9.16L12.24 9.16L12.24 9.01L12.36 7.3L12.6 5.21\
     L12.83 2.51L12.91 1.75L13.29 0.84L14.03 0.35L14.62 0.63L15.1 1.32L15.03 1.76L14.74 3.61\
     L14.19 6.51L13.82 8.46L14.03 8.46L14.28 8.21L15.26 6.91L16.91 4.84L17.64 4.03L18.49 3.12\
     L19.04 2.69L20.07 2.69L20.83 3.82L20.49 4.98L19.43 6.33L18.54 7.47L17.28 9.17L16.49 10.53\
     L16.57 10.64L16.75 10.62L19.61 10.02L21.15 9.74L22.99 9.42L23.82 9.81L23.91 10.21\
     L23.58 11.01L21.62 11.5L19.31 11.96L15.87 12.77L15.83 12.8L15.88 12.87L17.43 13.01\
     L18.09 13.05L19.71 13.05L22.73 13.27L23.52 13.79L23.99 14.43L23.91 14.92L22.7 15.54\
     L21.06 15.15L17.23 14.24L15.92 13.91L15.74 13.91L15.74 14.02L16.83 15.09L18.84 16.9\
     L21.34 19.23L21.47 19.8L21.15 20.26L20.81 20.21L18.61 18.55L17.76 17.81L15.83 16.19\
     L15.7 16.19L15.7 16.36L16.15 17.01L18.49 20.53L18.61 21.61L18.44 21.96L17.83 22.17\
     L17.17 22.05L15.79 20.13L14.38 17.96L13.24 16.02L13.1 16.1L12.42 23.35L12.11 23.72\
     L11.38 24L10.77 23.54L10.45 22.79L10.77 21.32L11.16 19.39L11.48 17.86L11.76 15.96\
     L11.93 15.33L11.92 15.29L11.78 15.31L10.35 17.27L8.17 20.22L6.44 22.06L6.03 22.23\
     L5.32 21.86L5.38 21.2L5.78 20.61L8.17 17.57L9.61 15.69L10.54 14.6L10.53 14.44L10.48 14.44\
     L4.14 18.56L3.01 18.71L2.52 18.25L2.58 17.5L2.81 17.26L4.72 15.95Z";

#[cfg(test)]
mod tests {
    use super::super::shapes::area;
    use super::*;

    #[test]
    fn each_fills_its_square_and_no_more() {
        let square = area(0.0, 0.0, SQUARE, SQUARE);
        let (written, _) = sign(Service::Claude);
        let drawn = placed(written, square, SQUARE, SQUARE).bounds();
        let ends = [
            drawn.min().x,
            drawn.min().y,
            SQUARE - drawn.max().x,
            SQUARE - drawn.max().y,
        ];
        assert!(ends.iter().all(|free| (0.0..0.1).contains(free)), "{ends:?}");
    }
}

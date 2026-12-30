//! The signs of the services that think for Dardo, as their owners draw them: full, and each in a
//! colour of its own.

use dardo_stage::upright;
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_app_kit::NSImage;
use objc2_foundation::{NSData, NSRect};

use super::look::{self, Shade};
use super::shapes::fill;
use super::signs::placed;
use crate::page::{Logo, Service};

/// The square that they are drawn in.
const SQUARE: f64 = 24.0;

/// As large as this area, which is a square. `ink`: of the letters around it, for one without a colour of its own.
pub fn draw(service: Service, area: NSRect, ink: Shade) {
    let (written, colour) = match service {
        Service::Claude => (CLAUDE, look::CLAUDE),
        Service::ChatGpt => (CHATGPT, ink),
        Service::Gemini => return draw_gemini(area),
    };
    fill(&placed(written, area, area.size.width, SQUARE), colour);
}

/// The same for one of the others.
pub fn draw_logo(logo: Logo, area: NSRect, ink: Shade) {
    let colour = logo.colour.map_or(ink, look::both);
    fill(&placed(logo.lines, area, area.size.width, SQUARE), colour);
}

fn draw_gemini(area: NSRect) {
    GEMINI.with(|picture| {
        if let Some(picture) = picture {
            upright(area, || picture.drawInRect(area));
        }
    });
}

thread_local! {
    /// `docs/readme/pictures/ais/gemini.svg`, which is all soft light and no lines, as a picture.
    static GEMINI: Option<Retained<NSImage>> = {
        let picture = NSData::with_bytes(include_bytes!("../../pictures/gemini.png"));
        NSImage::initWithData(NSImage::alloc(), &picture)
    };
}

/// `docs/readme/pictures/ais/chatgpt.svg`, without the disc behind it, and as below.
const CHATGPT: &str = "M9.21 8.77L9.21 6.51C9.21 6.32 9.28 6.17 9.44 6.08L13.99 3.46C14.6 3.1 15.34 2.94 16.1 2.94\
    C18.96 2.94 20.77 5.15 20.77 7.5C20.77 7.67 20.77 7.86 20.74 8.05L16.03 5.29\
    C15.75 5.13 15.46 5.13 15.18 5.29L9.21 8.77ZM19.81 17.57L19.81 12.17\
    C19.81 11.83 19.67 11.6 19.39 11.43L13.42 7.96L15.37 6.84C15.53 6.74 15.67 6.74 15.84 6.84\
    L20.38 9.46C21.69 10.22 22.57 11.83 22.57 13.4C22.57 15.21 21.5 16.88 19.81 17.57\
    L19.81 17.57ZM7.8 12.81L5.85 11.67C5.68 11.57 5.61 11.43 5.61 11.24L5.61 6.01\
    C5.61 3.46 7.56 1.53 10.2 1.53C11.2 1.53 12.13 1.87 12.92 2.46L8.23 5.17\
    C7.94 5.34 7.8 5.58 7.8 5.91L7.8 12.81L7.8 12.81ZM12 15.23L9.21 13.67L9.21 10.34L12 8.77\
    L14.79 10.34L14.79 13.67L12 15.23ZM13.8 22.47C12.8 22.47 11.87 22.13 11.08 21.54L15.77 18.83\
    C16.06 18.66 16.2 18.42 16.2 18.09L16.2 11.19L18.17 12.33\
    C18.34 12.43 18.41 12.57 18.41 12.76L18.41 17.99C18.41 20.54 16.44 22.47 13.8 22.47\
    L13.8 22.47ZM8.16 17.16L3.62 14.55C2.31 13.78 1.43 12.17 1.43 10.6\
    C1.43 8.77 2.52 7.12 4.21 6.43L4.21 11.86C4.21 12.19 4.35 12.43 4.64 12.59L10.58 16.04\
    L8.63 17.16C8.47 17.26 8.32 17.26 8.16 17.16ZM7.9 21.06C5.21 21.06 3.23 19.04 3.23 16.54\
    C3.23 16.35 3.26 16.16 3.28 15.97L7.97 18.68C8.25 18.85 8.54 18.85 8.82 18.68L14.79 15.24\
    L14.79 17.49C14.79 17.69 14.72 17.83 14.56 17.92L10.01 20.54C9.4 20.9 8.66 21.06 7.9 21.06Z\
    M13.8 23.89C16.67 23.89 19.08 21.85 19.62 19.14C22.29 18.45 24 15.95 24 13.4\
    C24 11.74 23.29 10.12 22 8.96C22.12 8.46 22.19 7.96 22.19 7.46\
    C22.19 4.06 19.43 1.51 16.25 1.51C15.6 1.51 14.99 1.61 14.37 1.82\
    C13.3 0.77 11.82 0.11 10.2 0.11C7.33 0.11 4.92 2.15 4.38 4.86C1.71 5.55 0 8.05 0 10.6\
    C0 12.26 0.71 13.88 2 15.04C1.88 15.54 1.81 16.04 1.81 16.54\
    C1.81 19.94 4.57 22.49 7.75 22.49C8.4 22.49 9.01 22.39 9.63 22.18\
    C10.7 23.23 12.18 23.89 13.8 23.89Z";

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
    use crate::page::logos;

    #[test]
    fn each_fills_its_square_and_no_more() {
        let square = area(0.0, 0.0, SQUARE, SQUARE);
        for written in [CLAUDE, CHATGPT] {
            let drawn = placed(written, square, SQUARE, SQUARE).bounds();
            let ends = [
                drawn.min().x,
                drawn.min().y,
                SQUARE - drawn.max().x,
                SQUARE - drawn.max().y,
            ];
            assert!(ends.iter().all(|free| (-0.01..0.12).contains(free)), "{ends:?}");
        }
    }

    /// None is cut, and none is smaller than the others: it goes from one edge to the other, at least one way.
    #[test]
    fn each_of_the_others_is_as_large_as_its_square() {
        let square = area(0.0, 0.0, SQUARE, SQUARE);
        for (id, logo) in logos() {
            let drawn = placed(logo.lines, square, SQUARE, SQUARE).bounds();
            let ends = [
                drawn.min().x,
                drawn.min().y,
                SQUARE - drawn.max().x,
                SQUARE - drawn.max().y,
            ];
            assert!(ends.iter().all(|free| *free > -0.02), "{id}: {ends:?}");
            let most = drawn.size.width.max(drawn.size.height);
            assert!(most > SQUARE - 0.05, "{id}: {most}");
        }
    }
}

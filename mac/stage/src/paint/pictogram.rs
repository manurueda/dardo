//! The small pictures before the words of a button. They are ours, and each is
//! drawn with one thin line.

use std::f64::consts::TAU;

use dardo_system::{Point, Rect};
use objc2::rc::Retained;
use objc2_quartz_core::CAShapeLayer;

use super::canvas::Canvas;
use super::outline::Outline;
use crate::colour::Colour;
use crate::failure::Icon;

/// Each is drawn on a square so wide.
const SIDE: f64 = 16.0;
const THIN: f64 = 1.5;
/// Of the one that goes round, which is mostly air.
const ROUND: f64 = 1.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pictogram {
    /// Before the words that report something.
    Flag,
    Of(Icon),
}

/// A square of the canvas to draw on, from its top left corner.
struct Square {
    area: Rect,
    /// What shows the way does so to the left.
    is_from_right: bool,
}

impl Square {
    fn at(&self, x: f64, y: f64) -> Point {
        let by = self.area.w / SIDE;
        Point::new(self.area.x + x * by, self.area.y + y * by)
    }

    fn part(&self, x: f64, y: f64, w: f64, h: f64) -> Rect {
        let (from, to) = (self.at(x, y), self.at(x + w, y + h));
        Rect::new(from.x, from.y, to.x - from.x, to.y - from.y)
    }

    /// From one side to the other for whoever reads that way.
    fn along(&self, x: f64, y: f64) -> Point {
        self.at(if self.is_from_right { SIDE - x } else { x }, y)
    }
}

impl Pictogram {
    fn outline(self, on: &Square) -> Outline {
        let new = Outline::new();
        let at = |x, y| on.at(x, y);
        match self {
            Pictogram::Flag => new
                .start(at(3.5, 14.2))
                .line(at(3.5, 2.3))
                .curve([at(5.2, 1.4), at(6.8, 1.5), at(8.2, 2.2)])
                .curve([at(9.7, 2.9), at(11.2, 3.0), at(12.9, 2.2)])
                .line(at(12.9, 8.9))
                .curve([at(11.2, 9.7), at(9.7, 9.6), at(8.2, 8.9)])
                .curve([at(6.8, 8.2), at(5.2, 8.1), at(3.5, 9.0)]),
            Pictogram::Of(Icon::Again) => new
                .arc(at(8.0, 8.2), on.part(0.0, 0.0, 5.3, 0.0).w, 0.0, 0.869 * TAU)
                .line(at(13.3, 5.9))
                .start(at(13.5, 2.4))
                .line(at(13.5, 6.1))
                .line(at(9.8, 6.1)),
            Pictogram::Of(Icon::File) => new
                .start(at(9.0, 1.9))
                .line(at(4.7, 1.9))
                .curve([at(3.9, 1.9), at(3.3, 2.5), at(3.3, 3.3)])
                .line(at(3.3, 12.7))
                .curve([at(3.3, 13.5), at(3.9, 14.1), at(4.7, 14.1)])
                .line(at(11.3, 14.1))
                .curve([at(12.1, 14.1), at(12.7, 13.5), at(12.7, 12.7)])
                .line(at(12.7, 5.6))
                .close()
                .start(at(8.9, 2.1))
                .line(at(8.9, 5.7))
                .line(at(12.5, 5.7)),
            Pictogram::Of(Icon::App) => [(2.2, 2.2), (9.2, 2.2), (2.2, 9.2), (9.2, 9.2)]
                .into_iter()
                .fold(new, |line, (x, y)| {
                    line.rounded(on.part(x, y, 4.6, 4.6), on.part(0.0, 0.0, 1.3, 0.0).w)
                }),
            Pictogram::Of(Icon::Page) => new
                .oval(on.part(2.0, 2.0, 12.0, 12.0))
                .oval(on.part(5.5, 2.0, 5.0, 12.0))
                .start(at(2.0, 8.0))
                .line(at(14.0, 8.0)),
            Pictogram::Of(Icon::Person) => new
                .oval(on.part(5.3, 2.1, 5.4, 5.4))
                .start(at(2.8, 13.9))
                .curve([at(2.8, 11.3), at(5.1, 9.9), at(8.0, 9.9)])
                .curve([at(10.9, 9.9), at(13.2, 11.3), at(13.2, 13.9)]),
            Pictogram::Of(Icon::Settings) => new
                .start(at(2.2, 5.0))
                .line(at(8.0, 5.0))
                .oval(on.part(8.0, 3.0, 4.0, 4.0))
                .start(at(12.0, 5.0))
                .line(at(13.8, 5.0))
                .start(at(2.2, 11.0))
                .line(at(4.0, 11.0))
                .oval(on.part(4.0, 9.0, 4.0, 4.0))
                .start(at(8.0, 11.0))
                .line(at(13.8, 11.0)),
            Pictogram::Of(Icon::GoesOn) => new
                .start(on.along(2.8, 8.0))
                .line(on.along(13.2, 8.0))
                .start(on.along(8.9, 3.7))
                .line(on.along(13.2, 8.0))
                .line(on.along(8.9, 12.3)),
        }
    }

    /// As large as that square.
    pub fn layer(self, canvas: Canvas, area: Rect, ink: Colour, is_from_right: bool) -> Retained<CAShapeLayer> {
        let thick = if self == Pictogram::Of(Icon::Again) {
            ROUND
        } else {
            THIN
        };
        let on = Square { area, is_from_right };
        canvas.stroke(self.outline(&on).path(), ink, thick * area.w / SIDE)
    }
}

#[cfg(test)]
mod tests {
    use objc2_core_graphics::CGPath;

    use super::*;

    const AREA: Rect = Rect::new(30.0, 7.0, 32.0, 32.0);

    fn around(picture: Pictogram, is_from_right: bool) -> Rect {
        let on = Square {
            area: AREA,
            is_from_right,
        };
        let bounds = CGPath::path_bounding_box(Some(picture.outline(&on).path()));
        Rect::new(bounds.origin.x, bounds.origin.y, bounds.size.width, bounds.size.height)
    }

    #[test]
    fn each_of_them_fills_its_square() {
        let all = Icon::ALL.map(Pictogram::Of).into_iter().chain([Pictogram::Flag]);
        for picture in all {
            let drawn = around(picture, false).grown(THIN);
            let inside = drawn.common(AREA).unwrap();
            assert_eq!(inside, drawn, "{picture:?} goes over its edge");
            let large = drawn.w.max(drawn.h);
            assert!(large > 0.7 * AREA.w, "{picture:?} is small: {drawn:?}");
        }
    }

    #[test]
    fn only_what_shows_the_way_turns_around() {
        let ends = |picture, is_from_right| {
            let on = Square {
                area: AREA,
                is_from_right,
            };
            let last = CGPath::current_point(Some(Pictogram::outline(picture, &on).path()));
            last.x - AREA.center().x
        };
        for icon in Icon::ALL {
            let [left, right] = [false, true].map(|is_from_right| ends(Pictogram::Of(icon), is_from_right));
            let turns = left != right;
            assert_eq!(turns, icon == Icon::GoesOn, "{icon:?}");
        }
        assert!(ends(Pictogram::Of(Icon::GoesOn), true) < 0.0);
    }
}

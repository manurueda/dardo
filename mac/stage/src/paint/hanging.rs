//! A sheet of glass that hangs from something over it, as from the arrow in the menu bar: its
//! tip goes there.

use std::f64::consts::{FRAC_PI_2, PI};

use dardo_system::{Point, Rect};
use objc2::rc::Retained;
use objc2_quartz_core::{CALayer, kCAFillRuleEvenOdd};

use super::canvas::{Canvas, cut, shade};
use super::outline::Outline;
use super::place::rect;
use crate::geometry::Size;
use crate::layout::TIP;
use crate::theme::{SHADOWS, WHITE};

/// Its places are from the top left corner of the sheet. `tip`: how far the middle of the tip,
/// which is over that edge, is from there. `None`: it has none.
pub(super) fn hanging(canvas: Canvas, size: Size, round: f64, tip: Option<f64>) -> Retained<CALayer> {
    let look = canvas.look;
    let shape = outline(Outline::new(), size, round, tip);
    let layer = canvas.group();
    layer.setFrame(rect(size.at(0.0, 0.0)));

    let around = canvas.group();
    for glow in SHADOWS {
        let cast = canvas.group();
        shade(&cast, glow);
        cast.setShadowPath(Some(shape.path()));
        around.addSublayer(&cast);
    }
    let (ink, width) = look.edge();
    around.addSublayer(&canvas.stroke(shape.path(), ink, 2.0 * width));
    // All but the sheet: one would see its shadow through it.
    let beyond = Outline::new().rounded(size.at(0.0, 0.0).grown(80.0), 0.0);
    let beyond = canvas.fill(outline(beyond, size, round, tip).path(), WHITE);
    // SAFETY: a constant of Core Animation.
    beyond.setFillRule(unsafe { kCAFillRuleEvenOdd });
    cut(&around, &beyond);
    layer.addSublayer(&around);

    let all = Rect::new(0.0, -TIP.h, size.w, size.h + TIP.h);
    let glass = canvas.group();
    glass.addSublayer(&canvas.gradient(all, &look.glass(), (0.5, 0.0), (0.5, 1.0)));
    if look.is_glass() {
        let rim = canvas.gradient(all, &look.rim(), (0.5, 0.0), (0.5, 1.0));
        // Its outer half is cut away with the rest.
        let line = canvas.stroke(shape.path(), WHITE, 2.0);
        line.setFrame(rect(size.at(0.0, TIP.h)));
        cut(&rim, &line);
        glass.addSublayer(&rim);
    }
    cut(&glass, &canvas.fill(shape.path(), WHITE));
    layer.addSublayer(&glass);
    layer
}

/// Around the sheet and its tip.
fn outline(to: Outline, size: Size, round: f64, tip: Option<f64>) -> Outline {
    let (right, bottom) = (size.w, size.h);
    let corner = |line: Outline, x: f64, y: f64, from: f64| line.arc(Point::new(x, y), round, from, FRAC_PI_2);
    let start = to.start(Point::new(round, 0.0));
    let line = match tip {
        Some(middle) => {
            let at = |x: f64, y: f64| Point::new(middle + x, y);
            start
                .line(at(-TIP.w / 2.0, 0.0))
                .curve([at(-8.5, 0.0), at(-7.0, -2.6), at(-3.6, -7.2)])
                .curve([at(-1.7, -9.77), at(1.7, -9.77), at(3.6, -7.2)])
                .curve([at(7.0, -2.6), at(8.5, 0.0), at(TIP.w / 2.0, 0.0)])
        }
        None => start,
    };
    let line = line.line(Point::new(right - round, 0.0));
    let line = corner(line, right - round, round, -FRAC_PI_2);
    let line = corner(line, right - round, bottom - round, 0.0);
    let line = corner(line, round, bottom - round, FRAC_PI_2);
    corner(line, round, round, PI).close()
}

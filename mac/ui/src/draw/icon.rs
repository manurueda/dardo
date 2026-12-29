//! The dart in the menu bar. It has the colour that macOS gives to all that is
//! there, and says how things are by its shape.

use block2::RcBlock;
use dardo_stage::dart;
use dardo_stage::shapes::{clipped, within};
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAffineTransformNSAppKitAdditions, NSBezierPath, NSGraphicsContext, NSImage, NSLineCapStyle, NSLineJoinStyle,
    NSWindingRule,
};
use objc2_foundation::{NSAffineTransform, NSPoint, NSRect, NSSize};

use super::look::INK;
use super::symbols::{put, symbol};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// It is hollow.
    Ready,
    /// It is filled, as whenever something goes on.
    Hears,
    /// It flies: one sees its way behind it.
    Works,
    /// A dot: the user has to look.
    Waits,
    /// It makes room for the sign that macOS has for no internet.
    Offline,
    /// It is hollow, and faint.
    Off,
}

/// What the dart says in the menu bar: how things are, and whether Dardo works behind their windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dart {
    pub sign: Sign,
    pub is_behind: bool,
}

/// As large as the others there.
pub const SIDE: f64 = 18.0;
/// The square of the dart, and where it has less room.
const LARGE: NSRect = area(1.0, 1.0, 16.0);
const SMALL: NSRect = area(-0.1, 5.2, 12.0);
const OUTLINE: f64 = 1.3;
/// Where its way begins and ends, as far down as to the right.
const WAY: [f64; 2] = [12.3, 16.1];
const WAY_WIDTH: f64 = 1.5;
/// In the corner that the dart leaves free: its middle, and its radius.
const DOT: (NSPoint, f64) = (NSPoint::new(14.7, 3.3), 2.3);
const NO_INTERNET: (&str, f64) = ("wifi.slash", 8.0);
/// One of their windows before the dart, in the same corner: its place, and how round it is.
const WINDOW: (NSRect, f64) = (NSRect::new(NSPoint::new(9.4, 10.4), NSSize::new(7.6, 6.4)), 1.9);
/// The dart ends so far from it. The line of a hollow one ends before its notch, or two lines would lie side by side.
const AWAY: f64 = 1.3;
const HOLLOW_AWAY: f64 = 2.75;
const FAINT: f64 = 0.4;

pub fn icon(dart: Dart) -> Retained<NSImage> {
    let draw = RcBlock::new(move |_: NSRect| {
        draw(dart, NSPoint::ZERO);
        true.into()
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(SIDE, SIDE), true, &draw);
    image.setTemplate(true);
    image
}

/// `at`: its upper left corner.
pub fn draw(dart: Dart, at: NSPoint) {
    NSGraphicsContext::saveGraphicsState_class();
    let there = NSAffineTransform::transform();
    there.translateXBy_yBy(at.x, at.y);
    there.concat();
    let share = if dart.sign == Sign::Off { FAINT } else { 1.0 };
    INK.faded(share).color().set();
    match dart.sign {
        // These two they have to see first, and they take the corner of the window.
        Sign::Waits => {
            body(LARGE).fill();
            dot().fill();
        }
        Sign::Offline => {
            body(SMALL).fill();
            no_internet();
        }
        sign if dart.is_behind => behind(sign),
        Sign::Ready | Sign::Off => outline(&body(LARGE)),
        Sign::Hears => body(LARGE).fill(),
        Sign::Works => {
            body(LARGE).fill();
            way().stroke();
        }
    }
    NSGraphicsContext::restoreGraphicsState_class();
}

const fn area(x: f64, y: f64, side: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(side, side))
}

pub fn body(square: NSRect) -> Retained<NSBezierPath> {
    let place = NSAffineTransform::transform();
    place.translateXBy_yBy(square.origin.x, square.origin.y);
    place.scaleBy(square.size.width / dart::SIDE);
    place.transformBezierPath(&NSBezierPath::bezierPathWithCGPath(&dart::dart()))
}

/// All of the line is inside, so it is as large as when it is filled.
fn outline(body: &NSBezierPath) {
    NSGraphicsContext::saveGraphicsState_class();
    body.addClip();
    body.setLineWidth(2.0 * OUTLINE);
    body.setLineJoinStyle(NSLineJoinStyle::Round);
    body.stroke();
    NSGraphicsContext::restoreGraphicsState_class();
}

/// The dart, and one of their windows before it. That is full as well while Dardo works.
fn behind(sign: Sign) {
    let (window, round) = WINDOW;
    let rounded = |area, round| NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(area, round, round);
    let is_hollow = matches!(sign, Sign::Ready | Sign::Off);
    let away = if is_hollow { HOLLOW_AWAY } else { AWAY };
    let around = NSBezierPath::bezierPathWithRect(area(0.0, 0.0, SIDE));
    around.appendBezierPath(&rounded(within(window, -away), round + away));
    around.setWindingRule(NSWindingRule::EvenOdd);
    clipped(&around, || match is_hollow {
        true => outline(&body(LARGE)),
        false => body(LARGE).fill(),
    });
    let window = rounded(window, round);
    match sign {
        Sign::Works => window.fill(),
        _ => outline(&window),
    }
}

fn way() -> Retained<NSBezierPath> {
    let [from, to] = WAY.map(|place| NSPoint::new(place, place));
    let way = NSBezierPath::bezierPath();
    way.setLineWidth(WAY_WIDTH);
    way.setLineCapStyle(NSLineCapStyle::Round);
    way.moveToPoint(from);
    way.lineToPoint(to);
    way
}

fn dot() -> Retained<NSBezierPath> {
    let (middle, radius) = DOT;
    let corner = NSPoint::new(middle.x - radius, middle.y - radius);
    NSBezierPath::bezierPathWithOvalInRect(NSRect::new(corner, NSSize::new(2.0 * radius, 2.0 * radius)))
}

/// In the same corner. It is sharp only on whole points.
fn no_internet() {
    let (name, points) = NO_INTERNET;
    if let Some(sign) = symbol(name, points) {
        let size = sign.size();
        put(&sign, INK, NSRect::new(NSPoint::new(SIDE - size.width, 0.0), size));
    }
}

#[cfg(test)]
mod tests {
    use objc2_app_kit::NSBitmapImageRep;

    use super::*;

    const SIGNS: [Sign; 6] = [
        Sign::Ready,
        Sign::Hears,
        Sign::Works,
        Sign::Waits,
        Sign::Off,
        Sign::Offline,
    ];

    fn darts(is_behind: bool) -> [Dart; 6] {
        SIGNS.map(|sign| Dart { sign, is_behind })
    }

    /// How much each of its pixels is covered, row by row.
    fn ink(dart: Dart) -> Vec<Vec<f64>> {
        let picture = icon(dart).TIFFRepresentation().unwrap();
        let picture = NSBitmapImageRep::imageRepWithData(&picture).unwrap();
        let at = |x: isize, y: isize| picture.colorAtX_y(x, y).unwrap().alphaComponent();
        let row = |y: isize| (0..picture.pixelsWide()).map(|x| at(x, y)).collect();
        (0..picture.pixelsHigh()).map(row).collect()
    }

    fn total(ink: &[Vec<f64>]) -> f64 {
        ink.iter().flatten().sum()
    }

    #[test]
    fn it_has_the_colour_and_the_size_of_the_others() {
        for dart in [darts(false), darts(true)].concat() {
            let icon = icon(dart);
            assert!(icon.isTemplate(), "{dart:?}");
            assert_eq!(icon.size(), NSSize::new(SIDE, SIDE), "{dart:?}");
            let ink = ink(dart);
            let last = ink.len() - 1;
            let is_cut = (0..=last).any(|n| ink[0][n] + ink[last][n] + ink[n][0] + ink[n][last] > 0.0);
            assert!(!is_cut, "{dart:?} is all in it");
        }
    }

    #[test]
    fn it_tells_its_states_by_their_shape() {
        // What waits for them looks the same, whatever it works behind.
        let is_first = |dart: &Dart| matches!(dart.sign, Sign::Waits | Sign::Offline);
        let (first, behind): (Vec<_>, Vec<_>) = darts(true).into_iter().partition(is_first);
        let alone = |dart: Dart| Dart {
            is_behind: false,
            ..dart
        };
        assert!(first.into_iter().all(|dart| ink(dart) == ink(alone(dart))));

        let looks = [&darts(false)[..], &behind].concat();
        let all: Vec<_> = looks.iter().copied().map(ink).collect();
        for (n, one) in all.iter().enumerate() {
            for (m, other) in all.iter().enumerate().skip(n + 1) {
                let pixels = one.iter().flatten().zip(other.iter().flatten());
                let differs: f64 = pixels.map(|(this, that)| (this - that).abs()).sum();
                let share = differs / total(&all[1]);
                assert!(share > 0.06, "{:?} and {:?}: {share}", looks[n], looks[m]);
            }
        }
        // It neither moves nor grows from one to the other.
        let begins = |ink: &[Vec<f64>]| ink.iter().position(|row| row.iter().any(|ink| *ink > 0.5));
        assert!(all[..4].iter().all(|ink| begins(ink) <= begins(&all[1])));
        assert!(total(&all[4]) < 0.5 * total(&all[0]), "it is faint");
    }

    #[test]
    fn a_hollow_one_has_no_line_beside_the_one_of_the_window() {
        let notch = |is_behind| {
            let ink = ink(Dart {
                sign: Sign::Ready,
                is_behind,
            });
            let at = |points: f64| (points / SIDE * ink.len() as f64) as usize;
            ink[at(8.4)][at(10.5)]
        };
        assert!(notch(false) > 0.5);
        assert_eq!(notch(true), 0.0);
    }
}

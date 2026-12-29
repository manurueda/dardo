//! The signs, drawn with a line that is as thick in all of them.

use dardo_stage::upright;
use objc2::rc::Retained;
use objc2_app_kit::{NSAffineTransformNSAppKitAdditions, NSBezierPath, NSLineCapStyle, NSLineJoinStyle};
use objc2_foundation::{NSAffineTransform, NSPoint, NSRect};

use super::look::Shade;
use super::shapes::{area, capsule, fill};
use crate::page::Sign;

/// The square that they are drawn in, and how thick a line is there.
const SQUARE: f64 = 18.0;
const LINE: f64 = 1.4;
const THIN: f64 = 1.15;

/// In the middle of an area, so large.
pub fn draw(sign: Sign, whole: NSRect, side: f64, ink: Shade) {
    draw_with(LINE, sign, whole, side, ink);
}

/// A large one, whose lines would be too heavy.
pub fn draw_thin(sign: Sign, whole: NSRect, side: f64, ink: Shade) {
    draw_with(THIN, sign, whole, side, ink);
}

fn draw_with(line: f64, sign: Sign, whole: NSRect, side: f64, ink: Shade) {
    let draw = || draw_lines(line, sign, whole, side, ink);
    match sign {
        // Its lines begin where one begins to read, and the way back goes there.
        Sign::List | Sign::Back => draw(),
        _ => upright(whole, draw),
    }
}

fn draw_lines(line: f64, sign: Sign, whole: NSRect, side: f64, ink: Shade) {
    let placed = |written: &str| placed(written, whole, side, SQUARE);
    let lines = placed(lines(sign));
    lines.setLineWidth(line * side / SQUARE);
    lines.setLineCapStyle(NSLineCapStyle::Round);
    lines.setLineJoinStyle(NSLineJoinStyle::Round);
    ink.color().setStroke();
    lines.stroke();
    if let Some(dot) = dot(sign) {
        fill(&placed(dot), ink);
    }
}

/// What is written in a square of that side, in the middle of an area and so large.
pub fn placed(written: &str, whole: NSRect, side: f64, square: f64) -> Retained<NSBezierPath> {
    let middle = whole.mid();
    let place = NSAffineTransform::transform();
    place.translateXBy_yBy(middle.x - side / 2.0, middle.y - side / 2.0);
    place.scaleBy(side / square);
    place.transformBezierPath(&path(written))
}

/// What is written of it: to move, a line and a curve as in an SVG, each with its
/// numbers, and Z for back to where that began. O is a circle, around a place and so
/// far from it, and R a rectangle with its round corners.
fn path(written: &str) -> Retained<NSBezierPath> {
    let path = NSBezierPath::bezierPath();
    for (what, numbers) in parts(written) {
        let at = |x: f64, y: f64| NSPoint::new(x, y);
        match (what, &numbers[..]) {
            ('M', &[x, y]) => path.moveToPoint(at(x, y)),
            ('L', &[x, y]) => path.lineToPoint(at(x, y)),
            ('C', &[a, b, c, d, x, y]) => {
                path.curveToPoint_controlPoint1_controlPoint2(at(x, y), at(a, b), at(c, d));
            }
            ('O', &[x, y, round]) => {
                path.appendBezierPath(&capsule(area(x - round, y - round, 2.0 * round, 2.0 * round)));
            }
            ('R', &[x, y, width, height, round]) => {
                let area = area(x, y, width, height);
                let shape = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(area, round, round);
                path.appendBezierPath(&shape);
            }
            _ => path.closePath(),
        }
    }
    path
}

fn parts(written: &str) -> impl Iterator<Item = (char, Vec<f64>)> {
    let mut rest = written;
    std::iter::from_fn(move || {
        let what = rest.chars().next()?;
        let numbers = &rest[1..];
        let end = numbers.find(char::is_alphabetic).unwrap_or(numbers.len());
        rest = &numbers[end..];
        let numbers = numbers[..end].split_whitespace();
        Some((what, numbers.filter_map(|number| number.parse().ok()).collect()))
    })
}

fn lines(sign: Sign) -> &'static str {
    match sign {
        Sign::Spark => {
            "M8 2.6C8.5 6.1 9.9 7.5 13.4 8C9.9 8.5 8.5 9.9 8 13.4C7.5 9.9 6.1 8.5 2.6 8\
             C6.1 7.5 7.5 6.1 8 2.6ZM14 11.4C14.2 12.9 14.7 13.4 16.2 13.6C14.7 13.8 14.2 14.3 14 15.8\
             C13.8 14.3 13.3 13.8 11.8 13.6C13.3 13.4 13.8 12.9 14 11.4Z"
        }
        Sign::Gift => {
            "M3.4 8.6L14.6 8.6L14.6 13.9C14.6 14.73 13.93 15.4 13.1 15.4L4.9 15.4\
             C4.07 15.4 3.4 14.73 3.4 13.9L3.4 8.6ZM2.4 5.6L15.6 5.6L15.6 8.6L2.4 8.6L2.4 5.6ZM9 5.6\
             L9 15.4M9 5.6C9 5.6 8.4 2.5 6.3 2.5C5.44 2.5 4.75 3.19 4.75 4.05C4.75 4.91 5.44 5.6 6.3 5.6\
             L9 5.6ZM9 5.6C9 5.6 9.6 2.5 11.7 2.5C12.56 2.5 13.25 3.19 13.25 4.05\
             C13.25 4.91 12.56 5.6 11.7 5.6L9 5.6Z"
        }
        Sign::Words => {
            "M9 4.7C7.5 3.5 5.5 3 2.8 3L2.8 13.6C5.5 13.6 7.5 14.1 9 15.3C10.5 14.1 12.5 13.6 15.2 13.6\
             L15.2 3C12.5 3 10.5 3.5 9 4.7ZM9 4.7L9 15.3"
        }
        Sign::Shortcuts => {
            "M4.6 2.9L13.4 2.9C14.5 2.9 15.4 3.8 15.4 4.9L15.4 10.1C15.4 11.2 14.5 12.1 13.4 12.1\
             L9.3 12.1L6 15.1L6 12.1L4.6 12.1C3.5 12.1 2.6 11.2 2.6 10.1L2.6 4.9C2.6 3.8 3.5 2.9 4.6 2.9Z\
             M6.3 7.5L11.7 7.5"
        }
        Sign::History => {
            "M3 9C3.01 11.84 5.01 14.29 7.79 14.86C10.58 15.43 13.38 13.97 14.51 11.36\
             C15.64 8.75 14.78 5.71 12.45 4.07C10.13 2.44 6.97 2.66 4.9 4.6L3 6.4M3 3L3 6.4L6.4 6.4M9 5.7\
             L9 9L11.3 10.5"
        }
        Sign::Microphone => "R6.5 2 5 8.8 2.5M3.7 8.7C3.7 11.63 6.07 14 9 14C11.93 14 14.3 11.63 14.3 8.7M9 14L9 16",
        Sign::Timer => "O9 10.1 5.7M9 7.1L9 10.1L11 11.5M7.1 2L10.9 2",
        Sign::Shield => {
            "M9 2L14.8 4.3L14.8 8.5C14.8 12 12.5 14.7 9 16C5.5 14.7 3.2 12 3.2 8.5L3.2 4.3L9 2ZM6.5 8.9\
             L8.3 10.7L11.6 7.3"
        }
        Sign::Behind => {
            "M7 13.2L2.9 2.9L13.2 7M8.4 10.1C8.4 9.1 9.2 8.4 10.1 8.4L13.9 8.4C14.9 8.4 15.6 9.1 15.6 10.1\
                          L15.6 13.9C15.6 14.9 14.9 15.6 13.9 15.6L10.1 15.6C9.2 15.6 8.4 14.9 8.4 13.9Z"
        }
        Sign::Size => {
            "M1.7 14L5.5 4L9.3 14M3 10.7L8 10.7M15.9 9L15.9 14M15.9 11.5C15.9 12.88 14.92 14 13.7 14\
             C12.48 14 11.5 12.88 11.5 11.5C11.5 10.12 12.48 9 13.7 9C14.92 9 15.9 10.12 15.9 11.5"
        }
        Sign::Login => {
            "M9 2.3L9 8.5M5.5 4.6C3.38 6.12 2.49 8.83 3.29 11.31C4.09 13.79 6.39 15.47 9 15.47\
             C11.61 15.47 13.91 13.79 14.71 11.31C15.51 8.83 14.62 6.12 12.5 4.6"
        }
        Sign::Plug => {
            "M6.3 2.2L6.3 5.6M11.7 2.2L11.7 5.6M4.2 5.6L13.8 5.6L13.8 8.5C13.8 11.15 11.65 13.3 9 13.3\
             C6.35 13.3 4.2 11.15 4.2 8.5L4.2 5.6ZM9 13.3L9 16"
        }
        Sign::Arrow => "M3.9 3.4L14.4 7.9L9.9 9.7L8.1 14.2Z",
        Sign::List => "O4 4.6 1.2M7.6 4.6L15 4.6O4 9 1.2M7.6 9L15 9O4 13.4 1.2M7.6 13.4L15 13.4",
        Sign::Screen => {
            "M2.6 6L2.6 4.6C2.6 3.5 3.5 2.6 4.6 2.6L6 2.6M12 2.6L13.4 2.6C14.5 2.6 15.4 3.5 15.4 4.6\
             L15.4 6M15.4 12L15.4 13.4C15.4 14.5 14.5 15.4 13.4 15.4L12 15.4M6 15.4L4.6 15.4\
             C3.5 15.4 2.6 14.5 2.6 13.4L2.6 12O9 9 2.6"
        }
        Sign::Gauge => {
            "M3.46 13.2C1.9 10.51 2.51 7.09 4.89 5.1C7.27 3.1 10.73 3.1 13.11 5.1\
             C15.49 7.09 16.1 10.51 14.54 13.2M9 10L11.28 7.47"
        }
        Sign::Globe => {
            "O9 9 6.4M2.6 9L15.4 9M9 2.6C10.9 4.4 11.8 6.6 11.8 9C11.8 11.4 10.9 13.6 9 15.4\
             C7.1 13.6 6.2 11.4 6.2 9C6.2 6.6 7.1 4.4 9 2.6Z"
        }
        Sign::Ask => {
            "O9 9 6.4M7.1 7.3C7.1 6.35 7.78 5.54 8.72 5.38C9.66 5.21 10.57 5.75 10.89 6.65\
             C11.21 7.54 10.83 8.54 10 9C9.4 9.35 9 9.7 9 10.4"
        }
        Sign::Bolt => "M10.2 2L4.2 10.2L8.6 10.2L7.8 16L13.8 7.8L9.4 7.8L10.2 2Z",
        Sign::Send => "M15.6 2.4L8.1 9.9M15.6 2.4L10.9 15.6L8.1 9.9L2.4 7.1L15.6 2.4Z",
        Sign::Pay => "R2 3.9 14 10.2 2.1M2 7.4L16 7.4M4.9 11.1L7.7 11.1",
        Sign::Key => "O5.9 12.1 3.3M8.3 9.7L15 3M12.1 5.9L14.1 7.9M10 8L11.4 9.4",
        Sign::Press => "R2.8 2.8 12.4 12.4 2.8M6.2 10.4L9 7.6L11.8 10.4",
        Sign::Record => "O9 9 6.4",
        Sign::Chart => "M3.6 14.6L3.6 10.4M9 14.6L9 3.4M14.4 14.6L14.4 7.4",
        Sign::Aloud => {
            "M2.6 7L2.6 11L5.2 11L8.8 14.2L8.8 3.8L5.2 7L2.6 7ZM11.6 6.6C12.9 8 12.9 10 11.6 11.4\
             M13.7 4.5C16.2 7.1 16.2 10.9 13.7 13.5"
        }
        Sign::Find => "O8 8 5M11.8 11.8L15.2 15.2",
        Sign::Ring => "O9 9 6.25",
        Sign::Tick => "M4.8 9.4L7.7 12.2L13.3 6",
        Sign::Voice => "M2.6 7.6L2.6 10.4M5.8 5.2L5.8 12.8M9 2.6L9 15.4M12.2 5.2L12.2 12.8M15.4 7.6L15.4 10.4",
        Sign::Tabs => "R2.2 3.2 13.6 11.6 2.2M2.2 7L15.8 7M8 3.2L8 7",
        Sign::Pencil => "M11.8 3.4L14.6 6.2L6.2 14.6L2.8 15.2L3.4 11.8ZM10 5.2L12.8 8",
        Sign::Mac => "R2 2.9 14 9.6 1.9M9 12.5L9 15.2M6 15.2L12 15.2",
        Sign::Folder => {
            "M2.4 5.2C2.4 4.2 3.2 3.4 4.2 3.4L6.9 3.4L8.7 5.4L13.8 5.4C14.8 5.4 15.6 6.2 15.6 7.2L15.6 12.8\
             C15.6 13.8 14.8 14.6 13.8 14.6L4.2 14.6C3.2 14.6 2.4 13.8 2.4 12.8L2.4 5.2Z"
        }
        Sign::Bookmark => {
            "M4.6 4.3C4.6 3.3 5.4 2.5 6.4 2.5L11.6 2.5C12.6 2.5 13.4 3.3 13.4 4.3L13.4 15.3L9 12.1L4.6 15.3L4.6 4.3Z"
        }
        Sign::Route => {
            "O4.4 13.6 1.8M6.2 13.6L11.4 13.6C12.9 13.6 14 12.6 14 11.3C14 10 12.9 9 11.4 9L6.6 9\
             C5.1 9 4 8 4 6.7C4 5.4 5.1 4.4 6.6 4.4L11.8 4.4O13.6 4.4 1.8"
        }
        Sign::Terminal => "R2 3 14 12 2.3M5.2 6.9L7.4 9L5.2 11.1M9.4 11.2L12.8 11.2",
        Sign::Me => "O9 6 3.1M3.2 15.2C3.2 12.3 5.7 10.9 9 10.9C12.3 10.9 14.8 12.3 14.8 15.2",
        Sign::Back => "M10.6 4.6L6.2 9L10.6 13.4",
        Sign::Laptop => "R3.2 3.6 11.6 8.2 1.5M1.7 14.4L16.3 14.4",
        Sign::Server => {
            "R2.6 2.9 12.8 5.2 1.7R2.6 9.9 12.8 5.2 1.7M5.6 5.5L5.61 5.5M8.4 5.5L8.41 5.5M5.6 12.5L5.61 12.5\
M8.4 12.5L8.41 12.5"
        }
        // Dots and nothing else.
        Sign::Others => "",
        Sign::Gear => {
            "M7.67 3.66L7.86 1.79C8.62 1.67 9.38 1.67 10.14 1.79L10.33 3.66C10.86 3.79 11.36 4.01 11.83 4.29\
             L13.29 3.09C13.91 3.54 14.46 4.09 14.91 4.71L13.71 6.17C13.99 6.64 14.21 7.14 14.34 7.67\
             L16.21 7.86C16.33 8.62 16.33 9.38 16.21 10.14L14.34 10.33C14.21 10.86 13.99 11.36 13.71 11.83\
             L14.91 13.29C14.46 13.91 13.91 14.46 13.29 14.91L11.83 13.71C11.36 13.99 10.86 14.21 10.33 14.34\
             L10.14 16.21C9.38 16.33 8.62 16.33 7.86 16.21L7.67 14.34C7.14 14.21 6.64 13.99 6.17 13.71\
             L4.71 14.91C4.09 14.46 3.54 13.91 3.09 13.29L4.29 11.83C4.01 11.36 3.79 10.86 3.66 10.33\
             L1.79 10.14C1.67 9.38 1.67 8.62 1.79 7.86L3.66 7.67C3.79 7.14 4.01 6.64 4.29 6.17\
             L3.09 4.71C3.54 4.09 4.09 3.54 4.71 3.09L6.17 4.29C6.64 4.01 7.14 3.79 7.67 3.66ZO9 9 2.3"
        }
        Sign::Power => {
            "M12.69 4.97C14.71 6.55 15.5 9.23 14.67 11.65C13.84 14.07 11.56 15.7 9 15.7\
             C6.44 15.7 4.16 14.07 3.33 11.65C2.5 9.23 3.29 6.55 5.31 4.97M9 2.3L9 8.4"
        }
    }
}

/// What of a sign is full.
fn dot(sign: Sign) -> Option<&'static str> {
    match sign {
        Sign::Ask => Some("O9 12.5 0.85"),
        Sign::Record => Some("O9 9 2.7"),
        Sign::Others => Some("O4 9 1.35O9 9 1.35O14 9 1.35"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its lines, if it has any, and then its dots.
    fn drawn(sign: Sign) -> Vec<&'static str> {
        let lines = Some(lines(sign)).filter(|_| sign != Sign::Others);
        lines.into_iter().chain(dot(sign)).collect()
    }

    #[test]
    fn each_is_written_as_it_is_read() {
        for sign in Sign::ALL {
            for written in drawn(sign) {
                assert!(!written.is_empty(), "{sign:?}");
                for (what, numbers) in parts(written) {
                    let many = match what {
                        'M' | 'L' => 2,
                        'C' => 6,
                        'O' => 3,
                        'R' => 5,
                        'Z' => 0,
                        _ => panic!("{sign:?}: {what}"),
                    };
                    assert_eq!(numbers.len(), many, "{sign:?}: {what} {numbers:?}");
                }
            }
        }
    }

    #[test]
    fn each_has_room_for_its_line_in_the_square() {
        for sign in Sign::ALL {
            let bounds = path(drawn(sign)[0]).bounds();
            let ends = [
                bounds.min().x,
                bounds.min().y,
                SQUARE - bounds.max().x,
                SQUARE - bounds.max().y,
            ];
            assert!(ends.iter().all(|free| *free >= LINE / 2.0), "{sign:?}: {ends:?}");
        }
    }
}

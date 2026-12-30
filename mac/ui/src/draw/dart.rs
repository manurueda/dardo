//! The dart, in its light.

use dardo_stage::{brand, dart, upright};
use objc2::rc::Retained;
use objc2_app_kit::{NSAffineTransformNSAppKitAdditions, NSBezierPath};
use objc2_foundation::{NSAffineTransform, NSRect};

use super::look::{self, BLACK, FAILS, KNOB, RIM, SOLID, Shade, WHITE, both};
use super::shapes::{self, blend, capsule, faded, fill, glowing, rim};
use super::symbols::{put, symbol};
use crate::page::Light;

/// From the tip to the tail.
const DOWN: f64 = 45.0;
/// The small round sign beside a dart that is 1 large: how far it is from the
/// left and from the top of that, how large it is, and what is in it.
const BESIDE: (f64, f64) = (0.55, -0.3);
const ROUND: f64 = 0.65;
const NO_INTERNET: (&str, f64) = ("wifi.slash", 0.35);
/// How much light there is around it at most, and how far that reaches on a dark ground.
const BRIGHT: f64 = 0.9;
const REACH: f64 = 0.7;
/// How wide its edge is while it is hollow, and on a picture, in the room that it is drawn in.
const HOLLOW: f64 = 2.4;
const THIN: f64 = 0.75;
/// The shadow on a picture: how much of it, how soft, and how far down. As over the screen.
const SHADOW: [f64; 3] = [0.34, 5.0, 1.5];

/// In the middle of an area, so large. It points up to the left from whichever side one reads.
pub fn draw(area: NSRect, side: f64, light: Light) {
    let place = square(area, side);
    let [dart, needle] = [dart::dart(), dart::needle()].map(|path| NSBezierPath::bezierPathWithCGPath(&path));
    upright(place, || {
        lit(
            &placed(&dart, place, dart::SIDE),
            &placed(&needle, place, dart::SIDE),
            light,
            0.3 * side,
        );
        if light == Light::Offline {
            no_internet(place, side);
        }
    });
}

/// As the companion has it over the screen.
fn no_internet(dart: NSRect, side: f64) {
    let (across, down) = BESIDE;
    let (left, top) = (dart.origin.x + across * side, dart.origin.y + down * side);
    let round = shapes::area(left, top, ROUND * side, ROUND * side);
    fill(&capsule(round), SOLID);
    rim(round, capsule, &RIM, 90.0, 0.5);
    let (name, points) = NO_INTERNET;
    if let Some(sign) = symbol(name, points * side) {
        put(&sign, FAILS, round);
    }
}

/// In the middle of an area that is dark in a light window too. `hears`, from 0 to 1: hollow while it does not, and full
/// and in its light while it does.
pub fn draw_on_dark(area: NSRect, side: f64, hears: f64) {
    let place = square(area, side);
    let [edge, dart, needle] = parts(HOLLOW, place);
    let colours = brand::LIGHT.map(both);
    upright(place, || {
        faded(1.0 - hears, || blend(&edge, &brand::DEEP.map(both), DOWN));
        faded(hears, || {
            glowing(colours[2].faded(BRIGHT), REACH * side, 0.0, || fill(&dart, colours[2]));
            blend(&dart, &colours, DOWN);
            pierce(&needle, &colours);
        });
    });
}

/// The same on a picture, full and as it is over the screen of a Mac: with a thin edge of light, and with its shadow.
pub fn draw_on_a_picture(area: NSRect, side: f64) {
    let place = square(area, side);
    let [edge, dart, needle] = parts(THIN, place);
    let colours = brand::LIGHT.map(both);
    let [share, blur, down] = SHADOW;
    let one = side / dart::SIDE;
    upright(place, || {
        glowing(BLACK.faded(share), blur * one, down * one, || fill(&dart, colours[2]));
        blend(&dart, &colours, DOWN);
        fill(&edge, WHITE.faded(0.55));
        pierce(&needle, &colours);
    });
}

/// Its edge, itself and its light. `wide`: the edge, in the room that it is drawn in.
fn parts(wide: f64, place: NSRect) -> [Retained<NSBezierPath>; 3] {
    let paths = [dart::edge(wide), dart::dart(), dart::needle()];
    paths.map(|path| placed(&NSBezierPath::bezierPathWithCGPath(&path), place, dart::SIDE))
}

/// `glow`: how far its light reaches.
fn lit(dart: &NSBezierPath, needle: &NSBezierPath, light: Light, glow: f64) {
    let colours = look::light(light);
    let share = match light {
        Light::Usual | Light::Waits | Light::Failed | Light::Offline => 0.45,
        Light::Bright => BRIGHT,
        Light::Off => 0.0,
    };
    if glow > 0.0 && share > 0.0 {
        glowing(colours[2].faded(share), glow, 0.0, || fill(dart, colours[2]));
    }
    blend(dart, &colours, DOWN);
    pierce(needle, &colours);
}

/// The line of light through it.
fn pierce(needle: &NSBezierPath, colours: &[Shade; 5]) {
    let ray: [Shade; 5] = [KNOB, KNOB, KNOB, colours[1], colours[3].faded(0.3)];
    blend(needle, &ray, DOWN);
}

fn square(area: NSRect, side: f64) -> NSRect {
    let middle = area.mid();
    shapes::area(middle.x - side / 2.0, middle.y - side / 2.0, side, side)
}

/// `high`: how high the room is that the path was drawn in.
fn placed(path: &NSBezierPath, area: NSRect, high: f64) -> Retained<NSBezierPath> {
    let place = NSAffineTransform::transform();
    place.translateXBy_yBy(area.origin.x, area.origin.y);
    place.scaleBy(area.size.height / high);
    place.transformBezierPath(path)
}

#[cfg(test)]
mod tests {
    use block2::RcBlock;
    use objc2_app_kit::{NSBitmapImageRep, NSImage};
    use objc2_foundation::NSSize;

    use super::*;

    /// How much is covered at a place in a square of 40, with a dart of 20 in
    /// its middle.
    fn ink(light: Light, x: isize, y: isize) -> f64 {
        let draw = RcBlock::new(move |area: NSRect| {
            draw(area, 20.0, light);
            true.into()
        });
        let picture = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(40.0, 40.0), true, &draw);
        let picture = NSBitmapImageRep::imageRepWithData(&picture.TIFFRepresentation().unwrap()).unwrap();
        let pixels = picture.pixelsWide() / 40;
        picture.colorAtX_y(x * pixels, y * pixels).unwrap().alphaComponent()
    }

    #[test]
    fn without_internet_it_has_a_small_sign_beside_it() {
        let above_the_wing = |light| ink(light, 29, 7);
        assert!(above_the_wing(Light::Offline) > 0.9);
        assert!(above_the_wing(Light::Bright) < 0.5);
        assert!(ink(Light::Bright, 17, 17) > 0.9, "that is the dart");
    }
}

//! What one sees at a moment: a hand on the keyboard, the dart, what somebody says, and the window that comes of it. It is
//! as dark in a light window.

use dardo_stage::lettering::Letters;
use dardo_stage::shapes::{area, blend, capsule, faded, fill, plate, scaled, shadowed};
use objc2::rc::Retained;
use objc2_app_kit::{NSBezierPath, NSFont, NSFontWeightRegular, NSFontWeightSemibold, NSImage};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::board;
use super::clock::Shows;
use super::line::{Line, ours};
use crate::draw::dart;
use crate::draw::included::{self, read};
use crate::draw::look::{BLACK, Shade, both};
use crate::draw::mirror::draw_from;
use crate::page::Lesson;

pub const SCENE: NSSize = NSSize::new(508.0, 250.0);
const GROUND: Shade = both(0x0E_1018);
/// The keyboard goes into the dark from one of these to the other, and up from here, where so much of it is gone at the top.
const ENDS: [f64; 2] = [208.8, 349.2];
const UP: f64 = 85.0;
const GONE: f64 = 0.75;
/// The picture of the hand while its finger is down, and how much farther up it lies until then.
const HAND: [f64; 3] = [6.0, 36.0, 262.0];
const LIFTED: [f64; 2] = [-9.0, 17.0];
/// Its shadow in both places: how much of it, how soft, and how far from it.
const SHADOWS: [[f64; 4]; 2] = [[0.45, 24.0, -4.0, 12.0], [0.5, 8.0, 0.0, 3.0]];
/// The middle of the dart, and how large it is.
const DART: NSPoint = NSPoint::new(428.0, 92.0);
const SIDE: f64 = 43.6;
/// What somebody says: how large, and where. It has the room of the window that comes of it, and ends as far from the
/// edge.
const SAID: f64 = 17.0;
const SAID_AT: [f64; 4] = [OPENS[0], 150.0, OPENS[2], 24.0];
const SAID_INK: Shade = both(0xF5_F6FA);
/// The window that comes of it, as a Mac draws its own: its corners, its colours, and how much smaller it is as it comes.
const OPENS: [f64; 4] = [361.0, 142.0, 134.0, 92.0];
const ROUND: f64 = 11.0;
const PAPER: Shade = both(0xFB_FBFD);
const INK: Shade = both(0x1A_1A1E);
const CLOSES: Shade = both(0xFF_6259);
const SMALLER: f64 = 0.08;
/// In it: how large the letters of its title and of a line are, where the first line is, and how far down the next one.
const TITLE: f64 = 11.0;
const NOTE: f64 = 11.5;
const NOTES: [f64; 2] = [12.0, 27.0];
const NEXT: f64 = 18.0;

thread_local! {
    static A_HAND: Option<Retained<NSImage>> = read(include_bytes!("../../../pictures/hand.webp"));
}

/// `said`: what there is of what somebody says.
pub fn draw(lesson: &Lesson, said: &str, shows: Shows, is_from_right: bool) {
    let down = eased(shows.down);
    fill(
        &NSBezierPath::bezierPathWithRect(area(0.0, 0.0, SCENE.width, SCENE.height)),
        GROUND,
    );
    board::draw(lesson, down);
    draw_dark();
    draw_hand(down);
    let room = area(DART.x - SIDE / 2.0, DART.y - SIDE / 2.0, SIDE, SIDE);
    dart::draw_on_dark(room, SIDE, shows.down);
    faded(eased(shows.said), || draw_said(&lesson.says, said));
    faded(eased(shows.opened), || {
        let smaller = 1.0 - SMALLER * (1.0 - eased(shows.opened));
        let window = placed(OPENS);
        scaled(window.mid(), smaller, || {
            draw_from(is_from_right, window, || draw_window(&lesson.opens, window))
        });
    });
}

/// Fast at first, and softly to its end.
pub fn eased(share: f64) -> f64 {
    1.0 - (1.0 - share).powi(3)
}

fn placed([left, top, wide, high]: [f64; 4]) -> NSRect {
    area(left, top, wide, high)
}

fn draw_dark() {
    let dark = |[left, top, wide, high]: [f64; 4], shares: [f64; 2], angle: f64| {
        let room = NSBezierPath::bezierPathWithRect(placed([left, top, wide, high]));
        blend(&room, &shares.map(|share| GROUND.faded(share)), angle);
    };
    let [from, to] = ENDS;
    dark([from, 0.0, to - from, SCENE.height], [0.0, 1.0], 0.0);
    // From a little before: two edges on one pixel let through what is under them.
    dark([to - 1.0, 0.0, SCENE.width - to + 1.0, SCENE.height], [1.0; 2], 0.0);
    dark([0.0, 0.0, to, UP], [GONE, 0.0], 90.0);
}

fn draw_hand(down: f64) {
    let between = |from: f64, to: f64| from + (to - from) * down;
    let [lifted, pressed] = SHADOWS;
    let [share, blur, across, under] = std::array::from_fn(|part| between(lifted[part], pressed[part]));
    let [left, top, side] = HAND;
    let [aside, above] = LIFTED.map(|by| between(by, 0.0));
    shadowed(BLACK.faded(share), blur, NSSize::new(across, -under), || {
        included::draw(&A_HAND, area(left + aside, top + above, side, side));
    });
}

/// All of it is as large from its first letter on.
fn draw_said(says: &str, said: &str) {
    let room = placed(SAID_AT);
    let line = |words, points| Line {
        words,
        points,
        font: ours,
        ink: SAID_INK,
    };
    line(said, line(says, SAID).points_in(room.size.width)).center_in(room);
}

fn draw_window([title, lines @ ..]: &[String; 3], window: NSRect) {
    let NSPoint { x, y } = window.origin;
    shadowed(BLACK.faded(0.45), 34.0, NSSize::new(0.0, -12.0), || {
        fill(&plate(window, ROUND), PAPER)
    });
    fill(&capsule(area(x + 9.0, y + 9.0, 8.0, 8.0)), CLOSES);
    let line = |words, points, font| Line {
        words,
        points,
        font,
        ink: INK,
    };
    let [left, top] = NOTES;
    // Not over the button that closes it.
    line(title, TITLE, of_a_title).center_in(area(x + 22.0, y + 5.0, window.size.width - 44.0, 16.0));
    for (place, words) in lines.iter().enumerate() {
        let down = y + top + place as f64 * NEXT;
        line(words, NOTE, of_a_mac).begin_in(area(x + left, down, window.size.width - 2.0 * left, NEXT));
    }
}

fn of_a_mac(letters: Letters) -> Retained<NSFont> {
    // SAFETY: a constant of AppKit.
    NSFont::systemFontOfSize_weight(letters.points, unsafe { NSFontWeightRegular })
}

fn of_a_title(letters: Letters) -> Retained<NSFont> {
    // SAFETY: a constant of AppKit.
    NSFont::systemFontOfSize_weight(letters.points, unsafe { NSFontWeightSemibold })
}

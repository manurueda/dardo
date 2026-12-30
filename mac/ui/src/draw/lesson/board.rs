//! The corner of a keyboard. Control stands out from the other keys, goes down and lights up.

use dardo_stage::keys::Cap;
use dardo_stage::shapes::{area, blend, faded, fill, glowing, plate, rim, scaled};
use objc2::rc::Retained;
use objc2_app_kit::NSBezierPath;
use objc2_foundation::NSRect;

use super::line::{Line, ours};
use crate::draw::look::{Shade, WHITE, both, lit};
use crate::page::Lesson;

/// How high a key is, how round and how thick, and how far down each row of them begins. One sees no more than the end of
/// the first.
const HIGH: f64 = 72.0;
const ROUND: f64 = 9.0;
const THICK: f64 = 2.0;
const ROWS: [f64; 3] = [-42.0, 38.0, 118.0];
/// From one letter to the next.
const NEXT: f64 = 80.0;
const KEY: [Shade; 2] = [both(0x2B_2E3A), both(0x20_222C)];
const CONTROL: [Shade; 2] = [both(0x3A_3E4E), both(0x2A_2D39)];
const UNDER: Shade = both(0x06_070B);
const NAMES: Shade = both(0xC5_CAD8);
/// What is printed on them: how large, how far down and how high. Both are so far from the sides.
const LETTER: f64 = 16.0;
const NAME: [f64; 3] = [13.0, 25.0, 16.0];
const SIGN: [f64; 3] = [14.0, 7.0, 16.0];
const PAD: f64 = 10.0;
/// While it is down, Control lies so much lower, is so much smaller, and has these two lights around it: how much of each,
/// and how far it goes.
const LOWER: f64 = 2.5;
const SMALLER: f64 = 0.025;
const LIGHTS: [[f64; 2]; 2] = [[0.45, 60.0], [0.75, 26.0]];

/// `down`: how far Control is, from 0 to 1.
pub fn draw(lesson: &Lesson, down: f64) {
    let [shift, control, option, command] = &lesson.caps;
    let [after_shift, next] = &lesson.letters;
    let [first, second, third] = ROWS;
    draw_key(key(20.0, first, 132.0));
    draw_letters([""; 3], 160.0, first);
    draw_named(shift, false, key(20.0, second, 172.0));
    draw_letters([after_shift, next, ""], 200.0, second);
    let fn_key = Cap {
        sign: None,
        name: "fn".into(),
    };
    draw_named(&fn_key, false, key(20.0, third, 72.0));
    draw_control(control, down, key(100.0, third, 72.0));
    // Its light stays under those that are nearer to the middle.
    draw_named(option, true, key(180.0, third, 72.0));
    draw_named(command, true, key(260.0, third, 92.0));
    draw_key(key(360.0, third, 120.0));
}

fn key(left: f64, row: f64, wide: f64) -> NSRect {
    area(left, row, wide, HIGH)
}

fn shape(key: NSRect) -> Retained<NSBezierPath> {
    plate(key, ROUND)
}

fn draw_key(key: NSRect) {
    draw_under(key, THICK);
    blend(&shape(key), &KEY, 90.0);
    let light = [0.16, 0.0, 0.0].map(|share| WHITE.faded(share));
    rim(key, shape, &light, 90.0, 0.5);
}

fn draw_under(key: NSRect, thick: f64) {
    let mut under = key;
    under.origin.y += thick;
    fill(&shape(under), UNDER);
}

/// Nobody sees the ones with none: they are over the edge, or in the dark.
fn draw_letters(letters: [&str; 3], left: f64, row: f64) {
    for (place, letter) in letters.into_iter().enumerate() {
        let key = key(left + place as f64 * NEXT, row, HIGH);
        draw_key(key);
        printed(letter, LETTER, NAMES).center_in(key);
    }
}

fn draw_named(cap: &Cap, has_sign: bool, key: NSRect) {
    draw_key(key);
    print(cap, has_sign, key, NAMES);
}

fn print(cap: &Cap, has_sign: bool, key: NSRect, ink: Shade) {
    let [left, wide] = [key.min().x + PAD, key.size.width - 2.0 * PAD];
    let room = |[_, down, high]: [f64; 3]| area(left, key.min().y + down, wide, high);
    printed(&cap.name, NAME[0], ink).begin_in(room(NAME));
    if let Some(sign) = cap.sign.filter(|_| has_sign) {
        printed(&sign.to_string(), SIGN[0], ink).end_in(room(SIGN));
    }
}

fn printed(words: &str, points: f64, ink: Shade) -> Line<'_> {
    Line {
        words,
        points,
        font: ours,
        ink,
    }
}

fn draw_control(cap: &Cap, down: f64, mut key: NSRect) {
    key.origin.y += LOWER * down;
    scaled(key.mid(), 1.0 - SMALLER * down, || {
        let edge = |share: f64| rim(key, shape, &[WHITE.faded(share); 2], 90.0, 1.0);
        draw_under(key, THICK * (1.0 - down));
        blend(&shape(key), &CONTROL, 90.0);
        edge(0.22);
        faded(down, || {
            let [_, near, far, _] = lit();
            for ([share, blur], ink) in LIGHTS.into_iter().zip([far, near]) {
                glowing(ink.faded(share), blur, 0.0, || fill(&shape(key), ink));
            }
            // From the left, and a little from above.
            blend(&shape(key), &lit()[..3], 30.0);
            edge(0.45);
        });
        print(cap, true, key, WHITE);
    });
}

//! What stands beside the dart in the menu bar while something goes on by itself: the apps in their rings, and when the
//! first of them comes.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAttributedStringNSStringDrawing, NSFont, NSFontAttributeName, NSFontWeightRegular,
    NSForegroundColorAttributeName, NSImage,
};
use objc2_foundation::{NSAttributedString, NSMutableAttributedString, NSPoint, NSRange, NSRect, NSSize, NSString};

use super::icon::{self, Dart};
use super::look::INK;
use super::round;
use super::shapes::area;
use crate::page::Beside;

/// From one ring to the next, from the last one to the words, and from those to the dart.
const NEXT: f64 = 4.0;
const WORDS: f64 = 6.0;
const DART: f64 = 10.0;

/// The letters of the menu bar, with digits of one width: nothing moves when a number goes up or down.
pub fn font() -> Retained<NSFont> {
    let size = NSFont::menuBarFontOfSize(0.0).pointSize();
    // SAFETY: a constant of AppKit.
    let weight = unsafe { NSFontWeightRegular };
    NSFont::monospacedDigitSystemFontOfSize_weight(size, weight)
}

/// So wide is all of it, up to the dart.
pub fn wide(beside: &Beside) -> f64 {
    let rings = beside.rounds.len() as f64;
    let words = match written(&beside.says) {
        Some(words) => WORDS + words.size().width.ceil(),
        None => 0.0,
    };
    rings * round::SIDE + (rings - 1.0).max(0.0) * NEXT + words + DART
}

/// All of it with the dart, as one picture. It has colours of its own, so macOS gives it none: it follows the menu bar by
/// itself.
pub fn picture(dart: Dart, beside: &Beside, is_from_right: bool) -> Retained<NSImage> {
    let (left, beside) = (wide(beside), beside.clone());
    let size = NSSize::new(left + icon::SIDE, round::SIDE);
    let draw = RcBlock::new(move |_: NSRect| {
        // Where one reads from the right all of it stands the other way around, and is not turned itself.
        let put = |x: f64, wide: f64| if is_from_right { size.width - x - wide } else { x };
        let mut x = 0.0;
        for one in &beside.rounds {
            round::draw(one, area(put(x, round::SIDE), 0.0, round::SIDE, round::SIDE));
            x += round::SIDE + NEXT;
        }
        if let Some(words) = written(&beside.says) {
            let size = words.size();
            let left = put(x - NEXT + WORDS, size.width.ceil());
            words.drawAtPoint(NSPoint::new(left, (round::SIDE - size.height) / 2.0));
        }
        let at = NSPoint::new(put(left, icon::SIDE), (round::SIDE - icon::SIDE) / 2.0);
        icon::draw(dart, at);
        true.into()
    });
    NSImage::imageWithSize_flipped_drawingHandler(size, true, &draw)
}

fn written(words: &str) -> Option<Retained<NSAttributedString>> {
    if words.is_empty() {
        return None;
    }
    let words = NSMutableAttributedString::from_nsstring(&NSString::from_str(words));
    let all = NSRange::new(0, words.length());
    // SAFETY: each has the value that AppKit wants for it.
    unsafe {
        words.addAttribute_value_range(NSFontAttributeName, &font(), all);
        words.addAttribute_value_range(NSForegroundColorAttributeName, &INK.color(), all);
    }
    Some(words.into_super())
}

//! The key that invites to look at the settings. It is blue, for whoever opens the box to see that there is more.

use std::rc::Rc;

use dardo_stage::Text;
use dardo_stage::lettering::{self, Letters, Weight};
use objc2::rc::Retained;
use objc2_app_kit::NSBezierPath;
use objc2_foundation::{NSRect, NSSize};

use super::faces::{On, State};
use super::look::{INVITES, INVITES_GLOW, INVITES_NEAR, INVITES_RIM, INVITES_SIDE, Theme, WHITE};
use super::plates::edged;
use super::shapes::{area, blend, cast, fill, plate, rim};
use super::signs;

/// How high it is, and how much of its side is seen under it.
const HIGH: f64 = 46.0;
const SIDE: f64 = 3.0;
/// So deep it goes while it is pressed.
const DOWN: f64 = 2.0;
const ROUND: f64 = 15.0;
/// How soft the light around it is, and how far under it.
const GLOW: [f64; 2] = [16.0, 6.0];
/// Free at both ends of what is on it.
const PAD: f64 = 14.0;
const SIGN: f64 = 19.0;
const AFTER_THE_SIGN: f64 = 10.0;
/// The largest letters in the box.
const WORDS: Letters = Letters {
    points: 15.0,
    pitch: 20.0,
    tracking: -0.15,
};
/// Where the line of its words begins and ends, as a share of its height.
#[cfg(test)]
pub const LINE: [f64; 2] = [0.5 - WORDS.pitch / HIGH / 2.0, 0.5 + WORDS.pitch / HIGH / 2.0];

/// It is as wide as its row, and never less than what is on it needs.
pub fn size(on: &On) -> NSSize {
    let words = text(&on.words, 1e4, Theme::default()).size().width;
    NSSize::new((2.0 * PAD + before(on) + words).ceil(), HIGH + SIDE)
}

pub fn outline(whole: NSRect) -> Retained<NSBezierPath> {
    shape(key(whole))
}

/// It lies on the glass, and is not part of what one presses.
pub fn glow(whole: NSRect) {
    let [soft, under] = GLOW;
    cast(key(whole), shape, INVITES_GLOW, soft, under);
}

pub fn draw(whole: NSRect, on: &On, state: State) {
    let theme = state.theme;
    let mut side = key(whole);
    side.origin.y += SIDE;
    let mut key = key(whole);
    key.origin.y += if state.is_down { DOWN } else { 0.0 };
    fill(&shape(side), INVITES_SIDE);
    match state.is_near {
        true => blend(&shape(key), &INVITES_NEAR, 90.0),
        false => blend(&shape(key), &INVITES, 90.0),
    }
    match theme.is_strong {
        true => edged(key, shape),
        false => rim(key, shape, &INVITES_RIM, 90.0, 1.0),
    }
    let words = text(&on.words, key.size.width - 2.0 * PAD - before(on), theme);
    let wide = before(on) + words.size().width;
    let from = key.mid().x - wide / 2.0;
    if let Some(sign) = on.sign {
        signs::draw(sign, area(from, key.min().y, SIGN, HIGH), SIGN, WHITE);
    }
    words.paint_in(area(from + before(on), key.min().y, wide - before(on), HIGH));
}

fn before(on: &On) -> f64 {
    on.sign.map_or(0.0, |_| SIGN + AFTER_THE_SIGN)
}

fn text(words: &str, width: f64, theme: Theme) -> Rc<Text> {
    let how = dardo_stage::Setting {
        letters: WORDS,
        font: &lettering::font(WORDS, Weight::Medium, false),
        ink: &WHITE.on(theme.is_dark),
        wraps: false,
        is_dark: theme.is_dark,
        is_strong: theme.is_strong,
    };
    Text::kept(words, &how, width)
}

fn key(whole: NSRect) -> NSRect {
    area(whole.min().x, whole.min().y, whole.size.width, HIGH)
}

fn shape(key: NSRect) -> Retained<NSBezierPath> {
    plate(key, ROUND)
}

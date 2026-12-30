//! A line of words in the drawing. Its ground is always dark, and what has no room is written smaller.

use dardo_stage::lettering::{Letters, Weight, font};
use dardo_stage::shapes::area;
use dardo_stage::{Setting, Text};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_foundation::NSRect;

use crate::draw::look::Shade;

pub struct Line<'a> {
    pub words: &'a str,
    pub points: f64,
    pub font: fn(Letters) -> Retained<NSFont>,
    pub ink: Shade,
}

/// The letters of Dardo.
pub fn ours(letters: Letters) -> Retained<NSFont> {
    font(letters, Weight::Medium, false)
}

impl Line<'_> {
    pub fn begin_in(&self, room: NSRect) {
        self.text(self.points_in(room.size.width)).paint_in(room);
    }

    pub fn end_in(&self, room: NSRect) {
        self.text(self.points_in(room.size.width)).end_in(room);
    }

    pub fn center_in(&self, room: NSRect) {
        let text = self.text(self.points_in(room.size.width));
        let wide = text.size().width;
        text.paint_in(area(room.mid().x - wide / 2.0, room.min().y, wide, room.size.height));
    }

    /// How large its letters are where there is so much room.
    pub fn points_in(&self, room: f64) -> f64 {
        let wide = self.text(self.points).size().width;
        self.points * (room / wide).min(1.0)
    }

    fn text(&self, points: f64) -> Text {
        let letters = Letters {
            points,
            pitch: (1.25 * points).ceil(),
            tracking: -0.01 * points,
        };
        let how = Setting {
            letters,
            font: &(self.font)(letters),
            ink: &self.ink.on(true),
            wraps: false,
            is_dark: true,
            is_strong: false,
        };
        Text::new(self.words, &how, f64::from(u16::MAX))
    }
}

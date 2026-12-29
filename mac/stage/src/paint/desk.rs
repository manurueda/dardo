//! A wallpaper, for pictures.

use dardo_system::Rect;
use objc2::rc::Retained;
use objc2_quartz_core::CALayer;

use super::canvas::Canvas;
use crate::colour::Colour;

impl Canvas {
    /// To lay the others on. It is so soft that it looks the same through glass, which cannot blur
    /// anything here. Else they lie on nothing.
    pub fn desk(self, area: Rect, is_there: bool) -> Retained<CALayer> {
        let colours = match self.look.is_dark {
            true => [0x0B1026, 0x2A1E5C, 0x6B2E6E],
            false => [0x9CC2FF, 0xC9B2F6, 0xFFCDB8],
        };
        let desk = self.gradient(
            Rect::new(0.0, 0.0, area.w, area.h),
            &colours.map(|colour| Colour::hex(colour).faded(f64::from(u8::from(is_there)))),
            (0.0, 1.0),
            (1.0, 0.0),
        );
        desk.into_super()
    }
}

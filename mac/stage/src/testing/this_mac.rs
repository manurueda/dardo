//! What Dardo looks like, as picture files: its icon, its logo, and what is by the companion.

use std::time::Duration;
#[cfg(feature = "testing")]
use std::time::Instant;

#[cfg(feature = "testing")]
use dardo_system::{Point, Rect};
#[cfg(feature = "testing")]
use objc2::rc::Retained;
#[cfg(feature = "testing")]
use objc2_quartz_core::CALayer;

#[cfg(feature = "testing")]
use crate::choices::TextSize;
#[cfg(feature = "testing")]
use crate::geometry::Size;
#[cfg(feature = "testing")]
use crate::motion::Motion;
use crate::paint::{self, Canvas, ICON, at_once, picture};
#[cfg(feature = "testing")]
use crate::paint::{Companion, Sheet, point, rect};
#[cfg(feature = "testing")]
use crate::scene::Scene;
use crate::theme::Look;

/// The app's icon, so many pixels wide: the bytes of a PNG.
pub fn icon(pixels: u32) -> Vec<u8> {
    let scale = f64::from(pixels) / ICON.w;
    let canvas = Canvas {
        look: Look::default(),
        scale,
        still_at: Some(Duration::ZERO),
    };
    at_once(|| picture(&paint::icon(canvas, pixels <= 32), scale))
}

/// The logo, so many pixels to each of its points: the bytes of a PNG.
pub fn logo(is_dark: bool, scale: f64) -> Vec<u8> {
    let canvas = Canvas {
        look: Look {
            is_dark,
            ..Look::default()
        },
        scale,
        still_at: Some(Duration::ZERO),
    };
    at_once(|| picture(&paint::logo(canvas), scale))
}

/// What is by the companion, in motion: one moment after the other, painted as the screen paints
/// it. Nothing comes on the screen.
#[cfg(feature = "testing")]
pub struct Film {
    canvas: Canvas,
    companion: Companion,
    motion: Motion,
    pointer: Retained<CALayer>,
    sheet: Sheet,
    start: Instant,
}

#[cfg(feature = "testing")]
impl Film {
    /// `size`: of the picture, in points. From its upper left corner all places on the `display`
    /// count, of which it shows a part. `has_desk`: it lies on a wallpaper, else on nothing.
    pub fn new(size: (f64, f64), display: Rect, scale: f64, has_desk: bool, looks: FilmLooks, start: Instant) -> Film {
        let canvas = Canvas {
            look: Look {
                is_dark: looks.is_dark,
                is_strong: looks.is_strong,
                is_still: looks.is_still,
                is_opaque: looks.is_opaque,
                text_size: looks.text_size,
            },
            scale,
            still_at: None,
        };
        let (companion, pointer, sheet) = at_once(|| {
            let companion = Companion::new(canvas, display);
            let pointer = canvas.pointer();
            companion.layer.addSublayer(&pointer);
            let size = Size::new(size.0, size.1);
            let desk = canvas.desk(size.at(0.0, 0.0), has_desk);
            // The desk counts from its bottom.
            let corner = Rect {
                y: size.h - display.bottom(),
                ..display
            };
            companion.layer.setFrame(rect(corner));
            desk.addSublayer(&companion.layer);
            (companion, pointer, Sheet::new(&desk, size, scale))
        });
        Film {
            canvas,
            companion,
            motion: Motion::default(),
            pointer,
            sheet,
            start,
        }
    }

    /// Behind all of it: a picture file, as large as this.
    pub fn lies_on(&self, file: &[u8]) {
        at_once(|| self.sheet.lies_on(file));
    }

    /// What there is to see by now.
    pub fn show(&mut self, scene: &Scene, pointer: Point, now: Instant) {
        self.sheet.passed((now - self.start).as_secs_f64());
        at_once(|| {
            self.pointer.setPosition(point(pointer));
            let body = self.motion.step(scene, pointer, self.canvas.look.is_still, now);
            self.companion.show(scene, &body, now);
        });
    }

    /// The bytes of a PNG.
    pub fn picture(&self) -> Vec<u8> {
        self.sheet.picture()
    }
}

/// What they have chosen in the settings of their Mac, and how large they want to read.
#[cfg(feature = "testing")]
#[derive(Debug, Clone, Copy, Default)]
pub struct FilmLooks {
    pub is_dark: bool,
    pub is_strong: bool,
    pub is_still: bool,
    pub is_opaque: bool,
    pub text_size: TextSize,
}

//! The pictures that come with the program.

use std::thread::LocalKey;

use dardo_stage::upright;
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_app_kit::{NSGraphicsContext, NSImage, NSImageInterpolation};
use objc2_foundation::{NSData, NSRect};

/// It is read once, and only when somebody sees it. `None`: this macOS cannot read it.
pub type Included = LocalKey<Option<Retained<NSImage>>>;

pub fn read(file: &[u8]) -> Option<Retained<NSImage>> {
    NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(file))
}

/// As large as this area, and the same from whichever side one reads.
pub fn draw(picture: &'static Included, area: NSRect) {
    picture.with(|picture| {
        let (Some(picture), Some(here)) = (picture, NSGraphicsContext::currentContext()) else {
            return;
        };
        NSGraphicsContext::saveGraphicsState_class();
        here.setImageInterpolation(NSImageInterpolation::High);
        upright(area, || picture.drawInRect(area));
        NSGraphicsContext::restoreGraphicsState_class();
    });
}

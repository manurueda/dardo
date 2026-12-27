//! A view that is only there to look at.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSAccessibility, NSAccessibilityImageRole, NSView};
use objc2_foundation::{NSEdgeInsets, NSRect, NSSize};

use super::mirror::draw_as_read;

/// Draws in an area, whose origin is at the top left.
pub type Draw = Box<dyn Fn(NSRect)>;

pub struct Ivars {
    size: NSSize,
    /// Its light needs so much more on every side, which nobody has to leave
    /// free.
    glow: f64,
    /// It is no other one where one reads from the right.
    is_upright: bool,
    draw: RefCell<Draw>,
}

define_class!(
    // SAFETY: a view that draws itself.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct Drawn;

    impl Drawn {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            let Ivars { is_upright, draw, .. } = self.ivars();
            let all = self.bounds();
            match is_upright {
                true => (draw.borrow())(all),
                false => draw_as_read(self, || (draw.borrow())(all)),
            }
        }

        #[unsafe(method(intrinsicContentSize))]
        fn size(&self) -> NSSize {
            self.ivars().size
        }

        #[unsafe(method(alignmentRectInsets))]
        fn insets(&self) -> NSEdgeInsets {
            around(self.ivars().glow)
        }
    }
);

impl Drawn {
    pub fn new(size: NSSize, glow: f64, mtm: MainThreadMarker) -> Retained<Drawn> {
        Drawn::made(size, glow, false, mtm)
    }

    /// Of what has a picture in it, or goes as a clock does.
    pub fn upright(size: NSSize, mtm: MainThreadMarker) -> Retained<Drawn> {
        Drawn::made(size, 0.0, true, mtm)
    }

    fn made(size: NSSize, glow: f64, is_upright: bool, mtm: MainThreadMarker) -> Retained<Drawn> {
        let view = Drawn::alloc(mtm).set_ivars(Ivars {
            size,
            glow,
            is_upright,
            draw: RefCell::new(Box::new(|_| {})),
        });
        // SAFETY: `init` of an NSView.
        let view: Retained<Drawn> = unsafe { msg_send![super(view), init] };
        // SAFETY: a constant of AppKit.
        view.setAccessibilityRole(Some(unsafe { NSAccessibilityImageRole }));
        view
    }

    pub fn show(&self, draw: Draw) {
        drop(self.ivars().draw.replace(draw));
        self.setNeedsDisplay(true);
    }
}

pub fn around(inset: f64) -> NSEdgeInsets {
    NSEdgeInsets {
        top: inset,
        left: inset,
        bottom: inset,
        right: inset,
    }
}

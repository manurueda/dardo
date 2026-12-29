//! What Dardo shows over the screen, in a window: painted by what paints it there.

use std::cell::RefCell;

use dardo_stage::{Shown, Still};
use objc2::rc::Retained;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSBitmapImageRep, NSCompositingOperation, NSGraphicsContext, NSImageInterpolation, NSView,
};
use objc2_foundation::{NSEdgeInsets, NSPoint, NSRect, NSSize};

use super::look::{LINE, Theme};
use super::plates::edged;
use super::shapes::{area, clipped, plate, rim};

/// What one sees of it on the sheet of what is open, and on a tile as wide as three.
pub const OPEN: NSSize = NSSize::new(476.0, 144.0);
pub const TILE: NSSize = NSSize::new(OPEN.width, 72.0);
/// So much smaller it is on the tile, where one sees some of what is beyond the sides of the sheet.
const SMALLER: f64 = 0.82;
const BEYOND: f64 = 62.0;
/// From there to the edges of the sheet or the tile.
pub const EDGE: f64 = 12.0;

const ROUND: f64 = 10.0;
/// So many of its pixels lie on a point.
const PIXELS: f64 = 2.0;
/// So many are kept, those that were asked for last: whoever comes back finds the one before, in
/// light and in dark.
const KEPT: usize = 8;

type Painted = (Still, Shown, Option<Retained<NSBitmapImageRep>>);

thread_local! {
    static LAST: RefCell<Vec<Painted>> = const { RefCell::new(vec![]) };
}

pub struct Ivars {
    size: NSSize,
    /// So much of it is outside of the room of the words, at both sides.
    beyond: f64,
    still: RefCell<Option<Still>>,
    picture: RefCell<Option<Retained<NSBitmapImageRep>>>,
}

define_class!(
    /// Whoever presses it presses what is under it.
    // SAFETY: a view that draws itself.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct StillView;

    impl StillView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(hitTest:))]
        fn hit(&self, _: NSPoint) -> *const NSView {
            std::ptr::null()
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            if let Some(picture) = &*self.ivars().picture.borrow() {
                draw(picture, self.bounds(), Theme::of(self).is_strong);
            }
        }

        #[unsafe(method(intrinsicContentSize))]
        fn size(&self) -> NSSize {
            let Ivars { size, beyond, .. } = self.ivars();
            NSSize::new(size.width - 2.0 * beyond, size.height)
        }

        #[unsafe(method(alignmentRectInsets))]
        fn insets(&self) -> NSEdgeInsets {
            let beyond = self.ivars().beyond;
            NSEdgeInsets {
                top: 0.0,
                left: beyond,
                bottom: 0.0,
                right: beyond,
            }
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn looks_other(&self) {
            // SAFETY: with what it was called with.
            let _: () = unsafe { msg_send![super(self), viewDidChangeEffectiveAppearance] };
            self.paint();
        }
    }
);

impl StillView {
    /// `room`: how wide the words of its page are. It can be wider.
    pub fn new(size: NSSize, room: f64, mtm: MainThreadMarker) -> Retained<StillView> {
        let view = StillView::alloc(mtm).set_ivars(Ivars {
            size,
            beyond: (size.width - room) / 2.0,
            still: RefCell::default(),
            picture: RefCell::default(),
        });
        // SAFETY: `init` of an NSView.
        let view: Retained<StillView> = unsafe { msg_send![super(view), init] };
        // The words beside it say what comes of it.
        view.setAccessibilityElement(false);
        view
    }

    pub fn show(&self, still: &Still) {
        self.ivars().still.replace(Some(still.clone()));
        self.paint();
    }

    pub fn picture(&self) -> Option<Retained<NSBitmapImageRep>> {
        self.ivars().picture.borrow().clone()
    }

    /// Here, and not as it is drawn: the stage cannot paint then.
    fn paint(&self) {
        let Ivars { still, picture, .. } = self.ivars();
        let Some(still) = &*still.borrow() else { return };
        picture.replace(painted(still, Theme::of(self)));
        self.setNeedsDisplay(true);
    }
}

/// Where all of it is, in the middle, when one sees so much of it.
pub fn whole(seen: NSSize) -> NSRect {
    let share = if seen == OPEN { 1.0 } else { SMALLER };
    let size = NSSize::new((OPEN.width + 2.0 * BEYOND) * share, OPEN.height * share);
    area(
        (seen.width - size.width) / 2.0,
        (seen.height - size.height) / 2.0,
        size.width,
        size.height,
    )
}

/// The same edge around a view with pictures in it.
pub fn frame(view: &NSView, theme: Theme) {
    let Some(layer) = view.layer() else { return };
    layer.setCornerRadius(ROUND);
    layer.setMasksToBounds(true);
    layer.setBorderWidth(0.5);
    layer.setBorderColor(Some(&LINE.on(theme.is_dark).CGColor()));
}

fn draw(picture: &NSBitmapImageRep, place: NSRect, is_strong: bool) {
    let shape = |area: NSRect| plate(area, ROUND);
    clipped(&shape(place), || {
        if let Some(context) = NSGraphicsContext::currentContext() {
            context.setImageInterpolation(NSImageInterpolation::High);
        }
        // SAFETY: it needs no hints.
        unsafe {
            picture.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                whole(place.size),
                NSRect::ZERO,
                NSCompositingOperation::SourceOver,
                1.0,
                true,
                None,
            );
        }
    });
    match is_strong {
        true => edged(place, shape),
        false => rim(place, shape, &[LINE, LINE], 0.0, 0.5),
    }
}

/// `None`: this Mac cannot paint it. That can take a while, and shows whatever has changed on the
/// screen until then: who changes more than this asks for it first, and it is kept.
pub fn painted(still: &Still, theme: Theme) -> Option<Retained<NSBitmapImageRep>> {
    let on = Shown {
        width: OPEN.width,
        height: OPEN.height,
        beyond: BEYOND,
        is_dark: theme.is_dark,
        is_strong: theme.is_strong,
        scale: PIXELS,
    };
    let there = LAST.with_borrow_mut(|last| {
        let at = last.iter().position(|(other, how, _)| other == still && *how == on)?;
        let there = last.remove(at);
        last.push(there.clone());
        Some(there.2)
    });
    there.unwrap_or_else(|| {
        let image = still.paint(on);
        let picture = image.map(|image| NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image));
        LAST.with_borrow_mut(|last| {
            last.push((still.clone(), on, picture.clone()));
            if last.len() > KEPT {
                last.remove(0);
            }
        });
        picture
    })
}

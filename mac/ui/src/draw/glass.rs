//! What the windows are made of: the blurred screen, and our glass over it.

use dardo_stage::Blur;
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSBezierPath, NSView, NSWorkspace};
use objc2_foundation::NSRect;
use objc2_quartz_core::kCACornerCurveContinuous;

use super::look::{EDGE, GLASS, RIM, SOLID, Theme};
use super::plates::{draw_plate, edged};
use super::shapes::{blend, fill, plate, rim, within};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Glass {
    /// All of a window, with corners that are so round.
    Window(f64),
    /// A plate in a window, so far from the edges of its view, and with corners that
    /// are so round.
    Plate { edge: f64, round: f64 },
}

define_class!(
    // SAFETY: a view that draws itself under what is in it.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Glass]
    struct Pane;

    impl Pane {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            let whole = self.bounds();
            let is_strong = Theme::of(self).is_strong;
            match *self.ivars() {
                Glass::Window(round) => {
                    let shape = |area: NSRect| plate(area, round);
                    ground(&shape(whole), is_strong);
                    if is_strong {
                        return edged(whole, shape);
                    }
                    rim(whole, shape, &[EDGE, EDGE], 0.0, 0.5);
                    rim(within(whole, 0.5), |area| plate(area, round - 0.5), &RIM, 90.0, 1.0);
                }
                Glass::Plate { edge, round } => draw_plate(within(whole, edge), round, is_strong),
            }
        }
    }
);

fn ground(shape: &NSBezierPath, is_strong: bool) {
    let is_solid = is_strong || NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency();
    match is_solid {
        true => fill(shape, SOLID),
        false => blend(shape, &GLASS, 90.0),
    }
}

impl Pane {
    fn new(glass: Glass, mtm: MainThreadMarker) -> Retained<Pane> {
        let pane = Pane::alloc(mtm).set_ivars(glass);
        // SAFETY: `init` of an NSView.
        unsafe { msg_send![super(pane), init] }
    }
}

/// What a window holds: the glass, and this on it. `round`: its corners, the same
/// on every macOS. None makes those of its own windows as round.
pub fn pane(round: f64, content: &NSView, mtm: MainThreadMarker) -> Retained<NSView> {
    let all = NSView::new(mtm);
    all.setFrameSize(content.frame().size);
    cut(&all, round);
    // The words are beside the blur and not in it, where it would mix their
    // colours with those of the screen.
    let blur = Blur::new(mtm);
    blur.round(round);
    for view in [&*blur.view, &*Pane::new(Glass::Window(round), mtm), content] {
        view.setFrame(all.bounds());
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        all.addSubview(view);
    }
    all
}

/// Nothing in it is seen outside of its corners. macOS draws a shadow and a
/// line around a window in the shape of all that is in it, and the glass of
/// macOS has a faint shadow in its corners while the user is at it: without
/// this, that line is square.
fn cut(all: &NSView, round: f64) {
    all.setWantsLayer(true);
    all.setClipsToBounds(true);
    if let Some(layer) = all.layer() {
        layer.setCornerRadius(round);
        // As those of a `plate`.
        // SAFETY: a constant of QuartzCore.
        layer.setCornerCurve(unsafe { kCACornerCurveContinuous });
    }
}

/// A plate for what stands on one as a whole, and not row by row.
pub fn plate_of(edge: f64, round: f64, mtm: MainThreadMarker) -> Retained<NSView> {
    Pane::new(Glass::Plate { edge, round }, mtm).into_super()
}

//! How something comes, changes or goes to another place while one looks at it. It has its new
//! place at once, and only what one sees takes a while.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSView, NSWorkspace};
use objc2_foundation::{NSArray, NSNumber, NSRect, NSString, ns_string};
use objc2_quartz_core::{
    CAKeyframeAnimation, CALayer, CAMediaTiming, CAMediaTimingFillMode, CAMediaTimingFunction, CATransition,
    kCAFillModeBackwards,
};

/// In seconds: to come, and to become or to go somewhere else.
const COMES: f64 = 0.2;
const CHANGES: f64 = 0.3;
/// Words rise by so much as they come, for so long.
const RISES: [f64; 2] = [6.0, 0.28];

/// Fast away, and softly there.
pub const PACE: [f32; 4] = [0.32, 0.72, 0.0, 1.0];

/// The numbers of a layer that say where it is.
const PLACE: [&str; 4] = ["position.x", "position.y", "bounds.size.width", "bounds.size.height"];

/// Reduce Motion: something may fade then, and goes nowhere.
pub fn is_still() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// It comes where there was something else, or nothing.
pub fn appear(view: &NSView) {
    if let Some(layer) = layer_of(view) {
        play(&layer, "opacity", &[(0.0, 0.0), (COMES, 1.0)], None);
    }
}

/// Words come where there were others.
pub fn follow(view: &NSView) {
    appear(view);
    if let Some(layer) = layer_of(view).filter(|_| !is_still()) {
        let [by, lasts] = RISES;
        let steps = [(0.0, by), (lasts, 0.0)];
        play(&layer, "transform.translation.y", &steps, Some(PACE));
    }
}

/// What is new on it comes over what was there.
pub fn change(view: &NSView) {
    cross(view, CHANGES);
}

/// The same for what goes from one to the next as they choose it.
pub fn pass(view: &NSView) {
    cross(view, COMES);
}

fn cross(view: &NSView, lasts: f64) {
    if let Some(layer) = layer_of(view) {
        let fade = CATransition::animation();
        fade.setDuration(lasts);
        fade.setFillMode(from_its_beginning());
        layer.addAnimation_forKey(&fade, Some(ns_string!("change")));
    }
}

/// It goes from where one sees it now to `to`.
pub fn glide(view: &NSView, to: NSRect) {
    let from = layer_of(view).map(|layer| {
        // SAFETY: it is only read.
        place_of(&unsafe { layer.presentationLayer() }.unwrap_or_else(|| layer.clone()))
    });
    view.setFrame(to);
    if let (Some(layer), Some(from)) = (view.layer(), from) {
        travel(&layer, from, CHANGES);
    }
}

/// Its own: a view that does not ask for one may be painted into that of another.
pub fn layer_of(view: &NSView) -> Option<Retained<CALayer>> {
    view.setWantsLayer(true);
    view.layer()
}

pub fn place_of(layer: &CALayer) -> [f64; 4] {
    let (at, size) = (layer.position(), layer.bounds().size);
    [at.x, at.y, size.width, size.height]
}

/// From there to where it is.
pub fn travel(layer: &CALayer, from: [f64; 4], lasts: f64) {
    for (what, (from, to)) in PLACE.into_iter().zip(from.into_iter().zip(place_of(layer))) {
        if from != to {
            play(layer, what, &[(0.0, from), (lasts, to)], Some(PACE));
        }
    }
}

/// `steps`: when, and what this number of the layer is then.
pub fn play(layer: &CALayer, what: &str, steps: &[(f64, f64)], pace: Option<[f32; 4]>) {
    let what = NSString::from_str(what);
    let lasts = steps.last().map_or(0.0, |(at, _)| *at);
    let numbers = |of: &dyn Fn(&(f64, f64)) -> f64| {
        let all: Vec<_> = steps.iter().map(|step| NSNumber::new_f64(of(step))).collect();
        NSArray::from_retained_slice(&all)
    };
    let plays = CAKeyframeAnimation::animationWithKeyPath(Some(&what));
    let values: Vec<Retained<AnyObject>> = steps
        .iter()
        .map(|(_, value)| NSNumber::new_f64(*value).into())
        .collect();
    // SAFETY: all that it is asked for are numbers.
    unsafe { plays.setValues(Some(&NSArray::from_retained_slice(&values))) };
    plays.setKeyTimes(Some(&numbers(&|(at, _)| at / lasts)));
    if let Some([x1, y1, x2, y2]) = pace {
        let pace = CAMediaTimingFunction::functionWithControlPoints(x1, y1, x2, y2);
        let paces = vec![pace; steps.len() - 1];
        plays.setTimingFunctions(Some(&NSArray::from_retained_slice(&paces)));
    }
    plays.setDuration(lasts);
    plays.setFillMode(from_its_beginning());
    layer.addAnimation_forKey(&plays, Some(&what));
}

/// Should one look a moment before it begins, one sees its beginning, and not its end.
fn from_its_beginning() -> &'static CAMediaTimingFillMode {
    // SAFETY: a constant of Core Animation.
    unsafe { kCAFillModeBackwards }
}

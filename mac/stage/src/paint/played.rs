//! What the window server moves by itself, as it is at a moment: for a film, which
//! no window server shows.

use std::collections::HashMap;
use std::time::Instant;

use objc2::encode::{Encode, Encoding};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSNumber, NSObjectNSKeyValueCoding, NSString};
use objc2_quartz_core::{
    CAAnimation, CABasicAnimation, CAKeyframeAnimation, CALayer, CAMediaTiming, CAMediaTimingFunction,
    kCAAnimationDiscrete,
};

/// By the layer, and by what moves there.
#[derive(Default)]
pub(crate) struct Played(HashMap<(usize, String), Moves>);

struct Moves {
    animation: Retained<CAAnimation>,
    began: Instant,
    /// In seconds, before it begins.
    waits: f64,
    /// What the layer has without it.
    rests: Option<Retained<AnyObject>>,
}

impl Played {
    /// All that is on that layer. `clock`: that of Core Animation, just before
    /// somebody showed what is new at that moment.
    pub fn show(&mut self, layer: &CALayer, clock: f64, now: Instant) {
        for key in layer.animationKeys().iter().flatten() {
            // SAFETY: nobody changes it.
            let Some(animation) = (unsafe { layer.animationForKey(&key) }) else {
                continue;
            };
            let Some(what) = path(&animation) else { continue };
            let place = (std::ptr::from_ref(layer) as usize, key.to_string());
            let there = self.0.get(&place);
            if there.is_none_or(|there| !std::ptr::eq(&*there.animation, &*animation)) {
                let begins = animation.beginTime();
                let new = Moves {
                    waits: if begins > 0.0 { (begins - clock).max(0.0) } else { 0.0 },
                    rests: layer.valueForKeyPath(&what),
                    animation,
                    began: now,
                };
                self.0.insert(place.clone(), new);
            }
            let moves = &self.0[&place];
            let passed = now.saturating_duration_since(moves.began).as_secs_f64() - moves.waits;
            let value = match value(&moves.animation, passed, moves.rests.as_deref()) {
                Some(value) => Some(NSNumber::new_f64(value).into()),
                None => moves.rests.clone(),
            };
            // SAFETY: every movement here is of a number that the layer has.
            unsafe { layer.setValue_forKeyPath(value.as_deref(), &what) };
        }
        // SAFETY: nobody else changes the layers of a film.
        let (parts, mask) = unsafe { (layer.sublayers(), layer.mask()) };
        for part in parts.iter().flatten().chain(mask) {
            self.show(&part, clock, now);
        }
    }
}

fn path(animation: &CAAnimation) -> Option<Retained<NSString>> {
    let basic = animation
        .downcast_ref::<CABasicAnimation>()
        .map(|moves| moves.keyPath());
    let path = basic.or_else(|| {
        animation
            .downcast_ref::<CAKeyframeAnimation>()
            .map(|moves| moves.keyPath())
    });
    path.flatten()
}

/// So many seconds after it began. `None`: as it is without it.
fn value(animation: &CAAnimation, passed: f64, rests: Option<&AnyObject>) -> Option<f64> {
    let lasts = animation.duration();
    let ways = passed / lasts;
    if passed < 0.0 {
        return None;
    }
    if let Some(moves) = animation.downcast_ref::<CABasicAnimation>() {
        let times = f64::from(moves.repeatCount().max(1.0)) * if moves.autoreverses() { 2.0 } else { 1.0 };
        if ways >= times {
            return None;
        }
        let number =
            |value: Option<&AnyObject>| value.and_then(|value| Some(value.downcast_ref::<NSNumber>()?.doubleValue()));
        let (from, to) = (moves.fromValue(), moves.toValue());
        let (from, to) = (number(from.as_deref().or(rests))?, number(to.as_deref().or(rests))?);
        let share = match moves.autoreverses() && ways as u64 % 2 == 1 {
            true => 1.0 - ways.fract(),
            false => ways.fract(),
        };
        let share = moves.timingFunction().map_or(share, |pace| paced(&pace, share));
        return Some(from + (to - from) * share);
    }
    let moves = animation.downcast_ref::<CAKeyframeAnimation>()?;
    if ways >= 1.0 {
        return None;
    }
    let numbers = |all: Option<Retained<objc2_foundation::NSArray>>| -> Vec<f64> {
        let all = all
            .iter()
            .flat_map(|all| all.iter())
            .collect::<Vec<Retained<AnyObject>>>();
        all.iter()
            .filter_map(|one| Some(one.downcast_ref::<NSNumber>()?.doubleValue()))
            .collect()
    };
    let values = numbers(moves.values());
    let times: Vec<f64> = moves
        .keyTimes()
        .iter()
        .flat_map(|all| all.iter())
        .map(|time| time.doubleValue())
        .collect();
    let n = times.iter().rposition(|time| *time <= ways)?;
    // SAFETY: a constant of Core Animation.
    if *moves.calculationMode() == *unsafe { kCAAnimationDiscrete } {
        return values.get(n).copied();
    }
    let (from, to) = (*values.get(n)?, *values.get(n + 1)?);
    Some(from + (to - from) * (ways - times[n]) / (times[n + 1] - times[n]))
}

/// Room for two numbers. Objective-C hands it on as a pointer, and calls it an array.
#[repr(transparent)]
struct Two(*mut f32);

// SAFETY: that is what the runtime says of it.
unsafe impl Encode for Two {
    const ENCODING: Encoding = Encoding::Array(2, &Encoding::Float);
}

/// How far it is when so much of its time is over.
fn paced(pace: &CAMediaTimingFunction, share: f64) -> f64 {
    let [by, then] = [1usize, 2].map(|n| {
        let mut place = [0f32; 2];
        // SAFETY: it writes two numbers there.
        let () = unsafe { msg_send![pace, getControlPointAtIndex: n, values: Two(place.as_mut_ptr())] };
        place.map(f64::from)
    });
    let curve = |a: f64, b: f64, t: f64| {
        let left = 1.0 - t;
        3.0 * left * left * t * a + 3.0 * left * t * t * b + t * t * t
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if curve(by[0], then[0], middle) < share {
            low = middle
        } else {
            high = middle
        }
    }
    curve(by[1], then[1], (low + high) / 2.0)
}

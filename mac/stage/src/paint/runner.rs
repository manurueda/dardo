//! The small dart while it crosses something off, with the light behind it.

use std::time::Instant;

use objc2::rc::Retained;
use objc2_quartz_core::CALayer;

use super::canvas::Canvas;
use super::entry::SIGN;
use super::parts::sign;
use super::place::{point, posed, rect};
use super::ribbon::Ribbon;
use crate::colour::Colour;
use crate::crossing::Crossing;
use crate::geometry::Size;

/// Half of how wide the light behind it is.
const WIDE: f64 = 2.5;

pub(crate) struct Runner {
    pub layer: Retained<CALayer>,
    dart: Retained<CALayer>,
    ribbon: Ribbon,
}

impl Runner {
    /// `pen`: its colours. `light`: those that it leaves behind, from there on.
    pub fn new(canvas: Canvas, pen: [Colour; 4], light: [Colour; 4]) -> Runner {
        let layer = canvas.group();
        let ribbon = Ribbon::of(canvas, light, WIDE);
        let dart = canvas.group();
        let area = Size::new(SIGN.w, SIGN.h).at(0.0, 0.0);
        dart.setBounds(rect(area));
        dart.addSublayer(&sign(canvas, area, pen));
        dart.setHidden(true);
        layer.addSublayer(&ribbon.layer);
        layer.addSublayer(&dart);
        Runner { layer, dart, ribbon }
    }

    /// Returns whether it is still on its way.
    pub fn show(&self, crossing: Option<&Crossing>, now: Instant) -> bool {
        let there = crossing.and_then(|crossing| crossing.at(now));
        self.dart.setHidden(there.is_none());
        if let Some(there) = there {
            self.dart.setPosition(point(there.middle));
            self.dart.setAffineTransform(posed(there.turn, 1.0));
            self.dart.setOpacity(there.seen as f32);
            self.ribbon.layer.setOpacity(there.seen as f32);
        }
        // Where it goes out of sight its light goes with it.
        let stays = crossing.filter(|crossing| there.is_some() || crossing.next.is_some());
        self.ribbon
            .show(&stays.map(|crossing| crossing.trail(now)).unwrap_or_default());
        crossing.is_some_and(|crossing| !crossing.is_over(now))
    }
}

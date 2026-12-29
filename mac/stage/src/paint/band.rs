//! Glass with round ends for a line of words: the bar of a long request lies on it, and so does what goes on by itself.

use dardo_system::{Point, Rect};
use objc2::rc::Retained;
use objc2_quartz_core::CALayer;

use super::canvas::Canvas;
use super::far::Light;
use super::glass::{Around, Glass, Pane};
use super::place::{grown, point, rect};
use super::words::{Style, Words};
use crate::answer::Run;
use crate::colour::Colour;
use crate::geometry::Size;
use crate::layout::LINE;
use crate::lettering::BODY;

/// From its top to the line of words.
pub(super) const TOP: f64 = (LINE - BODY.pitch) / 2.0;

pub(crate) struct Band {
    pub layer: Retained<CALayer>,
    /// Its shadow and its edge.
    pub around: Around,
    /// All that lies on the glass, and the glass.
    on: Retained<CALayer>,
    glass: Glass,
    /// For what lies on it and ends where it does. The places of that are those of the usual size.
    pub held: Retained<CALayer>,
    canvas: Canvas,
    usual: Size,
    area: Rect,
}

impl Band {
    /// `usual`: how large it is before it grows with what they read.
    pub fn new(canvas: Canvas, usual: Size) -> Band {
        let layer = canvas.group();
        let around = Around::new(canvas);
        layer.addSublayer(&around.layer);
        let on = canvas.group();
        on.setMasksToBounds(true);
        layer.addSublayer(&on);
        let glass = Glass::alone(canvas, canvas.look.glass());
        on.addSublayer(&glass.layer);
        let held = canvas.group();
        held.setAffineTransform(grown(canvas.zoom()));
        on.addSublayer(&held);
        let band = Band {
            layer,
            around,
            on,
            glass,
            held,
            canvas,
            usual,
            area: Rect::default(),
        };
        band.lay();
        band
    }

    /// As large as that from now on, before it grows with what they read. What lies on it stays where one begins to read:
    /// at its left end.
    pub(super) fn fit(&mut self, usual: Size) {
        if self.usual != usual {
            self.usual = usual;
            self.lay();
        }
    }

    fn lay(&self) {
        let size = self.size();
        let (whole, round) = (rect(size.at(0.0, 0.0)), size.h / 2.0);
        self.layer.setBounds(whole);
        self.around.fit(size, round);
        self.on.setFrame(whole);
        self.on.setCornerRadius(round);
        self.glass.fit(size, round);
    }

    /// As large as they want it.
    pub fn size(&self) -> Size {
        self.usual.times(self.canvas.zoom())
    }

    /// A ring on it and a light along its edge, over all else. `ring`: its middle, and how far it is from there to the
    /// middle of its line.
    pub(super) fn light(&self, ring: (Point, f64), is_from_right: bool) -> Light {
        let light = Light::new(self.canvas.zoomed(), self.usual, ring, is_from_right);
        light.layer.setAffineTransform(grown(self.canvas.zoom()));
        self.layer.addSublayer(&light.layer);
        light
    }

    /// There, as large as that, and so much of it.
    pub fn show(&mut self, area: Rect, seen: f64) {
        self.area = area;
        self.layer.setPosition(point(area.center()));
        self.layer.setAffineTransform(grown(area.h / self.size().h));
        self.layer.setOpacity(seen as f32);
    }

    /// Where it is now.
    #[cfg(any(test, feature = "testing"))]
    pub fn area(&self) -> Rect {
        self.area
    }

    /// Where the screen is seen through it.
    pub fn pane(&self) -> Pane {
        Pane {
            area: self.area,
            round: self.area.h / 2.0,
            opacity: f64::from(self.layer.opacity()),
        }
    }
}

/// What it says.
pub(super) fn words(text: &str, ink: Colour) -> Words {
    let run = Run {
        text: text.to_owned(),
        bold: true,
        ..Run::default()
    };
    Words::marked(&[run], Style::Body, ink, ink)
}

//! A capsule that one writes in, and the light around it for as long as one
//! does.

use std::cell::Cell;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSEvent, NSLayoutConstraint, NSView};
use objc2_foundation::{NSEdgeInsets, NSRect};

use super::button::watch;
use super::drawn::around;
use super::look::{FAILS, INK, LINE, PRESSED, TOUCHED, Theme, WELL, lit};
use super::shapes::{capsule, fill, glowing, plate, rim, within};

/// Around the capsule, for its light.
const GLOW: f64 = 6.0;
/// Of the corners of what lies under words.
const ROUND: f64 = 10.0;

/// What one writes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    /// Deeper than what is around it, and with an edge.
    Well,
    /// As a button, among which it stands.
    Button,
    /// Words that stand there like any others: nothing, until the pointer or the keyboard is there.
    Words,
}

pub struct Ivars {
    ground: Ground,
    is_lit: Cell<bool>,
    /// What was in it last did not do.
    is_wrong: Cell<bool>,
    is_near: Cell<bool>,
}

define_class!(
    // SAFETY: a view that draws itself under what is in it.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct Well;

    impl Well {
        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            let area = within(self.bounds(), GLOW);
            let Ivars {
                ground,
                is_lit,
                is_wrong,
                is_near,
            } = self.ivars();
            let shape = |area: NSRect| match ground {
                Ground::Words => plate(area, ROUND),
                Ground::Well | Ground::Button => capsule(area),
            };
            let is_strong = Theme::of(self).is_strong;
            let (shade, line) = match ground {
                _ if is_strong => (WELL, Some(INK)),
                Ground::Well => (WELL, Some(LINE)),
                Ground::Button => (PRESSED[0], None),
                Ground::Words if is_near.get() || is_lit.get() => (TOUCHED, None),
                Ground::Words => return,
            };
            if is_wrong.get() {
                fill(&shape(area), shade);
                return rim(area, shape, &[FAILS, FAILS], 0.0, 1.5);
            }
            if is_lit.get() {
                glowing(lit()[1].faded(0.55), GLOW, 0.0, || rim(area, shape, &lit(), 0.0, 1.5));
                return fill(&shape(area), shade);
            }
            fill(&shape(area), shade);
            if let Some(line) = line {
                rim(area, shape, &[line, line], 0.0, 1.0);
            }
        }

        #[unsafe(method(mouseEntered:))]
        fn comes_near(&self, _: &NSEvent) {
            self.is_near(true);
        }

        #[unsafe(method(mouseExited:))]
        fn goes_away(&self, _: &NSEvent) {
            self.is_near(false);
        }

        #[unsafe(method(alignmentRectInsets))]
        fn insets(&self) -> NSEdgeInsets {
            around(GLOW)
        }
    }
);

impl Well {
    pub fn new(ground: Ground, mtm: MainThreadMarker) -> Retained<Well> {
        let well = Well::alloc(mtm).set_ivars(Ivars {
            ground,
            is_lit: Cell::new(false),
            is_wrong: Cell::new(false),
            is_near: Cell::new(false),
        });
        // SAFETY: `init` of an NSView.
        let well: Retained<Well> = unsafe { msg_send![super(well), init] };
        if ground == Ground::Words {
            watch(&well);
        }
        well
    }

    fn is_near(&self, is_near: bool) {
        self.ivars().is_near.set(is_near);
        self.setNeedsDisplay(true);
    }

    /// It is as high as these are, and holds them so far from its sides, from its top and from its bottom.
    pub fn hold_words(&self, view: &NSView, [side, above]: [f64; 2]) {
        self.addSubview(view);
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        let begins = view.leadingAnchor();
        let ends = view.trailingAnchor();
        let constraints = [
            begins.constraintEqualToAnchor_constant(&self.leadingAnchor(), side),
            ends.constraintEqualToAnchor_constant(&self.trailingAnchor(), -side),
            view.topAnchor()
                .constraintEqualToAnchor_constant(&self.topAnchor(), above),
            view.bottomAnchor()
                .constraintEqualToAnchor_constant(&self.bottomAnchor(), -above),
        ];
        constraints.iter().for_each(|constraint| constraint.setActive(true));
    }

    /// It holds this, so far from its ends and in the middle of its height.
    pub fn hold(&self, view: &NSView, [left, right]: [f64; 2], height: f64) {
        self.addSubview(view);
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        let constraints = [
            view.leadingAnchor()
                .constraintEqualToAnchor_constant(&self.leadingAnchor(), left),
            view.trailingAnchor()
                .constraintEqualToAnchor_constant(&self.trailingAnchor(), -right),
            view.centerYAnchor().constraintEqualToAnchor(&self.centerYAnchor()),
            self.heightAnchor().constraintEqualToConstant(height),
        ];
        constraints.iter().for_each(|constraint| constraint.setActive(true));
    }

    /// And this too, so far from its beginning.
    pub fn begin_with(&self, view: &NSView, left: f64) {
        self.addSubview(view);
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        let begins = view.leadingAnchor();
        let begins = begins.constraintEqualToAnchor_constant(&self.leadingAnchor(), left);
        begins.setActive(true);
        let middle = view.centerYAnchor();
        middle.constraintEqualToAnchor(&self.centerYAnchor()).setActive(true);
    }

    /// One reads what is in it from another side now. AppKit looks at that when a constraint
    /// begins to hold, and never again.
    pub fn place(&self) {
        let all = self.constraints();
        NSLayoutConstraint::deactivateConstraints(&all);
        NSLayoutConstraint::activateConstraints(&all);
    }

    pub fn is_wrong(&self, is_wrong: bool) {
        if self.ivars().is_wrong.replace(is_wrong) != is_wrong {
            self.setNeedsDisplay(true);
        }
    }

    pub fn light(&self, is_lit: bool) {
        self.ivars().is_lit.set(is_lit);
        self.setNeedsDisplay(true);
    }
}

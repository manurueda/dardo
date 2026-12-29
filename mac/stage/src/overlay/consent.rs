//! The card that asks them once whether those who make Dardo may know how it is used, in a window
//! of its own. It hangs from the arrow in the menu bar. The clicks of the user end there, and
//! those of the agent are for what lies under it: nobody else can say yes for them.

use std::time::Instant;

use dardo_system::{Display, Point, Rect};
use objc2::rc::Retained;
use objc2_app_kit::{NSAccessibility, NSAccessibilityGroupRole};
use objc2_foundation::NSString;

use super::button::Button;
use super::list::ROOM;
use super::panel::{Level, Setting, Window};
use super::small::Around;
use super::voice_over::Press;
use super::watching::hear_moves;
use crate::answer::plain;
use crate::blur::Blur;
use crate::brand::NAME;
use crate::consent::Consent;
use crate::geometry::{Size, display_of};
use crate::layout::{TIP, hung};
use crate::life::{Presence, earliest};
use crate::paint::{Consenting, rect};
use crate::press::Target;
use crate::sheet::Sheet;

#[derive(Default)]
pub(super) struct OnConsent {
    shown: Option<Shown>,
    is_there: bool,
    seen: Presence,
    /// The user has the pointer on it.
    is_pointed: bool,
}

struct Shown {
    says: &'static str,
    button: Option<&'static str>,
    hangs: Option<Point>,
    card: Consenting,
    /// Over the check and its words. `None`: there is nothing to press.
    check: Option<Retained<Button>>,
    window: Window,
    /// Of its sheet, on the displays.
    area: Rect,
}

impl OnConsent {
    /// `consent`: what one sees of it in the scene. `near`: where one that hangs from nothing comes up,
    /// on that display. Returns when it looks different the next time by itself.
    pub fn show(
        &mut self,
        consent: Option<&Consent>,
        setting: &Setting,
        (near, around): (Point, &[Around]),
        press: &Press,
        now: Instant,
    ) -> Option<Instant> {
        let is_pointed = self.is_pointed;
        let is_of = |consent: &&Consent| {
            self.shown
                .as_ref()
                .is_some_and(|shown| shown.is_of(consent, is_pointed))
        };
        let new = consent.filter(|consent| !is_of(consent));
        // That one goes when the new one is there.
        let mut _before = None;
        if let Some(new) = new {
            let home = display_of(new.hangs.unwrap_or(near), &setting.displays)?;
            let around = around.iter().find(|around| around.display == home);
            let bar = around.map_or(home.area.y, |around| around.free.y);
            _before = self.shown.replace(Shown::new(setting, new, home, bar, press));
        }
        let shown = self.shown.as_mut()?;
        if let Some(consent) = consent {
            // It is the same check, and VoiceOver stays on it.
            shown.tick(consent.is_on);
        }
        self.is_there = consent.is_some();
        self.seen.be_for(setting.look, self.is_there, now);
        shown.window.fade(self.seen.opacity(now));
        shown.window.show();
        let changes = self.seen.changes(now);
        if !self.is_there && changes.is_none() {
            self.clear();
        }
        earliest([changes, consent.and_then(Consent::until)])
    }

    pub fn clear(&mut self) {
        *self = OnConsent::default();
    }

    /// Whether it matters where the pointer goes.
    pub fn minds_pointer(&self) -> bool {
        self.shown.is_some()
    }

    /// Whether the pointer has come to it now, or left it.
    pub fn feels(&self, pointer: Point) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|shown| shown.area.contains(pointer) != self.is_pointed)
    }

    pub fn is_at(&self, place: Point) -> bool {
        self.is_there && self.shown.as_ref().is_some_and(|shown| shown.area.contains(place))
    }

    /// `pointer`: where the user has it. `None`: Dardo took it there, and its clicks are for the apps.
    pub fn catch(&mut self, pointer: Option<Point>) {
        self.is_pointed = pointer.is_some_and(|place| self.is_at(place));
        if let Some(shown) = &self.shown {
            shown.window.take_clicks(self.is_pointed && shown.button.is_some());
        }
    }
}

impl Shown {
    /// `bar`: where the menu bar of that display ends.
    fn new(setting: &Setting, consent: &Consent, home: Display, bar: f64, press: &Press) -> Shown {
        let (marker, canvas) = (setting.marker, setting.canvas(home));
        let (large, zoom) = (canvas.zoomed(), canvas.zoom());
        let card = Consenting::new(large, consent.says, consent.button);
        let hangs = consent.hangs.map(|at| Point::new(at.x, at.y.max(bar)));
        let size = card.size.times(zoom);
        let (area, tip) = hung(size, TIP.times(zoom), hangs, home.area);
        let place = area.grown(ROOM);
        let view = Sheet::new(marker, Size::new(place.w, place.h));
        if setting.look.is_glass() {
            // Only a round sheet can be blurred, and so its tip is not.
            let blur = Blur::new(marker);
            blur.fit(size.at(ROOM, ROOM), card.round * zoom);
            view.addSubview(&blur.view);
        }
        let on = Sheet::new(marker, Size::new(place.w / zoom, place.h / zoom));
        let from = Point::new(ROOM / zoom, ROOM / zoom);
        let layer = card.layer(tip.map(|tip| tip / zoom));
        layer.setFrame(rect(card.size.at(from.x, from.y)));
        on.show(&layer);
        let put = |button: Retained<Button>, area: Rect| {
            button.setFrame(rect(Rect::new(from.x + area.x, from.y + area.y, area.w, area.h)));
            on.addSubview(&button);
            button
        };
        let check = consent.button.is_some().then(|| {
            let (size, press) = (Size::new(card.ticks.w, card.ticks.h), press.clone());
            let ticks = move |check: &Button| {
                if !press(Target::Check) {
                    check.tick(!check.is_ticked());
                }
            };
            put(Button::check(marker, large, size, consent.says, ticks), card.ticks)
        });
        if let Some((says, area)) = consent.button.zip(card.button) {
            let (size, ink, press) = (Size::new(area.w, area.h), large.look.ink(), press.clone());
            let done = move |_: &Button| {
                press(Target::Done);
            };
            put(Button::over(marker, large, size, ink, says, done), area);
        }
        on.grow(zoom);
        view.addSubview(&on);
        view.setAccessibilityElement(true);
        // SAFETY: a constant of AppKit.
        view.setAccessibilityRole(Some(unsafe { NSAccessibilityGroupRole }));
        let label = consent.button.map_or_else(|| plain(consent.says), |_| NAME.into());
        view.setAccessibilityLabel(Some(&NSString::from_str(&label)));
        hear_moves(&view);
        let shown = Shown {
            says: consent.says,
            button: consent.button,
            hangs: consent.hangs,
            card,
            check,
            window: Window::new(setting, Level::List, &view, place, None),
            area,
        };
        shown.tick(consent.is_on);
        shown
    }

    /// Under the pointer it stays where it is, wherever the arrow goes.
    fn is_of(&self, consent: &Consent, is_pointed: bool) -> bool {
        let is_there = self.hangs == consent.hangs || is_pointed;
        (self.says, self.button) == (consent.says, consent.button) && is_there
    }

    fn tick(&self, is_on: bool) {
        self.card.tick(is_on);
        if let Some(check) = &self.check {
            check.tick(is_on);
        }
    }
}

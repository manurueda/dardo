//! Whether those who make Dardo may know how it is used. They are asked once. The check is
//! empty, and only the button beside a ticked one is a yes.

use std::time::{Duration, Instant};

use dardo_system::Point;

use crate::question::SETTLES;
use crate::stay::Stay;

/// Who has done nothing with it by then has said no.
const LASTS: Duration = Duration::from_secs(60);
/// Who has pressed the check is at it.
const RESTS: Duration = Duration::from_secs(600);
/// Of the thanks.
const THANKS: Duration = Duration::from_millis(5800);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Consent {
    /// Beside the check: what they would say yes to, or the thanks for that.
    pub says: &'static str,
    /// `None`: they have answered.
    pub button: Option<&'static str>,
    pub is_on: bool,
    /// The middle of the lower edge of what it hangs from. `None`: nobody sees that.
    pub hangs: Option<Point>,
    /// When it came up for the first time.
    pub since: Instant,
    /// When it came up the last time, and for how long. `None`: not now.
    up: Option<(Instant, Stay)>,
}

impl Consent {
    /// It is not there before it [comes](Consent::come).
    pub fn new(says: &'static str, button: &'static str, now: Instant) -> Consent {
        Consent {
            says,
            button: Some(button),
            is_on: false,
            hangs: None,
            since: now,
            up: None,
        }
    }

    /// As they left it, with all of its time.
    pub fn come(&mut self, now: Instant) {
        let lasts = if self.is_on { RESTS } else { LASTS };
        self.up.get_or_insert((now, Stay::of(lasts, now)));
    }

    /// Not now.
    pub fn rest(&mut self) {
        self.up = None;
    }

    pub fn tick(&mut self, is_on: bool, now: Instant) {
        self.is_on = is_on;
        if let Some((_, stay)) = &mut self.up {
            stay.last(Some(RESTS), now);
        }
    }

    /// They said yes, and this stands in its place for a moment.
    pub fn thank(self, says: &'static str, now: Instant) -> Consent {
        Consent {
            says,
            button: None,
            is_on: true,
            since: now,
            up: Some((now, Stay::of(THANKS, now))),
            ..self
        }
    }

    /// Whether the pointer is on it now.
    pub fn point(&mut self, is_on: bool, now: Instant) {
        if let Some((_, stay)) = &mut self.up {
            stay.point(is_on, now);
        }
    }

    pub fn is_up(&self, now: Instant) -> bool {
        self.up.is_some_and(|(_, stay)| stay.over(now).is_none())
    }

    /// Nobody did anything with it for as long as it was there.
    pub fn is_over(&self, now: Instant) -> bool {
        self.up.is_some_and(|(_, stay)| stay.over(now).is_some())
    }

    /// When it goes by itself.
    pub fn until(&self) -> Option<Instant> {
        self.up?.1.until()
    }

    /// A click that was already on its way is for something else.
    pub fn takes_press(&self, now: Instant) -> bool {
        let has_settled = |(up, _)| now.saturating_duration_since(up) >= SETTLES;
        self.button.is_some() && self.up.is_some_and(has_settled)
    }
}

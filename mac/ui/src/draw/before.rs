//! What stands before the name of a page: the dart, or the way back from what
//! they have opened there.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSAccessibility, NSView};
use objc2_foundation::{NSRect, NSSize, NSString};

use super::button::Button;
use super::dart;
use super::drawn::Drawn;
use super::faces::{Face, On};
use super::moving::appear;
use super::shapes::{area, within};
use super::target::{Act, Target};
use super::words::Setting;
use crate::page::{Control, Do, Kind, Light, Look, Style};

/// The dart, and the light around it.
const DART: f64 = 18.0;
const GLOW: f64 = 6.0;
/// The ring with the way back in it.
pub const BACK: f64 = 26.0;
/// From the middle of the dart and from that of the ring to the name.
const TO_THE_NAME: [f64; 2] = [19.0, 24.0];

pub struct Before {
    dart: Retained<Drawn>,
    back: Retained<Button>,
    target: Retained<Target>,
}

impl Before {
    pub fn new(act: &Act, mtm: MainThreadMarker) -> Before {
        let dart = Drawn::new(NSSize::new(DART, DART), GLOW, mtm);
        dart.show(Box::new(|area| dart::draw(area, DART, Light::Usual)));
        // The name beside it says where one is.
        dart.setAccessibilityElement(false);
        let nothing = Kind::Button {
            title: String::new(),
            sign: None,
            look: Look::Plain,
            press: Do::new(|(), _| {}),
        };
        let target = Target::new(nothing, act.clone(), mtm);
        let back = Button::new(Face::Back, &target, mtm);
        Before { dart, back, target }
    }

    pub fn views(&self) -> [&NSView; 2] {
        [&self.dart, &self.back]
    }

    /// `back`: a button, and `None` where there is nothing to go back to. `begins`: they have just
    /// come to the page.
    pub fn show(&self, back: Option<Control>, begins: bool) {
        let is_other = self.dart.isHidden() != back.is_some();
        self.dart.setHidden(back.is_some());
        self.back.setHidden(back.is_none());
        if is_other && !begins {
            appear(if back.is_some() { &self.back } else { &self.dart });
        }
        let name = back.as_ref().map(|back| NSString::from_str(&back.name));
        self.back.setAccessibilityLabel(name.as_deref());
        if let Some(Control { kind, .. }) = back {
            self.back.show(On::default());
            self.target.does(kind);
        }
    }

    /// Where both are, in the order of `views`. The name of the page begins at `left`, and the
    /// middle of its line is at `middle`: a click on it goes back too.
    pub fn places(&self, name: &str, [left, middle]: [f64; 2]) -> [NSRect; 2] {
        let [dart, back] = TO_THE_NAME.map(|by| left - by);
        let dart = area(dart - DART / 2.0, middle - DART / 2.0, DART, DART);
        let name = Setting::of(Style::Head).width(name);
        let back = area(
            back - BACK / 2.0,
            middle - BACK / 2.0,
            left - back + BACK / 2.0 + name,
            BACK,
        );
        [within(dart, -GLOW), back]
    }
}

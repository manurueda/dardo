//! The colours of the windows and the letters in them.

use std::ptr::NonNull;

use block2::RcBlock;
use dardo_stage::brand::{self, Pair, Tint};
pub use dardo_stage::brand::{KEY, KEY_EDGE, KEY_SHADE};
use dardo_stage::lettering::{BODY, HEADING, Letters, SMALL, TITLE, Weight};
use dardo_stage::shapes::Ink;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceName, NSAppearanceNameAccessibilityHighContrastAqua,
    NSAppearanceNameAccessibilityHighContrastDarkAqua, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColor, NSView,
};
use objc2_foundation::NSArray;

use crate::page::{Light, Style};

/// So much of a colour, in light and in dark.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shade(Pair, [f64; 2]);

pub const INK: Shade = Shade(brand::INK, [1.0; 2]);
pub const PALE: Shade = Shade(brand::PALE_INK, [1.0; 2]);
/// Of what one can say, as on the cards, of the words that do it, and of what is said of something, beside its name.
pub const ANSWER: Shade = Shade(brand::ANSWER, [1.0; 2]);
pub const STRESSED: Shade = Shade(brand::STRESSED, [1.0; 2]);
/// Of words on what is filled with ink.
pub const ON_INK: Shade = Shade(brand::SURFACE, [1.0; 2]);
pub const AMBER: Shade = Shade(brand::AMBER, [1.0; 2]);
pub const FAILS: Shade = Shade(brand::FAILS, [1.0; 2]);
/// Something to press, with the pointer over it, and while it is pressed.
pub const PRESSED: [Shade; 3] = [
    Shade(brand::INK, [0.07, 0.10]),
    Shade(brand::INK, [0.12, 0.17]),
    Shade(brand::INK, [0.18, 0.24]),
];
/// So much ink is left of what cannot be pressed now.
pub const DISABLED: f64 = 0.4;
/// What words and controls lie on together, from its top to its bottom, and the
/// light on its edge.
pub const PLATE: [Shade; 2] = [white([0.62, 0.085]), white([0.38, 0.04])];
pub const PLATE_RIM: [Shade; 3] = [white([1.0, 0.20]), white([0.60, 0.05]), white([0.85, 0.10])];
/// Where one writes, and where something slides.
pub const WELL: Shade = Shade([brand::INK[0], 0x000000], [0.06, 0.26]);
/// What is chosen of several, side by side.
pub const LENS: Shade = Shade([0xFFFFFF; 2], [1.0, 0.19]);
/// Under the one that they look at, in a list, and under the one with the
/// pointer over it.
pub const CHOSEN: Shade = Shade(brand::INK, [0.09, 0.15]);
pub const TOUCHED: Shade = Shade(brand::INK, [0.05, 0.07]);
/// From one row to the next.
pub const LINE: Shade = Shade(brand::INK, [0.10, 0.12]);
/// The light on the edge of glass, from its top to its bottom, as on the cards.
pub const RIM: [Shade; 3] = [white([0.95, 0.36]), white([0.35, 0.08]), white([0.70, 0.18])];
/// Around that, against what is as light.
pub const EDGE: Shade = Shade([0x000000; 2], [0.14, 0.45]);
pub const SHADOW: Shade = Shade([0x000000; 2], [0.16, 0.30]);
/// What moves in a switch and on a slider.
pub const KNOB: Shade = Shade([0xFFFFFF; 2], [1.0; 2]);
/// A key that is lit, and a sign of ours on it: in the dark too.
pub const WHITE: Shade = both(0xFFFFFF);
pub const BLACK: Shade = both(0x000000);
/// The sign of Claude.
pub const CLAUDE: Shade = both(0xD97757);
/// Over the blurred screen, from the top of a window to its bottom, as on the
/// cards.
pub const GLASS: [Shade; 2] = [
    Shade([0xFFFFFF, 0x262834], [0.80, 0.74]),
    Shade([0xF3F4FC, 0x0D0E14], [0.68, 0.74]),
];
/// The same for who wants nothing to shine through.
pub const SOLID: Shade = Shade([0xF0F1F8, 0x17181F], [1.0; 2]);

/// The blue key that invites to look, from its top to its bottom, and with the pointer over it: that is lighter only
/// over its words and under them, for white has to be read there.
pub const INVITES: [Shade; 2] = [both(0x3571FA), both(0x2A62EC)];
pub const INVITES_NEAR: [Shade; 5] = [
    both(0x4F8CFF),
    both(0x326CF5),
    both(0x326CF5),
    both(0x326CF5),
    both(0x4580FF),
];
/// Its side, the light on its edge, and the one around it.
pub const INVITES_SIDE: Shade = both(0x1A3FAE);
pub const INVITES_RIM: [Shade; 2] = [white([0.55; 2]), white([0.10; 2])];
pub const INVITES_GLOW: Shade = Shade([0x2F6AF2; 2], [0.45; 2]);

/// The same on light and on dark.
pub const fn both(colour: u32) -> Shade {
    Shade([colour; 2], [1.0; 2])
}

/// So much light on light, and on dark.
const fn white(share: [f64; 2]) -> Shade {
    Shade([0xFFFFFF; 2], share)
}

pub fn letters(style: Style) -> (Letters, Weight) {
    match style {
        Style::Title => (TITLE, Weight::Strong),
        Style::Head => (HEADING, Weight::Strong),
        Style::Body | Style::Pale => (BODY, Weight::Regular),
        Style::Label => (SMALL, Weight::Regular),
    }
}

pub fn ink(style: Style) -> Shade {
    match style {
        Style::Title | Style::Head | Style::Body => INK,
        Style::Pale | Style::Label => PALE,
    }
}

/// The dart's, from its tip to its tail.
pub fn light(light: Light) -> [Shade; 5] {
    let [on_light, on_dark] = match light {
        Light::Usual | Light::Bright => [brand::DEEP, brand::LIGHT],
        Light::Waits => [brand::WAITS; 2],
        Light::Failed | Light::Offline => [brand::FAILED; 2],
        Light::Off => [brand::OFF; 2],
    };
    std::array::from_fn(|place| {
        // What is nearly white has no edge on white.
        let deep = on_light[if light == Light::Usual { place } else { place.max(1) }];
        Shade([deep, on_dark[place]], [1.0; 2])
    })
}

/// Of a line, a rim and all that is on: it can be on anything.
pub fn lit() -> [Shade; 4] {
    brand::PEN.map(|colour| Shade([colour; 2], [1.0; 2]))
}

/// The one of these that is so far along, from 0 to 1.
pub fn lit_at(share: f64) -> Shade {
    let along = share.clamp(0.0, 1.0) * (brand::PEN.len() - 1) as f64;
    let place = (along as usize).min(brand::PEN.len() - 2);
    let mixed = [16, 8, 0].map(|shift| {
        let part = |colour: u32| f64::from(colour >> shift & 0xFF);
        let (from, to) = (part(brand::PEN[place]), part(brand::PEN[place + 1]));
        ((from + (to - from) * (along - place as f64)).round() as u32) << shift
    });
    both(mixed[0] | mixed[1] | mixed[2])
}

/// One that things over the screen have, too.
pub fn tint((colours, shares): Tint) -> Shade {
    Shade(colours, shares)
}

impl Shade {
    pub fn faded(self, share: f64) -> Shade {
        Shade(self.0, self.1.map(|all| all * share))
    }

    /// It follows the window that it is in.
    pub fn color(self) -> Retained<NSColor> {
        let provider = RcBlock::new(move |appearance: NonNull<NSAppearance>| {
            // SAFETY: AppKit gives one that is there for as long as this call.
            let is_dark = is_dark(unsafe { appearance.as_ref() });
            let color = Retained::autorelease_ptr(self.on(is_dark));
            NonNull::new(color).expect("a colour is there")
        });
        // SAFETY: the block gives back a colour that lives until the caller has it.
        unsafe { NSColor::colorWithName_dynamicProvider(None, &provider) }
    }

    pub fn on(self, is_dark: bool) -> Retained<NSColor> {
        let look = usize::from(is_dark);
        let part = |shift: u32| f64::from(self.0[look] >> shift & 0xFF) / 255.0;
        NSColor::colorWithSRGBRed_green_blue_alpha(part(16), part(8), part(0), self.1[look])
    }
}

impl Ink for Shade {
    fn color(&self) -> Retained<NSColor> {
        Shade::color(*self)
    }
}

/// How the user wants a window to look.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Theme {
    pub is_dark: bool,
    /// Increase Contrast.
    pub is_strong: bool,
}

impl Theme {
    pub fn of(view: &NSView) -> Theme {
        Theme::in_which(&view.effectiveAppearance())
    }

    /// Of what is being drawn, for who knows no view.
    pub fn now() -> Theme {
        Theme::in_which(&NSAppearance::currentDrawingAppearance())
    }

    fn in_which(appearance: &NSAppearance) -> Theme {
        Theme {
            is_dark: is_dark(appearance),
            is_strong: is_strong(appearance),
        }
    }
}

fn is_dark(appearance: &NSAppearance) -> bool {
    // SAFETY: constants of AppKit.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    nearest(appearance, &[light, dark]).is_some_and(|name| &*name == dark)
}

fn is_strong(appearance: &NSAppearance) -> bool {
    // SAFETY: constants of AppKit.
    let (plain, strong) = unsafe {
        (
            [NSAppearanceNameAqua, NSAppearanceNameDarkAqua],
            [
                NSAppearanceNameAccessibilityHighContrastAqua,
                NSAppearanceNameAccessibilityHighContrastDarkAqua,
            ],
        )
    };
    let all = [plain[0], plain[1], strong[0], strong[1]];
    nearest(appearance, &all).is_some_and(|name| strong.iter().any(|one| **one == *name))
}

fn nearest(appearance: &NSAppearance, names: &[&NSAppearanceName]) -> Option<Retained<NSAppearanceName>> {
    appearance.bestMatchFromAppearancesWithNames(&NSArray::from_slice(names))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::invite;

    type Colour = [f64; 3];

    fn plain(rgb: u32) -> Colour {
        [16, 8, 0].map(|shift: u32| f64::from(rgb >> shift & 0xFF) / 255.0)
    }

    /// What one sees of it over `ground`.
    fn over(Shade(colour, share): Shade, look: usize, ground: Colour) -> Colour {
        let (colour, share) = (plain(colour[look]), share[look]);
        std::array::from_fn(|part| colour[part] * share + ground[part] * (1.0 - share))
    }

    /// As the WCAG count it: from 1 to 21, and 4.5 for small letters.
    fn contrast(one: Colour, other: Colour) -> f64 {
        let linear = |part: f64| match part <= 0.04045 {
            true => part / 12.92,
            false => ((part + 0.055) / 1.055).powf(2.4),
        };
        let light =
            |[red, green, blue]: Colour| 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue) + 0.05;
        let (one, other) = (light(one), light(other));
        one.max(other) / one.min(other)
    }

    /// Over all of the line that the words stand on, with the accents of their capitals.
    #[test]
    fn white_can_be_read_on_the_blue_key() {
        let [from, to] = invite::LINE;
        for inks in [&INVITES[..], &INVITES_NEAR] {
            for step in 0..=20 {
                let at = from + (to - from) * f64::from(step) / 20.0;
                let along = at * (inks.len() - 1) as f64;
                let above = along as usize;
                let [one, next] = [inks[above], inks[above + 1]].map(|Shade(colour, _)| plain(colour[0]));
                let blue = std::array::from_fn(|part| one[part] + (next[part] - one[part]) * along.fract());
                let contrast = contrast(plain(0xFFFFFF), blue);
                assert!(contrast >= 4.5, "{at:.2} down: {contrast:.2}");
            }
        }
    }

    #[test]
    fn all_words_can_be_read_over_any_screen() {
        assert!((contrast(plain(0x000000), plain(0xFFFFFF)) - 21.0).abs() < 0.01);
        let [top, bottom] = brand::KEY.map(|(colour, share)| Shade(colour, share));
        for look in [0, 1] {
            // As macOS shows it: that of the cards has been measured.
            for glass in brand::GLASS[look] {
                let window = plain(glass);
                for plate in PLATE {
                    let plate = over(plate, look, window);
                    for (what, words, ground, least) in [
                        ("words on the window", INK, window, 4.5),
                        ("small ones on the window", PALE, window, 4.5),
                        ("words on a plate", INK, plate, 4.5),
                        ("small ones on a plate", PALE, plate, 3.5),
                        ("what one can say", ANSWER, plate, 4.5),
                        ("the sign on a key", INK, over(top, look, plate), 3.0),
                        ("the name on a key", INK, over(bottom, look, plate), 4.0),
                        ("words on a button", INK, over(PRESSED[0], look, plate), 4.5),
                        ("words in a well", INK, over(WELL, look, plate), 4.5),
                        ("words in a lens", INK, over(LENS, look, over(WELL, look, plate)), 4.5),
                        ("the page they look at", INK, over(CHOSEN, look, plate), 4.5),
                        ("the one under the pointer", INK, over(TOUCHED, look, plate), 4.5),
                        ("words on the first button", ON_INK, over(INK, look, plate), 4.5),
                    ] {
                        let contrast = contrast(over(words, look, ground), ground);
                        assert!(contrast >= least, "{what}, {look}, over {glass:06X}: {contrast:.2}");
                    }
                }
            }
            let solid = over(SOLID, look, plain(0x000000));
            assert!(
                contrast(over(PALE, look, solid), solid) >= 4.5,
                "small ones, and nothing shines through"
            );
        }
    }
}

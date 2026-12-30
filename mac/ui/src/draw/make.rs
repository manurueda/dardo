//! A view for each kind of control, before it shows anything.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSAccessibility, NSView};
use objc2_foundation::NSSize;

use super::button::Button;
use super::drawn::Drawn;
use super::faces::{Face, HEIGHT};
use super::lesson::LessonView;
use super::listens::Listens;
use super::look::PALE;
use super::menu::Menu;
use super::minds::Minds;
use super::places::Places;
use super::stepper::Stepper;
use super::still::{self, StillView};
use super::tally::TallyView;
use super::target::Target;
use super::ways::Ways;
use super::well::{Ground, Well};
use super::{field, signs, writes};
use crate::page::{Kind, Look, Sign};

/// Around words that one can change: at their sides, and over and under them.
const AROUND: [f64; 2] = [8.0, 4.0];
/// So far they go out of the line that all words of a page begin at.
pub const OUT: f64 = AROUND[0];

/// The dart where the user meets it.
pub const DART: f64 = 56.0;
/// Over and under it.
const LIFT: f64 = 6.0;
/// Of a field with words before it, and of whatever else could have the line.
const FIELD: f64 = 240.0;
/// Of one to look for something, how large the sign in it is, and where its words
/// begin after that.
const SEARCH: f64 = 150.0;
const FIND: f64 = 15.0;
const FOUND: f64 = 31.0;

/// `room`: what there is of the line, when nothing else is on it.
pub fn make(kind: &Kind, room: Option<f64>, target: &Retained<Target>, mtm: MainThreadMarker) -> Retained<NSView> {
    let button = |face: Face| Button::new(face, target, mtm).into_super().into_super().into_super();
    match kind {
        Kind::Button { look, .. } => button(match look {
            Look::Plain => Face::Plain,
            Look::Primary => Face::Primary,
            Look::Quiet => Face::Small,
            Look::Invites => Face::Invites,
        }),
        Kind::Switch { .. } => button(Face::Switch),
        Kind::Play { .. } => button(Face::Play),
        Kind::Field { finds: true, .. } => {
            let field = field::make(false, ProtocolObject::from_ref(&**target), mtm);
            let find = Drawn::new(NSSize::new(FIND, FIND), 0.0, mtm);
            find.show(Box::new(|area| signs::draw(Sign::Find, area, FIND, PALE)));
            // The name of the field says it.
            find.setAccessibilityElement(false);
            // It stands among buttons, or it is what a line is for.
            let (ground, high, before) = match room {
                None => (Ground::Button, HEIGHT, 10.0),
                Some(_) => (Ground::Well, HEIGHT + 2.0, 14.0),
            };
            let well = Well::new(ground, mtm);
            well.hold(&field, [before - 10.0 + FOUND, before], high);
            well.begin_with(&find, before);
            if room.is_none() {
                well.widthAnchor().constraintEqualToConstant(SEARCH).setActive(true);
            }
            well.into_super()
        }
        Kind::Field { is_secret, .. } => {
            let field = field::make(*is_secret, ProtocolObject::from_ref(&**target), mtm);
            let well = Well::new(Ground::Well, mtm);
            well.hold(&field, [14.0, 14.0], HEIGHT + 2.0);
            if room.is_none() {
                well.widthAnchor().constraintEqualToConstant(FIELD).setActive(true);
            }
            well.into_super()
        }
        Kind::Writes { style, lines, .. } => {
            let width = room.unwrap_or(FIELD) - 2.0 * AROUND[0];
            let words = writes::make((*style, *lines), width, ProtocolObject::from_ref(&**target), mtm);
            let well = Well::new(Ground::Words, mtm);
            well.hold_words(&words, AROUND);
            well.into_super()
        }
        Kind::Choice { .. } => {
            let menu = Menu::new(target, mtm);
            menu.into_super().into_super().into_super().into_super()
        }
        Kind::Ways { ways, .. } => Ways::new(ways.len(), room.unwrap_or(FIELD), target, mtm).into_super(),
        Kind::Listens { ways, .. } => Listens::new(ways.len(), room.unwrap_or(FIELD), target, mtm).into_super(),
        Kind::Minds { minds, are_small, .. } => {
            Minds::new(minds.len(), *are_small, room.unwrap_or(FIELD), target, mtm).into_super()
        }
        Kind::Seconds { seconds, .. } => Stepper::new(*seconds, target, mtm).into_super().into_super(),
        Kind::Dart => dart(NSSize::new(DART, DART + 2.0 * LIFT), mtm).into_super(),
        Kind::Phrase(phrase) => {
            let made = Button::new(Face::Phrase, target, mtm);
            if phrase.is_only_read() {
                made.is_only_read();
            }
            made.into_super().into_super().into_super()
        }
        Kind::Still(_) => StillView::new(still::OPEN, room.unwrap_or(still::OPEN.width), mtm).into_super(),
        Kind::Places { places, .. } => Places::new(places.len(), target, mtm).into_super(),
        Kind::Lesson(_) => LessonView::new(mtm).into_super(),
        Kind::Tally(tally) => TallyView::new(tally.service, room.unwrap_or(FIELD), mtm).into_super(),
    }
}

/// With room for its light around it.
pub fn dart(size: NSSize, mtm: MainThreadMarker) -> Retained<Drawn> {
    Drawn::new(size, 0.4 * size.width, mtm)
}

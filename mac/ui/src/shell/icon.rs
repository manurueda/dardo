//! The dart in the menu bar, at its right how much of the user's plan is used, and at its left what goes on by itself.

use std::cell::{Cell, RefCell};

use dardo_app::Status;
use dardo_stage::brand::NAME;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{
    NSAccessibility, NSButton, NSCellImagePosition, NSEventMask, NSImage, NSSquareStatusItemLength, NSStatusBarButton,
    NSStatusItem, NSVariableStatusItemLength, NSWindowOcclusionState,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use super::room::Room;
use crate::draw::{Act, Dart, ICON, RING, Sign, Target, bar_font, icon, is_from_right, with_beside};
use crate::own::Todo;
use crate::page::{Beside, button};
use crate::place::Display;

pub struct Icon {
    /// They are there for as long as somebody holds them.
    item: Retained<NSStatusItem>,
    _target: Retained<Target>,
    button: Retained<NSStatusBarButton>,
    /// What one sees of it now.
    shows: RefCell<Option<(Dart, Option<Beside>)>>,
    room: Cell<Room>,
}

impl Icon {
    pub fn new(item: Retained<NSStatusItem>, act: &Act, mtm: MainThreadMarker) -> Option<Icon> {
        let shown = item.button(mtm)?;
        let click = button(NAME, |own| own.todo.push(Todo::Toggle));
        let target = Target::new(click.kind, act.clone(), mtm);
        // SAFETY: the target has that method, and is held next to the button.
        unsafe {
            shown.setTarget(Some(&target));
            shown.setAction(Some(sel!(act:)));
        }
        shown.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
        put_beside(&shown, "");
        Some(Icon {
            item,
            _target: target,
            button: shown,
            shows: RefCell::default(),
            room: Cell::default(),
        })
    }

    /// `how`: the same in words, for who does not see it. `behind`: what it means that it works behind their windows, for
    /// as long as it does. `used`: what stands at its right, and what that means. `beside`: what goes on by itself, at
    /// its left.
    pub fn show(
        &self,
        status: Status,
        how: &str,
        behind: Option<&str>,
        used: Option<&(String, String)>,
        beside: Option<Beside>,
    ) {
        // Who does not see it has all of it, whatever there is room for.
        let goes_on = beside.as_ref().map(|beside| beside.means.clone());
        let beside = beside.and_then(|beside| self.room.get().fits(beside));
        let (number, means) = used.map_or(("", None), |(number, means)| (&**number, Some(&**means)));
        let length = match (number, &beside) {
            ("", None) => NSSquareStatusItemLength,
            _ => NSVariableStatusItemLength,
        };
        let now = Some((dart(status, behind.is_some()), beside));
        if *self.shows.borrow() != now {
            if let Some((dart, beside)) = &now {
                self.button
                    .setImage(Some(&face(*dart, beside.as_ref(), is_from_right(&self.button))));
            }
            self.shows.replace(now);
        }
        if self.button.title().to_string() != number {
            put_beside(&self.button, number);
        }
        if self.item.length() != length {
            self.item.setLength(length);
        }
        let tip: Vec<&str> = behind.into_iter().chain(goes_on.as_deref()).chain(means).collect();
        let tip = (!tip.is_empty()).then(|| tip.join("\n"));
        if self.button.toolTip().map(|tip| tip.to_string()) != tip {
            self.button
                .setToolTip(tip.as_deref().map(NSString::from_str).as_deref());
        }
        let how = how.to_lowercase();
        let words: Vec<&str> = [NAME, &how].into_iter().chain(tip.as_deref()).collect();
        self.button
            .setAccessibilityLabel(Some(&NSString::from_str(&words.join(", "))));
    }

    /// macOS takes all of it out of the menu bar when some of it has no room there.
    pub fn look_for_room(&self, all: &[Display]) {
        let mut room = self.room.get();
        room.look(self.place(all).is_some());
        self.room.set(room);
    }

    /// Of the dart, and the display where the user can see it. `None`: macOS had no
    /// room for it.
    pub fn place(&self, all: &[Display]) -> Option<(NSRect, Display)> {
        self.part(all, |whole, picture, from_right| match picture {
            Some(picture) => column(whole, parts(picture, from_right)[1]),
            None => whole,
        })
    }

    /// The same of what stands beside it. `None`: nothing does, or nobody can see it.
    pub fn beside(&self, all: &[Display]) -> Option<(NSRect, Display)> {
        let there = self.part(all, |whole, picture, from_right| {
            picture.map_or(NSRect::ZERO, |picture| column(whole, parts(picture, from_right)[0]))
        });
        there.filter(|(beside, _)| self.shows_more() && beside.size.width > 0.0)
    }

    /// And of the first ring there: what opens for it hangs from that.
    pub fn ring(&self, all: &[Display]) -> Option<(NSRect, Display)> {
        let (beside, display) = self.beside(all)?;
        Some((first_ring(beside, is_from_right(&self.button)), display))
    }

    fn shows_more(&self) -> bool {
        self.shows.borrow().as_ref().is_some_and(|(_, beside)| beside.is_some())
    }

    /// On the screen. `which`: of the whole button, by where its picture is in it.
    fn part(
        &self,
        all: &[Display],
        which: impl Fn(NSRect, Option<NSRect>, bool) -> NSRect,
    ) -> Option<(NSRect, Display)> {
        let window = self.button.window()?;
        if !window.occlusionState().contains(NSWindowOcclusionState::Visible) {
            return None;
        }
        let on_screen = |area| window.convertRectToScreen(self.button.convertRect_toView(area, None));
        let whole = self.button.bounds();
        let display = all.iter().find(|display| display.shows(on_screen(whole)))?;
        let picture = self.button.cell().map(|cell| cell.imageRectForBounds(whole));
        Some((on_screen(which(whole, picture, is_from_right(&self.button))), *display))
    }
}

/// The dart, and what stands beside it.
fn face(dart: Dart, beside: Option<&Beside>, is_from_right: bool) -> Retained<NSImage> {
    match beside {
        Some(beside) => with_beside(dart, beside, is_from_right),
        None => icon(dart),
    }
}

/// Of the picture: what stands beside the dart, and the dart at its end.
fn parts(picture: NSRect, is_from_right: bool) -> [NSRect; 2] {
    let wide = (picture.size.width - ICON).max(0.0);
    let part = |left: f64, wide: f64| {
        NSRect::new(
            NSPoint::new(picture.min().x + left, picture.min().y),
            NSSize::new(wide, picture.size.height),
        )
    };
    match is_from_right {
        true => [part(ICON, wide), part(0.0, ICON.min(picture.size.width))],
        false => [part(0.0, wide), part(wide, ICON.min(picture.size.width))],
    }
}

/// `beside`: the rings and their words.
fn first_ring(beside: NSRect, is_from_right: bool) -> NSRect {
    let left = match is_from_right {
        true => beside.max().x - RING,
        false => beside.min().x,
    };
    NSRect::new(
        NSPoint::new(left, beside.min().y),
        NSSize::new(RING, beside.size.height),
    )
}

/// All that one sees of it.
#[cfg(any(test, feature = "testing"))]
pub fn dress(button: &NSButton, status: Status, is_behind: bool, beside: Option<&Beside>, number: &str) {
    button.setImage(Some(&face(dart(status, is_behind), beside, is_from_right(button))));
    put_beside(button, number);
}

/// Nothing stands beside the dart when `number` is empty. It has the letters of the menu
/// bar, and digits of one width: nothing moves when it goes up.
pub fn put_beside(button: &NSButton, number: &str) {
    button.setImagePosition(match number {
        "" => NSCellImagePosition::ImageOnly,
        _ => NSCellImagePosition::ImageLeading,
    });
    button.setFont(Some(&bar_font()));
    button.setTitle(&NSString::from_str(number));
}

/// What hangs from the icon hangs from its dart, however wide the rest is. `picture`: where
/// that is in it.
fn column(whole: NSRect, picture: NSRect) -> NSRect {
    let is_in = whole.min().x <= picture.min().x && picture.max().x <= whole.max().x;
    if !is_in || picture.size.width <= 0.0 {
        return whole;
    }
    NSRect::new(
        NSPoint::new(picture.min().x, whole.min().y),
        NSSize::new(picture.size.width, whole.size.height),
    )
}

fn dart(status: Status, is_behind: bool) -> Dart {
    Dart {
        sign: sign(status),
        is_behind,
    }
}

fn sign(status: Status) -> Sign {
    match status {
        Status::Ready => Sign::Ready,
        Status::Listening => Sign::Hears,
        Status::Thinking | Status::Working => Sign::Works,
        Status::NeedsYou | Status::Broken | Status::Asking => Sign::Waits,
        Status::Offline => Sign::Offline,
        Status::Starting | Status::Paused => Sign::Off,
    }
}

#[cfg(test)]
mod tests {
    use dardo_app::{Talk, View};
    use dardo_protocol::Label;
    use dardo_system::Point;

    use super::*;
    use crate::place::middle;

    #[test]
    fn what_hangs_from_it_hangs_from_the_dart() {
        let area = |x: f64, y: f64, wide: f64, high: f64| NSRect::new(NSPoint::new(x, y), NSSize::new(wide, high));
        let whole = area(0.0, 0.0, 62.0, 24.0);
        assert_eq!(column(whole, area(5.0, 3.0, 18.0, 18.0)), area(5.0, 0.0, 18.0, 24.0));
        // AppKit does not say where it is.
        for unknown in [NSRect::ZERO, area(50.0, 3.0, 18.0, 18.0), area(-4.0, 3.0, 18.0, 18.0)] {
            assert_eq!(column(whole, unknown), whole);
        }
    }

    #[test]
    fn the_dart_is_at_the_end_of_the_picture_from_where_one_reads() {
        let area = |x: f64, wide: f64| NSRect::new(NSPoint::new(x, 3.0), NSSize::new(wide, 22.0));
        assert_eq!(parts(area(5.0, 118.0), false), [area(5.0, 100.0), area(105.0, 18.0)]);
        assert_eq!(parts(area(5.0, 118.0), true), [area(23.0, 100.0), area(5.0, 18.0)]);
        assert_eq!(
            parts(area(5.0, 18.0), false),
            [area(5.0, 0.0), area(5.0, 18.0)],
            "nothing goes on"
        );
    }

    #[test]
    fn what_opens_for_what_repeats_hangs_from_its_first_ring() {
        let area = |x: f64, wide: f64| NSRect::new(NSPoint::new(x, 931.0), NSSize::new(wide, 24.0));
        let beside = area(900.0, 100.0);
        assert_eq!(first_ring(beside, false), area(900.0, RING));
        assert_eq!(first_ring(beside, true), area(1000.0 - RING, RING));
        // What begins goes to the middle of it, as the stage counts: from the top.
        let screen = NSRect::new(NSPoint::ZERO, NSSize::new(1512.0, 955.0));
        let display = Display {
            frame: screen,
            visible: screen,
            notch: None,
        };
        let there = middle(first_ring(beside, false), &[display]);
        assert_eq!(there, Some(Point::new(900.0 + RING / 2.0, 12.0)));
    }

    #[test]
    fn it_says_how_things_are() {
        let live = Talk::Live {
            with: "Gemini".into(),
            fps: None,
        };
        let on_a_call = Talk::Waits("Zoom uses the microphone".into());
        for (doing, talk, says) in [
            (Label::Listening, Talk::Off, Sign::Ready),
            (Label::Listening, on_a_call, Sign::Ready),
            (Label::Listening, Talk::Held, Sign::Hears),
            (Label::Paused, live, Sign::Hears),
            (Label::Thinking, Talk::Off, Sign::Works),
            (Label::Working, Talk::Off, Sign::Works),
            (Label::Asking, Talk::Off, Sign::Waits),
            (Label::Paused, Talk::Off, Sign::Off),
        ] {
            let doing = Some(doing);
            let view = View {
                doing,
                talk,
                ..View::default()
            };
            assert_eq!(sign(view.status()), says, "{doing:?}");
        }
        assert_eq!(sign(Status::NeedsYou), Sign::Waits);
        assert_eq!(sign(Status::Offline), Sign::Offline);
        assert_eq!(sign(View::default().status()), Sign::Off, "it starts");
    }
}

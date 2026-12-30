//! What is in a view.

use objc2::DowncastTarget;
use objc2::rc::Retained;
use objc2_app_kit::{NSAccessibility, NSColor, NSView};
use objc2_foundation::{NSPoint, NSRect, NSString};

/// Itself too.
pub fn each(view: &NSView, tell: &mut dyn FnMut(&NSView)) {
    tell(view);
    view.subviews().iter().for_each(|view| each(&view, tell));
}

pub fn all(view: &NSView) -> Vec<Retained<NSView>> {
    let mut all = vec![];
    each(view, &mut |view| all.push(view.into()));
    all
}

pub fn is_named(view: &NSView, name: &str) -> bool {
    view.accessibilityLabel().is_some_and(|label| label.to_string() == name)
}

pub fn has(view: &NSView, name: &str) -> bool {
    all(view).iter().any(|view| is_named(view, name))
}

/// The one of that kind that is spoken of with this name.
pub fn named<T: DowncastTarget>(view: &NSView, name: &str) -> Retained<T> {
    let named = all(view).into_iter().filter(|view| is_named(view, name));
    let mut found = named.filter_map(|view| view.downcast::<T>().ok());
    found.next().unwrap_or_else(|| panic!("no {name:?}"))
}

/// What one hears of a text.
pub fn words(view: &NSView) -> Option<String> {
    let value = view.accessibilityValue()?.downcast::<NSString>().ok()?;
    Some(value.to_string())
}

/// The one that has these words, and is not one to press.
pub fn saying(view: &NSView, words: &str) -> Retained<NSView> {
    let said = all(view)
        .into_iter()
        .find(|view| self::words(view).as_deref() == Some(words));
    said.unwrap_or_else(|| panic!("nothing says {words:?}"))
}

/// From where to where it has ink, from the left of the window.
pub fn across(view: &NSView) -> [f64; 2] {
    let area = view.bounds();
    let picture = view.bitmapImageRepForCachingDisplayInRect(area).expect("it has a size");
    view.cacheDisplayInRect_toBitmapImageRep(area, &picture);
    let (columns, lines) = (picture.pixelsWide(), picture.pixelsHigh());
    let has_ink = |column: &isize| {
        let colors = (0..lines).filter_map(|line| picture.colorAtX_y(*column, line));
        colors.into_iter().any(|color| color.alphaComponent() > 0.5)
    };
    let first = (0..columns).find(has_ink).expect("it draws something");
    let last = (first..columns).rev().find(has_ink).unwrap_or(first);
    [first, last + 1].map(|column| {
        let there = NSPoint::new(column as f64 / columns as f64 * area.size.width, 0.0);
        view.convertPoint_toView(there, None).x
    })
}

/// How far to the right in the window it has ink.
pub fn ends(view: &NSView) -> f64 {
    across(view)[1]
}

/// The most ink that there is in a part of it, from 0 to 1.
pub fn ink(view: &NSView, part: NSRect) -> f64 {
    most(view, part, NSColor::alphaComponent)
}

/// How light it is where it is lightest in a part of it. All that it shows there is gray.
pub fn lightest(view: &NSView, part: NSRect) -> f64 {
    most(view, part, NSColor::redComponent)
}

fn most(view: &NSView, part: NSRect, of: fn(&NSColor) -> f64) -> f64 {
    let picture = view.bitmapImageRepForCachingDisplayInRect(part).expect("it has a size");
    view.cacheDisplayInRect_toBitmapImageRep(part, &picture);
    let (columns, lines) = (picture.pixelsWide(), picture.pixelsHigh());
    let places = (0..columns).flat_map(|column| (0..lines).map(move |line| (column, line)));
    let colors = places.filter_map(|(column, line)| picture.colorAtX_y(column, line));
    colors.map(|color| of(&color)).fold(0.0, f64::max)
}

/// How light it is at a place. All that it shows is gray.
pub fn light(view: &NSView, place: [f64; 2]) -> f64 {
    colour(view, place)[0]
}

/// Its red, green and blue at a place, which is a share of its width and one of its height.
pub fn colour(view: &NSView, [across, down]: [f64; 2]) -> [f64; 3] {
    let area = view.bounds();
    let picture = view.bitmapImageRepForCachingDisplayInRect(area).expect("it has a size");
    view.cacheDisplayInRect_toBitmapImageRep(area, &picture);
    let at = |share: f64, pixels: isize| (share * pixels as f64) as isize;
    let color = picture.colorAtX_y(at(across, picture.pixelsWide()), at(down, picture.pixelsHigh()));
    let color = color.expect("a place in it");
    [color.redComponent(), color.greenComponent(), color.blueComponent()]
}

/// The first one of that kind.
pub fn first<T: DowncastTarget>(view: &NSView) -> Retained<T> {
    let mut found = all(view).into_iter().filter_map(|view| view.downcast::<T>().ok());
    found.next().expect("one of that kind")
}

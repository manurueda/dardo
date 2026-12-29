//! What is for the eyes and the ears of the user alone, such as the address of their account: the
//! model reads nothing of it, and its place is black in the pictures.

use dardo_system::PRIVATE_ID;
use objc2::rc::Retained;
use objc2_app_kit::{NSAccessibility, NSScrollView, NSView, NSWindow};
use objc2_foundation::{NSRect, NSString};

use super::shapes::within;

/// So much around it is black too: a window that opens or closes may not have its size yet.
const AROUND: f64 = 8.0;

pub fn keep_private(view: &NSView) {
    view.setAccessibilityIdentifier(Some(&NSString::from_str(PRIVATE_ID)));
}

/// The same place can have something private at one time and something else later.
pub fn for_all_eyes(view: &NSView, is_it: bool) {
    match is_it {
        true => view.setAccessibilityIdentifier(None),
        false => keep_private(view),
    }
}

/// Where on the screen a window has that.
pub fn private_in(window: &NSWindow) -> Vec<NSRect> {
    let mut all = vec![];
    if let Some(view) = window.contentView() {
        find(&view, &mut all);
    }
    if !all.is_empty() {
        window.layoutIfNeeded();
    }
    let place = |view: &NSView| within(window.convertRectToScreen(seen_at(view)), -AROUND);
    all.iter().map(|view| place(view)).collect()
}

fn find(view: &NSView, all: &mut Vec<Retained<NSView>>) {
    let id = view.accessibilityIdentifier();
    if id.is_some_and(|id| id.to_string() == PRIVATE_ID) {
        all.push(view.into());
    }
    view.subviews().iter().for_each(|part| find(&part, all));
}

/// In its window. What scrolls can have it anywhere a moment later.
fn seen_at(view: &NSView) -> NSRect {
    let scroll = view.enclosingScrollView().filter(|scroll| is_long(scroll));
    let view = scroll.as_deref().map_or(view, |scroll| scroll);
    view.convertRect_toView(view.bounds(), None)
}

/// There is more in it than it has room for.
fn is_long(scroll: &NSScrollView) -> bool {
    let all = scroll.documentView().map_or(0.0, |all| all.frame().size.height);
    all > scroll.contentSize().height
}

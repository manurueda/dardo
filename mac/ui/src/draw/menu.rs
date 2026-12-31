//! One of many, in a menu: AppKit's own, with a face of ours.

use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSColor, NSEvent, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSMenuItem,
    NSPopUpButton, NSView,
};
use objc2_foundation::{
    NSAttributedString, NSEdgeInsets, NSMutableAttributedString, NSRange, NSRect, NSSize, NSString,
};

use super::button::watch;
use super::faces::{Face, On, State};
use super::keys;
use super::look::Theme;
use super::mirror::{draw_as_read, is_from_right};
use super::target::Target;
use super::words::Setting;
use crate::page::{Item, Style};

/// It is as wide as its words, up to here.
const WIDEST: f64 = 260.0;

#[derive(Default)]
pub struct Ivars {
    options: RefCell<Vec<Item>>,
    /// What one sees while none is chosen.
    name: RefCell<String>,
    is_near: Cell<bool>,
}

define_class!(
    // SAFETY: a menu that draws itself. It calls the original of the one other
    // method it changes.
    #[unsafe(super(NSPopUpButton))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct Menu;

    impl Menu {
        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            let state = State {
                is_on: false,
                is_near: self.ivars().is_near.get(),
                is_down: self.isHighlighted(),
                is_enabled: self.isEnabled(),
                theme: Theme::of(self),
            };
            draw_as_read(self, || self.face().draw(self.bounds(), &self.on(), state));
        }

        #[unsafe(method(wantsUpdateLayer))]
        fn draws_no_layer(&self) -> bool {
            false
        }

        #[unsafe(method(intrinsicContentSize))]
        fn size(&self) -> NSSize {
            let on = self.on();
            let NSSize { width, height } = self.face().size(&on);
            NSSize::new(if on.keys.is_some() { width } else { width.min(WIDEST) }, height)
        }

        /// It has no border that would lie around it.
        #[unsafe(method(alignmentRectInsets))]
        fn insets(&self) -> NSEdgeInsets {
            self.face().over()
        }

        #[unsafe(method(focusRingMaskBounds))]
        fn ring(&self) -> NSRect {
            self.bounds()
        }

        #[unsafe(method(drawFocusRingMask))]
        fn draw_ring(&self) {
            self.face().outline(self.bounds()).fill();
        }

        #[unsafe(method(mouseEntered:))]
        fn comes_near(&self, _: &NSEvent) {
            self.is_near(true);
        }

        #[unsafe(method(mouseExited:))]
        fn goes_away(&self, _: &NSEvent) {
            self.is_near(false);
        }

        #[unsafe(method(sendAction:to:))]
        fn send(&self, action: Option<Sel>, target: Option<&AnyObject>) -> bool {
            // It shows another one, which is as wide as it is.
            self.invalidateIntrinsicContentSize();
            self.is_heard();
            // SAFETY: with what it was called with.
            unsafe { msg_send![super(self), sendAction: action, to: target] }
        }
    }
);

impl Menu {
    pub fn new(target: &Target, mtm: MainThreadMarker) -> Retained<Menu> {
        let menu = Menu::alloc(mtm).set_ivars(Ivars::default());
        // SAFETY: `init` of an NSPopUpButton.
        let menu: Retained<Menu> = unsafe { msg_send![super(menu), init] };
        menu.setBordered(false);
        // Of what opens.
        menu.setFont(Some(&font()));
        // SAFETY: whoever has the menu has the target too.
        unsafe {
            menu.setTarget(Some(target));
            menu.setAction(Some(sel!(act:)));
        }
        watch(&menu);
        menu
    }

    /// `chosen`: `None` when it is none of them.
    pub fn show(&self, options: &[Item], chosen: Option<usize>, name: &str) {
        name.clone_into(&mut self.ivars().name.borrow_mut());
        if *self.ivars().options.borrow() != options {
            self.fill(options);
        }
        self.selectItemAtIndex(chosen.map_or(-1, |place| place as isize));
        self.is_heard();
        self.invalidateIntrinsicContentSize();
        NSView::setNeedsDisplay(self, true);
    }

    /// Closed, it says the name alone of what is chosen, as one sees it, and not what is around that in the menu.
    fn is_heard(&self) {
        let options = self.ivars().options.borrow();
        let on = options.get(self.indexOfSelectedItem().try_into().unwrap_or(usize::MAX));
        let words = on.map(|item| NSString::from_str(&item.words));
        // VoiceOver stops at its cell.
        if let Some(cell) = self.cell() {
            // SAFETY: a menu has words for a value.
            unsafe { cell.setAccessibilityValue(words.as_ref().map(|words| &****words)) };
        }
    }

    /// Two options may have the same name, which `addItemWithTitle` of the
    /// button would make one.
    fn fill(&self, options: &[Item]) {
        self.removeAllItems();
        let Some(items) = self.menu() else { return };
        items.setUserInterfaceLayoutDirection(self.userInterfaceLayoutDirection());
        for Item { words, around, keys } in options {
            let item = NSMenuItem::new(self.mtm());
            if let Some(keys) = keys {
                item.setAttributedTitle(Some(&keys::picture(keys, is_from_right(self))));
            }
            if let Some(around) = around {
                item.setAttributedTitle(Some(&within(words, around, &font())));
                item.setAccessibilityLabel(Some(&NSString::from_str(around)));
            }
            // After the picture, which would take their place: they are what
            // one hears.
            item.setTitle(&NSString::from_str(words));
            items.addItem(&item);
        }
        options.clone_into(&mut self.ivars().options.borrow_mut());
    }

    /// One reads it from the other side now.
    pub fn fill_again(&self) {
        let options = self.ivars().options.borrow().clone();
        let chosen = self.indexOfSelectedItem();
        self.fill(&options);
        self.selectItemAtIndex(chosen);
    }

    fn face(&self) -> Face {
        let has_keys = self.ivars().options.borrow().iter().any(|option| option.keys.is_some());
        if has_keys { Face::Keys } else { Face::Choice }
    }

    /// What is chosen.
    fn on(&self) -> On {
        let options = self.ivars().options.borrow();
        // None is no place in any list.
        let place = self.indexOfSelectedItem().try_into().unwrap_or(usize::MAX);
        let of_none = || self.ivars().name.borrow().clone().into();
        let Item { words, keys, .. } = options.get(place).cloned().unwrap_or_else(of_none);
        let (words, keys) = match keys {
            Some(press) if !keys::fit(&press) => (press.short, None),
            keys => (words, keys),
        };
        On {
            words,
            keys,
            ..On::default()
        }
    }

    fn is_near(&self, is_near: bool) {
        self.ivars().is_near.set(is_near);
        NSView::setNeedsDisplay(self, true);
    }
}

/// Of what opens.
fn font() -> Retained<NSFont> {
    Setting::of(Style::Body).font()
}

/// `words`, and what is around them is paler.
fn within(words: &str, around: &str, font: &NSFont) -> Retained<NSAttributedString> {
    let set = NSMutableAttributedString::from_nsstring(&NSString::from_str(around));
    let long = |words: &str| words.encode_utf16().count();
    let (before, after) = around.split_once(words).unwrap_or((around, ""));
    let (from, to) = (long(before), long(around) - long(after));
    let paler = NSColor::secondaryLabelColor();
    // SAFETY: each has the value that AppKit wants for it.
    unsafe {
        set.addAttribute_value_range(NSFontAttributeName, font, NSRange::new(0, set.length()));
        for part in [NSRange::new(0, from), NSRange::new(to, long(after))] {
            set.addAttribute_value_range(NSForegroundColorAttributeName, &paler, part);
        }
    }
    set.into_super()
}

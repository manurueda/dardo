//! A place to write in: AppKit's own, with nothing around it.

use dardo_stage::{letters_as_they_are, spoken};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSColor, NSFocusRingType, NSMutableParagraphStyle, NSParagraphStyleAttributeName,
    NSSecureTextField, NSTextAlignment, NSTextField, NSTextFieldDelegate, NSTextView, NSView,
};
use objc2_foundation::{
    NSAttributedString, NSMutableAttributedString, NSNotification, NSPoint, NSRange, NSRect, NSSize, NSString,
};

use super::look::{INK, PALE, Theme, lit};
use super::mirror::is_from_right;
use super::pictured::pictured;
use super::well::Well;
use super::words::Setting;
use crate::page::Style;

define_class!(
    /// It lights the well that it is in while it has the keyboard.
    // SAFETY: it calls the original of all methods it changes.
    #[unsafe(super(NSTextField))]
    #[thread_kind = MainThreadOnly]
    struct Field;

    impl Field {
        #[unsafe(method(becomeFirstResponder))]
        fn is_written_in(&self) -> bool {
            // SAFETY: with what it was called with.
            let is: bool = unsafe { msg_send![super(self), becomeFirstResponder] };
            light(self, is);
            is
        }

        #[unsafe(method(textDidEndEditing:))]
        fn is_left(&self, news: &NSNotification) {
            // SAFETY: with what it was called with.
            let () = unsafe { msg_send![super(self), textDidEndEditing: news] };
            light(self, false);
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, dirty: NSRect) {
            letters_as_they_are();
            // SAFETY: with what it was called with.
            unsafe { msg_send![super(self), drawRect: dirty] }
        }
    }
);

define_class!(
    /// The same for a key. One sees dots, and macOS lets no other program read what is typed.
    // SAFETY: it calls the original of all methods it changes.
    #[unsafe(super(NSSecureTextField))]
    #[thread_kind = MainThreadOnly]
    struct Secret;

    impl Secret {
        #[unsafe(method(becomeFirstResponder))]
        fn is_written_in(&self) -> bool {
            // SAFETY: with what it was called with.
            let is: bool = unsafe { msg_send![super(self), becomeFirstResponder] };
            light(self, is);
            is
        }

        #[unsafe(method(textDidEndEditing:))]
        fn is_left(&self, news: &NSNotification) {
            // SAFETY: with what it was called with.
            let () = unsafe { msg_send![super(self), textDidEndEditing: news] };
            light(self, false);
        }
    }
);

define_class!(
    /// Whoever writes in a field of a window writes in this, over the field.
    // SAFETY: it calls the original of the method it changes, and says another
    // colour.
    #[unsafe(super(NSTextView))]
    #[thread_kind = MainThreadOnly]
    struct Editor;

    impl Editor {
        #[unsafe(method(drawRect:))]
        fn draw(&self, dirty: NSRect) {
            letters_as_they_are();
            // SAFETY: with what it was called with.
            unsafe { msg_send![super(self), drawRect: dirty] }
        }

        #[unsafe(method_id(insertionPointColor))]
        fn caret(&self) -> Retained<NSColor> {
            lit()[1].color()
        }
    }
);

/// For all fields of a window.
pub fn editor(mtm: MainThreadMarker) -> Retained<NSTextView> {
    // SAFETY: `init` of an NSTextView.
    let editor: Retained<Editor> = unsafe { msg_send![Editor::alloc(mtm), init] };
    editor.setFieldEditor(true);
    editor.into_super()
}

pub fn light(field: &NSView, is_lit: bool) {
    // SAFETY: nobody takes them away while this looks at them.
    let mut around = unsafe { field.superview() };
    while let Some(view) = around {
        if let Some(well) = view.downcast_ref::<Well>() {
            return well.light(is_lit);
        }
        // SAFETY: as above.
        around = unsafe { view.superview() };
    }
}

/// `is_secret`: for a key.
pub fn make(
    is_secret: bool,
    tells: &ProtocolObject<dyn NSTextFieldDelegate>,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let field = if is_secret {
        // SAFETY: `init` of an NSTextField.
        let secret: Retained<Secret> = unsafe { msg_send![Secret::alloc(mtm), init] };
        secret.into_super().into_super()
    } else {
        // SAFETY: as above.
        let field: Retained<Field> = unsafe { msg_send![Field::alloc(mtm), init] };
        field.into_super()
    };
    field.setBezeled(false);
    field.setDrawsBackground(false);
    field.setFocusRingType(NSFocusRingType::None);
    let font = setting().font();
    let high = font.ascender() - font.descender();
    field.heightAnchor().constraintEqualToConstant(high).setActive(true);
    field.setTextColor(Some(&INK.color()));
    field.setFont(Some(&font));
    if let Some(cell) = field.cell() {
        cell.setWraps(false);
        cell.setScrollable(true);
        // AppKit's own mode for a single line lifts it out of the middle. But on macOS 26 every other one takes a line for higher
        // than its letters: they stand too low, and what is under the line is cut off.
        cell.setUsesSingleLineMode(cell.cellSize().height > high + 1.0);
    }
    // SAFETY: whoever has the field has whom it tells, too.
    unsafe { field.setDelegate(Some(tells)) };
    begin(&field);
    field
}

/// What is in it begins where one begins to read. AppKit asks for that by itself: what one
/// writes goes by the field, and its hint by what that says of itself.
pub fn begin(field: &NSTextField) {
    // Else AppKit ends the writing with it, leaves the side as it was, and says nothing: the light
    // stays around the field, and nobody can write in it.
    let written = field.currentEditor().map(|_| field.stringValue());
    field.abortEditing();
    field.setAlignment(side(field));
    if let Some(hint) = field.placeholderAttributedString() {
        field.setPlaceholderAttributedString(Some(&at_its_side(&hint, field)));
    }
    if let Some(written) = written {
        field.setStringValue(&written);
        goes_on(field);
    }
}

fn side(field: &NSTextField) -> NSTextAlignment {
    match is_from_right(field) {
        true => NSTextAlignment::Right,
        false => NSTextAlignment::Natural,
    }
}

pub fn at_its_side(hint: &NSAttributedString, field: &NSTextField) -> Retained<NSAttributedString> {
    let style = NSMutableParagraphStyle::new();
    style.setAlignment(side(field));
    let all = NSMutableAttributedString::new();
    all.appendAttributedString(hint);
    // SAFETY: the value is what this name asks for, and the range is all of the text.
    unsafe { all.addAttribute_value_range(NSParagraphStyleAttributeName, &style, NSRange::new(0, all.length())) };
    all.into_super()
}

/// `hint`: there while it is empty.
pub fn show(field: &NSTextField, text: &str, hint: &str) {
    if field.stringValue().to_string() != text {
        field.setStringValue(&NSString::from_str(text));
        if !text.is_empty() {
            goes_on(field);
        }
    }
    field.setPlaceholderAttributedString(Some(&at_its_side(&drawn(hint, setting()), field)));
    field.setAccessibilityPlaceholderValue(Some(&NSString::from_str(&spoken(hint))));
}

/// They did not write what is in it now. They can go on where it ends.
fn goes_on(field: &NSTextField) {
    let Some(window) = field.window() else { return };
    window.makeFirstResponder(Some(field));
    if let Some(editor) = field.currentEditor() {
        editor.setSelectedRange(NSRange::new(editor.string().length(), 0));
    }
}

/// AppKit puts it where the first letter will be, and knows no caps for keys:
/// it is a picture that stands on the line, as high as a line of the letters
/// that come.
pub fn drawn(hint: &str, setting: Setting) -> Retained<NSAttributedString> {
    let font = setting.font();
    let [up, down] = [font.ascender(), -font.descender()];
    let size = NSSize::new(setting.width(hint), up + down);
    let hint = hint.to_owned();
    pictured(size, down, move |area| {
        let text = setting.inked(PALE).text(&hint, f64::from(u16::MAX), Theme::now());
        text.paint(NSPoint::new(area.origin.x, area.origin.y + up - text.base()));
    })
}

fn setting() -> Setting {
    Setting::of(Style::Body)
}

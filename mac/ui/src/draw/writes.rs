//! Words that one can change where they stand. They look like any others until the pointer or the keyboard is there, and
//! grow with what one writes.

use dardo_stage::{letters_as_they_are, spoken};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSAccessibility, NSFocusRingType, NSTextField, NSTextFieldDelegate, NSViewNoIntrinsicMetric};
use objc2_foundation::{NSNotification, NSPoint, NSRect, NSSize, NSString};

use super::field::{at_its_side, begin, drawn, light};
use super::look::INK;
use super::words::Setting;
use crate::page::{Lines, Style};

/// Higher than anybody writes.
const HIGH: f64 = 100_000.0;

define_class!(
    /// It lights what it is in while it has the keyboard. Its lines are this wide.
    // SAFETY: it calls the original of all methods it changes.
    #[unsafe(super(NSTextField))]
    #[thread_kind = MainThreadOnly]
    #[ivars = f64]
    struct Words;

    impl Words {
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

        #[unsafe(method(textDidChange:))]
        fn changes(&self, news: &NSNotification) {
            // SAFETY: with what it was called with.
            let () = unsafe { msg_send![super(self), textDidChange: news] };
            self.invalidateIntrinsicContentSize();
        }

        #[unsafe(method(intrinsicContentSize))]
        fn size(&self) -> NSSize {
            // AppKit leaves a little beside them, and does not count it when it lays them out.
            let beside = self.alignmentRectInsets();
            let wide = *self.ivars() + beside.left + beside.right;
            let room = NSRect::new(NSPoint::ZERO, NSSize::new(wide, HIGH));
            let high = self.cell().map_or(0.0, |cell| cell.cellSizeForBounds(room).height);
            // SAFETY: a constant of AppKit.
            NSSize::new(unsafe { NSViewNoIntrinsicMetric }, high.ceil())
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, dirty: NSRect) {
            letters_as_they_are();
            // SAFETY: with what it was called with.
            unsafe { msg_send![super(self), drawRect: dirty] }
        }
    }
);

/// `width`: of its lines.
pub fn make(
    (style, lines): (Style, Lines),
    width: f64,
    tells: &ProtocolObject<dyn NSTextFieldDelegate>,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let words = Words::alloc(mtm).set_ivars(width);
    // SAFETY: `init` of an NSTextField.
    let field: Retained<Words> = unsafe { msg_send![super(words), init] };
    field.setBezeled(false);
    field.setDrawsBackground(false);
    field.setFocusRingType(NSFocusRingType::None);
    if let Some(cell) = field.cell() {
        cell.setWraps(lines != Lines::One);
        cell.setScrollable(lines == Lines::One);
    }
    field.setTextColor(Some(&INK.color()));
    field.setFont(Some(&Setting::of(style).font()));
    // SAFETY: whoever has the field has whom it tells, too.
    unsafe { field.setDelegate(Some(tells)) };
    begin(&field);
    field.into_super()
}

/// `hint`: there while it is empty.
pub fn show(field: &NSTextField, text: &str, hint: &str, style: Style) {
    if field.stringValue().to_string() != text {
        field.setStringValue(&NSString::from_str(text));
        field.invalidateIntrinsicContentSize();
    }
    let drawn = drawn(hint, Setting::of(style));
    field.setPlaceholderAttributedString(Some(&at_its_side(&drawn, field)));
    field.setAccessibilityPlaceholderValue(Some(&NSString::from_str(&spoken(hint))));
}

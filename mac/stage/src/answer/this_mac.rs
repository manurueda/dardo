//! Foundation reads the marks in a line.

use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_foundation::{
    NSAttributedString, NSAttributedStringMarkdownInterpretedSyntax, NSAttributedStringMarkdownParsingOptions,
    NSInlinePresentationIntent, NSInlinePresentationIntentAttributeName, NSNumber, NSRange, NSString,
};

use super::Run;

pub fn marked(text: &str) -> Vec<Run> {
    // Where the app thinks nobody else throws away what the system leaves.
    autoreleasepool(|_| read(text))
}

fn read(text: &str) -> Vec<Run> {
    let Some(read) = read_marks(text) else {
        return vec![Run {
            text: text.to_owned(),
            ..Run::default()
        }];
    };
    let words = read.string();
    let mut runs: Vec<Run> = Vec::new();
    let mut at = 0;
    while at < words.length() {
        let mut same = NSRange::new(0, 0);
        // SAFETY: the place is inside of the text, and `same` outlives the
        // call. The attribute is a constant of Foundation.
        let marks =
            unsafe { read.attribute_atIndex_effectiveRange(NSInlinePresentationIntentAttributeName, at, &mut same) };
        let marks = marks.and_then(|marks| marks.downcast::<NSNumber>().ok());
        let marks = NSInlinePresentationIntent(marks.map_or(0, |marks| marks.as_usize()));
        let run = Run {
            text: words.substringWithRange(NSRange::new(at, same.end() - at)).to_string(),
            bold: marks.contains(NSInlinePresentationIntent::StronglyEmphasized),
            italic: marks.contains(NSInlinePresentationIntent::Emphasized),
            code: marks.contains(NSInlinePresentationIntent::Code),
        };
        at = same.end();
        match runs.last_mut() {
            // Only something else of it changed, such as where a link leads.
            Some(last) if (last.bold, last.italic, last.code) == (run.bold, run.italic, run.code) => {
                last.text += &run.text;
            }
            _ => runs.push(run),
        }
    }
    runs
}

fn read_marks(text: &str) -> Option<Retained<NSAttributedString>> {
    let options = NSAttributedStringMarkdownParsingOptions::new();
    options.setInterpretedSyntax(NSAttributedStringMarkdownInterpretedSyntax::InlineOnlyPreservingWhitespace);
    NSAttributedString::initWithMarkdownString_options_baseURL_error(
        NSAttributedString::alloc(),
        &NSString::from_str(text),
        Some(&options),
        None,
    )
    .ok()
}

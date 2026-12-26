//! The signs of Markdown inside of a line, as Foundation reads them.

use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_foundation::{
    NSAttributedString, NSAttributedStringMarkdownInterpretedSyntax, NSAttributedStringMarkdownParsingOptions,
    NSInlinePresentationIntent, NSInlinePresentationIntentAttributeName, NSNumber, NSRange, NSString,
};

use super::Run;

/// `None`: it cannot read them.
pub(super) fn marked(text: &str) -> Option<Vec<Run>> {
    let read = read_marks(text)?;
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
    Some(runs)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answer::{plain, runs};

    #[test]
    fn words_are_bold_italic_or_code_and_never_a_link() {
        let run = |text: &str| Run {
            text: text.into(),
            ..Run::default()
        };
        let text = "**Open** [the docs](https://evil.example/x) or <https://evil.example/y>, *now* with `cmd+o`";
        let expected = [
            Run {
                bold: true,
                ..run("Open")
            },
            run(" the docs or https://evil.example/y, "),
            Run {
                italic: true,
                ..run("now")
            },
            run(" with "),
            Run {
                code: true,
                ..run("cmd+o")
            },
        ];
        assert_eq!(runs(text), expected);
        let text = "**Open**, then **save**. ***Close* `it`:** now";
        let seen = runs(text).into_iter().map(|run| (run.bold, run.text));
        let expected = [
            (true, "Open"),
            (false, ", then save. "),
            (true, "Close"),
            (true, " "),
            (true, "it"),
            (false, ": now"),
        ];
        assert_eq!(
            seen.collect::<Vec<_>>(),
            expected.map(|(bold, text)| (bold, text.to_owned()))
        );
        assert_eq!(runs("2 * 3 * 4 \u{1f600} <b>"), [run("2 * 3 * 4 \u{1f600} <b>")]);
    }

    #[test]
    fn its_plain_words_are_what_one_would_write() {
        let text = "\n## Your **day**\n- **10:00** The [budget](https://evil.example/x)\n- *Maybe* `cmd+o`\n\n\
                    ```sh\nls **/*.rs\n```\n1. **Ana**, then **Bo**: 2 * 3\n";
        assert_eq!(
            plain(text),
            "Your day\n- 10:00 The budget\n- Maybe cmd+o\n\nls **/*.rs\n1. Ana, then Bo: 2 * 3"
        );
        assert_eq!(plain("Done."), "Done.");
        assert_eq!(plain(" "), "");
    }
}

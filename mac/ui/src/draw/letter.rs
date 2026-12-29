//! What went out, letter for letter: what each thing is called is pale, and what was said
//! of it is not. A line ends only after a comma.

use dardo_stage::lettering::{CODE, code, written};
use dardo_stage::{letters_as_they_are, upright};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityStaticTextRole, NSAttributedStringNSStringDrawing, NSForegroundColorAttributeName,
    NSMutableParagraphStyle, NSParagraphStyleAttributeName,
};
use objc2_foundation::{NSMutableAttributedString, NSPoint, NSRange, NSSize, NSString};

use super::drawn::Drawn;
use super::look::{ANSWER, PALE, Shade};

/// Between two commas: its pieces, and whether each says something.
type Part = Vec<(String, bool)>;

const MARKS: [char; 6] = [',', ':', '{', '}', '[', ']'];

/// `room`: no line is longer, unless something in it is.
pub fn letter(says: &str, room: f64, mtm: MainThreadMarker) -> Retained<Drawn> {
    // Each sign is as wide.
    let sign = set("0", PALE).size().width;
    let lines = lines(parts(says), (room / sign) as usize);
    let view = Drawn::new(NSSize::new(room, lines.len() as f64 * CODE.pitch), 0.0, mtm);
    view.setAccessibilityElement(true);
    // SAFETY: a constant of AppKit, and words are what a text has.
    unsafe {
        view.setAccessibilityRole(Some(NSAccessibilityStaticTextRole));
        view.setAccessibilityValue(Some(&NSString::from_str(says)));
    }
    view.show(Box::new(move |area| {
        // From the left, whatever one reads the rest of the window in.
        upright(area, || {
            letters_as_they_are();
            for (row, line) in lines.iter().enumerate() {
                let mut at = area.origin;
                at.y += row as f64 * CODE.pitch;
                for (piece, says) in line {
                    set(piece, if *says { ANSWER } else { PALE }).drawAtPoint(at);
                    at = NSPoint::new(at.x + sign * piece.chars().count() as f64, at.y);
                }
            }
        });
    }));
    view
}

/// With its own signs: what else is written gets the quotes of a printed text.
fn set(piece: &str, ink: Shade) -> Retained<NSMutableAttributedString> {
    let words = written(piece, CODE, &code());
    let how = NSMutableParagraphStyle::new();
    how.setMinimumLineHeight(CODE.pitch);
    how.setMaximumLineHeight(CODE.pitch);
    let ink = ink.color();
    // SAFETY: the values are of the kinds that these attributes take.
    unsafe {
        let all = NSRange::new(0, words.length());
        words.addAttribute_value_range(NSParagraphStyleAttributeName, &how, all);
        words.addAttribute_value_range(NSForegroundColorAttributeName, &ink, all);
    }
    words
}

/// With a space after a comma and after a colon, as one reads it.
fn parts(written: &str) -> Vec<Part> {
    let mut parts = vec![Part::new()];
    let mut rest = written;
    while let Some(first) = rest.chars().next() {
        let end = match first {
            '"' => end_of_a_text(rest),
            _ if MARKS.contains(&first) => 1,
            _ => rest.find(MARKS).unwrap_or(rest.len()),
        };
        let (piece, after) = rest.split_at(end);
        let says = !MARKS.contains(&first) && !after.starts_with(':');
        let space = if matches!(first, ',' | ':') { " " } else { "" };
        let part = parts.last_mut().expect("it begins with one");
        part.push((format!("{piece}{space}"), says));
        if first == ',' {
            parts.push(Part::new());
        }
        rest = after;
    }
    parts
}

/// After its second quotation mark that is none of its own.
fn end_of_a_text(rest: &str) -> usize {
    let mut is_escaped = false;
    let end = rest.char_indices().skip(1).find(|(_, sign)| {
        let ends = *sign == '"' && !is_escaped;
        is_escaped = *sign == '\\' && !is_escaped;
        ends
    });
    end.map_or(rest.len(), |(at, _)| at + 1)
}

/// `most`: so many signs have room on one.
fn lines(parts: Vec<Part>, most: usize) -> Vec<Part> {
    let long = |part: &Part| part.iter().map(|(piece, _)| piece.chars().count()).sum::<usize>();
    let mut lines: Vec<Part> = vec![];
    for part in parts {
        match lines.last_mut() {
            // Nobody sees the space at its end.
            Some(line) if long(line) + long(&part) <= most + 1 => line.extend(part),
            _ => lines.push(part),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &Part) -> String {
        line.iter().map(|(piece, _)| piece.as_str()).collect()
    }

    #[test]
    fn what_was_said_is_told_from_what_it_is_called() {
        let parts = parts(r#"{"event":"request","properties":{"steps":3,"why":"a \"b\", c"}}"#);
        let says: Vec<_> = parts.iter().flatten().filter(|(_, says)| *says).collect();
        let says: Vec<_> = says.iter().map(|(piece, _)| piece.as_str()).collect();
        assert_eq!(says, [r#""request""#, "3", r#""a \"b\", c""#]);
        assert_eq!(parts.len(), 3, "a comma of a text is none");
    }

    #[test]
    fn a_line_ends_after_a_comma() {
        let lines = lines(parts(r#"{"a":1,"b":2,"c":3}"#), 16);
        assert_eq!(
            lines.iter().map(read).collect::<Vec<_>>(),
            [r#"{"a": 1, "b": 2, "#, r#""c": 3}"#]
        );
    }
}

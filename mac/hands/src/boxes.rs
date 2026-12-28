//! What takes a text in a page, and what a new line is there. A program of the page hears the keys, and no field of the
//! Mac.

use dardo_lines::documents;
use dardo_system::{Facts, Handle};

use crate::plan::Break;

/// What some editors of code and sheets call the element that has the keys. Shift and Return run a cell of a notebook, and
/// go up in a sheet.
const NO_MESSAGE: [&str; 3] = [
    // Of Google Sheets.
    "cell-input",
    // Of CodeMirror.
    "cm-content",
    // Of Monaco.
    "native-edit-context",
];

/// In points. In others of them, and in a terminal, it is smaller than this: the text is drawn elsewhere.
const SEEN: f64 = 8.0;

/// Whether it is of Chrome, or of an app that is made with it.
pub fn is_of_chrome(element: &Handle) -> bool {
    element.get("ChromeAXNodeId").is_some()
}

/// Of an element in a page: elsewhere each letter would be a shortcut of that page, and a blank press the button. A list
/// goes to what is typed.
pub fn takes_letters(element: &Handle, facts: &Facts) -> bool {
    // Some are a whole page.
    let is_written_in = || element.element("AXEditableAncestor").is_some();
    facts.takes_text() || facts.is_list() || is_written_in()
}

/// Of one that takes letters.
pub fn breaks_in(element: &Handle, facts: &Facts) -> Break {
    let is_out_of_sight = facts.area.is_some_and(|area| area.w < SEEN || area.h < SEEN);
    let is_no_message = || {
        let classes = element.text("AXDOMClassList").unwrap_or_default();
        classes.split(' ').any(|class| NO_MESSAGE.contains(&class))
    };
    let is_a_document = || {
        let mut names = [&facts.title, &facts.label].into_iter();
        names.any(|name| documents::is_the_text(name))
    };
    match &*facts.role {
        _ if is_out_of_sight || is_no_message() || is_a_document() => Break::Return,
        "AXTextArea" => Break::WithShift,
        // It has one line.
        _ if facts.takes_text() || facts.is_list() => Break::Space,
        _ => Break::WithShift,
    }
}

//! What takes a text in a page, and what a new line is there. A program of the page hears the keys, and no field of the
//! Mac.

use dardo_lines::documents;
use dardo_system::{Facts, Handle};

use crate::plan::Break;

/// What editors of code, terminals and sheets call the element that has the keys. Return sends the line in a terminal, and
/// with shift it runs a cell of a notebook, or goes up in a sheet.
const OF_ITS_OWN: [&str; 7] = [
    "ace_text-input",
    // Of Google Sheets.
    "cell-input",
    // Of CodeMirror.
    "cm-content",
    // Of a table to write in.
    "handsontableInput",
    // Both of Monaco.
    "inputarea",
    "native-edit-context",
    // Of xterm.js.
    "xterm-helper-textarea",
];

/// In points. What is smaller only hears the keys, and the text is drawn elsewhere, as in older editors of code.
const SEEN: f64 = 8.0;

/// Whether it is of Chrome, or of an app that is made with it.
pub fn is_of_chrome(element: &Handle) -> bool {
    element.get("ChromeAXNodeId").is_some()
}

/// Of an element in a page: elsewhere each letter would be a shortcut of that page, and a blank press the button.
pub fn takes_letters(element: &Handle, facts: &Facts) -> bool {
    // It goes to what is typed. A button that opens a menu says that it is a list, too, and nobody can set what it holds.
    let is_a_list = || facts.is_list() && element.can_set("AXValue");
    // As a number, or a part of a day.
    let is_counted = facts.role == "AXIncrementor";
    // Some pages are written in as a whole. A button inside an editor names the editor here.
    let is_written_in = || {
        let editor = element.element("AXEditableAncestor");
        editor.is_some_and(|editor| editor.is(&**element))
    };
    facts.takes_text() || is_counted || is_a_list() || is_written_in()
}

/// Of one that takes letters. `None`: nobody can say what Return does there, alone or with shift.
pub fn breaks_in(element: &Handle, facts: &Facts) -> Option<Break> {
    let mut names = [&facts.title, &facts.label].into_iter();
    if names.any(|name| documents::is_the_text(name)) {
        return Some(Break::Return);
    }
    // Firefox does not say. No class at all is said, too.
    let classes = element.get("AXDOMClassList")?.text().unwrap_or_default();
    let is_out_of_sight = facts.area.is_some_and(|area| area.w < SEEN || area.h < SEEN);
    if is_out_of_sight || classes.split(' ').any(|class| OF_ITS_OWN.contains(&class)) {
        return None;
    }
    Some(match &*facts.role {
        // The whole of a page, or an editor in it.
        "AXGroup" | "AXTextArea" | "AXWebArea" => Break::WithShift,
        // The others have one line.
        _ => Break::Space,
    })
}

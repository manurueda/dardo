//! What takes a text in a page, and what a new line is there. A program of the page hears the keys, and no field of the
//! Mac.

use dardo_lines::documents;
use dardo_system::{Facts, Handle};

use crate::plan::Break;
use crate::web::page_around;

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

/// The most fields of a page to look at, and how far up from a suggestion its list can be.
const FIELDS: usize = 60;
const LISTS: usize = 4;

/// The box that `marked` is a suggestion for. Chrome says that this one has the keys as long as the page marks it, and
/// what is typed goes to the box.
pub fn box_of(marked: &Handle) -> Option<Handle> {
    if marked.facts()?.takes_text() || !is_of_chrome(marked) {
        return None;
    }
    let around: Vec<Handle> = marked
        .clone()
        .outwards()
        .skip(1)
        .take(LISTS)
        .map(|(it, _)| it)
        .collect();
    let is_around = |list: &Handle| around.iter().any(|it| it.is(&**list));
    let fields = page_around(marked)?.text_fields(FIELDS).ok()??;
    fields
        .into_iter()
        .find(|field| field.elements("AXOwns").iter().any(is_around))
}

/// Of an element in a page: elsewhere each letter would be a shortcut of that page, and a blank press the button.
pub fn takes_letters(element: &Handle, facts: &Facts) -> bool {
    // It goes to what is typed. A button that opens a menu says that it is a list, too, and nobody can set what it holds.
    let is_a_list = || facts.is_list() && element.can_set("AXValue");
    // As a number, or a part of a day.
    let is_counted = facts.role == "AXIncrementor";
    facts.takes_text() || is_counted || is_a_list() || is_written_in(element)
}

/// Some pages are written in as a whole. A button inside an editor names the editor here.
fn is_written_in(element: &Handle) -> bool {
    let editor = element.element("AXEditableAncestor");
    editor.is_some_and(|editor| editor.is(&**element))
}

/// What a blank presses: a text that comes there has missed its field.
const PRESSED: [&str; 7] = [
    "AXButton",
    "AXCheckBox",
    "AXDisclosureTriangle",
    "AXLink",
    "AXMenuButton",
    "AXRadioButton",
    "AXTab",
];

/// An app says these when it names nothing that has the keys. The last one is the whole window of
/// an app that was made for the iPad.
const SAYS_NOTHING: [&str; 4] = ["AXApplication", "AXSheet", "AXWindow", "iOSContentGroup"];

/// They go to what is typed, whatever else is in their page.
const CHOOSES: [&str; 4] = ["AXDateTimeArea", "AXIncrementor", "AXList", "AXPopUpButton"];

/// It takes no text and looks at each key: a calculator, a list, a game, the screen of another
/// computer. Of several letters in one event it sees one. `missed`: the text was for a field, and
/// that one does not have the keys. In some apps each letter is a shortcut, as it is in a page.
pub fn reads_keys(element: &Handle, missed: impl FnOnce() -> bool) -> bool {
    let Some(facts) = element.facts() else {
        return false;
    };
    let role = &*facts.role;
    if facts.takes_text() || PRESSED.contains(&role) || is_written_in(element) {
        return false;
    }
    match page_around(element) {
        None => {
            // Who draws the text by itself names nothing, or says where the caret is.
            let says_nothing = [role, &*facts.subrole].iter().any(|name| SAYS_NOTHING.contains(name));
            !says_nothing && element.get("AXSelectedTextRange").is_none() && !missed()
        }
        // Where a page has a field, the text may have missed it.
        Some(page) => CHOOSES.contains(&role) || matches!(page.text_fields(1), Ok(Some(none)) if none.is_empty()),
    }
}

/// What Draft, the editor of X and others, calls the element that has the keys.
const DRAFT: &str = "public-DraftEditor-content";

/// Whether that is its editor. Behind the windows it does not hear where the caret is and what is selected: it writes and
/// deletes where it had it last, and leaves it before the first letter.
pub fn is_draft(element: &Handle) -> bool {
    let classes = element.get("AXDOMClassList").and_then(|classes| classes.text());
    classes.is_some_and(|classes| classes.split(' ').any(|class| class == DRAFT))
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

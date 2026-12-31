//! What a stroke may not begin or end on. No app says that something of it is a canvas, and a page may
//! call anything one. So what a drag would move, choose, slide or pull is left out here, and the brain
//! sees in the picture whether the rest takes a line.

use dardo_protocol::NotDone;
use dardo_system::{Facts, Handle, Point, Window};

use super::Runner;
use crate::order::{Action, Done, Refusal};

const NO_CANVAS: &str = "a drag there moves, chooses or slides something, so that is no canvas";
const MOVED: &str = "the window moved along with the line";

/// So many elements out from the place count: the list around a row, the slider around its knob.
const AROUND: usize = 4;

/// A window can be moved by so much of its top, in points. A bar of tools in it says what it is.
const TITLE_BAR: f64 = 28.0;

/// What somebody drags, or what a drag in it chooses, as Apple calls them.
const DRAGGED: [&str; 24] = [
    "AXStaticText",
    "AXCell",
    "AXRow",
    "AXColumn",
    "AXTable",
    "AXOutline",
    "AXList",
    "AXBrowser",
    "AXSlider",
    "AXScrollBar",
    "AXValueIndicator",
    "AXSplitter",
    "AXIncrementor",
    "AXLevelIndicator",
    "AXHandle",
    "AXGrowArea",
    "AXRulerMarker",
    "AXColorWell",
    "AXToolbar",
    "AXMenuBar",
    "AXMenu",
    "AXSheet",
    "AXDrawer",
    "AXDockItem",
];

impl Runner {
    /// Whether every line of it begins and ends where it can only be drawn. A dot is a click, and the
    /// brain has judged it.
    pub(super) fn is_on_canvas(&self, action: &Action, app: i32) -> Result<(), Refusal> {
        let Action::Trace(strokes) = action else {
            return Ok(());
        };
        let lines = strokes.iter().filter(|places| places.len() > 1);
        let mut ends = lines.flat_map(|places| [places[0], places[places.len() - 1]]);
        let app = self.desk.elements(app);
        match ends.any(|at| takes_a_drag(&app, at)) {
            true => Err(Refusal::saying(NotDone::OffTargetWindow, NO_CANVAS)),
            false => Ok(()),
        }
    }

    /// `windows`: before the line. The window it was drawn in is where it was, or the line moved it.
    pub(super) fn stays_put(&self, action: &Action, windows: &[Window], done: Done) -> Result<Done, Refusal> {
        let is_line = matches!(action, Action::Trace(strokes) if strokes.iter().any(|s| s.len() > 1));
        let area = |windows: &[Window]| {
            let it = windows.iter().find(|window| Some(window.id) == self.drawn_in)?;
            Some(it.area)
        };
        if is_line && area(windows) != area(&self.desk.windows()) {
            return Err(Refusal::saying(NotDone::TargetChanged, MOVED).since(done.at));
        }
        Ok(done)
    }
}

fn takes_a_drag(app: &Handle, at: Point) -> bool {
    let Some(there) = app.at(at) else {
        return false;
    };
    let is_dragged = |(element, facts): (Handle, Facts)| match &*facts.role {
        "AXWindow" => facts.area.is_some_and(|area| at.y < area.y + TITLE_BAR),
        // One of a page has an address, and goes with the pointer. A canvas with a name has none.
        "AXImage" => element.text("AXURL").is_some(),
        role => DRAGGED.contains(&role) || facts.is_control() || facts.is_field(),
    };
    there.outwards().take(AROUND).any(is_dragged)
}

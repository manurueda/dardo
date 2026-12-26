//! What became of the things that were to be put back.

use dardo_lines::LineId;
use serde::{Deserialize, Serialize};

/// What was changed. It is one, however many lines changed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Thing {
    /// What was in front of the user: the app, the window, the tab, the page.
    Front,
    /// Something that came up.
    Opened,
    Field,
    /// The sound, the brightness, the music.
    Level,
    Switch,
    Scrolled,
    Clipboard,
    /// Whatever a line did beside these. Nobody can put it back.
    Other,
}

/// Why something could not be put back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stays {
    /// It has gone out already.
    WentOut,
    /// What it was in is no longer there.
    IsGone,
    /// Its app asks something first, such as whether to save.
    AppAsks,
    /// It was tried, and it does not look as before.
    DidNotWork,
    /// The user stopped it, or took the mouse. It can be asked for once more.
    Stopped,
    /// Nobody can see how it was, or whether it is like that again.
    Unseen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Became {
    /// As it was.
    Back,
    /// The user has changed it since, so it is theirs and stays.
    Yours,
    #[serde(untagged)]
    Stuck(Stays),
}

/// What became of one thing that was to be put back. The brain names a line by its
/// number, the app by the id that it came with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taken<L = LineId> {
    /// Those that had changed it.
    pub lines: Vec<L>,
    pub what: Thing,
    pub became: Became,
}

//! The windows, and the one that Dardo itself runs in: what is typed there
//! would answer Dardo's own questions, so nothing of the agent goes to it.

use dardo_console::privacy::TargetBinding;

/// A pixel of all the screens together.
pub type Place = (i16, i16);

/// What X11 and Linux tell of the windows. A window is meant with its frame,
/// and 0 is none.
pub trait Owners {
    /// The one that gets a click there.
    fn window_at(&mut self, place: Place) -> Result<u32, String>;
    /// The one that gets the keys.
    fn window_in_front(&mut self) -> Result<u32, String>;
    /// Whose it is, if it says so.
    fn owner(&mut self, window: u32) -> Option<TargetBinding>;
    fn has_a_window(&mut self, pid: u32) -> bool;
    /// Shells and the like can run in it. Also when nobody can tell.
    fn may_be_a_terminal(&mut self, window: u32) -> bool;
    /// The programs above Dardo, the nearest first. `None`: it runs in no
    /// terminal.
    fn started_by(&mut self) -> Option<Vec<u32>>;
    /// The window that the environment says Dardo runs in. It can be an old
    /// one, above all in tmux.
    fn named(&mut self) -> Option<u32>;
}

/// The terminal that Dardo runs in.
#[derive(Debug, Default)]
pub struct OwnTerminal {
    /// All windows of this program: nobody tells which of them it is.
    program: Option<u32>,
    windows: Vec<u32>,
}

impl OwnTerminal {
    /// Asked as Dardo starts, while the user is still where they typed that.
    pub fn find(owners: &mut impl Owners) -> Result<OwnTerminal, String> {
        let Some(above) = owners.started_by() else {
            return Ok(OwnTerminal::default());
        };
        // The panel that opened the terminal is above Dardo, too.
        let program = above.into_iter().find(|pid| owners.has_a_window(*pid));
        let mut windows: Vec<u32> = owners.named().into_iter().collect();
        if program.is_none() {
            // Nobody tells, as with tmux in between: it is the one in front.
            windows.push(owners.window_in_front()?);
        }
        windows.retain(|window| *window != 0 && owners.may_be_a_terminal(*window));
        Ok(OwnTerminal { program, windows })
    }

    pub fn is(&self, window: u32, owners: &mut impl Owners) -> bool {
        let owner = owners.owner(window).map(|owner| owner.pid);
        self.windows.contains(&window) || (owner.is_some() && owner == self.program)
    }
}

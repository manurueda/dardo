//! Whose the windows are, and which one gets the clicks and the keys.

use std::process;

use dardo_console::privacy::{ProcessProbe, TargetBinding};
use x11rb::NONE;
use x11rb::protocol::xproto::ConnectionExt as _;

use super::{Seat, e};
use crate::hands::{Owners, Place, Server};
use crate::proc::{self, ProcProbe};

/// Instead of a window: `PointerRoot`, as it is without a window manager.
const WHERE_THE_POINTER_IS: u32 = 1;

impl Owners for Seat {
    fn window_at(&mut self, (x, y): Place) -> Result<u32, String> {
        let root = self.x.root;
        let at = self.x.conn.translate_coordinates(root, root, x, y).map_err(e)?;
        Ok(at.reply().map_err(e)?.child)
    }

    fn window_in_front(&mut self) -> Result<u32, String> {
        let focus = self.x.conn.get_input_focus().map_err(e)?;
        match focus.reply().map_err(e)?.focus {
            NONE => Ok(NONE),
            WHERE_THE_POINTER_IS => {
                let there = self.pointer()?;
                self.window_at(there)
            }
            // It can go away in the meantime.
            window => Ok(self.x.frame_of(window).unwrap_or(NONE)),
        }
    }

    fn owner(&mut self, window: u32) -> Option<TargetBinding> {
        let pid = self.x.list().into_iter().find(|listed| listed.frame == window)?.pid?;
        let start_time = ProcProbe.start_time(pid)?;
        Some(TargetBinding { pid, start_time })
    }

    fn has_a_window(&mut self, pid: u32) -> bool {
        self.x.list().iter().any(|window| window.pid == Some(pid))
    }

    fn may_be_a_terminal(&mut self, window: u32) -> bool {
        self.owner(window)
            .is_none_or(|owner| proc::may_be_a_terminal(owner.pid))
    }

    fn started_by(&mut self) -> Option<Vec<u32>> {
        proc::started_by(process::id())
    }

    fn named(&mut self) -> Option<u32> {
        self.x.frame_of(self.terminal?)
    }
}

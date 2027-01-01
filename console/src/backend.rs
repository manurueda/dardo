//! What each system does for a session. [`crate::fakes`] does it on any of
//! them, without touching the screen, the mouse or the keyboard.

use std::iter;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

pub use dardo_lines::Deed;
use dardo_picture::Picture;
use dardo_protocol::Mode;
use dardo_protocol::brain::AxElement;

use crate::places::{Place, Places};
use crate::plan::{Mapping, PlannedEvent};
use crate::privacy::{AxNode, CapturePlan, ProcessProbe, TargetBinding, WindowInfo};

/// One look at the screen.
#[derive(Debug, Clone)]
pub struct Frame {
    pub picture: Picture,
    /// The app instance all of its pixels came from, in Private mode.
    pub owner: Option<TargetBinding>,
}

pub trait Capture {
    /// Read again where the displays are. Not needed where every answer is
    /// read anew.
    fn refresh(&mut self) {}
    /// `[x, y, w, h]` of each display in global points. They are known by their
    /// place in this list, from 1.
    fn displays(&self) -> Vec<[f64; 4]>;
    /// Top-level windows, the topmost first.
    fn windows(&self) -> Vec<WindowInfo>;
    /// What `plan` allows, and nothing else. `None`: nothing of it is there
    /// any more. An error ends what goes on, and without a voice the session.
    fn grab(&mut self, display: u32, plan: &CapturePlan) -> Result<Option<Frame>, String>;
    /// For now nobody looks any more. What the system shows them for as long as somebody
    /// does can go, and the next look begins anew.
    fn rest(&mut self) {}
    /// No picture will ever come again, as they no longer share their screen. The
    /// next look ends every session.
    fn is_over(&self) -> bool {
        false
    }
}

pub trait Accessibility {
    /// What the app shows, in the pixels of a picture. Reads that process
    /// only.
    fn tree(&mut self, target: TargetBinding, picture: &Mapping) -> Result<Vec<AxNode>, String>;
    /// Without the pointer.
    fn act(&mut self, target: TargetBinding, element: &AxElement, deed: &Deed) -> Result<(), String>;
    /// What has the keys now, whatever app it is of, in the pixels of a picture of
    /// the whole screen. The picture waits for it, so a busy app is not waited for.
    /// `None`: nobody can say.
    fn focus(&mut self, _picture: &Mapping) -> Result<Option<AxNode>, String> {
        Ok(None)
    }
    /// The same, or another element of whatever app, for the brain. It takes no time: what
    /// a busy app says comes later, up to [`SAYS_WITHIN`].
    fn one(&mut self, _which: One, _picture: &Mapping) -> Answer {
        nothing()
    }
}

/// Whether a line that takes a while is still wanted. An error ends it there.
pub type GoesOn<'a> = &'a mut dyn FnMut() -> Result<(), String>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum One {
    /// What a click there would press, in the pixels of the picture.
    At([f64; 2]),
    /// What has the keys now.
    Keys,
}

/// What an app has said by now, as it can hang halfway, and at last all of it: then nobody is left who could send more.
/// `None`: nothing there takes a click, or this system can never tell. Not even that: [`NoAnswer`].
pub type Answer = Receiver<Option<AxNode>>;

/// An app does not say what is there, or not in time. That is no empty place: it may be anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoAnswer;

/// That of somebody who knows at once that there is nothing to tell.
fn nothing() -> Answer {
    let (tell, answer) = channel();
    let _ = tell.send(None);
    answer
}

/// How long an app has to say what an element is. The brain waits for 1.5 s, and asks
/// nobody about a "Delete" whose name came later.
pub const SAYS_WITHIN: Duration = Duration::from_millis(1400);

/// And how long a picture waits for what has the keys.
pub const SAYS_SOON: Duration = Duration::from_millis(150);

/// All that comes in that time.
pub fn last_word(answer: &Answer, within: Duration) -> Option<AxNode> {
    let end = Instant::now() + within;
    let next = || answer.recv_timeout(end.saturating_duration_since(Instant::now()));
    iter::from_fn(|| next().ok()).last().flatten()
}

/// Whoever implements it keeps a [`crate::plan::Held`], leaves what the agent
/// holds out when it asks whether the user holds a key, and lets go of it
/// before it returns an error halfway.
pub trait Input {
    /// In Background mode to `target` only, without the user's pointer; in
    /// Drive mode as the mouse and the keyboard of the computer.
    fn post(&mut self, events: &[PlannedEvent], mode: Mode, target: Option<TargetBinding>) -> Result<(), String>;
    /// The same, and hands that take their time ask between two letters, and while they
    /// wait for the user.
    fn post_while(
        &mut self,
        events: &[PlannedEvent],
        mode: Mode,
        target: Option<TargetBinding>,
        _goes_on: GoesOn<'_>,
    ) -> Result<(), String> {
        self.post(events, mode, target)
    }
    /// What the agent holds down, by the names the brain is told.
    fn held(&self) -> Vec<String> {
        vec![]
    }
    /// Let go of it where the pointer is. Returns what it was.
    fn release_all(&mut self) -> Result<Vec<String>, String> {
        Ok(vec![])
    }
    /// Let go of it because of a stop: a button first goes back to where it
    /// went down.
    fn let_go(&mut self) -> Result<Vec<String>, String> {
        self.release_all()
    }
    /// The user has just typed in the terminal, and stays there. It is told to
    /// hands that cannot see what is in front, where [`Desk::terminal`] has no
    /// answer either.
    fn terminal_is_in_front(&mut self) {}
}

/// A window that somebody can work in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Window {
    pub id: u64,
    /// What the system calls the program that it is of.
    pub program: Vec<String>,
    pub title: String,
}

/// Those on the desktop now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Windows {
    /// The one that has the keyboard.
    pub front: Option<u64>,
    /// The topmost first.
    pub all: Vec<Window>,
}

impl Windows {
    pub fn in_front(&self) -> Option<&Window> {
        self.all.iter().find(|window| Some(window.id) == self.front)
    }
}

/// What the user calls by a name, and the windows on their desktop.
pub trait Desk {
    /// Read anew, for whatever was installed since.
    fn places(&mut self) -> Places;
    /// It waits for no window. An error: the system refuses.
    fn start(&mut self, place: &Place) -> Result<(), String>;
    /// What went wrong since with what was started last.
    fn trouble(&mut self) -> Option<String> {
        None
    }
    /// `None`: this system tells no program.
    fn windows(&mut self) -> Option<Windows>;
    /// That of the terminal that this program was started from, also when they
    /// have gone to another one since. `None`: nobody can say. Then it is the one
    /// that is in front when they ask for something.
    fn terminal(&mut self) -> Option<u64> {
        None
    }
    /// To the front, with the keyboard.
    fn bring(&mut self, window: u64);
}

pub struct Backends {
    pub capture: Box<dyn Capture>,
    pub ax: Box<dyn Accessibility>,
    pub input: Box<dyn Input>,
    pub probe: Box<dyn ProcessProbe>,
    pub desk: Box<dyn Desk>,
}

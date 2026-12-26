//! Does an order the way its mode allows, and leaves nothing down when it
//! cannot.

mod act;
mod again;
mod answer;
mod apps;
mod behind;
mod cancels;
mod choose;
mod chosen;
mod closes;
mod copies;
mod draft;
mod early;
mod element;
mod files;
mod menu;
mod moves;
mod open;
mod ours;
mod reads;
mod same_tab;
mod scroll;
mod send;
mod shortcut;
mod stays;
mod tab;
#[cfg(test)]
mod tests;
#[allow(dead_code, reason = "no line keeps anything yet")]
mod undo;

use std::process;
use std::sync::Arc;
use std::time::Instant;

use dardo_protocol::{Mode, NotDone};
use dardo_system::{Desk, Handle, OwnWindows, Point, Process, Window};
use dardo_undo::Taken;

use crate::brake::Ticket;
use crate::came_up::CameUp;
use crate::echo::Echo;
use crate::field::Selection;
use crate::order::{Action, Done, Order, Refusal, Scope};
use crate::pace::Pace;
use crate::plan::{Held, Route, To};
use crate::poster::Poster;
use crate::touched::Touched;
use crate::unread::Sent;
use crate::workspace::Workspace;

const GUIDE: &str = "Guide never acts; point, circle or say instead";

const NO_PICTURE: &str = "copy came without a picture";

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

const LARGEST_PICTURE: usize = 12 * 1024 * 1024;

/// The next line is kept under this name, so that what it does can go back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keeping {
    pub line: String,
    /// What may not go back is not done.
    pub all: bool,
}

pub struct Runner {
    desk: Arc<dyn Desk>,
    own: OwnWindows,
    poster: Box<dyn Poster>,
    workspace: Box<dyn Workspace>,
    /// Of the user's own hands. Nobody writes this one until `Hands` puts that of the tap in its place.
    pub(crate) touched: Touched,
    held: Held,
    /// For as long as a button is down.
    pace: Option<Pace>,
    /// The app behind the others that the last line went to. The next one
    /// goes there too when it does not say where.
    app: Option<Process>,
    /// The field that the last click put the caret in, until a line may have
    /// moved it.
    field: Option<Handle>,
    /// For the next line only.
    selection: Option<Selection>,
    /// When a line last moved a page.
    scrolled: Option<Instant>,
    /// When one last brought an app to the front.
    brought: Option<Instant>,
    /// The window that the last click has to bring there by itself.
    late: Option<Window>,
    /// Where the last click was, which may have opened a menu.
    clicked: Option<Point>,
    echo: Echo,
    /// What a line sent last to a program in a terminal.
    sent: Option<Sent>,
    came_up: CameUp,
    /// The tab that was on before one where only the agent reads.
    before_reading: Option<Handle>,
    /// How many lines wrote something.
    written: u32,
}

impl Runner {
    pub fn new(desk: Arc<dyn Desk>, own: OwnWindows, poster: Box<dyn Poster>, workspace: Box<dyn Workspace>) -> Runner {
        Runner {
            desk,
            own,
            poster,
            workspace,
            touched: Touched::default(),
            held: Held::default(),
            pace: None,
            app: None,
            field: None,
            selection: None,
            scrolled: None,
            brought: None,
            late: None,
            clicked: None,
            echo: Echo::default(),
            sent: None,
            came_up: CameUp::default(),
            before_reading: None,
            written: 0,
        }
    }

    pub fn run(&mut self, order: &Order, scope: &Scope, ticket: &Ticket) -> Result<Done, Refusal> {
        self.follow_the_click(order, scope, ticket);
        if let Err(refused) = self.take_back_the_front(order, scope, ticket) {
            self.let_go();
            return Err(refused);
        }
        let selection = self.selection.take();
        if !leaves_the_caret(order) {
            self.field = None;
        }
        if same_tab::writes(order) {
            self.written = self.written.wrapping_add(1);
        }
        let pick = self.pick_of(order, scope);
        if pick.is_none() {
            self.note_click(order);
        }
        let (closing, moving) = (self.closing_of(order, scope), self.moving_of(order, scope));
        let copying = self.copying_of(order, scope);
        let done = match order {
            _ if scope.mode == Mode::Guide => Err(Refusal::saying(NotDone::GuideMode, GUIDE)),
            _ if !ticket.holds() => Err(Refusal::new(NotDone::Interrupted)),
            _ if self.takes_out(order, scope) => Err(stays::refusal()),
            Order::Act(action) => self.act(action, scope, selection, ticket),
            Order::Use(it) => self.use_element(it, scope, selection, ticket),
            Order::Open(name) => self.open(name, false, scope, ticket),
            Order::Read(link) => self.open(link, true, scope, ticket),
            Order::HasRead => self.has_read(scope, ticket),
            Order::Tab(name) => self.tab(name, scope, ticket),
            Order::Choose(way) => self.choose(way, scope, ticket),
            Order::Cancel { any } => self.cancel(*any, scope, ticket),
            Order::Copy(png) => self.copy(png, scope.mode),
        };
        if matches!(order, Order::Act(Action::Type(text)) if text.contains(char::is_control)) {
            // It went there itself, and a tab in it can take the caret on.
            self.field = None;
        }
        if done.is_err() {
            self.let_go();
        }
        if done.is_ok() && matches!(order, Order::Act(Action::Scroll { .. })) {
            self.scrolled = Some(Instant::now());
        }
        let done = done?;
        if done.opened.is_some() {
            self.brought = Some(Instant::now());
        }
        match (pick, closing, moving, copying) {
            (Some(pick), ..) if self.has_closed(&pick.menu, ticket) => {
                // A picture may show the choice before the list says it.
                let at = Instant::now();
                let chosen = self.chosen(&pick, ticket);
                Ok(Done { at, chosen, ..done })
            }
            (_, Some(closing), ..) => self.sees_it_close(&closing, done, ticket),
            (_, _, Some(moving), _) => self.sees_it_move(&moving, done, ticket),
            (.., Some(copying)) => self.sees_it_copied(copying, done, ticket),
            _ => Ok(done),
        }
    }

    pub fn held(&self) -> Vec<String> {
        self.held.names()
    }

    /// Where the next keys go when nothing comes to the front.
    pub fn app(&self) -> Option<Process> {
        self.app
    }

    pub fn sent(&self) -> Option<Sent> {
        self.sent.clone()
    }

    /// What comes now does not go on from the lines until now.
    pub fn forget(&mut self) {
        self.app = None;
        self.field = None;
        self.clicked = None;
    }

    /// What comes now goes on in the app that was in `front` when they `asked` for
    /// that, also once another one is there. Only a line that went on meanwhile may
    /// have brought another. Nobody works in Dardo itself.
    pub fn stay(&mut self, front: Option<Process>, asked: Instant) {
        let is_another = self.brought.is_some_and(|brought| brought > asked);
        let app = if is_another { self.front() } else { front };
        self.app = app.filter(|app| app.pid != process::id() as i32);
    }

    /// Everything goes up where it went down. The names of what did.
    pub fn let_go(&mut self) -> Vec<String> {
        self.selection = None;
        self.late = None;
        let held = std::mem::take(&mut self.held);
        for event in held.let_go() {
            // The others go up also when one does not.
            let _ = self
                .poster
                .post(&event, held.way(&event.input, Route::all(To::Nowhere)));
        }
        held.names()
    }

    /// For the next order only.
    pub fn keeps(&mut self, _keeping: Keeping) {}

    /// The user has pressed something since the last of these lines ended. Of lines that nobody knows: no.
    pub fn was_touched_since(&self, _lines: &[String]) -> bool {
        false
    }

    /// What these lines did goes back, from the last change to the first.
    pub fn take_back(&mut self, _lines: &[String], _mode: Mode, _ticket: &Ticket) -> Vec<Taken<String>> {
        vec![]
    }

    /// Nobody asks for anything just now, and what the last lines did may still be on its way. Whether to ask again
    /// soon.
    pub fn settles(&mut self) -> bool {
        false
    }

    /// Another session begins, and its lines have the names of others.
    pub fn keeps_nothing(&mut self) {}

    fn copy(&self, png: &[u8], mode: Mode) -> Result<Done, Refusal> {
        if !png.starts_with(PNG) || png.len() > LARGEST_PICTURE {
            return Err(Refusal::saying(NotDone::BadCommand, NO_PICTURE));
        }
        let at = Instant::now();
        let is_copied = mode == Mode::DryRun || self.workspace.copy(png);
        is_copied
            .then(|| Done::since(at))
            .ok_or_else(|| Refusal::new(NotDone::CopyFailed))
    }
}

fn no_app() -> Refusal {
    Refusal::new(NotDone::NoTargetApp)
}

/// Whether the caret is surely where it was, or a text is on its way there.
fn leaves_the_caret(order: &Order) -> bool {
    match order {
        Order::Act(action) => matches!(action, Action::Type(_) | Action::Move(_) | Action::Scroll { .. }),
        Order::Copy(_) => true,
        Order::Use(_) | Order::Choose(_) | Order::Cancel { .. } => false,
        Order::Open(_) | Order::Read(_) | Order::HasRead | Order::Tab(_) => false,
    }
}

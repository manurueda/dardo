//! Does what the lines of the brain say, one after another.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::convert::Infallible;
use std::rc::Rc;
use std::time::{Duration, Instant};

use dardo_hands::{Action, Done, Hands, Order, Refusal, Scope, Target, TookBack, unchanged};
use dardo_kernel::job::{off_thread, unless};
use dardo_kernel::wire::Wire;
use dardo_lines::keys::copies_the_screen;
use dardo_lines::{Command, Verb};
use dardo_protocol::brain::{CommandResult, CommandResults};
use dardo_protocol::{Mode, NotDone, WireCommand, ev};
use serde_json::{Map, Value, json};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::{Notify, oneshot};
use tokio::time::sleep;

use super::plan::Plan;
use super::screen::{Screen, Shows};
use super::told::{Showing, Told};
use super::wanted::{Wanted, What, copied, mode_of};
use crate::show::now;

/// The first picture of an app behind the user's windows may take so long. The brain hears of the line after it, and
/// sees what came of it.
const COMES_WITHIN: Duration = Duration::from_secs(1);

/// So often it looks after a line whether something came up on another display, and so long before each look.
const LOOKS: usize = 5;
const LOOKS_EVERY: Duration = Duration::from_millis(400);

pub struct Worker {
    /// Where it works now.
    pub mode: Cell<Mode>,
    /// It may use their mouse and keyboard.
    pub drive: bool,
    /// The only app it sees and works in.
    pub only_app: Option<String>,
    hands: Rc<Hands>,
    screen: Rc<Screen>,
    wire: Rc<Wire>,
    told: UnboundedSender<Told>,
    /// The first one runs.
    lines: RefCell<VecDeque<WireCommand>>,
    /// Before the next one runs, nothing stays held.
    lets_go: Cell<bool>,
    /// A line has opened a page that only the agent reads, and its tab may be there.
    reads: Cell<bool>,
    /// Nobody needs that any more.
    has_read: Cell<bool>,
    news: Notify,
    stopped: Notify,
    /// A line has run, and none waits.
    pub through: Notify,
    /// A line has run in front of the user.
    acted: Notify,
    /// The last line that has run.
    last: RefCell<Option<String>>,
}

/// Of a line that is done: when it began, and what the brain hears beside that.
type Observed = (Instant, Map<String, Value>);

impl Worker {
    pub fn new(
        plan: Plan,
        hands: Rc<Hands>,
        screen: Rc<Screen>,
        wire: Rc<Wire>,
        told: UnboundedSender<Told>,
    ) -> Worker {
        Worker {
            mode: Cell::new(plan.mode),
            drive: plan.drive,
            only_app: plan.only_app,
            hands,
            screen,
            wire,
            told,
            lines: RefCell::default(),
            lets_go: Cell::default(),
            reads: Cell::default(),
            has_read: Cell::default(),
            news: Notify::new(),
            stopped: Notify::new(),
            through: Notify::new(),
            acted: Notify::new(),
            last: RefCell::default(),
        }
    }

    pub fn add(&self, line: WireCommand) {
        self.lines.borrow_mut().push_back(line);
        self.news.notify_one();
    }

    /// It comes from a plan that was stopped.
    pub fn refuse(&self, line: &WireCommand) {
        self.answer(line, Err(&Refusal::new(NotDone::Interrupted)));
    }

    /// No line is wanted any more, and nothing stays held. The brain waits
    /// for none of the answers.
    pub fn stop(&self) {
        self.lines.borrow_mut().clear();
        self.lets_go.set(true);
        self.stopped.notify_waiters();
        self.news.notify_one();
    }

    /// Nobody needs the pages any more that only the agent read. Their tab closes
    /// once no line waits.
    pub fn has_read(&self) {
        if self.reads.get() {
            self.has_read.set(true);
            self.news.notify_one();
        }
    }

    pub fn is_idle(&self) -> bool {
        self.lines.borrow().is_empty()
    }

    pub fn last(&self) -> Option<String> {
        self.last.borrow().clone()
    }

    pub async fn work(&self) -> Infallible {
        loop {
            let stopped = self.stopped.notified();
            if self.lets_go.take() {
                self.hands.let_go().await;
                continue;
            }
            let line = self.lines.borrow().front().cloned();
            if let Some(line) = line {
                if unless(stopped, self.run(&line)).await.is_ok() {
                    self.lines.borrow_mut().pop_front();
                    if self.is_idle() {
                        self.through.notify_one();
                    }
                }
            } else if self.has_read.take() {
                let closes = self.hands.run(Order::HasRead, self.scope(self.mode.get()));
                match unless(stopped, closes).await {
                    // When the user has stopped it, there is a next time.
                    Ok(done) => self.reads.set(done.is_err()),
                    // The brain comes to rest at the same time, and that does, too.
                    Err(()) => self.has_read.set(true),
                }
            } else {
                self.news.notified().await;
            }
        }
    }

    async fn run(&self, line: &WireCommand) {
        if let Some(lines) = &line.undoes {
            let at = now();
            let took = self.take_back(line, lines).await;
            return self.ends(line, took.as_ref().map(|took| (at, became(took))));
        }
        let wanted = {
            let (frames, tables) = (self.screen.frames.borrow(), self.screen.tables.borrow());
            Wanted::read(line, self.mode.get(), &frames, &tables)
        };
        // One that types can have a password in it.
        let told = wanted.as_ref().ok().map(|wanted| (&wanted.line, wanted.mode));
        let told = told.filter(|(line, _)| line.typed().is_none());
        let told = told.map(|(line, mode)| (line.clone(), mode));
        let follows = wanted.as_ref().is_ok_and(|wanted| !wanted.mode.posts_nothing());
        let acts = wanted.as_ref().is_ok_and(Wanted::acts_in_front) && self.only_app.is_none();
        let uses_it = wanted.as_ref().is_ok_and(Wanted::uses_the_front);
        if acts {
            self.screen.remembers_front().await;
        }
        let done = match wanted {
            Ok(wanted) => self.carry_out(wanted).await,
            Err(refusal) => Err(refusal),
        };
        if follows {
            // Before the brain hears of the line: a picture of the display before would say that nothing came of it. An app can
            // take longer to come up than the line that opens it waits, so every line looks, and one that only waits, too.
            self.goes_along(uses_it && done.is_ok()).await;
        }
        if acts {
            self.acted.notify_one();
        }
        self.ends(line, done.as_ref().map(seen));
        if let Some((command, mode)) = told.filter(|_| done.is_ok()) {
            if let Some(picture) = self.copied(&command, line).filter(|_| mode != Mode::DryRun) {
                self.tell(Told::Copied(picture));
            }
            self.tell(Told::Ran(Box::new(command)));
        }
    }

    /// What these `lines` did goes back.
    async fn take_back(&self, line: &WireCommand, lines: &[String]) -> Result<TookBack, Refusal> {
        let mode = mode_of(line, self.mode.get())?;
        if mode.posts_nothing() {
            // No line has done anything there.
            return Ok(TookBack::Things(vec![]));
        }
        let untouched = line.untouched == Some(true);
        self.hands.take_back(lines.to_vec(), untouched, mode).await
    }

    /// The pictures go to the display with what a line has brought to the front. `uses_it`: or has used there.
    async fn goes_along(&self, uses_it: bool) {
        if self.only_app.is_some() {
            return;
        }
        if self.mode.get() == Mode::Background {
            self.goes_behind().await;
            // Also when they had been led there before this line ended: the first picture can still be on its way.
            self.screen.comes(COMES_WITHIN).await;
            return;
        }
        if let Some(display) = self.screen.elsewhere(uses_it).await {
            self.screen.shows.replace(Shows::Display(display));
            self.tell(Told::LooksAt(display));
        }
    }

    /// In Background nothing comes to the front, and no picture of a display shows what the user's windows cover. So
    /// the pictures go to the app that the last line went to, and are of that one alone.
    pub async fn goes_behind(&self) {
        let app = self.hands.work().app();
        let app = app.filter(|_| self.only_app.is_none() && self.mode.get() == Mode::Background);
        let Some(app) = app else { return };
        let Some(shows) = self.screen.leads_to(app).await else {
            return;
        };
        self.tell(match shows {
            Shows::Display(display) => Told::LooksAt(display),
            _ => Told::LooksInto(app.pid),
        });
        self.screen.shows.replace(shows);
    }

    /// A window can come up a moment after the line that opens it.
    pub async fn follow_front(&self) -> Infallible {
        loop {
            self.acted.notified().await;
            for _ in 0..LOOKS {
                sleep(LOOKS_EVERY).await;
                self.goes_along(false).await;
            }
        }
    }

    /// The picture of the screen that the line has put into the clipboard.
    fn copied(&self, command: &Command, line: &WireCommand) -> Option<Vec<u8>> {
        // Else the pictures show less than there is on the screen.
        let sees_all = self.only_app.is_none() && !self.screen.is_behind() && self.screen.hides.get().is_none();
        let picture = match &command.verb {
            Verb::Press(keys) if sees_all && copies_the_screen(keys) => self.screen.last.borrow().clone(),
            Verb::Copy(_) => copied(line),
            _ => return None,
        };
        (!picture.is_empty()).then_some(picture)
    }

    /// The app of that name, if this session may open it.
    pub async fn finds(&self, name: String) -> Option<String> {
        self.hands.finds(name, self.scope(self.mode.get())).await
    }

    fn scope(&self, mode: Mode) -> Scope {
        let only = |name: &String| Target {
            name: name.clone(),
            shared: self.screen.shared.get(),
        };
        Scope {
            mode,
            app: self.only_app.as_ref().map(only),
            own: false,
        }
    }

    async fn carry_out(&self, wanted: Wanted) -> Result<Done, Refusal> {
        let at = now();
        match wanted.what {
            What::Nothing => {}
            What::Rest(time) => sleep(time).await,
            // To say what it would do shows nothing of it.
            What::Report | What::ShowWhatIsNew | What::ShowToDo | What::ShowSteps if wanted.mode == Mode::DryRun => {}
            What::Report => self.tell(Told::Reports),
            What::ShowWhatIsNew => self.tell(Told::ShowsWhatIsNew),
            What::ShowToDo => self.tell(Told::ShowsToDo),
            What::ShowSteps => self.tell(Told::ShowsSteps(true)),
            What::Show(on) => {
                if let Some((element, as_it_was)) = on.element.clone() {
                    off_thread(move || unchanged(&element, &as_it_was)).await?;
                }
                let (done, shown) = oneshot::channel();
                let line = wanted.line;
                self.tell(Told::Shows(Box::new(Showing { line, on: *on, done })));
                shown
                    .await
                    .unwrap_or_else(|_| Err(Refusal::new(NotDone::Interrupted)))?;
            }
            What::Do { order, at } => {
                if let Some(place) = at {
                    self.tell(Told::Acts(place));
                }
                if let Order::Read(_) = order {
                    self.reads.set(true);
                }
                let text = match &order {
                    Order::Act(Action::Type(text)) => Some(text.clone()),
                    _ => None,
                };
                let types = wanted.line.typed().is_some();
                let hides = || types && self.screen.hides_typing();
                let hid = hides();
                let scope = self.scope(wanted.mode);
                let scope = Scope {
                    own: wanted.own,
                    app: scope.app.or(wanted.behind),
                    ..scope
                };
                // It is for the next order, so nothing here may wait before that one.
                if let Some(keeping) = wanted.keeping {
                    self.hands.keeps(keeping);
                }
                let done = match wanted.sends {
                    true => self.hands.run_to_send(order, scope).await?,
                    false => self.hands.run(order, scope).await?,
                };
                // The text can bring its own Return, and a password field.
                let is_secret = done.secret || hid || hides();
                if let Some(text) = text.filter(|_| !is_secret) {
                    self.tell(Told::Types(text));
                }
                return Ok(done);
            }
        }
        Ok(Done::since(at))
    }

    /// It has had its turn, and this came of it. Of a refusal the user may hear why.
    fn ends(&self, line: &WireCommand, done: Result<Observed, &Refusal>) {
        let note = done.as_ref().err().and_then(|refusal| refusal.note.clone());
        self.answer(line, done);
        self.last.replace(Some(line.cmd_id.clone()));
        if let Some(note) = note {
            self.tell(Told::Blocked(note));
        }
    }

    fn answer(&self, line: &WireCommand, done: Result<Observed, &Refusal>) {
        let (began, error, observed) = match done {
            Ok((at, seen)) => (Some(at), None, Some(seen)),
            Err(refusal) => (refusal.at, Some(refusal.error.to_string()), None),
        };
        let result = CommandResult {
            cmd_id: line.cmd_id.clone(),
            ok: error.is_none(),
            at: began.map_or(self.wire.clock.now(), |began| self.wire.clock.at(began.into())),
            error,
            observed: observed.filter(|seen| !seen.is_empty()),
        };
        self.wire
            .tell(ev::COMMAND_RESULTS, &CommandResults { results: vec![result] });
    }

    fn tell(&self, news: Told) {
        // The app that let go of its session wants to hear nothing more.
        let _ = self.told.send(news);
    }
}

fn seen(done: &Done) -> Observed {
    let opened = done.opened.as_ref().map(|app| ("opened_app".into(), json!(app)));
    let unread = done.unread.then(|| ("unread".into(), json!(true)));
    let behind = done.stayed_behind.then(|| ("stayed_behind".into(), json!(true)));
    let was_open = done.was_open.then(|| ("was_open".into(), json!(true)));
    let chosen = done.chosen.as_ref().map(|says| ("chosen".into(), json!(says)));
    let seen = opened.into_iter().chain(unread).chain(behind).chain(was_open);
    (done.at, seen.chain(chosen).collect())
}

/// What the brain hears of that. The list comes also when nothing is in it: without one it takes it that nothing went
/// back.
fn became(took: &TookBack) -> Map<String, Value> {
    let (name, says) = match took {
        TookBack::Touched => ("touched", json!(true)),
        TookBack::Things(things) => ("taken", json!(things)),
    };
    Map::from_iter([(name.into(), says)])
}

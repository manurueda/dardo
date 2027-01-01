//! Does what the lines of the brain say, one after another.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::convert::Infallible;
use std::rc::Rc;
use std::time::{Duration, Instant};

use dardo_hands::{Action, Done, Hands, Order, Refusal, Scope, Target, TookBack, unchanged};
use dardo_kernel::job::{off_thread, unless, wait_until};
use dardo_kernel::wire::Wire;
use dardo_lines::keys::copies_the_screen;
use dardo_lines::{Command, Verb};
use dardo_protocol::brain::{CommandResult, CommandResults, Unseen};
use dardo_protocol::{Mode, NotDone, WireCommand, ev};
use dardo_system::Process;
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
/// sees what came of it. No longer than the eyes look for a window of it.
const COMES_WITHIN: Duration = Duration::from_secs(5);
/// How often it looks whether that app shows a window still.
const LOOKS_BEHIND: Duration = Duration::from_millis(250);
/// Of a place that a picture of the screen shows.
const THEIRS: &str = "that is what the user looks at, and nothing of the app that you work in shows there. To work in \
                      theirs, open its app first";
/// Of a place in a picture of an app behind the user's windows.
const LEFT: &str = "that picture is of an app behind the user's windows, and you do not work there any more. Look at what \
                    they see. To work in that app, open it first";

/// Of a place in a picture of an app that it has gone on from.
const BEFORE: &str = "that picture is of another app than the one that you work in, and none of this one \
                      has come yet. Look again first. To work in the other one, open it";
/// So often it looks after a line whether something came up on another display, and so long before each look.
const LOOKS: usize = 5;
const LOOKS_EVERY: Duration = Duration::from_millis(400);

pub struct Worker {
    /// Where it works now.
    pub mode: Cell<Mode>,
    /// It may use their mouse and keyboard.
    pub drive: Cell<bool>,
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
    /// A line has come, or it works somewhere else from now on. See [`Worker::follow_behind`].
    stirs: Notify,
    /// The last line that has run.
    last: RefCell<Option<String>>,
    /// The app behind the others that the brain has heard of last, and why no picture shows it.
    told_where: Cell<Option<(Process, Option<Unseen>)>>,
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
            drive: Cell::new(plan.drive),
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
            stirs: Notify::new(),
            last: RefCell::default(),
            told_where: Cell::default(),
        }
    }

    pub fn add(&self, line: WireCommand) {
        self.lines.borrow_mut().push_back(line);
        self.news.notify_one();
        self.stirs.notify_waiters();
    }

    /// From now on it works like this. False: it did so already.
    pub fn moves(&self, mode: Mode) -> bool {
        let is_another = self.mode.replace(mode) != mode;
        self.stirs.notify_waiters();
        is_another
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

    /// `tells`: how things are now, to the brain. It hears that before what a line did.
    pub async fn work(&self, tells: &dyn Fn()) -> Infallible {
        loop {
            let stopped = self.stopped.notified();
            if self.lets_go.take() {
                self.hands.let_go().await;
                continue;
            }
            let line = self.lines.borrow().front().cloned();
            if let Some(line) = line {
                if unless(stopped, self.run(&line, tells)).await.is_ok() {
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

    async fn run(&self, line: &WireCommand, tells: &dyn Fn()) {
        if let Some(lines) = &line.undoes {
            let at = now();
            let took = self.take_back(line, lines).await;
            return self.ends(line, took.as_ref().map(|took| (at, became(took))));
        }
        let wanted = {
            let (frames, tables) = (self.screen.frames.borrow(), self.screen.tables.borrow());
            Wanted::read(line, self.mode.get(), &frames, &tables)
        };
        let wanted = match wanted {
            Ok(wanted) => self.unless_blind(wanted).await,
            refused => refused,
        };
        // One that types can have a password in it.
        let told = wanted.as_ref().ok().map(|wanted| (&wanted.line, wanted.mode));
        let told = told.filter(|(line, _)| line.typed().is_none());
        let told = told.map(|(line, mode)| (line.clone(), mode));
        let follows = wanted.as_ref().is_ok_and(|wanted| !wanted.mode.posts_nothing());
        let acts = wanted.as_ref().is_ok_and(Wanted::acts_in_front) && self.only_app.is_none();
        let uses_it = wanted.as_ref().is_ok_and(Wanted::uses_the_front);
        let says_where = wanted.as_ref().ok().and_then(Wanted::says_where);
        let began = Instant::now();
        if acts {
            self.screen.remembers_front().await;
        }
        let done = match wanted {
            Ok(wanted) => self.carry_out(wanted).await,
            Err(refusal) => Err(refusal),
        };
        if let Some(on_screen) = says_where
            && let Some((app, at)) = self.hands.work().went_to()
            && at >= began
        {
            self.screen.went_to(app, on_screen);
        }
        // Before the brain hears of the line: a picture of the display before would say that nothing came of it. An app can
        // take longer to come up than the line that opens it waits, so every line looks, and one that only waits, too.
        if follows && self.works_behind() {
            self.goes_behind(tells).await;
            // Also when they had been led there before this line ended: the first picture can still be on its way.
            self.screen.comes(COMES_WITHIN).await;
        } else if follows {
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

    /// While no picture shows the app that it works in, the brain has only what
    /// the user looks at, or an app from before: two programs of one browser
    /// have one name. And once it works there no more, what it is asked for is
    /// about what the user looks at. Whoever does not know it yet takes the one
    /// for the other, so nothing is pressed then.
    async fn unless_blind(&self, wanted: Wanted) -> Result<Wanted, Refusal> {
        let What::Do { at, .. } = &wanted.what else {
            return Ok(wanted);
        };
        let follows = self.screen.follows().map(|it| it.app);
        let is_of_another = |shown: &Target| self.screen.is_blind() && shown.shared != follows;
        let why = if wanted.behind.is_some() && follows.is_none() {
            LEFT
        } else if wanted.behind.as_ref().is_some_and(is_of_another) {
            BEFORE
        } else if wanted.on_screen && self.screen.is_blind() && !self.screen.is_its_own(*at).await {
            THEIRS
        } else {
            return Ok(wanted);
        };
        Err(Refusal::told(NotDone::StaleTarget.saying(why)))
    }

    /// Nothing comes to the front, so what it works in can lie behind the windows of the user.
    fn works_behind(&self) -> bool {
        self.only_app.is_none() && self.mode.get() == Mode::Background
    }

    /// The pictures go to the display with what a line has brought to the front. `uses_it`: or has used there.
    async fn goes_along(&self, uses_it: bool) {
        if self.only_app.is_some() || self.works_behind() {
            return;
        }
        if let Some(display) = self.screen.elsewhere(uses_it).await {
            self.screen.shows.replace(Shows::Display(display));
            self.tell(Told::LooksAt(display));
        }
    }

    /// In Background no picture of a display shows what the user's windows cover. So the pictures go to the app that the
    /// last line went to, and are of that one alone. Until a line has gone to one they stay with what the user looks at.
    async fn goes_behind(&self, tells: &dyn Fn()) {
        let works_in = || {
            let there = self.hands.work().went_to().filter(|_| self.works_behind());
            there.map(|(app, _)| app)
        };
        let Some(app) = works_in() else {
            return self.turns_back(tells);
        };
        let lies = self.screen.lies(app).await;
        if works_in() != Some(app) {
            // It came to an end meanwhile.
            return;
        }
        let goes = self.screen.follow(lies);
        // Before the first picture of there: the brain would take the one that it has for that.
        self.tells_where(tells);
        match goes {
            Some(Shows::Display(display)) => self.tell(Told::LooksAt(display)),
            Some(Shows::Behind(app, _)) => self.tell(Told::LooksInto(app)),
            Some(_) => self.tell(Told::LooksBack),
            None => {}
        }
    }

    /// It works in no app behind the others any more.
    pub fn turns_back(&self, tells: &dyn Fn()) {
        let turns = self.screen.let_go();
        self.tells_where(tells);
        if turns {
            self.tell(Told::LooksBack);
        }
    }

    /// Which app it works in and whether a picture shows that, as soon as it is another or no longer so.
    fn tells_where(&self, tells: &dyn Fn()) {
        let now = self.screen.follows().map(|it| (it.app, it.unseen));
        if self.told_where.replace(now) != now {
            tells();
        }
    }

    /// They go on with their own: a window of theirs can come to lie over what it works in at any time, and the last one
    /// there can close, of which the eyes say nothing. It looks only while there is something to lose.
    pub async fn follow_behind(&self, tells: &dyn Fn()) -> Infallible {
        let is_there = || self.screen.follows().is_some() || self.works_behind() && !self.is_idle();
        loop {
            wait_until(&self.stirs, || is_there().then_some(())).await;
            sleep(LOOKS_BEHIND).await;
            self.goes_behind(tells).await;
        }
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
        let sees_all = self.only_app.is_none() && !self.screen.was_behind(None) && self.screen.hides.get().is_none();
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
            What::Report(_) | What::SignIn | What::Tell(_) | What::ShowWhatIsNew | What::ShowToDo | What::ShowSteps
                if wanted.mode == Mode::DryRun => {}
            What::Report(fault) => self.tell(Told::Reports(fault)),
            What::SignIn => self.tell(Told::SignsIn),
            What::Tell(words) => self.tell(Told::Tells(words)),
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
                // Over an app behind the others lies a window of theirs, and nothing happens in that.
                if let Some(place) = at.filter(|_| wanted.on_screen) {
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
    let only_page = done.only_page.then(|| ("only_page".into(), json!(true)));
    let seen = opened.into_iter().chain(unread).chain(behind).chain(was_open);
    (done.at, seen.chain(chosen).chain(only_page).collect())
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

//! Runs command lines in order: refuse what may not run, let the safety gate
//! judge the rest, look at the screen once more, hand the line to the client
//! and remember how it ended.

mod effect;
mod ended;
mod let_go;
mod send;
#[cfg(test)]
mod tests;
mod turned;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::future::ready;
use std::rc::Rc;

use dardo_gate::{Gate, Verdict};
use dardo_kernel::job::unless;
use dardo_kernel::{Frame, FrameRing, Job, Platform, SessionClock};
use dardo_lines::keys::has_line_break;
use dardo_lines::{Button, Command, ElementTable, Elements, Grammar, Hold, Point, Scale, Verb};
use dardo_picture::Area;
use dardo_protocol::brain::DrawEvent;

use self::ended::Miss;
pub(crate) use self::turned::Turned;
use crate::card::answer_card;
use crate::clocks::{Marks, Unseen};
use crate::drawings::{Drawings, drawing_news};
use crate::elements::{ElementStore, TABLE_WAIT};
use crate::forecast::{Asked, Forecast, Planned, Where, types_a_text};
use crate::halt::Halt;
use crate::hands::Hands;
use crate::hold::FrameHold;
use crate::journal::Journal;
use crate::reaction::Reaction;
use crate::refusal::BAD_LINE;
use crate::repeats::RepeatGuard;
use crate::rows::Rows;
use crate::settings::Settings;
use crate::story::{Ended, How, Story};
use crate::tasks::Tasks;
use crate::unsent::{ONLY_TYPED, Typed, says_sent};

/// What a run works with.
pub struct Parts {
    pub settings: Settings,
    pub gate: Rc<Gate>,
    pub hands: Rc<dyn Hands>,
    pub ring: Rc<FrameRing>,
    pub hold: Rc<FrameHold>,
    pub elements: Rc<ElementStore>,
    pub tasks: Rc<Tasks>,
    pub journal: Rc<dyn Journal>,
    /// Kept from run to run: the field that one clicked is where the next
    /// one types.
    pub forecast: Rc<RefCell<Forecast>>,
    pub rows: Rc<Rows>,
    pub clock: SessionClock,
}

/// A line on its way to the client.
pub struct Step {
    cmd: Command,
    planned: Planned,
    /// The gate's check. It started when the line was written.
    check: Job<Verdict>,
    marks: Marks,
}

pub struct Runner {
    parts: Parts,
    /// What the user asked for.
    task: String,
    pub(crate) halt: Halt,
    pub(crate) story: Story,
    pub(crate) reaction: Reaction,
    pub(crate) repeats: RefCell<RepeatGuard>,
    /// Zooms for the next prompt: the area and its pixels.
    pub(crate) zooms: RefCell<Vec<(Area, Rc<Frame>)>>,
    turned: RefCell<Turned>,
    /// The elements the model was shown.
    table: RefCell<Option<Rc<ElementTable>>>,
    /// The app the last `open` brought.
    opened: RefCell<Option<String>>,
    drawings: Drawings,
    unseen: Unseen,
    /// The buttons that lines of this run hold, and where each went down.
    mouse_down: RefCell<BTreeMap<Button, Point>>,
    /// The last line with a place did not run, because that looked different by
    /// then.
    looked_different: Cell<bool>,
    pub(crate) typed: Cell<Typed>,
    /// So many lines have run that can change the screen, or gave it time to.
    have_run: Cell<usize>,
}

impl Runner {
    pub fn new(task: impl Into<String>, parts: Parts) -> Runner {
        parts.forecast.borrow_mut().new_run(&parts.hands.report());
        Runner {
            task: task.into(),
            halt: Halt::default(),
            story: Story::default(),
            reaction: Reaction::default(),
            repeats: RefCell::default(),
            zooms: RefCell::default(),
            turned: RefCell::default(),
            table: RefCell::default(),
            opened: RefCell::default(),
            drawings: Drawings::new(parts.settings.draw),
            unseen: Unseen::default(),
            mouse_down: RefCell::default(),
            looked_different: Cell::default(),
            typed: Cell::default(),
            have_run: Cell::default(),
            parts,
        }
    }

    pub(crate) fn parts(&self) -> &Parts {
        &self.parts
    }

    pub(crate) fn task(&self) -> &str {
        &self.task
    }

    pub(crate) fn table(&self) -> Option<Rc<ElementTable>> {
        self.table.borrow().clone()
    }

    pub(crate) fn opened(&self) -> Option<String> {
        self.opened.borrow().clone()
    }

    /// End the run. The first reason is the one the user hears.
    pub fn stop(&self, why: &str) {
        self.halt.stop(why);
    }

    /// Something happened to the drawings on the client's screen.
    pub fn drawings_changed(&self, event: &DrawEvent) {
        self.drawings.changed(event);
        self.story.tell_once(drawing_news(event));
    }

    /// Every line so far and how it ended.
    pub fn lines(&self) -> Vec<Ended> {
        self.story.lines().clone()
    }

    /// The last words for the user.
    pub fn last_words(&self) -> String {
        self.story.last_words()
    }

    /// Run lines nobody planned: the user's own, or a voice model's. Returns
    /// what ran and how it ended, one entry per line.
    pub async fn act(&self, lines: &[String]) -> Result<Vec<Ended>, String> {
        let Parts {
            settings,
            ring,
            hold,
            clock,
            ..
        } = &self.parts;
        // An app that has held them all back since it was started shows none, and the user gets out of there all the
        // same.
        let is_blind = || settings.blind || hold.is_on() && !need_a_look(lines, settings.platform);
        let unseen = || is_blind().then(|| Rc::new(Frame::unseen(clock.now())));
        let frame = ring.newest().or_else(unseen).ok_or("need a frame")?;
        self.start_turn();
        let commands = self.read_all(lines, &frame).await?;
        if commands.is_empty() {
            return Err("need at least one command".into());
        }
        let work = async {
            for cmd in commands {
                if has_a_place(&cmd) {
                    // A line before it may have opened a dialog: the gate names
                    // what a click lands on from the newest table.
                    let newest = self.parts.ring.newest().unwrap_or_else(|| frame.clone());
                    match cmd.verb {
                        // A picture that is being painted never holds still, so
                        // its table would come late for every stroke. The app is
                        // asked about each of its places anyway.
                        Verb::Trace(_) => drop(self.table.replace(self.parts.elements.read_for(&newest))),
                        _ => self.look(&newest).await,
                    }
                }
                let marks = Marks::at(self.parts.clock.now(), frame.t);
                self.run(self.plan(cmd, &frame, marks), &frame).await;
                if self.halt.is_set() || self.turned.borrow().refused {
                    break;
                }
            }
        };
        let _ = unless(self.halt.stop_asked(), work).await;
        self.let_go().await;
        Ok(self.lines())
    }

    /// The lines planned so far have run: start afresh on `frame`. Returns
    /// what the last turn did.
    pub(crate) async fn new_turn(&self, frame: &Rc<Frame>) -> Turned {
        self.parts.rows.begin(Some(frame));
        self.look(frame).await;
        self.start_turn()
    }

    fn start_turn(&self) -> Turned {
        self.drawings.new_turn();
        self.repeats.borrow_mut().new_turn();
        self.parts.forecast.borrow_mut().new_turn(self.parts.gate.held());
        self.turned.take()
    }

    async fn look(&self, frame: &Frame) {
        self.table
            .replace(self.parts.elements.wait_for(frame, TABLE_WAIT).await);
    }

    pub(crate) fn turned(&self) -> Turned {
        self.turned.take()
    }

    /// Start checking a line while the lines before it still run.
    pub(crate) fn plan(&self, cmd: Command, frame: &Rc<Frame>, marks: Marks) -> Step {
        let Parts {
            gate, hands, forecast, ..
        } = &self.parts;
        let (table, report) = (self.table(), hands.report());
        let elements = table.as_ref().map(|table| &table.elements);
        let ask = |place| match place {
            Where::Under(at) => hands.under(at, frame),
            Where::Command(way) => hands.command(way),
            Where::Robbed => hands.keys(),
            Where::Keys if self.needs_the_keys(&cmd) => self.keys_for(&cmd),
            Where::Keys => Box::pin(ready(None)),
        };
        let mut planned = forecast.borrow_mut().plan(&cmd, elements, &report, ask);
        planned.after = self.have_run.get();
        let check = {
            let (gate, cmd, frame) = (gate.clone(), cmd.clone(), frame.clone());
            let (context, planned) = (self.context(), planned.clone());
            Job::spawn(async move {
                gate.assess(&cmd, Some(&frame), &context, &planned.landing().await, true)
                    .await
            })
        };
        Step {
            cmd,
            planned,
            check,
            marks,
        }
    }

    /// What has them says what to ask the user about, and whether a text has a
    /// place to go.
    fn needs_the_keys(&self, cmd: &Command) -> bool {
        self.parts.gate.asks() || types_a_text(cmd)
    }

    /// What has the keys as this line begins. A text goes into whatever it is,
    /// and waits for no app that has not said it yet.
    fn keys_for(&self, cmd: &Command) -> Asked {
        let hands = &self.parts.hands;
        match cmd.typed().is_none_or(has_line_break) {
            true => hands.keys_once_told(),
            false => hands.keys(),
        }
    }

    /// What the gate knows about the run.
    fn context(&self) -> String {
        let task = self.parts.settings.request.as_ref().unwrap_or(&self.task);
        format!("Task: {task}\nRecent: {}", self.story.recent(4))
    }

    /// Run a line in its turn.
    pub(crate) async fn run(&self, step: Step, frame: &Rc<Frame>) {
        let cmd = step.cmd.clone();
        // As `verify` has it of `done`.
        if let Verb::Say(words) = &cmd.verb
            && self.typed.get() == Typed::Only
            && says_sent(words)
        {
            return self.ended(&cmd, How::Skipped(format!("not said: {ONLY_TYPED}")));
        }
        self.turned.borrow_mut().wrote(&cmd);
        let Some(ran) = self.attempt(step, frame).await else {
            return;
        };
        self.took_effect(&cmd, ran, frame).await;
        // A model is told to write `answer` for what is long, and often says it.
        if self.parts.settings.draw
            && let Verb::Say(words) = &cmd.verb
            && let Some(card) = answer_card(words)
        {
            let marks = Marks::at(self.parts.clock.now(), frame.t);
            self.attempt(self.plan(card, frame, marks), frame).await;
        }
    }

    /// Tell the client what else is known about earlier lines.
    pub(crate) fn update_clocks(&self) {
        let limit = self.parts.settings.reaction.as_secs_f64();
        for (id, marks) in self.unseen.look(&self.parts.ring, limit) {
            self.parts.hands.clocks(id, &marks);
        }
    }

    /// The model is asked with a frame from `seen`.
    pub(crate) fn shown(&self, seen: f64) {
        self.update_clocks();
        for (id, marks) in self.unseen.show(seen, self.parts.clock.now()) {
            self.parts.hands.clocks(id, &marks);
        }
    }

    /// Only a line that names an element by its number has to wait for the
    /// elements.
    async fn read_all(&self, lines: &[String], frame: &Frame) -> Result<Vec<Command>, String> {
        let read = |table: Option<Rc<ElementTable>>| {
            let elements = table.as_ref().map(|table| &table.elements);
            let read = |line: &String| self.read(line, frame, elements);
            lines.iter().map(read).collect::<Result<Vec<_>, _>>()
        };
        if let Ok(commands) = read(None) {
            return Ok(commands);
        }
        self.look(frame).await;
        read(self.table())
    }

    /// A line of somebody who counts in pixels.
    fn read(&self, line: &str, frame: &Frame, elements: Option<&Elements>) -> Result<Command, String> {
        if line.contains(['\n', '\r']) {
            return Err(format!("more than one line: {line:?}"));
        }
        let grammar = Grammar {
            scale: Scale::Pixels(frame.width.into(), frame.height.into()),
            elements,
            windows: self.parts.settings.platform == Platform::Windows,
        };
        match grammar.read(line) {
            Some(Ok(cmd)) => Ok(cmd),
            Some(Err(rejected)) => Err(format!("{BAD_LINE} {line:?}: {}", rejected.reason)),
            None => Err(format!("not a command: {line:?}")),
        }
    }
}

/// Any of these lines was written for what the screen shows. With the others nobody waits for a picture: they get the
/// user out of what the app does not show.
pub fn need_a_look(lines: &[String], platform: Platform) -> bool {
    let grammar = Grammar {
        windows: platform == Platform::Windows,
        ..Grammar::default()
    };
    let on_mac = platform == Platform::Macos;
    let needs_none = |line: &String| matches!(grammar.read(line), Some(Ok(cmd)) if !cmd.is_about_the_screen(on_mac));
    !lines.iter().all(needs_none)
}

/// It lands on what is at a place, or under the pointer.
fn has_a_place(cmd: &Command) -> bool {
    let is_button = matches!(cmd.verb, Verb::Hold(Hold::Mouse(_)) | Verb::Release(_));
    is_button || cmd.point().is_some()
}

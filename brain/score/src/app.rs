//! The app at the other end of the brain. It opens a session as the app for the Mac does, runs the lines on the drawn
//! Mac one after another and puts back those that are not wanted any more. It answers what is asked about its screen,
//! and says yes when the order says that they do. What it hears and does it writes down.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::convert::Infallible;
use std::rc::Rc;
use std::time::Duration;

use dardo_kernel::connection::Message;
use dardo_kernel::job::unless;
use dardo_kernel::wire::Wire;
use dardo_lines::drawing::Shape;
use dardo_lines::{Point, Verb, received};
use dardo_protocol::brain::{
    self, AxElement, AxFocus, AxResult, ClientState, CommandResult, CommandResults, InputTextAppend, LiveStart,
    Order as Asked, PlanUpdated, RecordSet, Speaker, StepState,
};
use dardo_protocol::{AxQuery, BrainEvent, Label, NotDone, WireCommand, ev};
use dardo_undo::Taken;
use futures_util::future::join3;
use serde_json::{Map, json};
use tokio::sync::Notify;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::time::sleep;

use crate::back::Back;
use crate::busy::Busy;
use crate::diary::Diary;
use crate::greeting::greeting;
use crate::happened::{Ran, What};
use crate::mac::{Did, Mac, No};
use crate::order::Order;
use crate::screen::{HEIGHT, Screen, WIDTH};
use crate::yes::Yes;

/// How often the brain hears about the Mac.
const REPORTS: Duration = Duration::from_millis(500);
/// Of an error that says that the brain could not read what the app told it.
const UNREADABLE: &str = "bad_event";

pub struct App {
    wire: Rc<Wire>,
    diary: Rc<Diary>,
    screen: Screen,
    /// As it is when an order begins.
    at_first: Mac,
    mac: RefCell<Mac>,
    back: RefCell<Back>,
    order: RefCell<Rc<Order>>,
    /// The first one runs.
    lines: RefCell<VecDeque<WireCommand>>,
    news: Notify,
    stopped: Notify,
    /// The names of the lines of the order that have begun.
    begun: RefCell<Vec<String>>,
    /// The last line that was done.
    last: RefCell<Option<String>>,
    pointer: Cell<Point>,
    busy: RefCell<Busy>,
    is_live: Cell<bool>,
    yes: Rc<Yes>,
    /// Somebody wants to know when they have finished, as Dardo holds it.
    notes_words: Cell<bool>,
    /// What nobody has drawn. The test ends with that.
    failed: RefCell<Option<String>>,
}

impl App {
    /// `brain`: where it hears the app.
    pub fn open(mac: Mac, diary: Rc<Diary>, brain: UnboundedSender<Message>) -> Rc<App> {
        let wire = Rc::new(Wire::new(brain));
        wire.tell(ev::SESSION_CREATE, &greeting());
        Rc::new(App {
            screen: Screen::new(wire.clone()),
            yes: Yes::new(wire.clone(), diary.clone()),
            wire,
            diary,
            mac: RefCell::new(mac.clone()),
            back: RefCell::default(),
            at_first: mac,
            order: RefCell::default(),
            lines: RefCell::default(),
            news: Notify::new(),
            stopped: Notify::new(),
            begun: RefCell::default(),
            last: RefCell::default(),
            pointer: Cell::default(),
            busy: RefCell::default(),
            is_live: Cell::default(),
            notes_words: Cell::default(),
            failed: RefCell::default(),
        })
    }

    /// Until the brain is gone.
    pub async fn work(self: Rc<Self>, mut heard: UnboundedReceiver<Message>) {
        let listens = async {
            while let Some(message) = heard.recv().await {
                // It has no voice here.
                let Message::Text(text) = message else { continue };
                match BrainEvent::parse(&text) {
                    Ok(event) => self.hears(event),
                    Err(why) => self.fails(why),
                }
            }
        };
        let _ = unless(listens, join3(self.screen.shows(), self.reports(), self.runs_lines())).await;
    }

    pub fn turns_live_on(&self) {
        let start = LiveStart {
            provider: None,
            speak: Some(false),
        };
        self.wire.tell(ev::LIVE_START, &start);
    }

    pub fn sets(&self, changed: &brain::SessionUpdate) {
        self.wire.tell(ev::SESSION_UPDATE, changed);
    }

    pub fn notes_words(&self) {
        self.notes_words.set(true);
    }

    pub fn keeps_a_record(&self) {
        self.wire.tell(ev::RECORD_SET, &RecordSet { on: true });
    }

    /// The brain hears them.
    pub fn is_live(&self) -> bool {
        self.is_live.get()
    }

    /// What the microphone gives.
    pub fn sounds(&self, sound: &[i16]) {
        self.wire.hear(sound);
    }

    pub fn types(&self, text: String) {
        self.diary.notes(What::Types(text.clone()));
        let typed = InputTextAppend {
            text,
            replay: None,
            spoken: None,
        };
        self.wire.tell(ev::INPUT_TEXT_APPEND, &typed);
    }

    /// The Mac is as at first, with the app of this order in front. The error: there is no such app.
    pub fn begins(&self, order: Rc<Order>) -> Result<(), String> {
        let app = self.at_first.called(&order.front);
        let app = app.ok_or_else(|| format!("{}: no app on this Mac is called {}", order.id, order.front))?;
        let mac = Mac {
            front: app.name.clone(),
            ..self.at_first.clone()
        };
        if self.mac.replace(mac) != *self.mac.borrow() {
            self.screen.changes(Duration::ZERO);
        }
        self.back.take();
        self.begun.take();
        self.order.replace(order);
        Ok(())
    }

    pub fn is_busy(&self) -> bool {
        self.busy.borrow().is() || !self.lines.borrow().is_empty() || self.yes.is_asked()
    }

    /// What it still waits for, for whoever wants to know why an order never ends.
    pub fn busy(&self) -> Busy {
        self.busy.borrow().clone()
    }

    /// Why nobody can go on with this play.
    pub fn failed(&self) -> Option<String> {
        self.failed.borrow().clone()
    }

    pub fn mac(&self) -> Mac {
        self.mac.borrow().clone()
    }

    fn fails(&self, why: String) {
        self.failed.borrow_mut().get_or_insert(why);
    }

    fn hears(&self, event: BrainEvent) {
        self.busy.borrow_mut().hears(&event);
        match event {
            BrainEvent::Commands(batch) => {
                self.lines.borrow_mut().extend(batch.cmds);
                self.news.notify_one();
            }
            BrainEvent::Label(news) => self.is_labelled(Label::parse(&news.label)),
            BrainEvent::AxQuery(query) => self.wire.tell(ev::AX_RESULT, &self.finds(query)),
            BrainEvent::ConfirmRequest(request) => {
                let after = self.order.borrow().yes.map(Duration::from_millis);
                self.yes.asks(request, after);
            }
            BrainEvent::LiveState(state) => {
                self.is_live.set(state.on);
                state.error.into_iter().for_each(|why| self.fails(why));
            }
            BrainEvent::LiveActivity(activity) if activity.who == Speaker::User => self.yes.they_talk(activity.active),
            BrainEvent::LiveTranscript(said) if said.role == Speaker::Agent && !said.text.is_empty() => {
                self.tells(said.text);
            }
            // Dardo ends its own answers with no words.
            BrainEvent::LiveTranscript(said)
                if self.notes_words.get() && said.role == Speaker::User && said.is_final == Some(true) =>
            {
                self.diary.notes(What::Hears(said.text));
            }
            BrainEvent::Say(said) => self.tells(said.text),
            BrainEvent::Error(error) if error.code == UNREADABLE => self.fails(error.message),
            BrainEvent::Error(error) => self.tells(error.message),
            BrainEvent::PlanUpdated(plan) => self.tells(listed(&plan)),
            BrainEvent::OrderEnded(Asked { said, ended, why, .. }) => {
                let how = ended;
                self.diary.notes(What::IsOver { said, how, why });
            }
            // What the brain says to itself, and what only moves something on a real screen.
            _ => {}
        }
    }

    fn tells(&self, words: String) {
        self.diary.notes(What::IsTold(words));
    }

    /// `None`: this app is older than that label.
    fn is_labelled(&self, label: Option<Label>) {
        if label.is_some_and(Label::is_rest) {
            // No line is wanted any more.
            self.lines.borrow_mut().clear();
            self.stopped.notify_waiters();
        }
        if label != Some(Label::Asking) {
            self.yes.is_over();
        }
    }

    fn finds(&self, query: AxQuery) -> AxResult {
        let mac = self.mac.borrow();
        let elements = match query {
            // No program here keeps a text waiting, and no app has menus.
            AxQuery { unread: Some(true), .. } | AxQuery { menus: Some(true), .. } => vec![],
            AxQuery { chooses: Some(_), .. } => vec![],
            AxQuery { focus: Some(true), .. } => mac.typed_into().into_iter().collect(),
            AxQuery { at: Some(at), .. } => mac.under((at.x, at.y)).into_iter().collect(),
            AxQuery { opens: Some(name), .. } => {
                mac.called(&name).map(|app| app_called(&app.name)).into_iter().collect()
            }
            _ => mac.shown(),
        };
        AxResult {
            query_id: query.query_id,
            elements,
            ..AxResult::default()
        }
    }

    async fn reports(&self) -> Infallible {
        loop {
            self.wire.tell(ev::CLIENT_STATE, &self.state());
            sleep(REPORTS).await;
        }
    }

    fn state(&self) -> ClientState {
        let mac = self.mac.borrow();
        let (x, y) = self.pointer.get();
        ClientState {
            held: vec![],
            frontmost_app: Some(mac.front.clone()),
            frontmost_bundle: mac.app().map(|app| app.bundle.clone()),
            pointer: brain::Point {
                x: x as f64,
                y: y as f64,
            },
            drive_consent: Some(true),
            ax_focus: mac.typed_into().map(|field| AxFocus {
                role: field.role,
                title: field.title.unwrap_or_default(),
                context: None,
                takes_text: field.takes_text,
                after_cmd: self.last.borrow().clone(),
                hidden: None,
            }),
            works_in: None,
            frames_held: None,
            app_asks: None,
            // They only talk here.
            acts: None,
        }
    }

    async fn runs_lines(&self) -> Infallible {
        loop {
            let next = self.lines.borrow().front().cloned();
            let Some(line) = next else {
                self.news.notified().await;
                continue;
            };
            if unless(self.stopped.notified(), self.runs(&line)).await.is_ok() {
                self.lines.borrow_mut().pop_front();
            }
        }
    }

    async fn runs(&self, line: &WireCommand) {
        if let Some(lines) = &line.undoes {
            return self.puts_back(&line.cmd_id, lines).await;
        }
        let order = self.order.borrow().clone();
        self.begun.borrow_mut().push(line.cmd_id.clone());
        let (at, takes) = (self.wire.clock.now(), Duration::from_millis(order.takes));
        let did = match order.fails == Some(self.begun.borrow().len()) {
            true => Err("it did not work".to_owned()),
            false => self.is_seen(|| self.does(line)),
        };
        let (did, error) = match did {
            Ok(did) => (did, None),
            Err(why) => (Did::default(), Some(why)),
        };
        let place = self.diary.notes(What::Runs(Ran {
            line: line.line.clone(),
            on: did.on,
            effects: did.effects,
            came: None,
            takes: order.takes,
        }));
        // Whoever refuses it does so at once.
        if error.as_deref().and_then(NotDone::of) != Some(NotDone::OnlyAfterTheEnd) {
            sleep(takes).await;
        }
        self.diary.is_done(place, error.clone().map_or(Ok(()), Err));
        let result = CommandResult {
            cmd_id: line.cmd_id.clone(),
            ok: error.is_none(),
            at,
            error,
            observed: did
                .opened
                .map(|app| Map::from_iter([("opened_app".into(), json!(app))])),
        };
        self.wire
            .tell(ev::COMMAND_RESULTS, &CommandResults { results: vec![result] });
        self.last.replace(Some(line.cmd_id.clone()));
    }

    /// What these did. It takes as long as a line. Whether the user has `untouched` the Mac since then nobody has to
    /// ask: here they only talk.
    async fn puts_back(&self, id: &str, lines: &[String]) {
        let (at, takes) = (self.wire.clock.now(), Duration::from_millis(self.order.borrow().takes));
        let taken = self.is_seen(|| self.back.borrow_mut().takes_back(lines, &mut self.mac.borrow_mut()));
        let numbers = |names: &[String]| {
            let begun = self.begun.borrow();
            let number = |name: &String| begun.iter().position(|line| line == name);
            names.iter().filter_map(number).collect::<Vec<usize>>()
        };
        let numbered = |thing: &Taken<String>| Taken {
            lines: numbers(&thing.lines),
            what: thing.what,
            became: thing.became,
        };
        self.diary.notes(What::PutsBack {
            lines: numbers(lines),
            became: taken.iter().map(numbered).collect(),
        });
        sleep(takes).await;
        let result = CommandResult {
            cmd_id: id.into(),
            ok: true,
            at,
            error: None,
            observed: Some(Map::from_iter([("taken".into(), json!(taken))])),
        };
        self.wire
            .tell(ev::COMMAND_RESULTS, &CommandResults { results: vec![result] });
    }

    /// The screen shows what this changed once the line is over and it has drawn it.
    fn is_seen<T>(&self, does: impl FnOnce() -> T) -> T {
        let before = self.mac();
        let did = does();
        if self.mac() != before {
            let order = self.order.borrow();
            self.screen.changes(Duration::from_millis(order.takes + order.draws));
        }
        did
    }

    /// The error is the one for the brain.
    fn does(&self, line: &WireCommand) -> Result<Did, String> {
        let unknown = || self.fails(format!("nobody has drawn what comes of this line: {}", line.line));
        let command = match received(line, Some((WIDTH, HEIGHT)), None, false) {
            Ok(command) => command,
            Err(why) => {
                unknown();
                return Err(why);
            }
        };
        if let Verb::Draw(drawing) = &command.verb
            && drawing.shape == Shape::Answer
        {
            self.tells(drawing.words.clone());
            return Ok(Did::default());
        }
        if let Some(at) = command.end_point() {
            self.pointer.set(at);
        }
        let mut back = self.back.borrow_mut();
        let did = back.does(&line.cmd_id, line.keeps, &command, &mut self.mac.borrow_mut());
        did.map_err(|no| match no {
            No::Fails(why) => why.as_str().into(),
            No::Waits => NotDone::OnlyAfterTheEnd.saying("unknown"),
            No::Unknown => {
                unknown();
                "nobody has drawn it".into()
            }
        })
    }
}

fn app_called(name: &str) -> AxElement {
    AxElement {
        role: "AXApplication".into(),
        title: Some(name.into()),
        ..AxElement::default()
    }
}

/// The list that they see, with how far each part of it is.
fn listed(plan: &PlanUpdated) -> String {
    let part = |(place, words): (usize, &String)| {
        let how = match plan.state(place) {
            StepState::ToCome => "to come",
            StepState::Now => "now",
            StepState::Waits => "waits",
            StepState::Done => "done",
            StepState::Skipped(_) => "skipped",
            StepState::Failed(_) => "failed",
        };
        format!("{words} ({how})")
    };
    let parts: Vec<String> = plan.steps.iter().enumerate().map(part).collect();
    parts.join(", ")
}

#[cfg(test)]
mod tests;

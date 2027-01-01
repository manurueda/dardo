//! What the planner and the safety gate ask of the app during one run.

use std::cell::{Cell, RefCell};
use std::future::pending;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use dardo_gate::rules::{DANGEROUS, TOO_MUCH};
use dardo_gate::{Action, Ask, AskedFor, Came, Confirm, Effects, Looked, Reply, Verdict, hides, is_password};
use dardo_instant::Last;
use dardo_kernel::{Frame, FrameRing, Platform, SessionClock};
use dardo_lines::{Area, Command, Element, Hold, Page, Point, Verb, clean, sent};
use dardo_planner::{
    Copied, Hands, Line, LineId, Marks, Posted, Ran, Report, Unseen, may_bring_another_page, moves_focus,
};
use dardo_protocol::brain::{self, CommandResult, InkDraw, InkShape, SafetyEvent, SafetyOutcome};
use dardo_protocol::{AxPlace, ElementRef, Keeps, Label, Mode, NotDone, Payment, WireCommand, WireImage, ev};
use dardo_text::text::prefix;
use futures_util::future::{LocalBoxFuture, ready};

use super::asked::Asked;
use super::client::{Client, Money, NAMES_WITHIN, Silence, TELLS_WITHIN, Wording, is_observed, observed};
use super::paying::Paying;
use super::repeating::{Answer, TAKES_ITS_TIME};
use super::reported::name;
use super::terms::{Terms, is_app_name};
use super::trace::{Asking, Trace};
use super::workplace::acts_on_an_app;

/// How long an app may take to move the keys after a click, a Tab or a
/// shortcut, in seconds. Until then it says where they were.
const SETTLES: f64 = 0.04;
const INSPECT_SHOWS_MS: u64 = 1200;
/// Of what a list says, in characters.
const MAX_CHOSEN: usize = 80;

pub struct RunHands {
    client: Rc<Client>,
    terms: Rc<Terms>,
    clock: SessionClock,
    asked: Rc<Asked>,
    trace: Trace,
    mode: Mode,
    /// The line whose turn it is.
    line: Cell<LineId>,
    written: RefCell<String>,
    /// The app showed where that line will act.
    previewed: Cell<bool>,
    /// That place.
    at: Cell<Option<AxPlace>>,
    /// That line sends a message to somebody, for all that anybody knows.
    is_a_message: Cell<bool>,
    /// The user knows that the clipboard is no longer theirs.
    told_clipboard: Cell<bool>,
    /// What the app shows.
    ring: Rc<FrameRing>,
}

impl RunHands {
    /// For a run in the mode the session is in now, and for what they `asked`.
    pub fn new(
        client: Rc<Client>,
        terms: Rc<Terms>,
        clock: SessionClock,
        asked: Rc<Asked>,
        trace: Trace,
        ring: Rc<FrameRing>,
    ) -> RunHands {
        RunHands {
            mode: terms.mode(),
            client,
            terms,
            clock,
            asked,
            trace,
            line: Cell::default(),
            written: RefCell::default(),
            previewed: Cell::default(),
            at: Cell::default(),
            is_a_message: Cell::default(),
            told_clipboard: Cell::default(),
            ring,
        }
    }

    /// Ends once that is no longer there, as far as the app can tell.
    async fn leaves(&self, on: Option<Arc<Element>>) {
        match on.filter(|_| self.terms.can("ax.kept")) {
            Some(on) => self.client.leaves(&on, self.at.get()).await,
            None => pending().await,
        }
    }

    /// They are asked about money. The request holds on to what follows it from then on.
    /// `before`: see [`Ask::again`].
    fn money(&self, again: String, payment: Option<Payment>, before: Option<Came>) -> Money {
        // The same yes, to a text.
        let Some(payment) = payment else {
            self.asked.tells_to_pay();
            return Money {
                again,
                ..Money::default()
            };
        };
        let may_be_it = before.is_some_and(|came| came != Came::Nothing);
        let is_next = may_be_it || self.asked.may_be_paid().is_some();
        let may_be_paid = is_next || before.is_some() || self.asked.was_refused();
        let is_shown = self.terms.can("payments");
        let paying = is_shown.then(|| Rc::new(Paying::new(self.client.wire.clone(), may_be_paid)));
        self.asked.pays(paying.clone(), payment.clone());
        // With the sum its card would look like the one before. Without it the question stands
        // there, which says that this can be the second time.
        let payment = if is_next { Payment::default() } else { payment };
        Money {
            again,
            payment: Some(payment),
            paying,
        }
    }

    fn command(&self, line: Line) -> WireCommand {
        let Line { id, cmd, frame, .. } = line;
        let (written, reach) = sent(cmd, frame.height);
        WireCommand {
            cmd_id: name(id),
            line: written,
            frame_seq: (!frame.is_unseen()).then_some(frame.seq as u32),
            mode: Some(self.mode),
            element: cmd.target().map(|target| ElementRef {
                table: target.list.clone(),
                n: target.number,
            }),
            ax_only: line.ax_only.then_some(true),
            sends: line.sends.then_some(true),
            own: line.own.then_some(true),
            to_read: cmd.is_to_read().then_some(true),
            image: line.picture.map(image),
            reach,
            keeps: self.keeps(cmd),
            undoes: None,
            untouched: None,
        }
    }

    /// How much of what this line changes the app has to keep, to put it back. `None`: it cannot do that, or there is no
    /// list that says what goes back.
    fn keeps(&self, cmd: &Command) -> Option<Keeps> {
        let goes_back = self.asked.has_a_list() && self.takes_back();
        goes_back.then(|| match cmd.verb {
            // Nothing can put that back, and what is down has to come up all the same.
            Verb::Release(_) => Keeps::WhatItCan,
            _ if self.asked.has_finished() => Keeps::WhatItCan,
            _ => Keeps::Everything,
        })
    }

    /// What the line is on. What it types where a password, a card or a code belongs stays out of the record.
    fn notes(&self, cmd: &Command, verdict: &Verdict) {
        self.trace.is_on(verdict.shown());
        let writes = cmd.typed().is_some() || !cmd.keys().is_empty();
        match verdict.target.as_deref().filter(|_| writes) {
            Some(target) if is_password(target) => self.trace.hides_words(),
            Some(target) if hides(target) => self.trace.hides_numbers(),
            _ => {}
        }
    }

    /// Some lines show the user something, too.
    fn show(&self, cmd: &Command) {
        match &cmd.verb {
            Verb::Say(text) => self.say(text),
            &Verb::Inspect(Area { x, y, w, h }) => {
                let frame = InkDraw {
                    shape: InkShape::Rect,
                    x,
                    y,
                    w,
                    h,
                    ttl_ms: INSPECT_SHOWS_MS,
                };
                self.client.wire.tell(ev::INK_DRAW, &frame);
            }
            _ => {}
        }
    }

    fn say(&self, text: &str) {
        self.client.says(text);
        self.client.did(Last::said(self.clock.now()));
    }

    fn note_focus(&self, cmd: &Command, id: LineId) {
        if !moves_focus(cmd, self.terms.platform) {
            return;
        }
        let now = self.clock.now();
        self.client.reported.focus_moved(now, id);
        // Plain text stays in the field that it goes into.
        if cmd.typed().is_none_or(|text| text.contains(char::is_control)) {
            self.client.settles.set(now + SETTLES);
        }
    }
}

impl Hands for RunHands {
    fn report(&self) -> Report {
        self.client.reported.report(self.client.last_line())
    }

    fn app_asks(&self, since: &Frame) -> Option<String> {
        self.client.app_questions.since(since)
    }

    fn under(&self, (x, y): Point, frame: &Frame) -> LocalBoxFuture<'static, Option<Arc<Element>>> {
        if !self.terms.can("ax.at") {
            return Box::pin(ready(None));
        }
        let client = self.client.clone();
        let frame_seq = frame.seq as u32;
        Box::pin(async move {
            let found = client.under(AxPlace { x, y, frame_seq }).await;
            found.unwrap_or_else(|_| Some(silent())).map(Arc::new)
        })
    }

    fn command(&self, way: String) -> LocalBoxFuture<'static, Option<Arc<Element>>> {
        if !self.terms.can("ax.menus") {
            return Box::pin(ready(None));
        }
        let client = self.client.clone();
        Box::pin(async move { client.command(way).await.map(Arc::new) })
    }

    fn keys(&self) -> LocalBoxFuture<'static, Option<Arc<Element>>> {
        if !self.terms.can("ax.focus") {
            return Box::pin(ready(None));
        }
        let (client, clock) = (self.client.clone(), self.clock);
        let within = self.asked.one_yes().map_or(NAMES_WITHIN, |_| TAKES_ITS_TIME);
        Box::pin(async move { client.focused(clock, within).await.map(Arc::new) })
    }

    fn keys_once_told(&self) -> LocalBoxFuture<'static, Option<Arc<Element>>> {
        let platform = self.terms.platform;
        if !self.terms.can("ax.focus") {
            // Windows says nothing of a window that is not in front, and its "Pay 40 €" was pressed.
            let gets_keys = self.mode == Mode::Background && platform == Platform::Windows;
            return Box::pin(ready(gets_keys.then(|| Arc::new(silent()))));
        }
        // Of the keys the app for the Mac does not tell one from the other.
        if platform == Platform::Macos {
            return self.keys();
        }
        let (client, clock) = (self.client.clone(), self.clock);
        Box::pin(async move { client.focused_once_told(clock, NAMES_WITHIN).await.map(Arc::new) })
    }

    fn can_tell(&self, places: &[Point]) -> bool {
        self.terms.can(if places.is_empty() { "ax.focus" } else { "ax.at" })
    }

    fn knows(&self, reader: &str) -> bool {
        self.asked.knows(reader)
    }

    fn may_have_theirs(&self) -> Option<String> {
        self.asked.may_have_theirs()
    }

    fn may_be_paid_by<'a>(&'a self, button: &'a Element, pays: bool) -> LocalBoxFuture<'a, bool> {
        Box::pin(async move {
            if !self.asked.can_be_tried_again() {
                return false;
            }
            self.asked.comes_back_to(button);
            if pays
                && self.asked.was_pressed()
                && let Some(listed) = self.in_front().await
            {
                self.asked.goes_on_to(button, &listed);
            }
            self.asked.may_be_paid_by(button)
        })
    }

    fn may_send_unseen<'a>(&'a self, cmd: &'a Command, on: Option<&'a Element>) -> LocalBoxFuture<'a, Option<Unseen>> {
        Box::pin(async move { self.asked.one_yes()?.may_send_unseen(cmd, on).await })
    }

    fn unseen_chat_of(&self) -> Option<String> {
        self.asked.unseen_chat_of()
    }

    fn they_talk(&self) -> Option<LocalBoxFuture<'_, ()>> {
        Some(Box::pin(self.client.they_talk()?))
    }

    fn begin(&self, cmd: &Command, frame: &Frame) -> LineId {
        if cmd.typed().is_some() {
            self.asked.types();
        }
        let id = self.client.begin_line();
        let acts = cmd.acts() && !matches!(cmd.verb, Verb::Copy(_)) && self.mode != Mode::Guide;
        let (target, frame_seq) = (acts.then(|| place(cmd)).flatten(), frame.seq as u32);
        self.line.set(id);
        self.written.replace(cmd.to_string());
        self.trace.is_for(if acts { self.app() } else { None });
        self.previewed.set(target.is_some());
        self.at.set(target.map(|(x, y)| AxPlace { x, y, frame_seq }));
        if let Some(one_yes) = self.asked.one_yes() {
            one_yes.begins(cmd, self.at.get());
        }
        let started = SafetyEvent {
            cmd_id: name(id),
            frame_seq: target.map(|_| frame_seq),
            target: target.map(|(x, y)| brain::Point {
                x: x as f64,
                y: y as f64,
            }),
            ..SafetyEvent::default()
        };
        self.client.wire.tell(ev::SAFETY_STARTED, &started);
        id
    }

    fn run<'a>(&'a self, line: Line<'a>) -> LocalBoxFuture<'a, Result<Ran, String>> {
        let (id, cmd, is_a_message, pays) = (line.id, line.cmd, line.is_a_message, line.pays);
        self.show(cmd);
        self.client.wire.show(Label::Working);
        if acts_on_an_app(cmd) {
            self.trace.goes_out();
            // Who scrolls only reads on.
            if !matches!(cmd.verb, Verb::Scroll { .. }) {
                self.asked.acts();
            }
        }
        if may_bring_another_page(cmd, line.on, self.terms.platform) {
            self.asked.moves_on();
        }
        // Before it is, in case nobody waits for the answer.
        if pays {
            self.asked.presses_to_pay(line.on);
        }
        // A dry run only says it.
        let for_good = match self.mode.posts_nothing() {
            true => Effects::new(),
            false => self.asked.does(&line.for_good),
        };
        let on = line.on;
        let one_yes = self.asked.one_yes();
        one_yes.iter().for_each(|one_yes| one_yes.runs());
        let under_way = self.asked.runs(id, cmd.verb.name());
        let done = self.client.run(self.command(line));
        let paying = self.asked.paying().filter(|paying| paying.is_pressed());
        // From now on, in case nobody waits for the answer, and once more when
        // it is here.
        self.note_focus(cmd, id);
        let is_on_their_list = is_a_message && self.asked.goes_out();
        Box::pin(async move {
            let result = done.await;
            under_way.ends(self.app(), result.is_ok());
            self.note_focus(cmd, id);
            let not_done = result.as_ref().err().and_then(|why| NotDone::of(why));
            if let Some(one_yes) = one_yes {
                let is_done = result.is_ok().then_some(true).or(not_done.map(|_| false));
                one_yes.ran(on, is_done);
            }
            if not_done != Some(NotDone::StaleTarget) {
                self.asked.ran();
            }
            if is_on_their_list && not_done.is_some() {
                self.asked.stays();
            }
            // After anything else that the app can say, it may be paid.
            let was_not_pressed = match not_done {
                Some(NotDone::StaleTarget | NotDone::ElementDisabled | NotDone::OnlyAfterTheEnd) => true,
                // Another app would have got the key. What `open` opens may still come.
                Some(NotDone::OpenTimeout) => !matches!(cmd.verb, Verb::Open { .. }),
                _ => false,
            };
            if was_not_pressed {
                self.asked.did_not(&for_good);
            }
            if pays && was_not_pressed {
                self.asked.was_not_pressed();
                paying.iter().for_each(|paying| paying.is_not_pressed());
            }
            let result = result?;
            if let Some(last) = Last::of(cmd, self.clock.now()) {
                self.client.did(last);
            }
            if let Verb::Open { name, .. } = &cmd.verb
                && self.mode == Mode::Drive
            {
                self.asked.opens(name);
            }
            if matches!(cmd.verb, Verb::Copy(_)) && self.mode != Mode::DryRun && !self.told_clipboard.replace(true) {
                self.say(self.client.tongue.now().texts().meanwhile.copied_a_picture);
            }
            Ok(Ran {
                posted: Posted {
                    at: self.clock.now(),
                    client_at: Some(result.at).filter(|at| at.is_finite()),
                },
                opened: opened(&result)
                    .filter(|_| matches!(cmd.verb, Verb::Open { .. } | Verb::Tab(_)) && self.mode == Mode::Drive),
                stayed_behind: self.mode == Mode::Background && is_observed(&result, "stayed_behind"),
                is_late: self.mode == Mode::Drive && is_observed(&result, "stayed_behind"),
                was_open: is_observed(&result, "was_open"),
                chosen: chosen(&result),
                only_page: is_observed(&result, "only_page"),
            })
        })
    }

    fn withdraw(&self, id: LineId) {
        if let Some(paying) = self.asked.paying() {
            paying.is_withdrawn();
        }
        if self.previewed.get() && self.line.get() == id {
            let withdrawn = SafetyEvent {
                cmd_id: name(id),
                withdrawn: Some(true),
                ..SafetyEvent::default()
            };
            self.client.wire.tell(ev::SAFETY_FINISHED, &withdrawn);
        }
    }

    fn clocks(&self, id: LineId, marks: &Marks) {
        self.client.wire.tell(ev::CLOCK_REPORT, &marks.report(name(id)));
    }
}

impl Confirm for RunHands {
    fn asked_for(&self) -> AskedFor {
        let asked = self.asked.asked_for().told_in(self.client.tongue.for_a_question());
        let asked = asked
            .with_a_payment(self.asked.may_be_paid())
            .with_another_try(self.asked.was_refused() || self.asked.has_told_to_pay())
            .after_a_payment(self.asked.can_be_tried_again())
            .with_earlier(self.asked.earlier())
            .in_doubt(self.asked.is_in_doubt())
            .let_go_unseen(self.asked.lets_unseen());
        match self.asked.is_on_their_list() {
            Some(is_on_it) => asked
                .with_a_list(is_on_it)
                .with_a_next(self.asked.has_a_next())
                .held_back(self.asked.is_held_back()),
            None => asked,
        }
    }

    fn reported_held(&self) -> Option<Vec<String>> {
        Some(self.client.reported.held())
    }

    fn decided(&self, cmd: &Command, verdict: &Verdict) {
        self.notes(cmd, verdict);
        let sends = cmd.presses_return() || verdict.is_a_message();
        self.is_a_message.set(sends && verdict.sends_to_somebody());
        let finished = SafetyEvent {
            cmd_id: name(self.line.get()),
            risk: verdict.risk,
            outcome: Some(match verdict.action {
                Action::Allow => SafetyOutcome::Allow,
                Action::Confirm => SafetyOutcome::Confirm,
                Action::Deny => SafetyOutcome::Block,
            }),
            reason: Some(verdict.reason.clone()),
            ..SafetyEvent::default()
        };
        self.client.wire.tell(ev::SAFETY_FINISHED, &finished);
    }

    fn ask(&self, mut ask: Ask) -> LocalBoxFuture<'_, Reply> {
        Box::pin(async move {
            if ask.is_read_whole || ask.hides {
                match self.client.shows_all(&ask.summary).await {
                    Some(false) => return Reply::Unasked(TOO_MUCH.into()),
                    None if ask.is_read_whole => return Reply::Unasked(DANGEROUS.into()),
                    // A program in a terminal writes all of its question there.
                    Some(true) | None => {}
                }
            }
            let one_yes = self.asked.one_yes();
            let (mut for_good, mut in_parts) = (None, None);
            if let Some(one_yes) = &one_yes {
                match one_yes.answers(&ask).await {
                    // They said so when it began.
                    Answer::Is(reply) => {
                        self.asked.answered(&reply, self.terms.asks());
                        return reply;
                    }
                    Answer::Opens => return Reply::Yes,
                    Answer::Once(question, message) => {
                        (ask.summary, in_parts) = (question.summary, question.message);
                        for_good = Some(message);
                    }
                    Answer::Asks => {}
                }
            }
            let line = format!("{}: {}", self.written.borrow(), ask.summary);
            let pays = ask.pays.is_some();
            let is_a_message = self.is_a_message.get() && !pays;
            // Of money they are told each time.
            let (by_itself, goes_twice) = (ask.by_itself, ask.by_itself && !pays);
            let reply = match self.asked.has_let_go(&line) && goes_twice {
                true => Reply::Yes,
                false => {
                    let id = self.line.get();
                    self.trace.asks(Asking::of_the_gate(&self.written.borrow(), &ask));
                    let gone = self.leaves(ask.on);
                    let words = Wording {
                        summary: ask.summary,
                        message: in_parts,
                    };
                    let (says, does) = ((words, ask.told_in), ask.does);
                    let may_be_away = !ask.by_itself && self.asked.cause().asked.is_by_itself();
                    let silence = match may_be_away {
                        true => Silence::NoLater,
                        false => Silence::of(ask.by_itself),
                    };
                    let money = ask.pays.map(|again| self.money(again, ask.payment, ask.again));
                    self.asked.asks_of_the_next(is_a_message);
                    let reply = self.client.asks(Some(id), says, silence, money, does, gone);
                    let reply = reply.await;
                    self.asked.asks_of_the_next(false);
                    self.trace.answered(Some(&reply));
                    reply
                }
            };
            // "Send the message to “Theo”?" "No." is "not to Theo".
            let no = self.client.said_no().filter(|_| is_a_message && reply == Reply::No);
            if !no.is_some_and(|no| self.asked.refuses_the_next(&no)) {
                self.asked.answered(&reply, self.terms.asks());
            }
            if reply.is_a_yes() && !by_itself {
                self.asked.is_sure();
            }
            if goes_twice && reply.is_a_yes() {
                self.asked.lets_go(line);
            }
            let goes_out = reply.is_a_yes() && (is_a_message || for_good.is_some());
            if let Some(one_yes) = one_yes.filter(|_| goes_out) {
                one_yes.goes_out(for_good);
            }
            reply
        })
    }

    fn in_front(&self) -> LocalBoxFuture<'_, Option<Vec<Element>>> {
        // All that some apps tell is the bar of their window, and its buttons have no name.
        let tells = |on: &Element| on.kind() != "button" || !on.title.is_empty() || !on.label.is_empty();
        match self.terms.can("ax.query") {
            true => Box::pin(async move {
                let listed = self.client.in_front(TELLS_WITHIN).await;
                listed.filter(|listed| listed.iter().any(tells))
            }),
            false => Box::pin(ready(None)),
        }
    }

    fn settles(&self, does: &Effects) {
        self.asked.settles(does);
    }

    fn looked_at(&self, does: &Effects, for_good: &Effects) {
        self.asked.looked_at(does, for_good);
    }

    fn lets_run(&self, words: &[String]) {
        self.asked.lets_run(words);
    }

    fn lets_unseen_go(&self) {
        self.asked.lets_unseen_go();
    }

    fn app(&self) -> Option<String> {
        let works_in = self.client.reported.works_in();
        works_in.or_else(|| self.terms.app(&self.client.reported))
    }

    fn behind(&self, cmd: &Command) -> Option<String> {
        if cmd.point().is_some() || cmd.target().is_some() {
            // It is in what the newest frame shows. When that is the screen, an arrow points at it.
            let newest = self.ring.newest()?;
            let details = newest.details();
            return details.as_ref()?.app.clone();
        }
        let is_for_keys = matches!(
            cmd.verb,
            Verb::Press(_) | Verb::Type(_) | Verb::Choose(_) | Verb::Hold(Hold::Key(_))
        );
        is_for_keys.then(|| self.client.reported.works_in()).flatten()
    }

    fn has_finished(&self) -> bool {
        self.asked.has_finished()
    }

    fn looked_for_a_word(&self) -> Looked {
        self.asked.looked_for_a_word()
    }

    fn stays_unsent(&self) -> LocalBoxFuture<'_, bool> {
        Box::pin(async { self.terms.can("ax.focus") && self.client.stays_unsent(NAMES_WITHIN).await })
    }

    fn is_on_page<'a>(&'a self, is_one: &'a dyn Fn(&Page) -> bool) -> LocalBoxFuture<'a, bool> {
        Box::pin(async move { self.terms.can("ax.page") && self.client.is_on_page(is_one, NAMES_WITHIN).await })
    }

    fn at_theirs(&self) -> LocalBoxFuture<'_, (String, u32)> {
        Box::pin(async {
            let app = self.keys().await.map_or_else(String::new, |on| on.app.clone());
            // In Background it works in an app of its own, and they go on in theirs.
            let is_front = self.terms.mode() == Mode::Drive;
            (app, if is_front { self.client.reported.acted() } else { 0 })
        })
    }

    fn silent_for(&self) -> Duration {
        self.asked.silent_for()
    }

    fn stays_silent(&self, time: Duration) -> LocalBoxFuture<'_, bool> {
        self.asked.stay_silent(time)
    }

    fn order(&self) -> u32 {
        self.asked.order()
    }

    fn takes_back(&self) -> bool {
        self.terms.can("undo")
    }

    fn holds_back(&self, cmd: &Command, verdict: &Verdict) {
        self.notes(cmd, verdict);
    }
}

fn image(copied: Copied) -> WireImage {
    WireImage {
        png: BASE64_STANDARD.encode(copied.png),
        width: Some(copied.width),
        height: Some(copied.height),
    }
}

/// What nobody can say.
fn silent() -> Element {
    Element {
        is_silent: true,
        ..Element::default()
    }
}

/// Where a line acts.
fn place(cmd: &Command) -> Option<Point> {
    let element = cmd.element().map(|element| element.area.center());
    element.or(cmd.point())
}

/// The app that came to the front, by the name it shows.
fn opened(result: &CommandResult) -> Option<String> {
    let name = observed(result, "opened_app")?.as_str()?;
    is_app_name(name).then(|| name.to_owned())
}

/// What a list says now. They are the words of a page.
fn chosen(result: &CommandResult) -> Option<String> {
    let says = clean(observed(result, "chosen")?.as_str()?);
    (!says.is_empty()).then(|| prefix(&says, MAX_CHOSEN).to_owned())
}

#[cfg(test)]
mod tests {
    use std::iter;
    use std::time::Duration;

    use dardo_data::{By, Record};
    use dardo_kernel::noted::{Noted, Who};
    use dardo_kernel::{Config, FrameRing};
    use dardo_language::ENGLISH;
    use dardo_lines::Elements;
    use dardo_lines::testing::{element, line_in};
    use dardo_list::Did;
    use futures_util::FutureExt;
    use futures_util::future::join;
    use serde_json::{Value, json};
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
    use tokio::time::{Instant, sleep};

    use super::*;
    use crate::session::asked::tests::{SAID, TYPED, with_a_list};
    use crate::session::testing::event;
    use crate::session::trace::{Came, Traces};
    use crate::session::wire::Wire;
    use dardo_kernel::connection::Message;
    use dardo_kernel::shared::Shared;

    struct World {
        hands: RunHands,
        client: Rc<Client>,
        app: UnboundedReceiver<Message>,
        frame: Rc<Frame>,
    }

    impl World {
        fn new(mode: &str) -> World {
            World::that_can(&[], mode)
        }

        fn that_can(capabilities: &[&str], mode: &str) -> World {
            World::working_for(Rc::default(), capabilities, mode)
        }

        /// Its lines are for what they want of this.
        fn working_for(theirs: Rc<Asked>, capabilities: &[&str], mode: &str) -> World {
            World::agreed(theirs, json!({"mode": mode, "capabilities": capabilities}))
        }

        fn agreed(theirs: Rc<Asked>, mut asked: Value) -> World {
            let (out, app) = unbounded_channel();
            let clock = SessionClock::start();
            let wire = Wire::new("s".into(), clock, out);
            let client = Rc::new(Client::new(wire.into(), Arc::default(), Shared::default()));
            asked["modes"] = json!(["dry-run", "background", "drive", "guide"]);
            asked["drive_consent"] = json!(true);
            let asked = serde_json::from_value(asked).unwrap();
            let terms = Terms::agree(asked, true, &Config::default()).unwrap();
            let mut frame = Frame::new(*b"a frame", 100, 80, 0.0);
            frame.seq = 5;
            let ring = Rc::new(FrameRing::new(1));
            World {
                hands: RunHands::new(client.clone(), Rc::new(terms), clock, theirs, Trace::default(), ring),
                client,
                app,
                frame: Rc::new(frame),
            }
        }

        /// The app has the line, and has said nothing of it yet.
        fn posts<'a>(&'a self, cmd: &'a Command) -> (LineId, LocalBoxFuture<'a, Result<Ran, String>>) {
            let id = self.hands.begin(cmd, &self.frame);
            let line = Line {
                id,
                cmd,
                frame: &self.frame,
                picture: None,
                ax_only: false,
                sends: false,
                is_a_message: false,
                pays: false,
                for_good: Effects::new(),
                own: false,
                on: None,
            };
            (id, self.hands.run(line))
        }

        /// Run a line that the app says it ran, and what it says it saw.
        fn run(&mut self, cmd: &Command, observed: Value) -> Result<Ran, String> {
            let (id, done) = self.posts(cmd);
            let result = json!({"cmd_id": name(id), "ok": true, "at": 4.0, "observed": observed});
            self.client
                .ran(serde_json::from_value(json!({"results": [result]})).unwrap());
            done.now_or_never().expect("the app has answered")
        }

        fn heard(&mut self) -> Vec<(String, Value)> {
            iter::from_fn(|| self.app.try_recv().ok()).map(event).collect()
        }

        /// Its app can say what has the keys.
        fn on(platform: &str) -> World {
            let asked = json!({"platform": platform, "mode": "drive", "capabilities": ["ax.focus"]});
            World::agreed(Rc::default(), asked)
        }

        /// What a key would press, and after how many ms that is known, when the
        /// app says these one after another, and then always the last of them.
        async fn keys_told(&mut self, says: &[&Value]) -> (Option<Arc<Element>>, u64) {
            let (keys, start) = (self.hands.keys_once_told(), Instant::now());
            let answers = async {
                for nth in 0.. {
                    let query = loop {
                        match self.heard_of("ax.query").pop() {
                            Some(query) => break query,
                            None => sleep(Duration::from_millis(1)).await,
                        }
                    };
                    let mut result = says[says.len().min(nth + 1) - 1].clone();
                    result["query_id"] = query["query_id"].clone();
                    self.client.listed(serde_json::from_value(result).unwrap());
                }
            };
            let found = tokio::select! {
                found = keys => found,
                () = answers => unreachable!(),
            };
            (found, start.elapsed().as_millis() as u64)
        }

        fn heard_of(&mut self, event: &str) -> Vec<Value> {
            let events = self.heard();
            events
                .into_iter()
                .filter(|(kind, _)| kind == event)
                .map(|(_, data)| data)
                .collect()
        }
    }

    fn line(text: &str) -> Command {
        let (x, y, w, h) = (10, 20, 30, 11);
        let button = Element {
            area: Area { x, y, w, h },
            ..element("AXButton", "OK")
        };
        let elements = Elements {
            list: "t9".into(),
            rows: vec![(3, button.into())],
        };
        line_in(text, &elements)
    }

    #[test]
    fn the_app_hears_which_lines_were_checked_for_its_own_windows() {
        let world = World::new("drive");
        let cmd = line("click 40 60");
        for own in [true, false] {
            let line = Line {
                id: 1,
                cmd: &cmd,
                frame: &world.frame,
                picture: None,
                ax_only: false,
                sends: false,
                is_a_message: false,
                pays: false,
                for_good: Effects::new(),
                own,
                on: None,
            };
            assert_eq!(world.hands.command(line).own, own.then_some(true));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn asks_what_is_at_a_place_only_an_app_that_can_tell() {
        let mut world = World::that_can(&["ax.at"], "drive");
        let there = world.hands.under((40, 60), &world.frame);
        let answer = async {
            tokio::task::yield_now().await;
            let query = world.heard_of("ax.query").remove(0);
            assert_eq!(query["at"], json!({"x": 40, "y": 60, "frame_seq": 5}));
            let button = json!({"role": "AXButton", "title": "OK\n\u{202e}", "x": 10, "y": 20, "w": 30, "h": 11});
            let result = json!({"query_id": query["query_id"], "elements": [button]});
            world.client.listed(serde_json::from_value(result).unwrap());
        };
        let (found, ()) = join(there, answer).await;
        assert_eq!(found.unwrap().title, "OK", "only its words");
        let mut silent = World::new("drive");
        assert_eq!(silent.hands.under((40, 60), &silent.frame).await, None);
        assert!(silent.heard().is_empty());
    }

    /// Firefox gave no answer about a page that had just opened, which was taken for a place with nothing in it.
    #[tokio::test(start_paused = true)]
    async fn a_place_whose_app_gives_no_answer_is_no_empty_one() {
        let (empty, silent) = (json!({"elements": []}), json!({"elements": [], "silent": true}));
        for (platform, says, is_silent) in [
            ("windows", Some(&silent), Some(true)),
            ("linux", Some(&silent), Some(true)),
            ("macos", Some(&silent), Some(true)),
            ("windows", None, Some(true)),
            ("macos", None, Some(true)),
            ("windows", Some(&empty), None),
            ("linux", Some(&empty), None),
            ("macos", Some(&empty), None),
        ] {
            let asked = json!({"platform": platform, "mode": "drive", "capabilities": ["ax.at"]});
            let mut world = World::agreed(Rc::default(), asked);
            let there = world.hands.under((40, 60), &world.frame);
            let answer = async {
                tokio::task::yield_now().await;
                let query = world.heard_of("ax.query").remove(0);
                let Some(mut says) = says.cloned() else { return };
                says["query_id"] = query["query_id"].clone();
                world.client.listed(serde_json::from_value(says).unwrap());
            };
            let (found, ()) = join(there, answer).await;
            assert_eq!(found.map(|found| found.is_silent), is_silent, "{platform}: {says:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn asks_what_has_the_keys_once_a_line_has_moved_them() {
        for (text, waits_ms) in [
            ("press cmd+n", 40),
            ("click 40 60", 40),
            ("type \"a\\tb\"", 40),
            ("type \"ab\"", 0),
            ("scroll 40 60 0 5", 0),
        ] {
            let mut world = World::that_can(&["ax.focus"], "drive");
            world.run(&line(text), json!(null)).unwrap();
            world.heard();
            let (keys, start) = (world.hands.keys(), Instant::now());
            let answer = async {
                let query = loop {
                    match world.heard_of("ax.query").pop() {
                        Some(query) => break query,
                        None => sleep(Duration::from_millis(1)).await,
                    }
                };
                assert_eq!(query["focus"], json!(true));
                let field = json!({
                    "role": "AXTextArea", "title": "Note", "app": "com.apple.Notes", "x": 0, "y": 0, "w": 0, "h": 0,
                });
                let result = json!({"query_id": query["query_id"], "elements": [field]});
                world.client.listed(serde_json::from_value(result).unwrap());
                start.elapsed().as_millis()
            };
            let (found, waited) = join(keys, answer).await;
            assert_eq!(found.unwrap().app(), Some("com.apple.Notes"));
            assert!((waits_ms..waits_ms + 5).contains(&waited), "{text}: {waited}");
        }
    }

    /// Chrome had told of its window alone when a Return paid: "Pay 40 €" had
    /// the keys on the page in it.
    #[tokio::test(start_paused = true)]
    async fn on_a_pc_a_key_waits_until_its_app_has_said_what_it_presses() {
        let button = json!({"role": "button", "title": "Pay 40 €", "x": 0, "y": 0, "w": 0, "h": 0});
        let (pay, empty) = (json!({"elements": [button]}), json!({"elements": []}));
        let silent = json!({"elements": [], "silent": true});
        for (platform, says, pays, waits_ms) in [
            ("windows", vec![&silent, &silent, &pay], true, 0..1000),
            ("linux", vec![&silent, &silent, &pay], true, 0..1000),
            // Nobody can say it, so there is nothing to wait for.
            ("linux", vec![&empty, &pay], false, 0..100),
            ("macos", vec![&silent, &pay], false, 0..100),
        ] {
            let (found, waited) = World::on(platform).keys_told(&says).await;
            assert_eq!(found.is_some_and(|on| on.title == "Pay 40 €"), pays, "{platform}");
            assert!(waits_ms.contains(&waited), "{platform}: {waited}");
        }
    }

    /// Its window is not in front there, and Windows does not say what has the keys in it.
    #[tokio::test]
    async fn in_the_background_of_windows_nobody_can_say_what_a_key_presses() {
        for (platform, mode, is_silent) in [
            ("windows", "background", true),
            ("windows", "drive", false),
            ("linux", "background", false),
            ("macos", "background", false),
        ] {
            let asked = json!({"platform": platform, "mode": mode, "capabilities": []});
            let world = World::agreed(Rc::default(), asked);
            let told = world.hands.keys_once_told().await;
            assert_eq!(told.is_some_and(|on| on.is_silent), is_silent, "{platform} {mode}");
            let letters = world.hands.keys().await;
            assert!(letters.is_none(), "letters press nothing: {platform} {mode}");
        }
    }

    /// A page that has just opened is silent as well, and it is not the app that never tells.
    #[tokio::test(start_paused = true)]
    async fn a_page_that_opens_after_an_app_that_never_tells_is_waited_for() {
        let button = json!({"role": "button", "title": "Pay 40 €", "x": 0, "y": 0, "w": 0, "h": 0});
        let pay = json!({"elements": [button]});
        let silent = json!({"elements": [], "silent": true});
        let mut world = World::on("windows");
        assert!(world.keys_told(&[&silent]).await.0.is_none());
        let (found, waited) = world.keys_told(&[&silent, &silent, &pay]).await;
        assert!(
            found.is_some_and(|on| on.title == "Pay 40 €"),
            "pressed after {waited} ms"
        );
    }

    /// Each Return took so long in an app that never tells.
    #[tokio::test(start_paused = true)]
    async fn an_app_that_never_says_what_has_the_keys_is_waited_for_once() {
        let (empty, silent) = (json!({"elements": []}), json!({"elements": [], "silent": true}));
        let mut world = World::on("windows");
        for (says, waits_ms) in [
            (&silent, 14900..15100),
            (&silent, 1900..2100),
            (&empty, 0..100),
            (&silent, 14900..15100),
        ] {
            let (found, waited) = world.keys_told(&[says]).await;
            assert!(found.is_none() && waits_ms.contains(&waited), "{says}: {waited}");
        }
    }

    #[tokio::test]
    async fn asks_nothing_that_nobody_can_tell() {
        let mut silent = World::new("drive");
        assert_eq!(silent.hands.keys().await, None);
        assert!(silent.heard().is_empty());
    }

    #[tokio::test]
    async fn the_app_hears_where_a_line_acts_and_then_the_line() {
        let mut world = World::new("drive");
        let ran = world.run(&line("click 40 60"), json!(null)).unwrap();
        assert_eq!((ran.posted.client_at, ran.opened), (Some(4.0), None));
        let events = world.heard();
        let started = json!({"cmd_id": "c_000000000001", "frame_seq": 5, "target": {"x": 40.0, "y": 60.0}});
        assert_eq!(events[0], ("computer.safety.started".into(), started));
        assert_eq!(events[1].1["label"], "Working");
        assert_eq!(
            events[2].1["cmds"][0],
            json!({"cmd_id": "c_000000000001", "line": "click 40 60", "frame_seq": 5, "mode": "drive"})
        );
    }

    #[tokio::test]
    async fn a_scroll_says_how_far_in_pixels_and_in_pages() {
        let mut world = World::new("drive");
        world.run(&line("scroll 40 60 down 3"), json!(null)).unwrap();
        world.run(&line("scroll 40 60 0 300"), json!(null)).unwrap();
        let sent = world.heard_of("computer.commands");
        let told = |i: usize| (sent[i]["cmds"][0]["line"].clone(), sent[i]["cmds"][0]["reach"].clone());
        assert_eq!(told(0), (json!("scroll 40 60 0 168"), json!("down 3")));
        assert_eq!(told(1), (json!("scroll 40 60 0 300"), json!(null)));
    }

    #[tokio::test]
    async fn the_app_hears_which_pages_only_the_model_reads() {
        let mut world = World::new("drive");
        for text in ["open \"https://example.org\" to read", "open \"https://example.org\""] {
            world.run(&line(text), json!(null)).unwrap();
        }
        let sent = world.heard_of("computer.commands");
        let told = |i: usize| {
            (
                sent[i]["cmds"][0]["line"].clone(),
                sent[i]["cmds"][0]["to_read"].clone(),
            )
        };
        let page = json!("open \"https://example.org\"");
        assert_eq!([told(0), told(1)], [(page.clone(), json!(true)), (page, json!(null))]);
    }

    #[tokio::test]
    async fn an_element_goes_with_the_table_it_is_from() {
        let mut world = World::new("drive");
        world.run(&line("press #3"), json!(null)).unwrap();
        let heard = world.heard();
        assert_eq!(heard[0].1["target"], json!({"x": 25.0, "y": 25.0}));
        assert_eq!(heard[2].1["cmds"][0]["element"], json!({"table": "t9", "n": 3}));
    }

    #[tokio::test]
    async fn only_a_line_that_acts_shows_where() {
        for (mode, text, shown) in [
            ("drive", "click 40 60", true),
            ("guide", "click 40 60", false),
            ("drive", "press tab", false),
            ("drive", "copy 1 2 30 40", false),
        ] {
            let mut world = World::new(mode);
            let id = world.hands.begin(&line(text), &world.frame);
            assert_eq!(
                world.heard_of("computer.safety.started")[0].get("target").is_some(),
                shown,
                "{mode} {text}"
            );
            world.hands.withdraw(id);
            assert_eq!(
                world.heard_of("computer.safety.finished").len(),
                usize::from(shown),
                "{mode} {text}"
            );
        }
    }

    #[tokio::test]
    async fn the_app_hears_what_the_gate_decided() {
        let mut world = World::new("drive");
        let cmd = line("press cmd+q");
        world.hands.begin(&cmd, &world.frame);
        world.hands.decided(&cmd, &Verdict::deny("not that"));
        world.hands.decided(&cmd, &Verdict::allow(""));
        let finished = world.heard_of("computer.safety.finished");
        assert_eq!(
            finished[0],
            json!({"cmd_id": "c_000000000001", "outcome": "block", "reason": "not that"})
        );
        assert_eq!(finished[1]["outcome"], "allow");
    }

    #[tokio::test]
    async fn the_user_hears_and_sees_what_is_for_them() {
        let mut world = World::new("drive");
        world.run(&line("say \"here it is\""), json!(null)).unwrap();
        world.run(&line("inspect 1 2 30 40"), json!(null)).unwrap();
        for _ in 0..2 {
            world.run(&line("copy 1 2 30 40"), json!(null)).unwrap();
        }
        let events = world.heard();
        let of = |kind: &str| {
            events
                .iter()
                .filter(|(k, _)| k == kind)
                .map(|(_, data)| data)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            of("say"),
            [
                &json!({"text": "here it is"}),
                &json!({"text": ENGLISH.meanwhile.copied_a_picture})
            ]
        );
        let looked = json!({"shape": "rect", "x": 1, "y": 2, "w": 30, "h": 40, "ttl_ms": INSPECT_SHOWS_MS});
        assert_eq!(of("ink.draw"), [&looked]);
    }

    #[tokio::test]
    async fn an_app_that_opened_counts_in_drive_only() {
        for (mode, text, observed, opened) in [
            ("drive", "open Notes", json!({"opened_app": "Notas"}), Some("Notas")),
            ("drive", "tab \"Ana\"", json!({"opened_app": "Notas"}), Some("Notas")),
            ("dry-run", "open Notes", json!({"opened_app": "Notas"}), None),
            ("drive", "press tab", json!({"opened_app": "Notas"}), None),
            ("drive", "open Notes", json!({"opened_app": "a\nb"}), None),
            ("drive", "open Notes", json!(null), None),
        ] {
            let ran = World::new(mode).run(&line(text), observed).unwrap();
            assert_eq!(ran.opened.as_deref(), opened, "{mode} {text}");
        }
    }

    #[tokio::test]
    async fn the_app_says_when_what_it_opened_stays_behind() {
        for (mode, observed, stayed_behind, is_late) in [
            ("background", json!({"stayed_behind": true}), true, false),
            ("background", json!(null), false, false),
            ("drive", json!({"stayed_behind": true}), false, true),
            ("drive", json!(null), false, false),
        ] {
            let ran = World::new(mode).run(&line("open \"Notes\""), observed).unwrap();
            assert_eq!((ran.stayed_behind, ran.is_late), (stayed_behind, is_late), "{mode}");
        }
    }

    #[tokio::test]
    async fn the_app_says_that_at_most_a_page_took_the_keys() {
        for (observed, only_page) in [
            (json!({"only_page": true}), true),
            (json!({"only_page": 1}), false),
            (json!({"unread": true}), false),
            (json!(null), false),
        ] {
            let ran = World::new("background").run(&line("press cmd+p"), observed).unwrap();
            assert_eq!(ran.only_page, only_page);
        }
    }

    #[tokio::test]
    async fn the_app_says_what_was_open_already() {
        for (observed, was_open) in [
            (json!({"was_open": true}), true),
            (json!({"was_open": 1}), false),
            (json!({"unread": true}), false),
            (json!(null), false),
        ] {
            let ran = World::new("drive").run(&line("open Notes"), observed).unwrap();
            assert_eq!(ran.was_open, was_open);
        }
    }

    #[tokio::test]
    async fn the_app_says_what_a_list_says_now() {
        let long = "x".repeat(200);
        for (observed, chosen) in [
            (json!({"chosen": "Send press releases"}), Some("Send press releases")),
            // What a page writes is one line, and not a long one.
            (json!({"chosen": "Se\u{200b}nd\nnews "}), Some("Send news")),
            (json!({"chosen": long}), Some(&long[..80])),
            (json!({"chosen": " \u{200b}"}), None),
            (json!({"chosen": true}), None),
            (json!(null), None),
        ] {
            let ran = World::new("drive").run(&line("click 40 60"), observed).unwrap();
            assert_eq!(ran.chosen.as_deref(), chosen);
        }
    }

    #[test]
    fn the_gate_hears_of_the_entry_that_the_lines_are_for() {
        for (entry, can, hears) in [
            (Some(SAID), "undo", (false, 40, true)),
            (Some(TYPED), "draw", (true, 30, false)),
            (None, "undo", (true, 0, true)),
        ] {
            let (asked, ..) = with_a_list();
            asked.works_for(entry);
            let hands = World::working_for(asked.into(), &[can], "drive").hands;
            let told = (hands.has_finished(), hands.order(), hands.takes_back());
            assert_eq!(told, hears, "{entry:?}");
        }
    }

    /// The app hears nothing of one that waits, so nobody else would say that these words are for no record.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn what_goes_into_such_a_field_is_in_no_record_also_while_the_line_waits() {
        type Tells = fn(&RunHands, &Command, &Verdict);
        let ways: [(Tells, usize); 2] = [(RunHands::decided, 1), (RunHands::holds_back, 0)];
        for (role, called, said, kept) in [
            (
                "AXSecureTextField",
                "Password",
                "log me in with hunter2",
                "(22 letters)",
            ),
            ("AXTextField", "Card number", "type 482913 there", "type ••• there"),
            ("AXTextField", "When", "type 482913 there", "type 482913 there"),
        ] {
            let verdict = Verdict {
                target: Some(element(role, called).into()),
                ..Verdict::allow("")
            };
            for (tells, events) in ways {
                let home = tempfile::tempdir().unwrap();
                let record = Rc::new(Record::in_folder(home.path()));
                record.keep(true);
                let mut world = World::new("drive");
                let (clock, ring) = (world.hands.clock, Rc::new(FrameRing::new(1)));
                let traces = Traces::new(record.clone(), None, clock, ring, Rc::default(), Duration::ZERO);
                world.hands.trace = traces.begins(said, By::Typed, None, Came::now(clock));
                tells(&world.hands, &line("type \"482913\""), &verdict);
                assert_eq!(world.heard().len(), events, "{called}");
                drop(world);
                assert_eq!(record.all().unwrap()[0].said, kept, "{called}");
            }
        }
    }

    /// While they talk it does nothing that it cannot put back.
    #[tokio::test]
    async fn the_app_hears_how_much_it_has_to_keep_of_what_a_line_changes() {
        let (all, some) = (json!("everything"), json!("what_it_can"));
        for (entry, can, text, keeps) in [
            (Some(SAID), "undo", "click 40 60", &all),
            (Some(TYPED), "undo", "click 40 60", &some),
            (None, "undo", "click 40 60", &some),
            // What is down comes up, whether anybody can put that back or not.
            (Some(SAID), "undo", "release mouse", &some),
            (Some(SAID), "draw", "click 40 60", &Value::Null),
        ] {
            let (asked, ..) = with_a_list();
            asked.works_for(entry);
            let mut world = World::working_for(asked.into(), &[can], "drive");
            world.run(&line(text), json!(null)).unwrap();
            let sent = &world.heard_of("computer.commands")[0]["cmds"][0];
            assert_eq!(&sent["keeps"], keeps, "{entry:?}, {can}: {text}");
        }
        // There is nothing on which it says what goes back.
        let mut world = World::that_can(&["undo"], "drive");
        world.run(&line("click 40 60"), json!(null)).unwrap();
        let sent = &world.heard_of("computer.commands")[0]["cmds"][0];
        let as_ever = json!({"cmd_id": "c_000000000001", "line": "click 40 60", "frame_seq": 5, "mode": "drive"});
        assert_eq!(*sent, as_ever);
    }

    /// Also of one that the app did not do, and of one for whose answer nobody waits any more: it may have run.
    #[tokio::test(start_paused = true)]
    async fn the_list_hears_of_each_line_once() {
        let (asked, list, notes) = with_a_list();
        asked.works_for(Some(SAID));
        let world = World::working_for(asked.into(), &[], "drive");
        let in_front = json!({"held": [], "pointer": {"x": 0, "y": 0}, "frontmost_app": "Notes"});
        let in_front = serde_json::from_value(in_front).unwrap();
        world.client.reported.update(world.hands.clock.now(), in_front);
        let cmd = line("click 40 60");
        for (error, on, ok) in [
            (Some(""), Some("Notes"), true),
            (Some("stale_target"), Some("Notes"), false),
            (None, None, false),
        ] {
            let (id, done) = world.posts(&cmd);
            assert!(list.0.borrow().is_empty(), "the app has it");
            match error {
                Some(error) => {
                    let result = json!({"cmd_id": name(id), "ok": ok, "at": 4.0, "error": error});
                    let results = serde_json::from_value(json!({"results": [result]})).unwrap();
                    world.client.ran(results);
                    assert_eq!(done.await.is_ok(), ok);
                }
                None => drop(done),
            }
            let did = Did {
                line: id,
                on: on.map(Into::into),
            };
            assert_eq!(list.0.take(), [(SAID, did)]);
            let line = Noted::Line {
                id: Some(SAID),
                who: Who::Operator(0),
                verb: "click",
                began: Instant::now(),
                ok,
            };
            assert_eq!(notes.take(), [(Instant::now(), line)]);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn focus_may_move_from_the_moment_a_line_is_posted() {
        let world = World::new("drive");
        let focused = || {
            let state = json!({"held": [], "pointer": {"x": 0, "y": 0}, "ax_focus": {"role": "AXTextField", "title": "", "after_cmd": name(1)}});
            world
                .client
                .reported
                .update(world.hands.clock.now(), serde_json::from_value(state).unwrap());
            world.hands.report().focus.is_some()
        };
        tokio::time::advance(std::time::Duration::from_secs(5)).await;
        let cmd = line("click 40 60");
        let id = world.hands.begin(&cmd, &world.frame);
        assert!(focused(), "nothing moved it yet");
        let line = Line {
            id,
            cmd: &cmd,
            frame: &world.frame,
            picture: None,
            ax_only: false,
            sends: false,
            is_a_message: false,
            pays: false,
            for_good: Effects::new(),
            own: false,
            on: None,
        };
        drop(world.hands.run(line));
        assert!(!focused());
        tokio::time::advance(std::time::Duration::from_secs(2)).await;
        assert!(focused());
    }
}

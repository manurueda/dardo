//! One app's session: what the app says, and what comes of it.

mod agreed;
mod app_asks;
mod asked;
mod asker;
mod board;
mod calls;
mod client;
mod desk;
mod floor;
mod hands;
mod instant;
mod jobs;
mod limits;
mod list;
mod live;
mod memory;
mod offers;
mod paying;
mod planning;
mod refusal;
mod remembered;
mod repeating;
mod reported;
mod rest;
mod screen;
mod sent;
mod shortcuts;
mod spoken;
mod steps;
mod talk;
mod terms;
#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;
mod to_do;
mod tokens;
mod told_in;
mod trace;
mod undo;
mod unheard;
mod waiting;
mod ways;
mod wire;
mod working;
mod workplace;

use std::cell::{Cell, RefCell};
use std::convert::Infallible;
use std::future::pending;
use std::rc::Rc;

use dardo_data::{By, End};
use dardo_kernel::connection::Message;
use dardo_kernel::egress::hears_here;
use dardo_kernel::speech::Samples;
use dardo_kernel::{Config, SessionClock};
use dardo_language::ENGLISH;
use dardo_live::{Ordered, voiced};
use dardo_planner::{Ids, unseen};
use dardo_protocol::brain::{
    ClientEvent, ClientState, Incoming, InputTextAppend, LiveStart, SessionCreate, Speaker, TaskId,
};
use dardo_protocol::media::{self, MediaKind};
use dardo_protocol::{Mode, NackScope, Origin, SessionCreated, ev};
use dardo_speech::{clean_transcript, early_enabled, is_cancel, is_stop};
use futures_util::future::{join3, join5};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use self::app_asks::COMES_WITHIN;
use self::board::Ending;
use self::instant::Instant;
use self::jobs::Jobs;
use self::live::LiveMode;
use self::offers::Answered;
use self::planning::{Planning, Wanted};
use self::refusal::Refusal;
use self::shortcuts::Lesson;
use self::steps::StepsOrder;
use self::talk::{About, Talk};
use self::terms::Terms;
use self::trace::{Came, Trace, WORDS};
use self::unheard::Unheard;
use self::ways::Offered;
use self::wire::Wire;
use self::workplace::Workplace;
use crate::secret::random_hex;
use crate::services::Services;

/// Why a task ends that nobody waits for any more.
const GONE: &str = "the app is gone";
/// Why it ends when they stop it.
const THEY_STOPPED: &str = "the user stopped it";

/// What the sessions of a brain share.
pub struct Shared {
    pub version: &'static str,
    pub config: Rc<Config>,
    pub services: Rc<dyn Services>,
    /// No task has the number of another one, not even of a session that is
    /// over.
    pub ids: Ids,
}

pub struct Session {
    place: Rc<Workplace>,
    planning: Rc<Planning>,
    live: Rc<LiveMode>,
    talk: Talk,
    /// What the last stop ended was for a request of theirs, and nobody wants anything else yet.
    stopped_theirs: Cell<bool>,
    /// Since when nothing goes on from a line behind their windows.
    rests: Cell<Option<f64>>,
    wishes: UnboundedSender<Wish>,
    /// The last start of Live still waits its turn.
    early: RefCell<Option<Early>>,
    /// So many stops of it still do. What the microphone hears by then is said with the talk keys held.
    stops: Cell<u32>,
    /// Of other programs.
    jobs: Jobs,
}

/// What the microphone has heard since the app turned Live on, until Live begins.
type Early = Rc<RefCell<Vec<Samples>>>;

/// Something to do for the user. A stop has to end before the next one
/// begins, so they wait for each other.
pub enum Wish {
    Text(InputTextAppend),
    /// What they said while they held the talk keys.
    Said(String),
    /// In that way.
    Stop(End),
    /// They stopped it only for a look at its steps.
    GoOn,
    Rerun(TaskId),
    Close(TaskId, Ending),
    StartLive(LiveStart, Early),
    StopLive,
}

impl Session {
    /// The app gets what is said to `out`, and [`Session::work`] what it
    /// wishes for.
    pub fn open(
        asked: SessionCreate,
        ours: bool,
        shared: &Shared,
        out: UnboundedSender<Message>,
    ) -> Result<(Session, UnboundedReceiver<Wish>), String> {
        let config = &shared.config;
        let terms = Terms::agree(asked, ours, config)?;
        let clock = SessionClock::start();
        let wire = Rc::new(Wire::new(format!("s_{}", random_hex()?), clock, out));
        let created = SessionCreated {
            session: wire.session().into(),
            brain: format!("dardo/{}", shared.version),
            provider: Some(config.now().provider),
            decider: Some(config.decider.clone()),
            stt: Some(config.stt.clone()),
            voice_local: Some(hears_here(config)),
        };
        wire.tell(ev::SESSION_CREATED, &created);
        wire.tell_label();
        let (wishes, inbox) = unbounded_channel();
        let spoken = wishes.clone();
        let said = Rc::new(move |words| {
            let _ = spoken.send(Wish::Said(words));
        });
        let (speech, early) = (shared.services.speech(), early_enabled(config));
        let phrases = config.phrases.clone();
        let place = Rc::new(Workplace::new(shared, clock, terms, wire));
        let told = place.clone();
        let unread = Rc::new(move |ended, why: Unheard| {
            // A short press on the keys was nothing to read.
            if why != Unheard::NoSound {
                let came = Came::at(told.clock.at(ended));
                told.orders("", By::Voice, came).fails(&why.told(&ENGLISH.hearing));
            }
            told.client.wire.tell(ev::ERROR, &why.event(&told.texts().hearing));
        });
        let talk = Talk::new(speech, phrases, early, place.client.clone(), said, unread);
        let planning = Rc::new(Planning::new(place.clone()));
        let list = list::of_session(&place);
        let session = Session {
            live: Rc::new(LiveMode::new(place.clone(), planning.clone(), list)),
            talk,
            place,
            planning,
            stopped_theirs: Cell::default(),
            rests: Cell::default(),
            wishes,
            early: RefCell::default(),
            stops: Cell::default(),
            jobs: Jobs::default(),
        };
        Ok((session, inbox))
    }

    /// What goes on for as long as the app is there.
    pub async fn work(&self, mut wishes: UnboundedReceiver<Wish>) -> Infallible {
        let fulfil = async {
            while let Some(wish) = wishes.recv().await {
                if let Err(refusal) = self.fulfil(wish).await {
                    self.place.error(refusal.code(), refusal.told(self.place.texts()));
                }
            }
        };
        let place = &self.place;
        let count = async {
            if place.terms.can("tokens") {
                tokens::tell(place.services.tokens(), &place.client.wire).await;
            }
        };
        let ready = self.planning.stays_ready();
        let limits = limits::tell(place, || self.is_at_work());
        let tells = join3(count, limits, place.tells_what_was_read());
        let repeats = repeating::follow(place, &self.planning, || self.is_at_work());
        join5(fulfil, place.board.follow(), ready, tells, repeats).await;
        pending().await
    }

    /// The app is gone, or the brain ends. What goes on for it ends.
    pub fn hang_up(&self) {
        self.live.hang_up();
        self.talk.cancel();
        self.place.floor.interrupt(GONE);
    }

    /// The same, until all of it has ended.
    pub async fn close(&self) {
        self.hang_up();
        self.place.floor.clear(GONE).await;
    }

    /// A text message from the app.
    pub fn read(&self, text: &str) {
        let done = Incoming::parse(text).and_then(|message| self.receive(message.event));
        self.note(done);
    }

    /// A screenshot, or what the microphone hears.
    pub fn take(&self, message: &[u8]) {
        let done = media::decode(message).and_then(|(kind, ts, seq, payload)| match kind {
            MediaKind::ScreenFrame => self.place.screen.show(ts, seq, payload),
            MediaKind::AudioIn => self.hear(payload),
            MediaKind::VoiceOut => Err("the voice of the agent goes to the app".into()),
        });
        self.note(done);
    }

    fn note(&self, done: Result<(), String>) {
        if let Err(why) = done {
            self.place.error("bad_event", why);
        }
    }

    fn hear(&self, sound: &[u8]) -> Result<(), String> {
        let (samples, rest) = sound.as_chunks::<2>();
        if !rest.is_empty() {
            self.talk.forget();
            return Err("invalid PCM16".into());
        }
        let samples = samples.iter().map(|sample| i16::from_le_bytes(*sample)).collect();
        match &*self.early.borrow() {
            Some(early) => early.borrow_mut().push(samples),
            None if self.stops.get() == 0 && self.live.hear(&samples) => {}
            None => self.talk.hear(&samples),
        }
        Ok(())
    }

    /// What the app reports counts at once: somebody may wait for it. What
    /// it wishes for waits its turn.
    fn receive(&self, event: ClientEvent) -> Result<(), String> {
        let place = &self.place;
        match event {
            ClientEvent::CommandResults(results) => place.client.ran(results),
            ClientEvent::ConfirmReply(reply) => place.client.confirmed(reply),
            ClientEvent::AxResult(list) => place.client.listed(list),
            ClientEvent::FrameMeta(details) => place.screen.describe(details),
            ClientEvent::DrawEvent(event) if place.client.closed(&event) => {}
            ClientEvent::DrawEvent(event) => self.planning.drawings_changed(&event),
            ClientEvent::MemorySet(memory) => self.planning.memory.set(&memory.text)?,
            ClientEvent::RecordSet(record) if place.terms.ours => place.services.record().keep(record.on),
            ClientEvent::RecordSet(_) => return Err("only the app of this program turns the record on".into()),
            ClientEvent::RepeatChange(change) if repeating::changes(place, &change)? => {
                self.wish(Wish::Stop(End::ByHand));
            }
            ClientEvent::RepeatChange(_) => {}
            ClientEvent::RepeatSign(sign) => repeating::hears(place, &sign)?,
            ClientEvent::KnowReply(reply) => offers::replied(&reply, place),
            ClientEvent::ClientState(state) => self.learn(state)?,
            // A client bound to one app sends that app's elements and no
            // others.
            ClientEvent::AxElements(table) if place.terms.target_app.is_some() => place.screen.list(table)?,
            ClientEvent::AxElements(_) => return Err("element tables need a client with a target app".into()),
            ClientEvent::InputAudioEnd(end) => self.talk.end(end.pointer, end.brief == Some(true)),
            ClientEvent::SessionCreate(_) => return Err("this is a session already".into()),
            ClientEvent::SessionUpdate(changed) => place.terms.update(changed)?,
            ClientEvent::InputTextAppend(text) => self.wish(Wish::Text(text)),
            // The app runs nothing more until whoever acts has let go. A task ends with that: it has no list.
            ClientEvent::InputNack(stopped) if stopped.scope == NackScope::UserInput && self.live.their_hands() => {
                place.floor.interrupt(THEY_STOPPED);
            }
            ClientEvent::InputNack(stopped) => self.wish(Wish::Stop(match stopped.scope {
                NackScope::Escape => End::ByEsc,
                NackScope::UserInput => End::ByHand,
                NackScope::Permission => End::Stopped,
            })),
            ClientEvent::InputGoOn => self.wish(Wish::GoOn),
            ClientEvent::InputOverVoice => place.client.is_spoken_over(),
            ClientEvent::TaskActivate(task) => self.wish(Wish::Rerun(task.task_id)),
            ClientEvent::TaskDismiss(task) => self.wish(Wish::Close(task.task_id, Ending::Stopped)),
            ClientEvent::TaskFinish(task) => self.wish(Wish::Close(task.task_id, Ending::Done)),
            ClientEvent::LiveStart(live) => {
                let early = Early::default();
                self.early.replace(Some(early.clone()));
                self.wish(Wish::StartLive(live, early));
            }
            ClientEvent::LiveStop => {
                self.talk.forget();
                self.early.take();
                self.stops.set(self.stops.get() + 1);
                self.wish(Wish::StopLive);
            }
        }
        Ok(())
    }

    fn wish(&self, wish: Wish) {
        // Nobody fulfils it any more once the session ends.
        let _ = self.wishes.send(wish);
    }

    fn learn(&self, mut state: ClientState) -> Result<(), String> {
        let terms = &self.place.terms;
        self.place.screen.held(state.frames_held.clone())?;
        self.place.screen.hold.misses(state.works_in.as_ref().and_then(unseen));
        if let Some(given) = state.drive_consent {
            terms.consent(given);
            if terms.mode() == Mode::Drive && terms.check(Mode::Drive).is_err() {
                terms.switch(Mode::DryRun)?;
                self.wish(Wish::Stop(End::Stopped));
            }
        }
        let client = &self.place.client;
        let newest = self.place.screen.ring.newest();
        client.app_questions.update(state.app_asks.take(), newest.as_deref());
        client.reported.update(self.place.clock.now(), state);
        self.lets_go();
        Ok(())
    }

    /// The pictures are of an app behind their windows only while something works there. They may say nothing new for
    /// hours, so the app hears by itself when that is over: once no app can ask something because of the last line.
    fn lets_go(&self) {
        let (place, now) = (&self.place, self.place.clock.now());
        if !place.stays_behind() || self.goes_on_there() {
            return self.rests.set(None);
        }
        let since = self.rests.get().unwrap_or(now);
        self.rests.set(Some(since));
        if now - since >= COMES_WITHIN.as_secs_f64() {
            place.rests();
        }
    }

    async fn fulfil(&self, wish: Wish) -> Result<(), Refusal> {
        let stopped_theirs = self.stopped_theirs.take();
        match wish {
            Wish::GoOn if stopped_theirs => return self.goes_on().await,
            Wish::GoOn => {}
            Wish::Text(text) => return self.answer(text).await,
            Wish::Said(words) => return self.answer_speech(&words).await,
            Wish::Stop(how) => self.stop(how).await,
            Wish::Rerun(task) => {
                let task = self.find(&task)?;
                if self.place.floor.is_busy() {
                    self.stop(End::ByHand).await;
                }
                let again = self.planning.once_more(task);
                let trace = again.trace.clone();
                trace.unless_begun(self.planning.start(again))?;
            }
            Wish::Close(task, how) => {
                let task = self.find(&task)?;
                if self.place.board.current() == Some(task) {
                    self.stop(End::ByHand).await;
                }
                self.place.board.close(task, how);
            }
            Wish::StartLive(live, early) => {
                self.talk.forget();
                self.live.start(live.provider, live.speak == Some(true));
                for samples in early.take() {
                    self.live.hear(&samples);
                }
                self.early.borrow_mut().take_if(|last| Rc::ptr_eq(last, &early));
            }
            Wish::StopLive => {
                self.stops.set(self.stops.get() - 1);
                self.live.stop();
            }
        }
        Ok(())
    }

    /// Everything that works for the user ends. Live goes on listening.
    async fn stop(&self, how: End) {
        // Before Live hears of it, and is at work no longer.
        let was_at_work = self.is_at_work();
        // Beside what somebody else has asked for the conversation can be at something, too.
        self.stopped_theirs.set(match self.place.board.current() {
            Some(_) => self.planning.is_for_them(),
            None => self.live.is_at_work(),
        });
        self.place.traces.stopped(how, &Trace::default());
        self.talk.cancel();
        self.live.halt();
        self.place.halt(THEY_STOPPED, was_at_work).await;
    }

    /// Whoever was at the list goes on with it, as if they had said so. Nothing else can go on by itself.
    async fn goes_on(&self) -> Result<(), Refusal> {
        let place = &self.place;
        let words = place.texts().list.goes_on;
        let waits = self.is_at_work() || place.client.question().is_some();
        if waits || !self.planning.memory.past.goes_on_with(words) || self.live.go_on(words) {
            return Ok(());
        }
        let wanted = Wanted {
            goes_on: true,
            ..Wanted::new(words, Origin::User)
        };
        self.begin(wanted, place.orders(words, By::Again, Came::now(place.clock)))
            .await
    }

    async fn answer(&self, input: InputTextAppend) -> Result<(), Refusal> {
        // The app may recognize speech that the brain could not.
        if input.spoken == Some(true) {
            return self.answer_speech(&input.text).await;
        }
        let came = Came::now(self.place.clock);
        // An old task the user repeats may be in a model's words.
        let (origin, by) = match input.replay {
            Some(true) => (Origin::Model, By::Again),
            _ => (Origin::User, By::Typed),
        };
        if let (By::Typed, Some(order)) = (by, StepsOrder::read(&input.text, &self.place)) {
            order.begin(&input.text, &self.place, &self.place.orders(&input.text, by, came));
            return Ok(());
        }
        let wants = match by {
            By::Typed => shortcuts::wants(&input.text, &self.place),
            _ => input.text.clone(),
        };
        let about = self.about();
        let way = match by {
            By::Typed => self.way(&input.text, &about),
            _ => self.place.client.ways.pressed(&input.text),
        };
        if by == By::Typed && way.is_none() && self.goes_to_the_work(&wants, &about, by, &came).await {
            return Ok(());
        }
        let title = way.as_ref().map_or(&*input.text, Offered::order);
        let trace = match by == By::Again && self.place.terms.mode() == Mode::DryRun {
            // They only want to see what it would do.
            true => Trace::default(),
            false => self.place.orders(title, by, came),
        };
        if let Some(way) = way {
            return self.begin(way.wanted(), trace).await;
        }
        if let (By::Typed, Some(lesson)) = (by, Lesson::read(&input.text, &self.place)) {
            lesson.begin(input.text, self.place.clone(), trace);
            return Ok(());
        }
        self.begin(Wanted::new(wants, origin), trace).await
    }

    /// The button under what did not work that has these words. While a question waits they are for that, and one of
    /// their own shortcuts comes first.
    fn way(&self, words: &str, about: &About) -> Option<Offered> {
        let may_be = about.question.is_none() && shortcuts::means(words, &self.place).is_none();
        may_be.then(|| self.place.client.ways.said(words)).flatten()
    }

    async fn begin(&self, wanted: Wanted, trace: Trace) -> Result<(), Refusal> {
        let wanted = Wanted {
            trace: trace.clone(),
            ..wanted
        };
        // What they are asked is of the request before. They may only have said thanks, so that is no answer to it.
        self.place.client.offers.goes(true);
        self.place.client.offers.leaves_it();
        self.place.client.ways.are_gone();
        trace.unless_begun(self.planning.begin(wanted).await)
    }

    fn is_at_work(&self) -> bool {
        self.place.floor.is_busy() || self.live.is_at_work()
    }

    /// Whether the next line can go on from the last one. What they say now can be about that, too.
    fn goes_on_there(&self) -> bool {
        self.place.floor.is_busy() || self.live.goes_on() || self.place.client.they_talk().is_some()
    }

    /// What somebody can mean who says or types something now.
    fn about(&self) -> About {
        About {
            question: self.place.client.question(),
            was_busy: self.is_at_work(),
            ..About::default()
        }
    }

    /// Whether the user said that to what is under way: a stop, an answer to a
    /// line that waits for them, or a yes or a no to whoever is at work. `about`:
    /// what was there when they began.
    async fn goes_to_the_work(&self, words: &str, about: &About, by: By, came: &Came) -> bool {
        let seen = about.question.as_ref();
        // Nobody knows when they began to type, nor when they began to say what the app heard by itself.
        let is_heard = by == By::Voice && about.ended.is_some();
        if let Some(answered) = Answered::read(words, is_heard, &self.place) {
            // A no is worth no place in what they asked for.
            let trace = match answered.keeps {
                true => self.place.orders(words, by, came.clone()),
                false => Trace::default(),
            };
            match answered.run(&self.place, &trace) {
                Ordered::Failed(why) => {
                    trace.fails(&why);
                    self.place.says(why);
                }
                _ => trace.ends(End::Done),
            }
            return true;
        }
        if !is_stop(words) {
            let client = &self.place.client;
            client.overhears(words);
            let is_to_it = match by {
                By::Voice => client.hears_said(words, seen),
                _ => client.hears(words, seen),
            };
            if is_to_it {
                return true;
            }
            let is_answer = self.planning.overhears(words);
            if is_answer {
                let trace = || self.place.orders(words, by, came.clone());
                self.planning.hands_on(words, trace);
            }
            return is_answer;
        }
        // To a line that waited for them it was a no, and that is all.
        let is_for_an_app = is_cancel(words) && seen.is_none();
        let cancel = is_for_an_app.then(|| Instant::cancels(words, about.was_busy, &self.place));
        let is_spoken = by == By::Voice;
        repeating::hears_a_stop(&self.place, words, about.was_busy);
        self.stop(if is_spoken { End::ByVoice } else { End::ByHand }).await;
        if let Some(cancel) = cancel.flatten() {
            self.planning.cancel(cancel, self.place.orders(words, by, came.clone()));
        }
        true
    }

    async fn answer_speech(&self, words: &str) -> Result<(), Refusal> {
        // An app that recognizes speech by itself does not say when it began.
        let about = self.talk.about().unwrap_or_else(|| self.about());
        let clock = self.place.clock;
        let mut came = Came::at(about.ended.map_or(clock.now(), |ended| clock.at(ended)));
        came.marks(WORDS, clock.now());
        let (words, is_unvoiced) = voiced(clean_transcript(words), &about.sound);
        let wants = shortcuts::wants(&words, &self.place);
        let steps = StepsOrder::read(&words, &self.place);
        let way = self.way(&words, &about);
        let may_be_an_answer = !words.is_empty() && steps.is_none() && way.is_none();
        let is_answer = may_be_an_answer && self.goes_to_the_work(&wants, &about, By::Voice, &came).await;
        // What waited has heard it, so the app may count down again.
        self.place.client.wire.talks(Speaker::User, false);
        self.place.client.is_through();
        if let Some(order) = steps {
            order.begin(&words, &self.place, &self.place.orders(&words, By::Voice, came));
            return Ok(());
        }
        if let Some(way) = way {
            let trace = self.place.orders(way.order(), By::Voice, came);
            return self.begin(way.wanted(), trace).await;
        }
        if words.is_empty() {
            // Unless they had something to answer, they may have held the key for something else.
            if !about.is_brief || about.question.is_some() {
                self.place.orders("", By::Voice, came).fails(ENGLISH.hearing.nothing);
                self.place.heard_nothing(is_unvoiced);
            }
        } else if !is_answer {
            let trace = self.place.orders(&words, By::Voice, came);
            if let Some(lesson) = Lesson::read(&words, &self.place) {
                lesson.begin(words, self.place.clone(), trace);
                return Ok(());
            }
            let wanted = Wanted {
                pointer: about.pointer,
                ..Wanted::new(wants.clone(), Origin::User)
            };
            match self.begin(wanted, trace).await {
                Err(Refusal::Bad(why)) => {
                    crate::log(&format!("push to talk: {} {why}", ENGLISH.hearing.not_started));
                    let told = self.place.texts().hearing.not_started.to_owned();
                    let told = match Instant::read(&wants, None, false, &self.place) {
                        Some(text) => text.give_back(&self.place, told),
                        None => told,
                    };
                    self.place.error(unheard::CODE, told);
                }
                begun => return begun,
            }
        }
        Ok(())
    }

    /// A task on the list.
    fn find(&self, task: &TaskId) -> Result<u64, String> {
        let id = match task {
            TaskId::Int(id) => u64::try_from(*id).ok(),
            TaskId::Str(id) => id.parse().ok(),
        };
        id.filter(|id| self.place.board.describe(*id).is_some())
            .ok_or("unknown task".into())
    }
}

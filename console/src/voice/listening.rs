//! Who is heard, and when: the keys, the microphone, and who else uses one.
//!
//! It runs on a thread of its own. The session stands still for seconds while a long
//! text is typed, and whoever mutes the microphone or begins to talk means now. All
//! that they do and say goes on to the session in one row, in the order in which it
//! happened, and waits there.

use std::any::Any;
use std::mem;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use dardo_kernel::Config;
use dardo_kernel::egress::gets_words;
use dardo_voice::{Alarm, Heard, Lost, Samples, Watch, Whom};
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::ears::{Ears, Model, Told};
use super::others::Others;
use super::patience::Patience;
use super::soft::Soft;
use super::twice::{ControlTwice, Twice};
use crate::safety::{UserEvent, UserEventKind};
use crate::session::UserMonitor;

const LOOK_EVERY: Duration = Duration::from_millis(10);

/// Keys that go up so soon were not held, in seconds.
const TAP: f64 = 0.3;

/// Whoever held them for so long has said something, in seconds.
const SAYS: f64 = 1.0;

/// The longest pause before a microphone is tried again. It costs little.
const PAUSE: Duration = Duration::from_secs(10);

/// How long the last sound of a microphone may be on its way.
const LAST_SOUND: Duration = Duration::from_secs(1);

/// One that gives nothing but zeros for so long is muted, in seconds. The quietest room is
/// some sound, too.
const ZEROS: f64 = 10.0;

/// Nobody says one thing for longer: the brain takes no more of it. And some
/// desktops do not always say that the keys went up. Whoever types nothing
/// then would be heard until they press them again.
const LONGEST: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, PartialEq)]
pub enum News {
    /// What they do with the mouse and the keyboard. An error: nobody sees that any more.
    User(Result<UserEvent, String>),
    /// They hold the keys to say one thing, and the microphone opens for it.
    Holds,
    /// They did not hold them, or something else came with them: what was heard meanwhile is
    /// nothing.
    OnlyPressed,
    Sound(Samples),
    /// No sound comes any more from a microphone that is open.
    Silent,
    /// All that it heard has been told before.
    Closed(Closed),
    /// For them to read.
    Tells(Tells),
}

/// Why the microphone closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closed {
    /// They let go of the keys, or muted it.
    ByThem,
    /// Another program uses one, or the keys were not for Dardo.
    ForAnother,
    /// It is gone, or there is nobody who could hear them.
    ForNobody,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tells {
    Model(Model),
    /// They can talk now.
    Listens,
    Muted,
    TakenBy(Whom),
    Lost(Lost),
    /// It is open, and nothing comes from it but zeros.
    HearsNothing,
    /// Somebody talks, and it is too soft for the brain.
    TooSoft,
    /// They only pressed the keys, and have to hold them.
    HoldThem,
    /// Something else came with the keys, so nothing of what they said with them counts.
    Shortcut,
    /// One thing took longer than it can, so nothing of it counts.
    TooLong,
}

/// What the session wants of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wish {
    /// They typed or said what the keys mean: to be heard, or not to be.
    Hear(bool),
    /// Nobody could hear them now, whatever it is open for, and until then it does not open
    /// again by itself.
    Rest(Instant),
    /// They are asked something else meanwhile, or not any more: nothing of what they say
    /// then is for Dardo.
    Stand(bool),
}

/// The end of it that the session has. The microphone closes with it.
pub struct Voice {
    pub news: UnboundedReceiver<News>,
    // In this order: without wishes the thread ends, and only then can it be waited for.
    pub wishes: UnboundedSender<Wish>,
    _thread: Thread,
}

/// `None`: a test looks for it.
struct Thread(Option<JoinHandle<()>>);

impl Drop for Thread {
    fn drop(&mut self) {
        // What went wrong there, the session has seen by the end of the news.
        let _ = self.0.take().map(JoinHandle::join);
    }
}

/// `converses`: a model can hold a conversation with them, so the microphone is open all
/// the time. Else only while they hold the keys.
pub fn listen(
    user: UserMonitor,
    ears: Box<dyn Ears>,
    config: &Config,
    converses: bool,
    now: Instant,
) -> Result<Voice, String> {
    let (mut listening, mut voice) = Listening::new(user, ears, config, converses, now);
    let work = move || {
        while listening.look(Instant::now()) {
            thread::sleep(LOOK_EVERY);
        }
    };
    let thread = thread::Builder::new().name("voice".into()).spawn(work);
    let thread = thread.map_err(|why| format!("the microphone was not opened: {why}"))?;
    voice._thread = Thread(Some(thread));
    Ok(voice)
}

/// All of it but the time that goes by.
pub struct Listening {
    user: UserMonitor,
    ears: Box<dyn Ears>,
    news: UnboundedSender<News>,
    wishes: UnboundedReceiver<Wish>,
    converses: bool,
    keys: ControlTwice,
    pressed: Option<Press>,
    /// They say one thing, with the keys down.
    holds: bool,
    /// They have not muted it.
    is_on: bool,
    /// They are asked something else.
    stands: bool,
    speech: Speech,
    watched: Option<Told<Vec<Whom>>>,
    others: Others,
    /// They have read who uses it.
    knows_who: bool,
    microphone: Microphone,
    patience: Patience,
    /// After it was lost, and after there was nobody who could hear them.
    pauses: Option<Instant>,
    rests: Option<Instant>,
    /// They wait to read that they can talk.
    greets: bool,
    /// They have read why nobody hears them.
    knows_why: bool,
    silence: Silence,
    soft: Soft,
    start: Instant,
}

/// As long as nothing but zeros has come from any microphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Silence {
    SoFar,
    /// They have read it.
    Told,
    /// Some take away the noise, and give zeros between two words. So after the first sound
    /// zeros say nothing.
    Over,
}

/// Of the keys, once they mean something.
#[derive(Debug, Clone, Copy)]
struct Press {
    /// By the clock of the keys.
    at: f64,
    /// The desktop has them for Dardo alone. Control twice is in other programs, too: it
    /// finds the mouse with the PowerToys, and runs anything in the editors of JetBrains.
    is_ours: bool,
    /// Nobody heard them before: it was muted, or closed for a call.
    opens: bool,
}

/// The speech model.
struct Speech {
    news: UnboundedReceiver<Model>,
    /// How far it is. `None`: nobody has said it yet.
    is: Option<Model>,
    /// So many quarters of it they have read about, and the last reason why it did not come.
    quarters: u32,
    why: Option<String>,
}

enum Microphone {
    Closed,
    Open(Open),
    /// What was said to it until then is still on its way.
    Closes {
        heard: UnboundedReceiver<Heard>,
        why: Closed,
        until: Instant,
    },
}

struct Open {
    _device: Box<dyn Any + Send>,
    heard: UnboundedReceiver<Heard>,
    watch: Watch,
    since: Instant,
    /// From when what they say reaches it, in seconds since the start.
    hears: Option<f64>,
    wants: Wants,
}

/// What it is open for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wants {
    /// All that they say.
    All,
    /// The one thing that they say with the keys down.
    One,
    Nothing,
}

impl Listening {
    pub fn new(
        user: UserMonitor,
        mut ears: Box<dyn Ears>,
        config: &Config,
        converses: bool,
        now: Instant,
    ) -> (Listening, Voice) {
        let (news, told) = unbounded_channel();
        let (wish, wishes) = unbounded_channel();
        let speech = Speech {
            news: ears.prepare(config),
            is: None,
            quarters: 0,
            why: None,
        };
        let listening = Listening {
            user,
            ears,
            news,
            wishes,
            converses,
            keys: ControlTwice::default(),
            pressed: None,
            holds: false,
            is_on: true,
            stands: false,
            speech,
            watched: None,
            others: Others::default(),
            knows_who: false,
            microphone: Microphone::Closed,
            patience: Patience::default(),
            pauses: None,
            rests: None,
            greets: converses,
            knows_why: false,
            silence: Silence::SoFar,
            soft: Soft::new(converses && gets_words(&config.live_provider)),
            start: now,
        };
        let voice = Voice {
            news: told,
            wishes: wish,
            _thread: Thread(None),
        };
        (listening, voice)
    }

    /// Does what there is to do now. `false`: nobody needs it any more.
    pub fn look(&mut self, now: Instant) -> bool {
        for pause in [&mut self.pauses, &mut self.rests] {
            pause.take_if(|until| *until <= now);
        }
        match (self.user)() {
            Ok(events) => events.into_iter().for_each(|event| self.heed(event)),
            Err(why) => {
                self.tell(News::User(Err(why)));
                return false;
            }
        }
        if !self.heed_the_session() {
            return false;
        }
        self.heed_the_model();
        self.heed_the_others(now);
        self.hear(now);
        self.end_what_is_too_long(now);
        self.follow(now);
        self.greet();
        true
    }

    fn tell(&self, news: News) {
        // Without a session it is over in a moment.
        let _ = self.news.send(news);
    }

    fn heed(&mut self, event: UserEvent) {
        let twice = self.keys.observe(event);
        self.tell(News::User(Ok(event)));
        let is_ours = matches!(event.kind, UserEventKind::Talk { .. });
        match twice {
            Some(Twice::Down) => self.press(event.t, is_ours),
            Some(Twice::Up) => self.let_go(event.t, true),
            Some(Twice::Lost) => self.let_go(event.t, false),
            None => {}
        }
    }

    fn press(&mut self, at: f64, is_ours: bool) {
        // Nobody told that they had gone up. All that they have said since then counts.
        if self.holds && self.pressed.is_some() {
            return;
        }
        if !self.can_hear(is_ours) {
            return;
        }
        let is_on = self.converses && self.is_on && self.yields().is_none();
        if is_on && (self.knows_why || self.pauses.is_some() || self.rests.is_some()) {
            return self.wants_to_be_heard();
        }
        self.pressed = Some(Press {
            at,
            is_ours,
            opens: !is_on,
        });
        self.holds = !is_on;
        self.tries_again();
    }

    /// Nobody mutes what does not hear them: they have plugged it in, or allowed it, and
    /// read in a moment what came of that.
    fn wants_to_be_heard(&mut self) {
        if matches!(self.microphone, Microphone::Open(_)) {
            self.microphone = Microphone::Closed;
            self.tell(News::Closed(Closed::ForNobody));
        }
        self.greets = true;
        self.tries_again();
    }

    /// `is_all`: they pressed nothing else with them. Whether they held them is known
    /// only now, and by the time that the keys say: a desktop can tell late that they
    /// went up.
    fn let_go(&mut self, at: f64, is_all: bool) {
        let held = mem::take(&mut self.holds);
        let Some(keys) = self.pressed.take() else {
            return;
        };
        let lasted = at - keys.at;
        if is_all && lasted >= TAP {
            // What they said with them counts.
            return;
        }
        if let Microphone::Open(open) = &mut self.microphone
            && held
        {
            open.wants = Wants::Nothing;
            self.tell(News::OnlyPressed);
            if lasted >= SAYS {
                self.tell(News::Tells(Tells::Shortcut));
            }
        }
        match self.converses {
            _ if !is_all => {}
            // It was closed for a call, so whoever asks for it there wants to talk to both.
            true if keys.is_ours && keys.opens && self.is_on => self.others.let_be(),
            // What they may have pressed for another program opens no microphone.
            true => self.switch(keys.is_ours && !self.is_on),
            false => self.tell(News::Tells(Tells::HoldThem)),
        }
    }

    /// If not, they read how far the model is. One that did not come is fetched
    /// now. That can cost them all of it once more, so one that was given up
    /// waits for what is surely meant for Dardo.
    fn can_hear(&mut self, is_ours: bool) -> bool {
        let is_wanted = match self.speech.is {
            Some(Model::Failed(_)) => true,
            Some(Model::Stopped(_)) => is_ours,
            _ => false,
        };
        if is_wanted {
            self.ears.fetch_again();
            self.speech.is = Some(Model::Comes(0.0));
            // Why it does not come is news again.
            (self.speech.quarters, self.speech.why) = (1, None);
        }
        let is_ready = self.speech.is == Some(Model::Ready);
        if let Some(model) = self.speech.is.clone().filter(|_| !is_ready) {
            self.tell(News::Tells(Tells::Model(model)));
        }
        is_ready
    }

    /// They want to be heard now, or to read why nobody hears them.
    fn tries_again(&mut self) {
        (self.pauses, self.rests, self.knows_why) = (None, None, false);
    }

    fn switch(&mut self, on: bool) {
        (self.is_on, self.greets) = (on, on);
        match on {
            true => self.tries_again(),
            false => self.tell(News::Tells(Tells::Muted)),
        }
    }

    /// Who uses a microphone, when that is all that keeps this one closed.
    fn yields(&self) -> Option<&Whom> {
        self.others.first().filter(|_| self.is_on)
    }

    /// `false`: there is none any more.
    fn heed_the_session(&mut self) -> bool {
        loop {
            let wish = self.wishes.try_recv();
            if self.converses && matches!(wish, Ok(Wish::Hear(_))) {
                self.leave_the_keys();
            }
            match wish {
                Ok(Wish::Rest(until)) => {
                    self.rests = Some(until);
                    (self.holds, self.greets) = (false, self.greets && self.converses);
                }
                Ok(Wish::Stand(stands)) => self.stands = stands,
                Ok(Wish::Hear(true)) => self.hears_them(),
                Ok(Wish::Hear(false)) if self.converses => self.switch(false),
                Ok(Wish::Hear(false)) => (self.holds, self.greets) = (false, false),
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => return false,
            }
        }
    }

    /// What they type or say counts more than the keys: a desktop can keep to itself that
    /// they went up.
    fn leave_the_keys(&mut self) {
        self.keys = ControlTwice::default();
        if let Some(keys) = self.pressed {
            self.let_go(keys.at, false);
        }
    }

    /// They typed that they want to be heard: from now on, or until they type that they
    /// have finished.
    fn hears_them(&mut self) {
        let can_hear = self.can_hear(true);
        match self.converses {
            true if self.yields().is_some() => self.others.let_be(),
            true => self.switch(true),
            false => {
                (self.holds, self.greets) = (can_hear, can_hear);
                self.tries_again();
            }
        }
    }

    /// They read how far it is now and then, and once why it does not come.
    fn heed_the_model(&mut self) {
        while let Ok(model) = self.speech.news.try_recv() {
            let Speech { is, quarters, why, .. } = &mut self.speech;
            let is_news = match &model {
                Model::Comes(share) => {
                    // The first one tells that it begins.
                    let these = 1 + (share * 4.0) as u32;
                    let is_more = these > *quarters && *share < 1.0;
                    if is_more {
                        (*quarters, *why) = (these, None);
                    }
                    is_more
                }
                Model::Failed(now) => why.replace(now.clone()).as_ref() != Some(now),
                Model::Ready | Model::Stopped(_) | Model::Useless(_) => true,
            };
            *is = Some(model.clone());
            if is_news {
                self.tell(News::Tells(Tells::Model(model)));
            }
        }
    }

    /// They read once who uses it. With the keys down they want to be heard on a call, too.
    fn heed_the_others(&mut self, now: Instant) {
        if !self.converses || self.speech.is != Some(Model::Ready) {
            return;
        }
        let ears = &mut self.ears;
        let (_, them) = self.watched.get_or_insert_with(|| ears.others());
        loop {
            match them.try_recv() {
                Ok(them) => self.others.are(them, now),
                Err(TryRecvError::Empty) => break,
                // Nobody would tell of the end of a call then.
                Err(TryRecvError::Disconnected) => break self.others.are(vec![], now),
            }
        }
        self.others.look(now);
        let who = self.yields().cloned();
        let knew = mem::replace(&mut self.knows_who, who.is_some());
        if let Some(who) = who.filter(|_| !knew) {
            self.greets = true;
            self.tell(News::Tells(Tells::TakenBy(who)));
        }
    }

    fn hear(&mut self, now: Instant) {
        let at = now.saturating_duration_since(self.start).as_secs_f64();
        loop {
            match &mut self.microphone {
                Microphone::Closed => return,
                Microphone::Open(open) => match open.heard.try_recv() {
                    Ok(Heard::Sound { samples, .. }) => {
                        if open.watch.heard(at) {
                            open.hears = Some(at);
                        }
                        if self.silence != Silence::Over && samples.iter().any(|sample| sample.unsigned_abs() > 1) {
                            self.greets |= self.silence == Silence::Told;
                            self.silence = Silence::Over;
                        }
                        let is_too_soft = open.wants == Wants::All && self.soft.is_news(&samples);
                        if open.wants != Wants::Nothing {
                            self.tell(News::Sound(samples));
                        }
                        if is_too_soft {
                            self.tell(News::Tells(Tells::TooSoft));
                        }
                    }
                    Ok(Heard::Hears) => open.hears = Some(at),
                    Ok(Heard::Lost(why)) => return self.lose(why, now),
                    Ok(Heard::Opened(name)) => self.soft.opened(name),
                    // Nobody has a lid here, and Dardo writes what it has to say.
                    Ok(Heard::Shut | Heard::Over { .. }) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return self.lose(Lost::Gone, now),
                },
                Microphone::Closes { heard, why, until } => match heard.try_recv() {
                    Ok(Heard::Sound { samples, .. }) if *why == Closed::ByThem => self.tell(News::Sound(samples)),
                    Err(TryRecvError::Empty) if now < *until => return,
                    Ok(Heard::Lost(_)) | Err(_) => {
                        let why = *why;
                        self.microphone = Microphone::Closed;
                        return self.tell(News::Closed(why));
                    }
                    Ok(_) => {}
                },
            }
        }
        if let Microphone::Open(open) = &mut self.microphone {
            let is_long = open.wants == Wants::All && open.hears.is_some_and(|since| at >= since + ZEROS);
            match open.watch.look(at) {
                Some(Alarm::Silent) => {
                    open.hears = None;
                    self.tell(News::Silent);
                    self.explain(Lost::Silent);
                }
                Some(Alarm::Dead) => self.lose(Lost::Silent, now),
                None if is_long && self.silence == Silence::SoFar => {
                    self.silence = Silence::Told;
                    self.tell(News::Tells(Tells::HearsNothing));
                }
                None => {}
            }
        }
    }

    fn lose(&mut self, why: Lost, now: Instant) {
        let held = mem::take(&mut self.holds);
        self.microphone = Microphone::Closed;
        self.pauses = Some(self.patience.failed(now, PAUSE));
        self.tell(News::Closed(Closed::ForNobody));
        // While devices change it is gone for a moment, which is no news.
        if held || self.patience.failures > 1 {
            self.explain(why);
        }
    }

    /// Why nobody hears them. They read it, too, when that is over.
    fn explain(&mut self, why: Lost) {
        if !mem::replace(&mut self.knows_why, true) {
            self.greets = self.converses;
            self.tell(News::Tells(Tells::Lost(why)));
        }
    }

    /// Of what they say with the keys down, or typed that they want to say.
    fn end_what_is_too_long(&mut self, now: Instant) {
        let Microphone::Open(open) = &mut self.microphone else {
            return;
        };
        if !self.holds || open.wants != Wants::One || now < open.since + LONGEST {
            return;
        }
        open.wants = Wants::Nothing;
        (self.holds, self.pressed, self.keys) = (false, None, ControlTwice::default());
        self.tell(News::OnlyPressed);
        self.tell(News::Tells(Tells::TooLong));
    }

    /// Opens and closes the microphone as they want it now.
    fn follow(&mut self, now: Instant) {
        let yields = self.yields().is_some();
        let is_free = self.others.is_known && !yields;
        let listens = self.converses && self.is_on && is_free && self.rests.is_none();
        let can_open = self.speech.is == Some(Model::Ready) && self.pauses.is_none() && !self.stands;
        let wants = match can_open {
            true if self.holds => Wants::One,
            true if listens => Wants::All,
            _ => Wants::Nothing,
        };
        match &mut self.microphone {
            Microphone::Closed if wants != Wants::Nothing => {
                let (device, heard) = self.ears.listen();
                if wants == Wants::One {
                    self.tell(News::Holds);
                }
                self.microphone = Microphone::Open(Open {
                    _device: device,
                    heard,
                    watch: Watch::new(now.saturating_duration_since(self.start).as_secs_f64()),
                    since: now,
                    hears: None,
                    wants,
                });
            }
            // It opened for a press of the keys, which has unmuted it.
            Microphone::Open(open) if open.wants == Wants::Nothing && wants == Wants::All => open.wants = wants,
            Microphone::Open(open) if open.wants != wants || wants == Wants::Nothing => {
                let why = match open.wants {
                    Wants::All if self.is_on && yields => Closed::ForAnother,
                    Wants::All if self.is_on => Closed::ForNobody,
                    Wants::Nothing => Closed::ForAnother,
                    _ => Closed::ByThem,
                };
                self.close(why, now);
            }
            _ => {}
        }
    }

    /// If it is open.
    fn close(&mut self, why: Closed, now: Instant) {
        match mem::replace(&mut self.microphone, Microphone::Closed) {
            Microphone::Open(open) if open.wants == Wants::Nothing => self.tell(News::Closed(why)),
            Microphone::Open(open) => {
                self.microphone = Microphone::Closes {
                    heard: open.heard,
                    why,
                    until: now + LAST_SOUND,
                };
            }
            same => self.microphone = same,
        }
    }

    /// They read that they can talk, and not when it is only for one thing while it is muted.
    fn greet(&mut self) {
        let wants = if self.converses { Wants::All } else { Wants::One };
        let hears = matches!(&self.microphone, Microphone::Open(open) if open.hears.is_some() && open.wants == wants);
        if hears && mem::take(&mut self.greets) {
            self.knows_why = false;
            self.tell(News::Tells(Tells::Listens));
        }
    }
}

#[cfg(test)]
mod tests;

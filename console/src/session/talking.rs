//! What they say instead of typing it: what the brain gets of it, and what the
//! session does while they talk.
//!
//! The brain finds out by itself where a sentence ends, whether it was for Dardo, and
//! what is to be done, also when that is a yes to a question. It counts time by the
//! sound that comes: where no more comes, it gets silence.

use std::collections::VecDeque;
use std::mem;
use std::time::{Duration, Instant};

use dardo::as_started;
use dardo_kernel::Config;
use dardo_protocol::brain::{
    By, Empty, End, InputAudioEnd, LiveActivity, LiveStart, LiveState, LiveTranscript, Order, Speaker,
};
use dardo_protocol::media::RATE;
use dardo_protocol::{BrainEvent, Label, NackScope, NotDone, ev};
use dardo_speech::is_mute;
use tokio::sync::mpsc::error::TryRecvError;

use super::{Client, UNSEEN};
use crate::runner::{THINKS, without_stars};
use crate::safety::InputArbiter;
use crate::voice::Way;
use crate::voice::ears::Ears;
use crate::voice::listening::{Closed, News, Tells, Voice, Wish, listen};
use crate::voice::patience::Patience;
use crate::voice::telling::{no_longer, told};

/// The longest pause before Live is tried again.
const PAUSE: Duration = Duration::from_secs(60);

/// The longest pause before it looks again at a screen that it could not see. Whoever has
/// just unlocked it talks to Dardo at once.
const LOOKS_AGAIN: Duration = Duration::from_secs(10);

/// The longest wait for an answer. Some services do not say that they have none.
const ANSWERS: Duration = Duration::from_secs(60);

/// How long a question waits for what they have just said to it. If that was nothing,
/// as with a cough, nobody tells.
const UNDERSTOOD: Duration = Duration::from_secs(4);

/// How long what the agent types can be on its way to the terminal.
const TYPED: Duration = Duration::from_millis(200);

/// As much sound as a microphone gives at once, in samples.
const CHUNK: usize = RATE as usize / 50;
/// So many of them without a voice, and whatever somebody was saying is over: three
/// seconds.
const SILENCE: usize = 150;

pub(super) struct Talk {
    voice: Voice,
    /// What they did with the mouse and the keyboard while the hands were at a line.
    kept: VecDeque<News>,
    way: Way,
    live: Live,
    patience: Patience,
    /// They have read why it does not listen, and not yet that it does again.
    trouble: Option<Trouble>,
    /// Why no sound comes. `None`: it comes.
    closed: Option<Closed>,
    /// What still comes was said to a conversation that is over.
    is_late: bool,
    /// They say one thing with the keys down, and Live is off.
    holds: bool,
    /// They have not read yet what was understood of that.
    is_unread: bool,
    says: Says,
    /// What began last was said in a conversation, also when that is over by now.
    is_talk: bool,
    /// The brain thinks about what they said. It does nothing with the mouse yet.
    thinks: bool,
    /// Of what they asked for, they have read what became of it.
    pub is_told: bool,
    /// They have read what to do when it listens.
    knows_how: bool,
    /// Until then the terminal can get what the agent has typed.
    typed: Option<Instant>,
}

/// How far the brain is with the conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Live {
    Off,
    Starts,
    On,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trouble {
    /// Nobody converses with them.
    Service,
    /// No picture comes of the screen.
    Screen,
}

/// What the brain hears of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Says {
    Nothing,
    Something,
    /// They have finished, and it is not through with that.
    Said {
        at: Instant,
        /// When it last had something to do for it.
        worked: Instant,
    },
}

impl Talk {
    pub fn new(voice: Voice, way: Way) -> Talk {
        Talk {
            voice,
            kept: VecDeque::new(),
            way,
            live: Live::Off,
            patience: Patience::default(),
            trouble: None,
            closed: Some(Closed::ForNobody),
            is_late: false,
            holds: false,
            is_unread: false,
            says: Says::Nothing,
            is_talk: false,
            thinks: false,
            is_told: false,
            knows_how: false,
            typed: None,
        }
    }

    fn wish(&self, wish: Wish) {
        // Without that thread the session ends in a moment.
        let _ = self.voice.wishes.send(wish);
    }

    /// It thinks about what they said, or waits for the rest of it.
    fn is_under_way(&self, now: Instant) -> bool {
        self.thinks
            || match self.says {
                Says::Nothing => false,
                Says::Something => true,
                Says::Said { worked, .. } => now < worked + ANSWERS,
            }
    }

    /// Whatever they are saying may be an answer.
    fn may_answer(&self, now: Instant) -> bool {
        match self.says {
            Says::Nothing => false,
            Says::Something => true,
            // With the keys it is always told what became of it.
            Says::Said { at, .. } if self.live == Live::Off => now < at + ANSWERS,
            Says::Said { at, .. } => now < at + UNDERSTOOD,
        }
    }
}

impl Client {
    /// From now on they can say what they would type. The keys are read on another thread
    /// then: see [`listening`](crate::voice::listening).
    pub fn listen(&mut self, ears: Box<dyn Ears>, config: &Config, way: Way) -> Result<(), String> {
        let user = mem::replace(&mut self.user, Box::new(|| Ok(vec![])));
        let voice = listen(user, ears, config, way.converses, self.link.now())?;
        self.talks(voice, way);
        Ok(())
    }

    pub(super) fn talks(&mut self, voice: Voice, way: Way) {
        // They have just started it there.
        self.terminal = self.backends.desk.terminal().or_else(|| self.in_front());
        self.talk = Some(Talk::new(voice, way));
    }

    /// Whether they can say what they would type.
    pub fn listens(&self) -> bool {
        self.talk.is_some()
    }

    /// The microphone is open, and hears whatever sounds in the room.
    pub(crate) fn is_open(&self) -> bool {
        self.talk.as_ref().is_some_and(|talk| talk.closed.is_none())
    }

    /// They typed something for the conversation. What goes on goes on.
    pub fn types(&mut self, text: &str) -> Result<(), String> {
        // The keys that they typed it with are for nothing else.
        self.sent = self.link.now();
        self.terminal = self.backends.desk.terminal().or_else(|| self.in_front());
        self.backends.input.terminal_is_in_front();
        if self.is_for_the_microphone(text) {
            return Ok(());
        }
        if let Some(talk) = &mut self.talk {
            // The next words that come back are these.
            talk.is_unread = false;
        }
        self.tongue.hears(text);
        if !self.covers_the_screen() {
            self.show_at_once()?;
        }
        self.write(text);
        Ok(())
    }

    /// They are asked something that is not for the brain, and answer it in the terminal.
    /// Nobody hears them meanwhile, and what was under way is over: it would use the same
    /// keyboard.
    pub fn stands_still(&mut self) -> Result<(), String> {
        let Some(talk) = &self.talk else {
            return Ok(());
        };
        talk.wish(Wish::Stand(true));
        // Without a conversation nobody would know that it still thinks about what they said.
        let is_at_it = self.is_at_it();
        self.end_live()?;
        if is_at_it {
            self.stop(NackScope::Escape);
        }
        Ok(())
    }

    /// They have answered. What they did with their keys and the mouse for that is for
    /// nothing else.
    pub fn goes_on(&mut self) -> Result<(), String> {
        while let Some(news) = self.news()? {
            match news {
                News::User(event) => drop(event?),
                news => self.heed_the_voice(news)?,
            }
        }
        self.arbiter = InputArbiter::default();
        self.sent = self.link.now();
        // A line from before that can still be on its way: nobody has looked meanwhile.
        self.stopped = self.stopped.map(|_| self.sent);
        if let Some(talk) = &self.talk {
            talk.wish(Wish::Stand(false));
        }
        Ok(())
    }

    /// They typed what the keys of the microphone do.
    pub(super) fn is_for_the_microphone(&self, text: &str) -> bool {
        let wish = self.talk.as_ref().zip(to_be_heard(text));
        wish.map(|(talk, on)| talk.wish(Wish::Hear(on))).is_some()
    }

    /// The agent has typed something. It would come back as an order of theirs, if the
    /// terminal has the keys, or if nobody can tell.
    pub(super) fn has_typed(&mut self) {
        let front = self.in_front();
        if let Some(talk) = &mut self.talk
            && (front.is_none() || front == self.terminal)
        {
            talk.typed = Some(self.link.now() + TYPED);
        }
    }

    /// What the terminal has got since somebody last asked can be of the agent.
    pub fn may_have_typed_there(&mut self) -> bool {
        let now = self.link.now();
        let Some(talk) = &mut self.talk else {
            return false;
        };
        let typed = talk.typed;
        talk.typed = typed.filter(|until| now < *until);
        typed.is_some()
    }

    /// The next thing that they did or said.
    pub(super) fn news(&mut self) -> Result<Option<News>, String> {
        let Some(talk) = &mut self.talk else {
            return Ok(None);
        };
        if let Some(kept) = talk.kept.pop_front() {
            return Ok(Some(kept));
        }
        match talk.voice.news.try_recv() {
            Ok(news) => Ok(Some(news)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(UNSEEN.into()),
        }
    }

    /// While the hands are at a line, which can take a quarter of a minute: whoever says stop
    /// means now. An error: the brain has heard it, and nobody wants the rest of the line. What
    /// they press or click the hands see by themselves.
    pub(super) fn heed_meanwhile(&mut self) -> Result<(), String> {
        while let Some(talk) = &mut self.talk
            && let Ok(news) = talk.voice.news.try_recv()
        {
            match news {
                News::User(_) => talk.kept.push_back(news),
                news => self.heed_the_voice(news)?,
            }
        }
        match self.is_stopping() || self.is_told_to_stop() {
            true => Err(NotDone::Interrupted.saying("nobody wants it any more")),
            false => Ok(()),
        }
    }

    /// What is not about the mouse and the other keys.
    pub(super) fn heed_the_voice(&mut self, news: News) -> Result<(), String> {
        let now = self.link.now();
        let Some(talk) = &mut self.talk else {
            return Ok(());
        };
        match news {
            News::User(_) => {}
            News::Holds => {
                // As long as a conversation goes on, it is for that.
                talk.holds = talk.live == Live::Off;
                if talk.holds {
                    talk.says = Says::Something;
                    self.sees_now()?;
                }
            }
            News::OnlyPressed => {
                if mem::take(&mut talk.holds) {
                    talk.says = Says::Nothing;
                    // It forgets what it heard.
                    self.link.wire.tell(ev::LIVE_STOP, &Empty {});
                }
            }
            News::Sound(_) if talk.is_late => {}
            News::Sound(samples) => {
                talk.closed = None;
                if !talk.holds && talk.live == Live::Off {
                    talk.live = Live::Starts;
                    if !self.sees_now()? {
                        return Ok(());
                    }
                    let live = LiveStart {
                        provider: None,
                        speak: Some(false),
                    };
                    self.link.wire.tell(ev::LIVE_START, &live);
                }
                self.link.wire.hear(&samples);
            }
            News::Silent => self.falls_silent(),
            News::Closed(why) => {
                (talk.closed, talk.is_late) = (Some(why), false);
                if mem::take(&mut talk.holds) {
                    // Also when it was lost: what they had said until then counts.
                    (talk.says, talk.is_unread) = (Says::Said { at: now, worked: now }, true);
                    self.link.wire.tell(
                        ev::INPUT_AUDIO_END,
                        &InputAudioEnd {
                            pointer: None,
                            brief: None,
                        },
                    );
                    return Ok(());
                }
                match why {
                    // What they said until then is for it, to the last word.
                    Closed::ByThem => self.falls_silent(),
                    // What they have asked for goes on: it may be that call.
                    Closed::ForAnother if talk.says != Says::Something => {}
                    // What was half heard is for nobody.
                    Closed::ForAnother | Closed::ForNobody => self.end_live()?,
                }
            }
            // It closes in a moment.
            News::Tells(Tells::Listens) if talk.is_late => {}
            News::Tells(what) => {
                let says = told(&what, &talk.way, talk.knows_how, self.tongue.texts());
                if what == Tells::Listens {
                    // If that is not so, they read why again.
                    (talk.knows_how, talk.trouble) = (true, None);
                }
                self.words.extend(says);
            }
        }
        Ok(())
    }

    /// The brain knows what they talk about. `false`: it does not, and hears nothing of it.
    fn sees_now(&mut self) -> Result<bool, String> {
        if self.covers_the_screen() {
            return Ok(true);
        }
        match self.show_at_once() {
            Ok(()) => Ok(true),
            Err(why) => self.sees_nothing(why).map(|()| false),
        }
    }

    /// No picture came of the screen, as of one that is locked or has just been switched on.
    /// Whoever only types has asked for that picture, so the session ends, and they read
    /// why. Whoever talks has Dardo there all day: what goes on ends, and it looks again by
    /// itself.
    pub(super) fn sees_nothing(&mut self, why: String) -> Result<(), String> {
        // An app that they have closed does not come back, and nor does a screen that they
        // no longer share.
        self.terms.scope.check(self.backends.probe.as_ref())?;
        let is_over = self.backends.capture.is_over();
        let ends = self.is_at_it() && !self.is_stopping();
        let now = self.link.now();
        let Some(talk) = self.talk.as_mut().filter(|_| !is_over) else {
            return Err(why);
        };
        let again = talk.patience.failed(now, LOOKS_AGAIN);
        talk.wish(Wish::Rest(again));
        let is_news = talk.trouble.replace(Trouble::Screen) != Some(Trouble::Screen);
        // Of its own tries they read once, and of what they have asked for each time.
        if is_news || ends || talk.holds {
            let stopped = self.tongue.texts().gave_up.sees_nothing;
            self.words.push(format!("{stopped} ({why})"));
        }
        if talk.live == Live::Off {
            // What they say with the keys down is for nobody either.
            talk.is_late |= mem::take(&mut talk.holds);
            talk.says = Says::Nothing;
            self.link.wire.tell(ev::LIVE_STOP, &Empty {});
        }
        (self.expects, self.due) = (None, again);
        self.end_live()?;
        if !self.label.is_rest() {
            self.stop(NackScope::Permission);
        }
        Ok(())
    }

    fn falls_silent(&self) {
        if self.talk.as_ref().is_some_and(|talk| talk.live != Live::Off) {
            (0..SILENCE).for_each(|_| self.link.wire.hear(&[0; CHUNK]));
        }
    }

    /// The next sound begins it again.
    fn end_live(&mut self) -> Result<(), String> {
        let Some(talk) = self.talk.as_mut().filter(|talk| talk.live != Live::Off) else {
            return Ok(());
        };
        talk.live = Live::Off;
        talk.thinks = false;
        // What still comes of that sound would begin it at once.
        talk.is_late = talk.closed.is_none();
        let talked = mem::replace(&mut talk.says, Says::Nothing) != Says::Nothing;
        self.link.wire.tell(ev::LIVE_STOP, &Empty {});
        match talked {
            // Nobody will ever know what they said, and that is no yes to what is about
            // to happen.
            true => self.is_misheard(),
            false => Ok(()),
        }
    }

    /// Who hears nothing any more, and has nothing to do for them, does not have to wait
    /// for them either.
    pub(super) fn heed_the_silence(&mut self) -> Result<(), String> {
        let is_closed = self.talk.as_ref().is_some_and(|talk| talk.closed.is_some());
        match is_closed && !self.is_at_it() {
            true => self.end_live(),
            false => Ok(()),
        }
    }

    /// They talk, or something is done for them. The brain has to see the screen then, and
    /// at no other time.
    pub(super) fn is_at_it(&self) -> bool {
        let is_talked_to = |talk: &Talk| talk.is_under_way(self.link.now());
        self.talk.as_ref().is_none_or(is_talked_to)
            || !self.label.is_rest()
            || !self.queue.is_empty()
            || self.expects.is_some()
    }

    /// They say something that may be the answer to a question.
    pub(super) fn may_answer(&self) -> bool {
        self.talk.as_ref().is_some_and(|talk| talk.may_answer(self.link.now()))
    }

    /// What the brain tells of them, and of what it does for them.
    pub(super) fn heed_the_talk(&mut self, event: &BrainEvent) -> Result<(), String> {
        let now = self.link.now();
        let Some(talk) = &mut self.talk else {
            return Ok(());
        };
        if let Says::Said { worked, .. } = &mut talk.says {
            *worked = now;
        }
        match event {
            BrainEvent::Label(label) => {
                talk.thinks = label.thinks == Some(true);
                if self.label.is_rest() && Label::parse(&label.label) == Some(Label::Thinking) {
                    self.words.push(THINKS.into());
                }
            }
            BrainEvent::LiveState(state) => self.follow_live(state)?,
            BrainEvent::LiveActivity(LiveActivity {
                who: Speaker::User,
                active: true,
                ..
            }) if talk.live != Live::Off => {
                talk.says = Says::Something;
                // It sees at once what they talk about.
                self.due = now;
                // It tells it late, and will never hear the end of it.
                if talk.closed == Some(Closed::ForAnother) {
                    self.end_live()?;
                }
            }
            BrainEvent::LiveActivity(LiveActivity { who: Speaker::User, .. }) => {
                talk.says = match talk.live {
                    // With the keys it is told once they are understood.
                    Live::Off => Says::Nothing,
                    _ => Says::Said { at: now, worked: now },
                };
            }
            BrainEvent::LiveTranscript(LiveTranscript {
                role,
                text,
                is_final: Some(true),
            }) => match role {
                Speaker::User => {
                    self.words.push(as_theirs(text));
                    self.tongue.hears(text);
                }
                // It is through with all that they said.
                Speaker::Agent if text.is_empty() => {
                    if matches!(talk.says, Says::Said { .. }) {
                        talk.says = Says::Nothing;
                    }
                }
                Speaker::Agent => {
                    talk.is_told = true;
                    self.words.push(without_stars(text));
                }
            },
            BrainEvent::Say(_) => talk.is_told = true,
            BrainEvent::OrderBegan(order) => {
                (talk.is_told, talk.is_talk) = (false, talk.live != Live::Off);
                if mem::take(&mut talk.is_unread) {
                    self.words.push(as_theirs(&order.said));
                    self.tongue.hears(&order.said);
                }
            }
            BrainEvent::OrderEnded(order) => {
                // Of a task it is told what became of that.
                let is_no_task = talk.is_talk && order.by != By::Typed;
                if is_no_task && !mem::replace(&mut talk.is_told, true) {
                    self.words.extend(what_became_of(order));
                }
            }
            // Nobody could read what they said.
            BrainEvent::Error(_) if talk.live == Live::Off && !talk.holds => talk.says = Says::Nothing,
            _ => {}
        }
        Ok(())
    }

    fn follow_live(&mut self, state: &LiveState) -> Result<(), String> {
        let now = self.link.now();
        let Some(talk) = &mut self.talk else {
            return Ok(());
        };
        if talk.live == Live::Off {
            if state.on {
                // They changed their mind meanwhile.
                self.link.wire.tell(ev::LIVE_STOP, &Empty {});
            }
        } else if let Some(why) = &state.error {
            let had_begun = talk.live == Live::On;
            let again = talk.patience.failed(now, PAUSE);
            talk.wish(Wish::Rest(again));
            let is_news = talk.trouble.replace(Trouble::Service) != Some(Trouble::Service);
            // Nobody has to hear of each time.
            if is_news || had_begun {
                let stopped = no_longer(&self.tongue.texts().notices);
                self.words.push(format!("{stopped}: {}", as_started(why)));
            }
            self.end_live()?;
        } else if state.on {
            (talk.live, talk.says) = (Live::On, Says::Nothing);
            if talk.trouble.take().is_some() {
                self.words.push(format!("{}.", self.tongue.texts().notices.listening));
            }
        } else if state.muted == Some(true) {
            // They said so. The brain has ended it already.
            talk.wish(Wish::Hear(false));
            self.end_live()?;
        }
        Ok(())
    }
}

/// What they type for the microphone, and mean the keys.
fn to_be_heard(text: &str) -> Option<bool> {
    match text.eq_ignore_ascii_case("unmute") {
        true => Some(true),
        false => is_mute(text).then_some(false),
    }
}

/// As if they had typed it.
fn as_theirs(words: &str) -> String {
    format!("\n> {words}")
}

/// `None`: they know, or it was not for Dardo.
fn what_became_of(order: &Order) -> Option<String> {
    match order.ended {
        End::Done => Some("Done".into()),
        ended => ended.is_stop().then(|| "Stopped".into()),
    }
}

//! The user talks: with the keys held, or all the time with Live.

use std::time::Duration;

use dardo_data::Lack;
use dardo_hands::Twice;
use dardo_protocol::Label;
use dardo_protocol::media::RATE;
use dardo_stage::Touch;
use dardo_voice::{Access, Permission};
use tokio::time::Instant;

use super::live::Live;
use super::{App, missing};
use crate::microphone::{Microphone, News};
use crate::notice::Notice;
use crate::show::now;

/// Keys that go up so soon were not held.
const TAP: Duration = Duration::from_millis(300);
/// Who has held Control for less than this and said nothing may have thought about a shortcut.
const A_THOUGHT: Duration = Duration::from_secs(2);
/// As much sound as a microphone gives at once, in samples.
const CHUNK: usize = RATE as usize / 50;
/// So many of them without a voice, and whatever somebody was saying is over: three seconds.
const SILENCE: usize = 150;

impl App {
    pub(super) fn talk(&mut self, on: bool) {
        if !on {
            return match self.is_tap() {
                true => self.tapped(),
                false => self.wants.talks = false,
            };
        }
        self.they_begin();
        // Not another word of Dardo while they speak.
        self.listens_to_them();
        self.hear_them();
    }

    /// They want something: nobody reads any more what it said, nor waits for what it left off.
    fn they_begin(&mut self) {
        self.show.stage.user_opens_the_microphone();
        self.glance.is_over();
    }

    fn hear_them(&mut self) {
        if self.works_unheard() {
            // The keys can open the microphone only for something new, and that
            // would end what it does.
            return self.listens_all_the_same();
        }
        // Live hears them anyway, unless they have muted it and it is still at it.
        let goes_on = self.live != Live::Off;
        let hears = goes_on && self.view.settings.live;
        self.wants.talks = !hears && self.can_begin(goes_on) && self.may_hear();
        // Before they agree there is nothing to turn off.
        self.wants.pressed = (!self.asks(false)).then(Instant::now);
    }

    /// They went on to press something else with it.
    pub(super) fn meant_another_key(&mut self) {
        match self.is_tap() {
            true => self.forget_tap(false),
            false => self.wants.talks = false,
        }
    }

    /// Control, once, for who is heard only while they hold it. Nobody taps it like that, so it says
    /// nothing of how to talk. For everybody else it means nothing: they mute with Control twice.
    pub(super) fn holds(&mut self, keys: Twice) {
        let (since, unsure) = (self.wants.pressed.take(), self.wants.unsure.take());
        match (keys, since) {
            // It may still be a shortcut: what there is to read stays, and to hear goes on later.
            (Twice::Down, _) if self.view.settings.holds_to_talk => {
                self.ports.sound.pause(true);
                match self.is_refused() {
                    true => self.wants.pressed = Some(Instant::now()),
                    false => self.hear_them(),
                }
                self.wants.unsure = (self.wants.talks && self.live != Live::Off).then(Vec::new);
                return;
            }
            (Twice::Up, Some(since)) => {
                self.they_begin();
                self.listens_to_them();
                // Whoever only thought about a shortcut has not asked why nobody can.
                self.may_hear();
                self.wants.talks = false;
                if let Some(microphone) = &mut self.microphone {
                    microphone.is_brief = since.elapsed() < A_THOUGHT;
                }
                if let Some(said) = unsure {
                    self.they_meant(said);
                }
            }
            (Twice::Lost, Some(_)) if self.live == Live::Off => self.forget_tap(false),
            (Twice::Lost, Some(_)) => {
                self.wants.talks = false;
                self.microphone.take_if(|microphone| microphone.is_live());
            }
            // It meant nothing.
            _ => {}
        }
        self.ports.sound.pause(false);
    }

    /// Only the listener of this session tells of these keys, and not that they let go after it is gone.
    pub(super) fn forget_keys(&mut self) {
        if self.view.settings.talk_key().need_the_guard() {
            (self.wants.talks, self.wants.pressed, self.wants.unsure) = (false, None, None);
            self.ports.sound.pause(false);
        }
    }

    /// They said this while it was still at something. That may be over by now, and still it goes on until
    /// the brain is through with this, too.
    fn they_meant(&mut self, said: Vec<i16>) {
        self.live.hears(false);
        if !self.live_goes_on() {
            self.end_live();
        }
        if let Some(open) = &self.open {
            said.chunks(CHUNK).for_each(|sound| open.session.hear(sound));
        }
        if self.microphone.is_none() {
            self.spoken(said, false);
        }
    }

    /// The keys go up, and they did not hold them.
    fn is_tap(&mut self) -> bool {
        let pressed = self.wants.pressed.take();
        pressed.is_some_and(|pressed| pressed.elapsed() < TAP)
    }

    /// The talk keys are the switch of Live too, unless they are there to be held.
    fn tapped(&mut self) {
        let (holds, could_talk) = (self.view.settings.holds_to_talk, self.wants.talks);
        self.forget_tap(!holds);
        if !holds {
            self.switch_live(!self.view.settings.live);
        } else if could_talk {
            self.say_how_to_talk();
        }
    }

    /// Nobody says anything in a tap. `goes_live`: it turns Live on, which goes on with
    /// the microphone.
    fn forget_tap(&mut self, goes_live: bool) {
        if std::mem::take(&mut self.wants.talks) && self.live == Live::Off {
            match goes_live {
                true => self.microphone.iter_mut().for_each(Microphone::goes_live),
                false => self.microphone = None,
            }
            if let Some(open) = &self.open {
                open.session.stop_live();
            }
        }
    }

    /// To who holds the keys for that. If those do not work nobody can talk to it, and
    /// they have to know.
    pub(super) fn say_how_to_talk(&mut self) {
        let shown = self.shown();
        let stage = &mut self.show.stage;
        match &self.talk_keys {
            Ok(keys) => {
                let [before, after] = shown.keys.to_hold;
                stage.say_keys([before, &keys.shown(&shown.keys), after], keys.keys(shown), now());
            }
            Err(why) => stage.say(why, now()),
        }
    }

    /// Whether the user can be heard, or soon. If not, they know what to do.
    pub(super) fn can_begin(&mut self, live: bool) -> bool {
        self.try_again();
        let asks = self.asks(live);
        if asks {
            self.mention(&Notice::line(self.shown().notices.first_see));
        } else if self.open.is_none() {
            self.mention(&Notice::line(self.shown().notices.still_starting));
        }
        !asks
    }

    /// The microphone, by them or by whoever looks after this Mac.
    fn is_refused(&self) -> bool {
        matches!(
            self.ports.mac.access(Permission::Microphone),
            Access::Denied | Access::Restricted
        )
    }

    fn may_hear(&mut self) -> bool {
        self.deaf = self.is_refused();
        if self.deaf {
            self.notify(&missing(Lack::Microphone, self.shown()).notice);
        }
        !self.deaf
    }

    /// Opens and closes the microphone as the user wants it.
    pub(super) fn follow_voice(&mut self) {
        if self.yields().is_some() {
            self.yield_microphone();
        } else if !self.view.settings.live && !self.wants.talks {
            self.mute_microphone();
        }
        // The last of what they said with the keys comes first.
        let is_free = self.microphone.as_ref().is_none_or(Microphone::is_live);
        let wanted = match self.open {
            None => None,
            // As long as Live goes on, it is for that.
            Some(_) if self.wants.talks => Some(self.live != Live::Off),
            Some(_) => (is_free && self.goes_live()).then_some(true),
        };
        let hears = self.microphone.as_ref().filter(|microphone| microphone.is_open());
        let hears = hears.map(Microphone::is_live);
        if wanted != hears {
            if hears == Some(true) {
                self.end_live();
            }
            if let Some(microphone) = &mut self.microphone {
                microphone.release();
            }
            if let Some(is_live) = wanted {
                self.listen(is_live);
            }
        }
        let is_heard = wanted.is_some_and(|is_live| !is_live || self.live != Live::Off) && !self.is_shut();
        let hears = self.hears();
        let stage = &mut self.show.stage;
        stage.hears(hears, now());
        stage.microphone(is_heard, now());
        if !is_heard {
            stage.level(0.0);
        }
    }

    fn listen(&mut self, is_live: bool) {
        let Some(open) = &self.open else { return };
        if let Some(last) = &self.microphone {
            // They speak again before the last of it was heard.
            open.session.end_of_speech(last.is_brief);
        }
        if !is_live {
            self.looks();
        }
        let device = self.ports.sound.listen(self.view.settings.microphone.as_deref());
        self.microphone = Some(Microphone::new(device, is_live));
    }

    pub(super) fn pass_on(&mut self, samples: &[i16], level: f64) {
        if let Some(unsure) = &mut self.wants.unsure {
            unsure.extend_from_slice(samples);
        } else if let Some(open) = &self.open {
            open.session.hear(samples);
        }
        self.show.stage.level(level);
    }

    pub(super) fn heard(&mut self, news: News) {
        let is_live = self.microphone.as_ref().is_some_and(Microphone::is_live);
        match news {
            News::Opened(name) => self.mind.phrases.hear_with(name),
            News::Hears => self.greet(),
            News::Sound {
                samples,
                level,
                is_back,
            } => {
                if is_back {
                    // It does not say any more that there is none.
                    self.show.stage.user_begins();
                }
                if self.begins_live() {
                    self.begin_live();
                }
                self.greet();
                self.pass_on(&samples, level);
            }
            News::Over { is_heard } => self.is_spoken_over(is_heard, is_live),
            News::Silent if self.begins_live() => {
                // One that Live tries only is lost in a moment.
            }
            News::Silent => {
                self.falls_silent();
                self.is_not_heard(self.shown().notices.no_sound);
            }
            News::Shut => {
                self.greets = is_live;
                self.falls_silent();
                self.is_not_heard(self.shown().notices.lid.short);
            }
            News::Said(said) => {
                let is_brief = self.microphone.take().is_some_and(|last| last.is_brief);
                self.spoken(said, is_brief);
            }
            News::Lost { why, .. } if is_live => self.lost_live_microphone(why),
            News::Lost { why, said } => {
                self.wants.talks = false;
                self.microphone = None;
                // The reason is the last thing on the pill.
                self.follow_voice();
                match said.is_empty() {
                    true => self.misheard(),
                    false => self.spoken(said, false),
                }
                let notices = &self.shown().notices;
                self.notify(&Notice::unheard(&why, notices.microphone_stopped, notices));
            }
        }
    }

    /// Somebody speaks while Dardo does. `is_heard`: what they say comes next. No
    /// yes is in that, so they say it again to a question that waits, as whoever
    /// was not understood has to.
    fn is_spoken_over(&mut self, is_heard: bool, is_live: bool) {
        self.hush();
        if is_heard && is_live {
            self.open.iter().for_each(|open| open.session.speaks_over());
        }
        let listening = self.shown().notices.listening;
        let stage = &mut self.show.stage;
        if !stage.not_heard(listening, now()) && !is_heard {
            stage.say(listening, now());
        }
    }

    /// No sound comes any more. The brain would wait for the end of what they were saying: it knows only by the sound
    /// that time goes by.
    pub(super) fn falls_silent(&self) {
        if let Some(open) = self.open.as_ref().filter(|_| self.live.is_on()) {
            (0..SILENCE).for_each(|_| open.session.hear(&[0; CHUNK]));
        }
    }

    /// They turned Live on, and can speak from now on.
    fn greet(&mut self) {
        let can_speak = self.live != Live::Off && self.hears();
        if can_speak && std::mem::take(&mut self.greets) {
            self.show.stage.say(self.shown().notices.listening, now());
        }
    }

    /// While the agent is at work, they wait for something else.
    fn is_not_heard(&mut self, why: &str) {
        if self.view.doing.is_none_or(Label::is_rest) {
            self.notify(&Notice::line(why));
        }
    }

    pub(super) fn is_shut(&self) -> bool {
        self.microphone.as_ref().is_some_and(Microphone::is_shut)
    }

    pub(super) fn hears(&self) -> bool {
        self.microphone.as_ref().is_some_and(Microphone::hears)
    }

    /// Who holds the keys to talk has said all of it when they let go, and from then on it is
    /// about that. The brain says so only once it knows their words.
    pub(super) fn show_that_it_thinks(&mut self) {
        self.view.thinks = match &self.microphone {
            _ if !self.view.settings.holds_to_talk => self.model_thinks,
            // It hears them now.
            Some(microphone) if microphone.is_open() => false,
            // The last sound is on its way.
            Some(_) => true,
            None => self.is_unheard || self.begun.is_some() || self.model_thinks,
        };
        self.show.stage.thinks(self.view.thinks, now());
    }

    /// `is_brief`: they may have held the key for something else.
    fn spoken(&mut self, said: Vec<i16>, is_brief: bool) {
        self.said = said;
        if let Some(open) = &self.open {
            open.session.end_of_speech(is_brief);
            self.is_unheard = true;
        }
    }

    /// Nobody will ever know what they said, and that is no yes to what is
    /// about to happen.
    pub(super) fn misheard(&mut self) {
        self.is_unheard = false;
        self.holds_back();
    }

    /// What goes by itself in a moment, unless somebody says no, does not go.
    pub(super) fn holds_back(&mut self) {
        let stage = &mut self.show.stage;
        if stage.in_silence() == Touch::Yes {
            stage.answered(false, now());
            self.answers(false);
        }
    }
}

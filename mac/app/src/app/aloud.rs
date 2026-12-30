//! What Dardo says aloud, in a voice of the Mac, to whoever turned that on: its
//! answers and its questions, and nothing of what it writes on the way.

use std::time::Duration;

use dardo_lines::drawing::Shape;
use dardo_lines::{Command, Effect, Verb};
use dardo_voice::Reading;

use super::{App, Errand};
use crate::to_say::to_say;

/// How often it is looked whether it is over, and whether VoiceOver has come meanwhile.
const LOOKS: Duration = Duration::from_millis(200);

impl App {
    /// They want to hear it, and it disturbs nobody. VoiceOver reads all of it to them, and says it alone.
    pub(super) fn may_speak(&self) -> bool {
        let (settings, mac) = (&self.view.settings, &self.ports.mac);
        let is_wanted = settings.speaks && !settings.is_muted();
        is_wanted && !self.others.are_there() && !mac.is_locked() && !mac.has_voice_over()
    }

    /// They hold the keys, or said something that nobody has understood yet.
    fn they_talk(&self) -> bool {
        let is_held = self.microphone.as_ref().is_some_and(|microphone| !microphone.is_live());
        is_held || self.is_unheard || self.wants.pressed.is_some()
    }

    /// The answer to what they asked for, unless it does something after it.
    pub(super) fn may_answer(&mut self, text: String) {
        if self.is_at_work() && !self.show.stage.waits() {
            self.answer = Some(text);
        } else {
            self.reads(&text);
        }
    }

    /// What it said before it did something was on the way, and is no answer: a line
    /// that types is told as [`Told::Types`](crate::session::Told). A long answer stands
    /// on a card, and is a line of its own.
    pub(super) fn goes_on(&mut self, line: &Command) {
        match (&line.verb, line.effect()) {
            (Verb::Draw(card), _) if card.shape == Shape::Answer => self.answer = Some(card.words.clone()),
            (_, Effect::Acts | Effect::Prepares) => self.answer = None,
            _ => {}
        }
    }

    /// What they asked for is over.
    pub(super) fn gives_answer(&mut self) {
        if let Some(answer) = self.answer.take() {
            self.reads(&answer);
        }
    }

    /// To who wants to hear it.
    pub(super) fn reads(&mut self, text: &str) {
        self.answer = None;
        if self.view.is_sample {
            self.sample(false);
        }
        if let Some(text) = to_say(text, self.tongue) {
            self.unsaid.push(self.reading(text));
            self.speaks_up();
        }
    }

    /// As soon as they are through: the microphone would take it for a part of what they say.
    fn speaks_up(&mut self) {
        if self.they_talk() {
            return;
        }
        let unsaid = std::mem::take(&mut self.unsaid);
        if self.may_speak() {
            unsaid.into_iter().for_each(|reading| self.ports.sound.read(reading));
        }
    }

    /// In the voice that they chose, and in the language that they speak.
    fn reading(&self, text: String) -> Reading {
        let settings = &self.view.settings;
        Reading {
            text,
            language: self.tongue.texts().writing.code.into(),
            voice: settings.voice.clone(),
            rate: settings.rate,
        }
    }

    /// They say something, or write it. A voice takes a moment to load, so it
    /// does that before there is an answer.
    pub(super) fn listens_to_them(&mut self) {
        self.hush();
        if self.may_speak() {
            self.ports.sound.read(self.reading(String::new()));
        }
    }

    /// Not another word, nor what it was about to say.
    pub(super) fn hush(&mut self) {
        self.answer = None;
        self.unsaid.clear();
        self.ports.sound.hush();
    }

    /// How the voice that they chose sounds. They press for it, so they hear it
    /// also in the middle of a call.
    pub(super) fn sample(&mut self, on: bool) {
        self.ports.sound.hush();
        self.view.is_sample = on;
        if on {
            let texts = self.tongue.texts();
            self.ports.sound.read(self.reading(texts.window.voice_sample.into()));
        }
    }

    /// Silent as soon as a call or VoiceOver begins, or they do not want to hear it.
    pub(super) fn follow_aloud(&mut self) {
        let had_voice_over = std::mem::replace(&mut self.has_voice_over, self.ports.mac.has_voice_over());
        if had_voice_over != self.has_voice_over {
            // What it was saying, or asks them, VoiceOver says from its beginning.
            self.show_as_chosen();
        }
        if !self.view.is_sample && self.ports.sound.speaks() && !self.may_speak() {
            self.ports.sound.hush();
        }
        self.speaks_up();
        let asks = self.view.settings.speaks && self.show.stage.waits();
        let looks = |app: &mut App| app.view.is_sample &= app.ports.sound.speaks();
        self.look_while(
            asks || self.ports.sound.speaks() || self.view.is_sample,
            Errand::Aloud,
            LOOKS,
            looks,
        );
    }
}

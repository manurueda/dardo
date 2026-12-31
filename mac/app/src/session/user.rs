//! What the user says and wants, on its way to the brain.

use std::process;

use dardo_protocol::brain::{
    ConfirmReply, DrawEvent, Empty, InputAudioEnd, InputNack, InputTextAppend, KnowHow, KnowReply, LiveStart,
    MemorySet, Point, RecordSet, RepeatChange, SessionUpdate,
};
use dardo_protocol::ends::RepeatSign;
use dardo_protocol::{Mode, NackScope, ev};
use dardo_system::Process;

use super::Session;
use super::plan::Plan;

impl Session {
    /// Something the user typed. `replay`: one from the history, which is
    /// nothing new to remember, or what a button stands for.
    pub fn ask(&self, text: String, replay: bool) {
        self.append(InputTextAppend {
            text,
            replay: replay.then_some(true),
            spoken: None,
        });
    }

    /// What the user said, when the app recognized it by itself.
    pub fn ask_as_spoken(&self, text: String) {
        self.append(InputTextAppend {
            text,
            replay: None,
            spoken: Some(true),
        });
    }

    fn append(&self, text: InputTextAppend) {
        self.wire.tell(ev::INPUT_TEXT_APPEND, &text);
    }

    /// What the microphone hears, at 24 kHz.
    pub fn hear(&self, sound: &[i16]) {
        self.wire.hear(sound);
    }

    /// The sound that comes next was said over the voice of Dardo: it is no yes.
    pub fn speaks_over(&self) {
        self.wire.tell(ev::INPUT_OVER_VOICE, &Empty {});
    }

    /// The user has let go of the talk keys. What they mean by "this" is
    /// where the pointer is. `is_brief`: they may have held them for something else.
    pub fn end_of_speech(&self, is_brief: bool) {
        let pointer = self.devices.desk.pointer();
        let end = InputAudioEnd {
            pointer: Some(Point {
                x: pointer.x,
                y: pointer.y,
            }),
            brief: is_brief.then_some(true),
        };
        self.wire.tell(ev::INPUT_AUDIO_END, &end);
    }

    /// The model answers in writing: whoever wants to hear it hears the voice that they chose.
    pub fn start_live(&self) {
        let live = LiveStart {
            provider: None,
            speak: Some(false),
        };
        self.wire.tell(ev::LIVE_START, &live);
    }

    pub fn stop_live(&self) {
        self.wire.tell(ev::LIVE_STOP, &Empty {});
    }

    /// What the brain knows about the user.
    pub fn remember(&self, text: String) {
        self.wire.tell(ev::MEMORY_SET, &MemorySet { text });
    }

    /// Whether they want it kept what they ask for and what came of it. The
    /// brain writes it, and drops what there is when they do not.
    pub fn record(&self, on: bool) {
        self.wire.tell(ev::RECORD_SET, &RecordSet { on });
    }

    /// This has happened with something that they wait for.
    pub fn tells_a_sign(&self, sign: &RepeatSign) {
        self.wire.tell(ev::REPEAT_SIGN, sign);
    }

    /// They changed something that goes on by itself.
    pub fn change_repeat(&self, change: &RepeatChange) {
        self.wire.tell(ev::REPEAT_CHANGE, change);
    }

    /// See [`Told::Offers`].
    pub fn offer_became(&self, offer_id: String, how: KnowHow) {
        self.wire.tell(ev::KNOW_REPLY, &KnowReply { offer_id, how });
    }

    /// Something happened to the drawings that are on the screen.
    pub fn drawings_changed(&self, event: &DrawEvent) {
        self.wire.tell(ev::DRAW_EVENT, event);
    }

    /// What the user says to the question there is.
    pub fn answer(&self, approved: bool) {
        let Some(confirm_id) = self.question_ends() else { return };
        self.wire
            .tell(ev::CONFIRM_REPLY, &ConfirmReply { confirm_id, approved });
    }

    /// They want it so from now on, see [`Plan::can_become`].
    pub fn change(&self, plan: &Plan) {
        // The brain works with their mouse only once it has heard that it may.
        if self.worker.drive.replace(plan.drive) != plan.drive {
            self.tell_state();
        }
        self.update(SessionUpdate {
            confirmations: Some(plan.ask_first),
            ultra_fast: Some(plan.ultra_fast),
            sends: Some(plan.sends),
            pays: Some(plan.pays),
            signs_in: Some(plan.signs_in),
            limits: Some(plan.limits),
            ..SessionUpdate::default()
        });
        self.works_in(plan.mode);
    }

    fn update(&self, changed: SessionUpdate) {
        self.wire.tell(ev::SESSION_UPDATE, &changed);
    }

    /// What it does with their mouse goes on behind their windows at once, in the
    /// app where it was. What it does behind them stays there until it is through:
    /// its keys would go to the app that they have in front.
    fn works_in(&self, mode: Mode) {
        self.wanted.set(mode);
        if mode == Mode::Background && self.goes_on() {
            let desk = &self.devices.desk;
            self.devices
                .hands
                .stay(desk.front().and_then(|app| desk.process(app.pid)));
        }
        if mode == Mode::Background || !self.is_behind() {
            self.moves();
        }
    }

    /// From now on it works where they want it.
    pub(super) fn moves(&self) {
        let mode = self.wanted.get();
        if self.worker.moves(mode) {
            self.heed();
            self.update(SessionUpdate {
                mode: Some(mode),
                ..SessionUpdate::default()
            });
        }
    }

    fn goes_on(&self) -> bool {
        !self.label.get().is_rest() || !self.worker.is_idle() || self.task.borrow().is_some()
    }

    /// It is at something in an app that stays behind their windows.
    fn is_behind(&self) -> bool {
        let is_theirs = |app: Process| app.pid != process::id() as i32;
        self.task.borrow().is_some() || self.devices.hands.work().app().is_some_and(is_theirs)
    }

    /// Their hand is on the mouse or on the keyboard.
    pub fn takes_over(&self) {
        // While they look it has stopped already, and to stop once more would say that nothing was at work.
        if !self.they_look.get() || self.is_busy() {
            self.stop(NackScope::UserInput);
        }
    }

    /// Whether they stopped it for a look at its steps, and have done nothing else yet.
    pub fn they_look(&self, yes: bool) {
        if self.they_look.replace(yes) != yes {
            self.heed();
        }
    }

    /// They have looked: what they stopped for that goes on.
    pub fn go_on(&self) {
        self.wire.tell(ev::INPUT_GO_ON, &Empty {});
    }

    /// The user takes over from the agent, or, with Esc, stops everything.
    pub fn stop(&self, scope: NackScope) {
        let stopped = InputNack {
            scope,
            cmd_ids: vec![],
            released: self.held(),
        };
        self.wire.tell(ev::INPUT_NACK, &stopped);
        self.stopping.set(!self.label.get().is_rest());
        self.rest();
    }

    /// Nothing of the session goes on and nothing stays held.
    pub async fn close(&self) {
        self.worker.stop();
        self.devices.hands.let_go().await;
    }
}

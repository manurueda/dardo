//! What an app and the brain say to each other, v1. The source of truth is
//! `dardo-protocol.v1.json`: `tests/spec.rs` checks every type here
//! against it.
//!
//! What the brain says is below; [`brain`] has what an app says to it.

pub mod brain;
pub mod ends;
pub mod media;
mod not_done;

pub use not_done::NotDone;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SESSION_PATH: &str = "/v1/session";

pub mod ev {
    // client -> brain
    pub const SESSION_CREATE: &str = "session.create";
    pub const SESSION_UPDATE: &str = "session.update";
    pub const INPUT_TEXT_APPEND: &str = "input.text.append";
    pub const INPUT_AUDIO_END: &str = "input.audio.end";
    pub const INPUT_GO_ON: &str = "input.go_on";
    /// The sound that comes next was said while the app read something aloud:
    /// it is no yes to a question that they had not heard to its end.
    pub const INPUT_OVER_VOICE: &str = "input.over_voice";
    pub const COMMAND_RESULTS: &str = "computer.command.results";
    pub const INPUT_NACK: &str = "computer.input.nack";
    pub const TASK_ACTIVATE: &str = "task.activate";
    pub const TASK_DISMISS: &str = "task.dismiss";
    pub const TASK_FINISH: &str = "task.finish";
    pub const CONFIRM_REPLY: &str = "confirm.reply";
    pub const CLIENT_STATE: &str = "client.state";
    pub const FRAME_META: &str = "media.frame.meta";
    pub const LIVE_START: &str = "live.start";
    pub const LIVE_STOP: &str = "live.stop";
    pub const AX_RESULT: &str = "ax.result";
    pub const AX_ELEMENTS: &str = "ax.elements";
    pub const MEMORY_SET: &str = "memory.set";
    pub const RECORD_SET: &str = "record.set";
    pub const REPEAT_CHANGE: &str = "repeat.change";
    /// Only from an app with the `ends` capability.
    pub const REPEAT_SIGN: &str = "repeat.sign";
    /// Only from an app with the `offers` capability.
    pub const KNOW_REPLY: &str = "know.reply";
    /// Only from an app with the `draw` capability.
    pub const DRAW_EVENT: &str = "draw.event";
    // brain -> client
    pub const SESSION_CREATED: &str = "session.created";
    pub const LABEL_UPDATED: &str = "computer.label.updated";
    pub const COMMANDS: &str = "computer.commands";
    pub const SAFETY_STARTED: &str = "computer.safety.started";
    pub const SAFETY_FINISHED: &str = "computer.safety.finished";
    pub const CONFIRM_REQUEST: &str = "confirm.request";
    pub const INK_DRAW: &str = "ink.draw";
    pub const SAY: &str = "say";
    pub const TASK_UPDATED: &str = "task.updated";
    pub const PLAN_UPDATED: &str = "plan.updated";
    pub const PLAN_SHOW: &str = "plan.show";
    pub const CLOCK_REPORT: &str = "clock.report";
    pub const ERROR: &str = "error";
    pub const LIVE_STATE: &str = "live.state";
    pub const LIVE_TRANSCRIPT: &str = "live.transcript";
    pub const LIVE_ACTIVITY: &str = "live.activity";
    pub const AX_QUERY: &str = "ax.query";
    /// Only to an app with the `tokens` capability.
    pub const TOKENS_TODAY: &str = "tokens.today";
    /// Only to an app whose user wants to see them.
    pub const LIMITS_NOW: &str = "limits.now";
    /// Both only to an app with the `orders` capability.
    pub const ORDER_BEGAN: &str = "order.began";
    pub const ORDER_ENDED: &str = "order.ended";
    /// All three only to an app with the `payments` capability.
    pub const PAYMENT_BEGAN: &str = "payment.began";
    pub const PAYMENT_SEEN: &str = "payment.seen";
    pub const PAYMENT_ENDED: &str = "payment.ended";

    pub const REPEATS_NOW: &str = "repeats.now";
    pub const REPEAT_FOUND: &str = "repeat.found";
    /// Both only to an app with the `offers` capability.
    pub const KNOW_OFFER: &str = "know.offer";
    pub const KNOW_OVER: &str = "know.over";
}

pub const CLIENT_TO_BRAIN: [&str; 24] = [
    ev::SESSION_CREATE,
    ev::SESSION_UPDATE,
    ev::INPUT_TEXT_APPEND,
    ev::INPUT_AUDIO_END,
    ev::INPUT_GO_ON,
    ev::INPUT_OVER_VOICE,
    ev::COMMAND_RESULTS,
    ev::INPUT_NACK,
    ev::TASK_ACTIVATE,
    ev::TASK_DISMISS,
    ev::TASK_FINISH,
    ev::CONFIRM_REPLY,
    ev::CLIENT_STATE,
    ev::FRAME_META,
    ev::LIVE_START,
    ev::LIVE_STOP,
    ev::AX_RESULT,
    ev::AX_ELEMENTS,
    ev::MEMORY_SET,
    ev::RECORD_SET,
    ev::REPEAT_CHANGE,
    ev::REPEAT_SIGN,
    ev::KNOW_REPLY,
    ev::DRAW_EVENT,
];
pub const BRAIN_TO_CLIENT: [&str; 28] = [
    ev::SESSION_CREATED,
    ev::LABEL_UPDATED,
    ev::COMMANDS,
    ev::SAFETY_STARTED,
    ev::SAFETY_FINISHED,
    ev::CONFIRM_REQUEST,
    ev::INK_DRAW,
    ev::SAY,
    ev::TASK_UPDATED,
    ev::PLAN_UPDATED,
    ev::PLAN_SHOW,
    ev::CLOCK_REPORT,
    ev::ERROR,
    ev::LIVE_STATE,
    ev::LIVE_TRANSCRIPT,
    ev::LIVE_ACTIVITY,
    ev::AX_QUERY,
    ev::TOKENS_TODAY,
    ev::LIMITS_NOW,
    ev::ORDER_BEGAN,
    ev::ORDER_ENDED,
    ev::PAYMENT_BEGAN,
    ev::PAYMENT_SEEN,
    ev::PAYMENT_ENDED,
    ev::REPEATS_NOW,
    ev::REPEAT_FOUND,
    ev::KNOW_OFFER,
    ev::KNOW_OVER,
];

/// What the apps of this repository can do: answer what accessibility lists,
/// and send that with each picture.
pub const CAPABILITIES: [&str; 2] = ["ax.query", "ax.elements"];

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Plan every event, post nothing. The default.
    #[default]
    DryRun,
    /// Act on the bound target app only, without the user's pointer.
    Background,
    /// Post real input; needs explicit drive consent.
    Drive,
    /// Explain, point and draw; never act. The app refuses every line that
    /// would, whatever the brain sends.
    Guide,
}

impl Mode {
    const ALL: [Mode; 4] = [Mode::DryRun, Mode::Background, Mode::Drive, Mode::Guide];

    pub fn as_str(self) -> &'static str {
        match self {
            Mode::DryRun => "dry-run",
            Mode::Background => "background",
            Mode::Drive => "drive",
            Mode::Guide => "guide",
        }
    }

    pub fn parse(name: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|mode| mode.as_str() == name)
    }

    /// Modes where nothing is ever posted to an app.
    pub fn posts_nothing(self) -> bool {
        matches!(self, Mode::DryRun | Mode::Guide)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Envelope {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default)]
    pub ts: f64,
    pub data: Value,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum NackScope {
    UserInput,
    Escape,
    Permission,
}

// ------------------------------------------------------------------ brain -> client

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SessionCreated {
    pub session: String,
    pub brain: String,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub decider: Option<String>,
    /// The brain's speech-to-text spec.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stt: Option<String>,
    /// Speech-to-text runs on this computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_local: Option<bool>,
}

/// What the agent is doing, as `computer.label.updated` says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    /// Nothing, whether or not a microphone is open.
    Listening,
    Thinking,
    Working,
    /// It waits for a word of the user.
    Asking,
    Paused,
}

impl Label {
    const ALL: [Label; 5] = [
        Label::Listening,
        Label::Thinking,
        Label::Working,
        Label::Asking,
        Label::Paused,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Label::Listening => "Listening",
            Label::Thinking => "Thinking",
            Label::Working => "Working",
            Label::Asking => "Waiting for you",
            Label::Paused => "Paused",
        }
    }

    pub fn parse(name: &str) -> Option<Label> {
        Label::ALL.into_iter().find(|label| label.as_str() == name)
    }

    /// Nothing acts now: no line is wanted any more and nothing stays held.
    pub fn is_rest(self) -> bool {
        matches!(self, Label::Listening | Label::Paused)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LabelUpdated {
    pub label: String,
    /// Nothing acts, and the model thinks about what they said in the conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinks: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ElementRef {
    pub table: String,
    pub n: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct WireCommand {
    pub cmd_id: String,
    pub line: String,
    /// The picture the line was written for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_seq: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<ElementRef>,
    /// Set accessibility focus on the element or refuse the line
    /// (`ax_focus_failed`): no click or keys at its centre instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ax_only: Option<bool>,
    /// What a `copy` puts on the clipboard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<WireImage>,
    /// How far a `scroll` goes, for who can look at what scrolls there. The
    /// line says about as much in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<String>,
    /// It is there to send what is written. While that is in its field, it has
    /// failed (`still_there`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sends: Option<bool>,
    /// It was checked for a window of the client itself. No other line presses
    /// or types anything there (`stale_target`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<bool>,
    /// Only the model reads the page that it opens. The client closes it once
    /// the request has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_read: Option<bool>,
    /// Only for a client that can `undo`: before the line changes something, the client keeps how that was, under
    /// `cmd_id`, to put it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeps: Option<Keeps>,
    /// In place of a line, which is empty then: what these did goes back as it was before them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undoes: Option<Vec<String>>,
    /// Of `undoes`: only if the user has pressed no key and no button since the last of them ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub untouched: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct WireImage {
    /// In base64.
    pub png: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
}

/// How much of what a line changes has to be kept.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Keeps {
    /// What can be, and the line runs in any case.
    WhatItCan,
    /// All of it: where the client cannot say how something was before, or could not put it back, it does nothing and
    /// answers `only_after_the_end: unknown`.
    Everything,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Commands {
    pub cmds: Vec<WireCommand>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ConfirmRequest {
    pub confirm_id: String,
    #[serde(default)]
    pub cmd_id: Option<String>,
    pub summary: String,
    /// The language that `summary` is written in, such as "es" or "pt-BR". What a client shows
    /// beside it, above all the words on its buttons, is in the same one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    pub countdown_s: f64,
    /// Nobody has to say yes: the client does, once the user had the time to
    /// stop it. Only for one that can `countdown`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_itself: Option<bool>,
    /// Money goes out: they always get the time to stop it, however little they
    /// want of it for the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pays: Option<bool>,
    /// What the page says of that money. `None` beside `pays`: it is a text, and whoever
    /// reads that may pay by it. It takes the same yes, and has the look of any other question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment: Option<Payment>,
    /// The same question in parts, for a card of its own that shows more. Only a client that said of them that they
    /// fit gets them: see `fits_message`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<ToSend>,
    /// It is no question: `summary` says what only the user can do, and a yes says that
    /// they have. The client counts nothing, since the brain says when it is over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theirs: Option<bool>,
    /// What it does that cannot be taken back, when anybody knows: a client that reads their
    /// answer itself takes none for a yes that asks for something else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<Vec<String>>,
}

/// What is known of a payment that they are asked about, as the page says it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payment {
    /// As it is written there: "18,40 €".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<String>,
    /// Who gets it: a shop, a person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// What else there is to say of it: "2 bags of coffee", "Before: $18.40".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
}

/// A message that goes out again and again by one yes, as a card shows it: each part in the language of `summary`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToSend {
    /// Who gets it, over all the rest: "To Marta".
    pub to: String,
    /// In which app: "WhatsApp".
    pub app: String,
    /// All of it, or what it is about when its words are others each time.
    pub text: String,
    /// Below that, a sentence each: how often, until when, and that they are asked again after so many.
    pub how: Vec<String>,
    /// Beside the two answers: "Send it?".
    pub asks: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Say {
    pub text: String,
    /// Why nothing comes of what they asked yet. Once something does, it goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_it_acts: Option<bool>,
}

impl<T: Into<String>> From<T> for Say {
    fn from(text: T) -> Say {
        Say {
            text: text.into(),
            until_it_acts: None,
        }
    }
}

/// A button of an error. Who presses it, or says its words, wants its order and has said yes
/// to nothing.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Way {
    pub says: String,
    /// It goes back as `input.text.append`, with `replay`.
    pub order: String,
    /// What the picture before the words is of. One that nobody knows goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ErrorEvent {
    pub code: String,
    /// What is the matter. Behind it can stand a question, about which of the ways to take.
    pub message: String,
    /// How they can go on, the likelier way first: at most two.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ways: Vec<Way>,
    /// Push to talk only: the brain could not transcribe the recording, so a
    /// client may transcribe its own copy on device (the Mac app does).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speech_fallback: Option<bool>,
    /// What the user asked for ends with this. What was tried for it: nothing,
    /// when nobody knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tried: Option<Vec<String>>,
    /// Nobody is signed in to this plan, whose model thinks. Only for a client that can `sign_in`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct AxQuery {
    pub query_id: String,
    /// Only what takes a click there, for a client that can `ax.at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<AxPlace>,
    /// Only what has the keys, for a client that can `ax.focus`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<bool>,
    /// With `focus`: also whether what is typed now stays unsent until a Return. A client
    /// that does not know this answers without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsent: Option<bool>,
    /// With `focus`: also the page of that field and what stands around it, for a client that can `ax.page`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<bool>,
    /// Only what became of the text that the last line sent to a program in a
    /// terminal, when that line said `unread`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<bool>,
    /// Only the app that `open` finds by this name, for a client that can
    /// `ax.app`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
    /// Only the commands in the menus of the app in front, which stay closed, for
    /// a client that can `ax.menus`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menus: Option<bool>,
    /// Only the command that `choose` finds there by this way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chooses: Option<String>,
    /// Only what is in the window in front, and what is open over it. A client
    /// that does not know this lists all it sees, and nobody minds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front: Option<bool>,
    /// With `at` or `focus`, for a client that can `ax.kept`: it keeps hold of what it
    /// finds, until the next one that says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeps: Option<bool>,
    /// Only whether that is still there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<bool>,
    /// With `at`: also where a link there leads, and the page that it is on. A client
    /// that does not know this answers without them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leads: Option<bool>,
    /// Only whether the card of a question shows all of these words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fits: Option<String>,
    /// Only whether a card of its own shows all of this message, when that of a question does not. Answered in `fits`, too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fits_message: Option<ToSend>,
    /// Only a picture of the windows of the app that `open` finds by this name, for a
    /// client that can `ax.looks`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looks: Option<String>,
    /// Only what is at work on the computer and ends by itself, for a client
    /// that knows `ends`. The words by which the user calls it, or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_work: Option<String>,
}

/// In pixels of a frame.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AxPlace {
    pub x: i64,
    pub y: i64,
    pub frame_seq: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TaskUpdated {
    pub task_id: Value,
    pub state: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
}

/// Who asked for a task.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// Typed, spoken or started again in the app.
    User,
    /// Written by a model or another program.
    Model,
}

/// A decoded brain event.
#[derive(Debug, Clone, PartialEq)]
pub enum BrainEvent {
    SessionCreated(SessionCreated),
    Label(LabelUpdated),
    Commands(Commands),
    SafetyStarted(brain::SafetyEvent),
    SafetyFinished(brain::SafetyEvent),
    ConfirmRequest(ConfirmRequest),
    InkDraw(brain::InkDraw),
    Say(Say),
    Error(ErrorEvent),
    AxQuery(AxQuery),
    TaskUpdated(TaskUpdated),
    PlanUpdated(brain::PlanUpdated),
    PlanShow(brain::PlanShow),
    ClockReport(brain::ClockReport),
    LiveState(brain::LiveState),
    LiveTranscript(brain::LiveTranscript),
    LiveActivity(brain::LiveActivity),
    TokensToday(brain::Tokens),
    LimitsNow(brain::Limits),
    OrderBegan(brain::OrderBegan),
    OrderEnded(brain::Order),
    PaymentBegan(brain::PaymentBegan),
    PaymentSeen(brain::PaymentSeen),
    PaymentEnded(brain::PaymentEnded),
    RepeatsNow(brain::RepeatsNow),
    RepeatFound(brain::RepeatFound),
    KnowOffer(brain::KnowOffer),
    KnowOver(brain::KnowOver),
}

impl BrainEvent {
    pub fn parse(text: &str) -> Result<BrainEvent, String> {
        let env: Envelope = serde_json::from_str(text).map_err(|e| format!("bad envelope: {e}"))?;
        fn data<T: serde::de::DeserializeOwned>(env: &Envelope) -> Result<T, String> {
            serde_json::from_value(env.data.clone()).map_err(|e| format!("bad {} data: {e}", env.kind))
        }
        Ok(match env.kind.as_str() {
            ev::SESSION_CREATED => BrainEvent::SessionCreated(data(&env)?),
            ev::LABEL_UPDATED => BrainEvent::Label(data(&env)?),
            ev::COMMANDS => BrainEvent::Commands(data(&env)?),
            ev::SAFETY_STARTED => BrainEvent::SafetyStarted(data(&env)?),
            ev::SAFETY_FINISHED => BrainEvent::SafetyFinished(data(&env)?),
            ev::CONFIRM_REQUEST => BrainEvent::ConfirmRequest(data(&env)?),
            ev::INK_DRAW => BrainEvent::InkDraw(data(&env)?),
            ev::SAY => BrainEvent::Say(data(&env)?),
            ev::ERROR => BrainEvent::Error(data(&env)?),
            ev::AX_QUERY => BrainEvent::AxQuery(data(&env)?),
            ev::TASK_UPDATED => BrainEvent::TaskUpdated(data(&env)?),
            ev::PLAN_UPDATED => BrainEvent::PlanUpdated(data(&env)?),
            ev::PLAN_SHOW => BrainEvent::PlanShow(data(&env)?),
            ev::CLOCK_REPORT => BrainEvent::ClockReport(data(&env)?),
            ev::LIVE_STATE => BrainEvent::LiveState(data(&env)?),
            ev::LIVE_TRANSCRIPT => BrainEvent::LiveTranscript(data(&env)?),
            ev::LIVE_ACTIVITY => BrainEvent::LiveActivity(data(&env)?),
            ev::TOKENS_TODAY => BrainEvent::TokensToday(data(&env)?),
            ev::LIMITS_NOW => BrainEvent::LimitsNow(data(&env)?),
            ev::ORDER_BEGAN => BrainEvent::OrderBegan(data(&env)?),
            ev::ORDER_ENDED => BrainEvent::OrderEnded(data(&env)?),
            ev::PAYMENT_BEGAN => BrainEvent::PaymentBegan(data(&env)?),
            ev::PAYMENT_SEEN => BrainEvent::PaymentSeen(data(&env)?),
            ev::PAYMENT_ENDED => BrainEvent::PaymentEnded(data(&env)?),
            ev::REPEATS_NOW => BrainEvent::RepeatsNow(data(&env)?),
            ev::REPEAT_FOUND => BrainEvent::RepeatFound(data(&env)?),
            ev::KNOW_OFFER => BrainEvent::KnowOffer(data(&env)?),
            ev::KNOW_OVER => BrainEvent::KnowOver(data(&env)?),
            other => return Err(format!("unknown event {other}")),
        })
    }
}

/// One client envelope as JSON text.
pub fn encode(kind: &str, session: Option<&str>, ts: f64, id: u64, data: &impl Serialize) -> String {
    let env = Envelope {
        kind: kind.to_string(),
        id: Some(format!("evt_{id:016x}")),
        session: session.map(str::to_string),
        ts,
        data: serde_json::to_value(data).expect("payload serializes"),
    };
    serde_json::to_string(&env).expect("envelope serializes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_use_wire_names() {
        for (mode, name) in Mode::ALL.into_iter().zip(["dry-run", "background", "drive", "guide"]) {
            assert_eq!(serde_json::to_value(mode).unwrap(), name);
            assert_eq!((mode.as_str(), Mode::parse(name)), (name, Some(mode)));
        }
        assert_eq!(Mode::parse("Drive"), None);
        assert_eq!(Mode::default(), Mode::DryRun);
        assert!(Mode::Guide.posts_nothing() && Mode::DryRun.posts_nothing() && !Mode::Background.posts_nothing());
    }

    #[test]
    fn labels_use_wire_names() {
        for label in Label::ALL {
            assert_eq!(Label::parse(label.as_str()), Some(label));
        }
        assert_eq!(Label::parse("Waiting for you"), Some(Label::Asking));
        assert_eq!(Label::parse("Idle"), None);
        assert_eq!(Label::ALL.map(Label::is_rest), [true, false, false, false, true]);
    }

    #[test]
    fn parses_commands_and_rejects_unknown_events() {
        let text = r#"{"type":"computer.commands","id":"e","session":"s","ts":1,
            "data":{"cmds":[{"cmd_id":"c1","line":"click 10 20","frame_seq":3,"mode":"dry-run"}]}}"#;
        match BrainEvent::parse(text).unwrap() {
            BrainEvent::Commands(c) => {
                assert_eq!((c.cmds[0].mode, c.cmds[0].frame_seq), (Some(Mode::DryRun), Some(3)));
            }
            other => panic!("{other:?}"),
        }
        assert!(BrainEvent::parse(r#"{"type":"nope","data":{}}"#).is_err());
    }

    #[test]
    fn every_event_of_the_brain_is_known() {
        for kind in BRAIN_TO_CLIENT {
            let text = format!(r#"{{"type":"{kind}","data":5}}"#);
            let error = BrainEvent::parse(&text).unwrap_err();
            assert!(error.starts_with(&format!("bad {kind} data")), "{error}");
        }
    }
}

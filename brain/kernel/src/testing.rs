//! Scripted stand-ins for the ports, for the tests of the crates above.

mod lookup;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use dardo_protocol::brain::Tokens;
use dardo_providers::NotOpen;
use futures_util::future::LocalBoxFuture;
use futures_util::stream::{self, LocalBoxStream, StreamExt};
use serde_json::{Map, Value};
use tokio::time::Instant;

use crate::decider::{Answer, DecideError, Decider, Judgment, Kind, Observation, Question};
use crate::frame::Frame;
use crate::limits::LimitsNow;
use crate::model::{Conversation, Message, Model, ModelError, Role, Space, StreamTiming, Turn};
use crate::speech::{Recognizer, Samples, SpeechError};
use crate::vault::Vault;
pub use lookup::{Move, ScriptedLookup};

/// One scripted reply: pieces of text, then maybe an error.
#[derive(Debug, Clone, Default)]
pub struct Reply {
    pub deltas: Vec<String>,
    pub error: Option<ModelError>,
    pub before_first: Duration,
    pub between: Duration,
    /// Told with the first piece.
    pub tokens: Tokens,
    /// It was longer than it may be.
    pub truncated: bool,
}

impl From<&str> for Reply {
    fn from(text: &str) -> Reply {
        Reply {
            deltas: vec![text.into()],
            ..Reply::default()
        }
    }
}

impl From<ModelError> for Reply {
    fn from(error: ModelError) -> Reply {
        Reply {
            error: Some(error),
            ..Reply::default()
        }
    }
}

/// What one call sent.
#[derive(Debug, Clone)]
pub struct Sent {
    pub messages: Vec<Message>,
    /// So many pictures, with all of them.
    pub images: usize,
}

/// A model that plays its replies in order, then says nothing. Behind an `Rc`
/// it is a conversation too.
pub struct ScriptedModel {
    replies: RefCell<VecDeque<Reply>>,
    /// `vendor:model`: some things depend on who it is.
    pub name: Cell<&'static str>,
    pub sent: RefCell<Vec<Sent>>,
    /// All pictures that it was sent.
    pub pictures: RefCell<Vec<Rc<Frame>>>,
    pub space: Space,
    /// Each request to it is counted.
    pub is_paid: Cell<bool>,
    /// The conversation remembers nothing at its next turn.
    pub forgot: Cell<bool>,
    /// How often it was made ready.
    pub readied: Cell<usize>,
    /// It still starts, and is not ready before.
    pub starts: Cell<Option<Instant>>,
    /// The plan that it runs on, which has no more when it does not answer. An error can say that it is somebody else's.
    pub plan: RefCell<Option<LimitsNow>>,
}

impl Default for ScriptedModel {
    fn default() -> ScriptedModel {
        ScriptedModel {
            replies: RefCell::default(),
            name: Cell::new("fake:scripted"),
            sent: RefCell::default(),
            pictures: RefCell::default(),
            space: Space::default(),
            is_paid: Cell::default(),
            forgot: Cell::default(),
            readied: Cell::default(),
            starts: Cell::default(),
            plan: RefCell::default(),
        }
    }
}

impl ScriptedModel {
    pub fn new<R: Into<Reply>>(replies: impl IntoIterator<Item = R>) -> Rc<ScriptedModel> {
        Rc::new(ScriptedModel {
            replies: RefCell::new(replies.into_iter().map(Into::into).collect()),
            ..ScriptedModel::default()
        })
    }

    pub fn turns(&self) -> usize {
        self.sent.borrow().len()
    }

    /// The text of the last message of call `i`.
    pub fn prompt(&self, i: usize) -> String {
        self.sent.borrow()[i]
            .messages
            .last()
            .map(|m| m.content.clone())
            .unwrap_or_default()
    }

    fn play<'a>(
        &self,
        messages: Vec<Message>,
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        let shown = messages.iter().flat_map(|message| &message.images);
        self.pictures.borrow_mut().extend(shown.cloned());
        let images = messages.iter().map(|message| message.images.len()).sum();
        self.sent.borrow_mut().push(Sent { messages, images });
        let reply = self.replies.borrow_mut().pop_front().unwrap_or_default();
        if let Some(plan) = &*self.plan.borrow() {
            match &reply.error {
                Some(e) if e.trouble().is_some() => plan.another(&Err::<(), _>(e.clone())),
                error => plan.answers(error.is_none()),
            }
        }
        let (first, between, tokens) = (reply.before_first, reply.between, reply.tokens);
        timing.truncated.set(reply.truncated);
        let items = reply.deltas.into_iter().map(Ok).chain(reply.error.map(Err)).enumerate();
        stream::iter(items)
            .then(move |(i, item)| async move {
                let wait = if i == 0 { first } else { between };
                if !wait.is_zero() {
                    tokio::time::sleep(wait).await;
                }
                if i == 0 {
                    timing.mark_headers();
                    timing.input_tokens.set(Some(tokens.input));
                    timing.cached_tokens.set(Some(tokens.cached));
                    timing.output_tokens.set(Some(tokens.output));
                }
                timing.mark_token();
                item
            })
            .boxed_local()
    }
}

impl Model for ScriptedModel {
    fn name(&self) -> &str {
        self.name.get()
    }

    fn space(&self) -> Space {
        self.space
    }

    fn stream<'a>(&'a self, turn: Turn<'a>) -> LocalBoxStream<'a, Result<String, ModelError>> {
        self.play(turn.messages.to_vec(), turn.timing)
    }
}

impl Conversation for Rc<ScriptedModel> {
    fn name(&self) -> &str {
        self.name.get()
    }

    fn space(&self) -> Space {
        self.space
    }

    fn reads_ahead(&self) -> bool {
        !self.is_paid.get()
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        self.readied.set(self.readied.get() + 1);
        Box::pin(async {
            if let Some(until) = self.starts.get() {
                tokio::time::sleep_until(until).await;
            }
            Ok(self.turns() == 0 || self.forgot.get())
        })
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        self.forgot.set(false);
        self.play(vec![Message::new(Role::User, text).showing(images)], timing)
    }
}

/// A decider that answers every question of a kind with the same value.
pub struct ScriptedDecider {
    pub name: Cell<&'static str>,
    /// Also how likely it calls what it chooses.
    pub probability: Cell<f64>,
    /// It gives that number. Not every model does.
    pub says_how_likely: Cell<bool>,
    pub score: Cell<f64>,
    pub choice: RefCell<Option<String>>,
    /// The same for a question of this name alone.
    pub choices: RefCell<BTreeMap<String, String>>,
    pub error: RefCell<Option<DecideError>>,
    pub delay: Cell<Duration>,
    /// The names of the questions of each call.
    pub asked: RefCell<Vec<Vec<String>>>,
    /// What each call was told beside the pictures.
    pub told: RefCell<Vec<Map<String, Value>>>,
    /// The last picture of each call.
    pub pictures: RefCell<Vec<Option<Rc<Frame>>>>,
    /// As in [`ScriptedModel`].
    pub plan: RefCell<Option<LimitsNow>>,
}

impl Default for ScriptedDecider {
    fn default() -> ScriptedDecider {
        ScriptedDecider {
            name: Cell::new("fake"),
            probability: Cell::new(1.0),
            says_how_likely: Cell::new(true),
            score: Cell::new(0.0),
            choice: RefCell::new(None),
            choices: RefCell::default(),
            error: RefCell::new(None),
            delay: Cell::new(Duration::ZERO),
            asked: RefCell::new(vec![]),
            told: RefCell::default(),
            pictures: RefCell::default(),
            plan: RefCell::new(None),
        }
    }
}

impl Decider for ScriptedDecider {
    fn name(&self) -> &str {
        self.name.get()
    }

    fn decide<'a>(
        &'a self,
        questions: &'a [Question],
        about: Observation<'a>,
    ) -> LocalBoxFuture<'a, Result<Vec<Answer>, DecideError>> {
        Box::pin(async move {
            self.asked
                .borrow_mut()
                .push(questions.iter().map(|q| q.name.to_string()).collect());
            self.told.borrow_mut().push(about.state.cloned().unwrap_or_default());
            self.pictures.borrow_mut().push(about.images.last().cloned());
            if !self.delay.get().is_zero() {
                tokio::time::sleep(self.delay.get()).await;
            }
            let error = self.error.borrow().clone();
            if let Some(plan) = &*self.plan.borrow() {
                plan.answers(error.is_none());
            }
            if let Some(error) = error {
                return Err(error);
            }
            let own = |name: &str| self.choices.borrow().get(name).cloned();
            let judgment = |name: &str, kind: &Kind| match kind {
                Kind::Predicate => Judgment::Probability(self.probability.get()),
                Kind::Score { .. } => Judgment::Score(self.score.get()),
                Kind::Choice(options) => {
                    let choice = own(name)
                        .or_else(|| self.choice.borrow().clone())
                        .or_else(|| options.first().cloned())
                        .unwrap_or_default();
                    let likely = (choice.clone(), self.probability.get());
                    Judgment::Choice {
                        probabilities: self.says_how_likely.get().then_some(likely).into_iter().collect(),
                        choice,
                        confidence: None,
                    }
                }
            };
            Ok(questions
                .iter()
                .map(|q| Answer {
                    name: q.name.to_string(),
                    judgment: judgment(&q.name, &q.kind),
                    latency_ms: 0.0,
                    backend: "fake".into(),
                })
                .collect())
        })
    }
}

/// A recognizer that hears its texts in order, then nothing.
#[derive(Default)]
pub struct ScriptedRecognizer {
    /// What the next recordings say. The ones after them say nothing.
    pub texts: RefCell<VecDeque<Result<String, SpeechError>>>,
    pub delay: Cell<Duration>,
    /// How often it was made ready. That takes `delay` too.
    pub warmed: Cell<usize>,
    /// Samples in each recording it was given.
    pub heard: RefCell<Vec<usize>>,
}

impl ScriptedRecognizer {
    pub fn new(texts: impl IntoIterator<Item = Result<String, SpeechError>>) -> Rc<ScriptedRecognizer> {
        Rc::new(ScriptedRecognizer {
            texts: RefCell::new(texts.into_iter().collect()),
            ..Default::default()
        })
    }

    pub fn saying<'a>(texts: impl IntoIterator<Item = &'a str>) -> Rc<ScriptedRecognizer> {
        ScriptedRecognizer::new(texts.into_iter().map(|t| Ok(t.to_owned())))
    }
}

impl Recognizer for ScriptedRecognizer {
    fn name(&self) -> &str {
        "fake"
    }

    fn warm(&self) -> LocalBoxFuture<'_, Result<(), SpeechError>> {
        Box::pin(async {
            tokio::time::sleep(self.delay.get()).await;
            self.warmed.set(self.warmed.get() + 1);
            Ok(())
        })
    }

    fn transcribe(&self, samples: Samples, _rate: u32) -> LocalBoxFuture<'_, Result<String, SpeechError>> {
        Box::pin(async move {
            self.heard.borrow_mut().push(samples.len());
            if !self.delay.get().is_zero() {
                tokio::time::sleep(self.delay.get()).await;
            }
            self.texts.borrow_mut().pop_front().unwrap_or_else(|| Ok(String::new()))
        })
    }
}

/// A safe place that only one test has.
#[derive(Default)]
pub struct MemoryVault {
    keys: Mutex<BTreeMap<String, String>>,
    /// Why it hands out none.
    lock: Option<NotOpen>,
    /// Why it does not even say whose are there.
    missing: Option<NotOpen>,
    asked: Mutex<Vec<String>>,
}

impl MemoryVault {
    pub fn with(keys: &[(&str, &str)]) -> MemoryVault {
        let keys = keys.iter().map(|(name, key)| (name.to_string(), key.to_string()));
        MemoryVault {
            keys: Mutex::new(keys.collect()),
            ..MemoryVault::default()
        }
    }

    /// In words of its own.
    pub fn locked(self, why: &'static str) -> MemoryVault {
        self.closed(NotOpen::Says(why.into()))
    }

    pub fn closed(self, why: NotOpen) -> MemoryVault {
        MemoryVault {
            lock: Some(why),
            ..self
        }
    }

    /// A system without such a place.
    pub fn missing() -> MemoryVault {
        MemoryVault {
            missing: Some(NotOpen::NoKeyring),
            ..MemoryVault::default().closed(NotOpen::NoKeyring)
        }
    }

    /// `names`, or whose key somebody wanted.
    pub fn asked(&self) -> Vec<String> {
        held(&self.asked).clone()
    }

    pub fn keys(&self) -> BTreeMap<String, String> {
        held(&self.keys).clone()
    }

    fn open(&self) -> Result<MutexGuard<'_, BTreeMap<String, String>>, NotOpen> {
        match &self.lock {
            Some(why) => Err(why.clone()),
            None => Ok(held(&self.keys)),
        }
    }
}

fn held<T>(it: &Mutex<T>) -> MutexGuard<'_, T> {
    it.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Vault for MemoryVault {
    fn name(&self) -> &'static str {
        "the test's memory"
    }

    fn names(&self) -> Result<BTreeSet<String>, NotOpen> {
        held(&self.asked).push("names".into());
        match &self.missing {
            Some(why) => Err(why.clone()),
            None => Ok(held(&self.keys).keys().cloned().collect()),
        }
    }

    fn key(&self, name: &str) -> Result<Option<String>, NotOpen> {
        held(&self.asked).push(name.into());
        Ok(self.open()?.get(name).cloned())
    }

    fn save(&self, name: &str, key: &str) -> Result<(), NotOpen> {
        self.open()?.insert(name.into(), key.into());
        Ok(())
    }

    fn forget(&self, name: &str) -> Result<(), NotOpen> {
        self.open()?.remove(name);
        Ok(())
    }
}

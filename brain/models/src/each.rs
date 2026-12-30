//! Every AI of the table, asked as `each/<id>.json` says that its makers have it: on
//! their pages, in their code or at their real address. What Dardo sends, what it
//! understands of an answer and of their list, and what the user reads when they refuse.
//! Nobody has an account with all of them, and this is what can be known without one.
//!
//! `cargo test -p dardo-models each -- --nocapture` says of each what was tried, and
//! what the user would read.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::path::PathBuf;
use std::rc::Rc;

use dardo_http::Http;
use dardo_http::image::DataUrl;
use dardo_http::testing::{Answer, Received, StubServer};
use dardo_kernel::model::Space;
use dardo_kernel::{Config, Conversation, Frame, Message, Model, ModelError, Role, StreamTiming, Turn};
use dardo_language::ENGLISH;
use dardo_providers::{At, Provider, Speaks, Trouble, Where, all, find};
use futures_util::TryStreamExt;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::make::{made, talk_with};
use crate::offers::look_with;
use crate::testing::{counted, env};

#[cfg(unix)]
mod plans;

/// Stands for the user's.
const KEY: &str = "KEY";
/// Has it.
const VARIABLE: &str = "THEIR_KEY";
/// What a model is told before anything else.
const SYSTEM: &str = "SYS";
const QUESTIONS: [&str; 2] = ["What do you see?", "And now?"];
/// More often than anybody is asked for one answer.
const OFTEN: usize = 9;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct One {
    /// The day on which all of it was looked up.
    seen: String,
    pages: Vec<String>,
    /// As the table has it.
    address: Option<String>,
    model: String,
    points: Points,
    asks: Asks,
    /// Each a `data: {…}` and an empty line, or the `{…}` alone from Ollama and from the
    /// program of a plan. A text is a line as it stands.
    answers: Vec<Value>,
    says: String,
    #[serde(default)]
    tokens: Tokens,
    /// What a pointer leads to in the second question of a conversation.
    #[serde(default)]
    goes_on: BTreeMap<String, Value>,
    list: Option<List>,
    refuses: Vec<Refusal>,
    /// What nobody says.
    not_found: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Points {
    Pixels,
    Grid,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asks {
    /// Of a plan it is how the command line of its program begins.
    path: String,
    headers: BTreeMap<String, String>,
    /// All of this is sent, and more may be. A list is as long as here.
    has: Value,
    /// Fields that are not sent, or pointers to them: `/input/0/id`.
    #[serde(default)]
    never: Vec<String>,
    /// A pointer to the picture.
    picture: String,
}

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Tokens {
    read: Option<u64>,
    kept: Option<u64>,
    wrote: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    path: String,
    body: Value,
    /// The models of it that Dardo proposes, in this order.
    offers: Vec<String>,
    /// Those that it does not.
    #[serde(default)]
    leaves_out: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Refusal {
    /// The page or the code that has it, or `live` and the day on which their address said
    /// it.
    of: String,
    /// A program ends with it, and goes on with 0.
    status: u16,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    /// A text goes as it stands. A list with the status 200 is a stream, as in `answers`.
    /// A program writes a text on its error output, and nobody is signed in to one with null.
    body: Value,
    /// What the user is told. None: nothing that they could mend, and `told` has how the
    /// sentence begins that they read.
    trouble: Option<String>,
    told: Option<String>,
    /// In seconds.
    wait: Option<u64>,
    #[serde(default)]
    asked: Asked,
    /// Dardo asks once more in another way, and is answered.
    again: Option<Again>,
}

impl Refusal {
    fn name(&self, i: usize) -> String {
        format!("refuses/{i} ({} of {})", self.status, self.of)
    }
}

#[derive(Default, PartialEq, Deserialize)]
enum Asked {
    #[default]
    #[serde(rename = "chat")]
    Chat,
    #[serde(rename = "list")]
    List,
    #[serde(rename = "list without a key")]
    ListWithoutKey,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Again {
    has: Value,
    #[serde(default)]
    never: Vec<String>,
}

#[tokio::test(flavor = "local")]
async fn each_ai_is_asked_as_its_makers_have_it() {
    let (files, later, http) = (files(), later(), Http::new());
    let mut wrong = vec![];
    for provider in all().filter(|provider| !later.contains(provider.id)) {
        let mut notes = Notes::default();
        match files.get(provider.id).map(|text| serde_json::from_str::<One>(text)) {
            Some(Ok(one)) => Try::new(provider, &one, &http, &mut notes).all().await,
            Some(Err(why)) => notes.holds(false, format!("its file: {why}")),
            None => notes.holds(false, "it has no file in brain/models/each"),
        }
        println!("{}: {}", provider.id, notes.tried.join("\n    "));
        wrong.extend(notes.wrong.iter().map(|what| format!("{}: {what}", provider.id)));
    }
    let known: BTreeSet<_> = all().map(|provider| provider.id).collect();
    for id in files.keys().chain(&later).filter(|id| !known.contains(id.as_str())) {
        wrong.push(format!("{id}: nobody in the table has that name"));
    }
    for id in files.keys().filter(|id| later.contains(*id)) {
        wrong.push(format!("{id}: it has a file and is still to come"));
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("each")
}

/// By the id of whom they are about.
fn files() -> BTreeMap<String, String> {
    let entries = std::fs::read_dir(folder()).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    let files = paths.filter(|path| path.extension().is_some_and(|kind| kind == "json"));
    let read = |path: PathBuf| {
        let id = path.file_stem().unwrap().to_string_lossy().into_owned();
        (id, std::fs::read_to_string(&path).unwrap())
    };
    files.map(read).collect()
}

/// Those that nobody has looked up yet, in as many files as people who do.
fn later() -> BTreeSet<String> {
    let Ok(entries) = std::fs::read_dir(folder().join("later")) else {
        return BTreeSet::new();
    };
    let mut later = BTreeSet::new();
    for entry in entries {
        let ids = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        later.extend(ids.split_whitespace().map(str::to_owned));
    }
    later
}

#[derive(Default)]
struct Notes {
    tried: Vec<String>,
    wrong: Vec<String>,
}

impl Notes {
    fn holds(&mut self, is_so: bool, otherwise: impl Into<String>) {
        if !is_so {
            self.wrong.push(otherwise.into());
        }
    }

    fn same<T: Debug + PartialEq>(&mut self, what: &str, it_is: &T, file: &T) {
        let otherwise = format!("{what} is {it_is:?}, and its file has {file:?}");
        self.holds(it_is == file, otherwise);
    }

    /// `sent` may say more than `has`.
    fn within(&mut self, at: &str, sent: &Value, has: &Value) {
        match (sent, has) {
            (Value::Object(sent), Value::Object(has)) => {
                for (name, has) in has {
                    let sent = sent.get(name).unwrap_or(&Value::Null);
                    self.within(&format!("{at}/{name}"), sent, has);
                }
            }
            (Value::Array(sent), Value::Array(has)) if sent.len() == has.len() => {
                for (i, (sent, has)) in sent.iter().zip(has).enumerate() {
                    self.within(&format!("{at}/{i}"), sent, has);
                }
            }
            _ => self.holds(sent == has, format!("{at} is sent as {sent}, and its file has {has}")),
        }
    }

    fn never(&mut self, sent: &Value, fields: &[String]) {
        for field in fields {
            let slash = if field.starts_with('/') { "" } else { "/" };
            let is_sent = sent.pointer(&format!("{slash}{field}")).is_some();
            self.holds(!is_sent, format!("{field} is sent, and its file says never"));
        }
    }
}

struct Try<'a> {
    provider: &'a Provider,
    one: &'a One,
    http: &'a Http,
    notes: &'a mut Notes,
}

impl<'a> Try<'a> {
    fn new(provider: &'a Provider, one: &'a One, http: &'a Http, notes: &'a mut Notes) -> Try<'a> {
        Try {
            provider,
            one,
            http,
            notes,
        }
    }

    async fn all(mut self) {
        self.is_the_row();
        if self.provider.is_a_plan() {
            #[cfg(unix)]
            self.plan().await;
            return;
        }
        self.answers().await;
        if let Some(list) = &self.one.list {
            self.lists(list).await;
        }
        for (i, refusal) in self.one.refuses.iter().enumerate() {
            self.refuses(refusal, &refusal.name(i)).await;
        }
    }

    fn is_the_row(&mut self) {
        let (one, provider, notes) = (self.one, self.provider, &mut *self.notes);
        notes.same("its address", &address_of(provider), &one.address.as_deref());
        if let Some(start) = provider.start {
            notes.same("the model to begin with", &start, &&*one.model);
        }
        let is_a_day = one.seen.len() == 10 && one.seen.split('-').count() == 3;
        notes.holds(is_a_day, "`seen` is no day such as 2026-12-30");
        let says_where = |said: &String| said.starts_with("https://") || said.starts_with("live ");
        let has_pages = !one.pages.is_empty() && one.pages.iter().all(says_where);
        notes.holds(has_pages, "`pages` has none, or something else");
        let have_sources = one.refuses.iter().map(|refusal| &refusal.of).all(says_where);
        notes.holds(have_sources, "a refusal is `of` no page and no day");
        let has_list = one.list.is_some() || one.not_found.iter().any(|what| what.contains("list"));
        notes.holds(has_list, "it has no list, and `not_found` does not say why");
    }

    /// Two questions of one conversation, each with a picture, or one question to whoever
    /// holds none.
    async fn answers(&mut self) {
        let one = self.one;
        let server = StubServer::start(vec![self.stream(200, &one.answers); OFTEN]);
        let (row, config) = self.moved(&server);
        let system = Box::new(|_| SYSTEM.to_owned());
        let (questions, space) = match talk_with(&row, &one.model, &config, self.http, system) {
            Some(mut talk) => (QUESTIONS.len(), self.talks(&mut *talk).await),
            None => {
                let model = made(&row, &one.model, &config, self.http).unwrap();
                let timing = StreamTiming::start();
                let reply = ask(&*model, &timing).await;
                self.is_the_answer(reply, &timing);
                (1, model.space())
            }
        };
        self.points(space);
        let requests = server.requests();
        let paths: Vec<_> = requests.iter().map(|request| &*request.path).collect();
        // Ollama is first told to read its model from the disk, and asked nothing.
        let asks = |request: &&Received| request.path == one.asks.path && request.json()["messages"] != json!([]);
        let there = requests.iter().filter(asks);
        let there: Vec<_> = there.collect();
        let otherwise = format!("{questions} go to {}, and it was {paths:?}", one.asks.path);
        self.notes.holds(there.len() == questions, otherwise);
        if let Some(first) = there.first() {
            self.is_the_question(first);
        }
        if let [_, next] = there[..] {
            self.goes_on(&next.json());
        }
        self.notes.tried.push(format!("{questions} questions to {}", one.model));
    }

    /// Asks both questions. Where it points.
    async fn talks(&mut self, talk: &mut dyn Conversation) -> Space {
        for question in QUESTIONS {
            talk.ready().await.unwrap();
            let timing = StreamTiming::start();
            let shown = [picture(question)];
            let reply = talk.ask(question, &shown, &timing).try_collect().await;
            self.is_the_answer(reply, &timing);
        }
        talk.space()
    }

    fn points(&mut self, space: Space) {
        let points = if space == Space::Pixels {
            Points::Pixels
        } else {
            Points::Grid
        };
        self.notes.same("where it points", &points, &self.one.points);
    }

    fn is_the_answer(&mut self, reply: Result<String, ModelError>, timing: &StreamTiming) {
        let (one, notes) = (self.one, &mut *self.notes);
        match reply {
            Ok(text) => notes.same("its answer", &text.trim(), &&*one.says),
            Err(e) => notes.holds(false, format!("no answer: {e}")),
        }
        let (read, kept, wrote) = counted(timing);
        notes.same("what it used", &Tokens { read, kept, wrote }, &one.tokens);
        notes.holds(!timing.truncated.get(), "its answer counts as cut off");
    }

    fn is_the_question(&mut self, request: &Received) {
        let (asks, notes) = (&self.one.asks, &mut *self.notes);
        for (name, value) in &asks.headers {
            let sent = request.header(name);
            notes.same(&format!("the header {name}"), &sent, &Some(value.as_str()));
        }
        self.is_asked(&request.json());
    }

    /// All that the file has is sent, and the picture.
    fn is_asked(&mut self, sent: &Value) {
        let (asks, notes) = (&self.one.asks, &mut *self.notes);
        notes.within("", sent, &asks.has);
        notes.never(sent, &asks.never);
        let shown = sent.pointer(&asks.picture).and_then(Value::as_str);
        let is_shown = shown.is_some_and(|text| text.ends_with(&base64(QUESTIONS[0])));
        notes.holds(is_shown, format!("{} is not the picture: {shown:?}", asks.picture));
    }

    /// All that was said stands in the second question, too.
    fn goes_on(&mut self, next: &Value) {
        let (one, notes) = (self.one, &mut *self.notes);
        let texts = texts(next);
        let is_there = |what: &str| texts.iter().any(|text| text.contains(what));
        for what in [SYSTEM, QUESTIONS[0], QUESTIONS[1], &one.says] {
            notes.holds(is_there(what), format!("the second request lacks {what:?}"));
        }
        for question in QUESTIONS {
            let otherwise = format!("the second request lacks the picture of {question:?}");
            notes.holds(is_there(&base64(question)), otherwise);
        }
        for (pointer, has) in &one.goes_on {
            notes.within(pointer, next.pointer(pointer).unwrap_or(&Value::Null), has);
        }
        notes.never(next, &one.asks.never);
    }

    async fn lists(&mut self, list: &List) {
        let server = StubServer::start(vec![Answer::ok(list.body.to_string()); OFTEN]);
        let (row, config) = self.moved(&server);
        let found = look_with(self.key(), &row, &config, self.http).await;
        let (one, notes) = (self.one, &mut *self.notes);
        let offers: Vec<_> = found.that_see(&row).into_iter().map(str::to_owned).collect();
        notes.same("what it offers", &offers, &list.offers);
        let requests = server.requests();
        let paths: Vec<_> = requests.iter().map(|request| &*request.path).collect();
        notes.same("where it asks for the list", &paths, &vec![&*list.path]);
        for (name, value) in one.asks.headers.iter().filter(|(_, value)| value.contains(KEY)) {
            let sent = requests.first().and_then(|request| request.header(name));
            notes.same(&format!("the header {name} for the list"), &sent, &Some(value.as_str()));
        }
        let is_there = |start: &str| list.offers.iter().any(|model| model == start);
        let has_start = self.provider.start.is_none_or(is_there);
        notes.holds(has_start, "the model to begin with is not in its list");
        let texts = texts(&list.body);
        for model in &list.leaves_out {
            let is_left_out = texts.contains(&&**model) && !list.offers.contains(model);
            notes.holds(is_left_out, format!("{model} is not in the list, or is offered"));
        }
        notes.tried.push(format!("its list: {}", offers.join(", ")));
    }

    async fn refuses(&mut self, refusal: &Refusal, name: &str) {
        let mut answers = vec![self.refusal(refusal); OFTEN];
        if refusal.again.is_some() {
            answers.truncate(1);
            answers.extend(vec![self.stream(200, &self.one.answers); OFTEN]);
        }
        let server = StubServer::start(answers);
        let (row, config) = self.moved(&server);
        if refusal.asked != Asked::Chat {
            let key = self.key().filter(|_| refusal.asked == Asked::List);
            let found = look_with(key, &row, &config, self.http).await;
            let trouble = found.trouble(&row, config.choose_in);
            let told = trouble.as_ref().map(|trouble| trouble.told(ENGLISH));
            return self.is_told(refusal, name, trouble.as_ref(), &told.unwrap_or_default());
        }
        let model = made(&row, &self.one.model, &config, self.http).unwrap();
        let reply = ask(&*model, &StreamTiming::start()).await;
        let notes = &mut *self.notes;
        match (reply, &refusal.again) {
            (Ok(text), Some(again)) => {
                notes.same(name, &text.trim(), &&*self.one.says);
                let sent = server.requests().last().map(Received::json).unwrap_or_default();
                notes.within(name, &sent, &again.has);
                notes.never(&sent, &again.never);
                notes
                    .tried
                    .push(format!("{}, and asked in another way it answers", refusal.status));
            }
            (Err(e), None) => self.is_told(refusal, name, e.trouble(), &e.told(ENGLISH)),
            (Ok(text), None) => notes.holds(false, format!("{name} counts as an answer: {text:?}")),
            (Err(e), Some(_)) => notes.holds(false, format!("{name} is not asked in another way: {e}")),
        }
    }

    fn is_told(&mut self, refusal: &Refusal, name: &str, trouble: Option<&Trouble>, told: &str) {
        let notes = &mut *self.notes;
        let kind = trouble.map(|trouble| format!("{trouble:?}"));
        let kind = kind.as_ref().and_then(|kind| kind.split([' ', '(']).next());
        notes.same(name, &kind, &refusal.trouble.as_deref());
        let wait = if let Some(Trouble::NoMore { wait, .. }) = trouble {
            *wait
        } else {
            None
        };
        notes.same(&format!("{name}: how long to wait"), &wait, &refusal.wait);
        let begins = refusal.told.as_deref();
        let is_so = begins.map_or(refusal.trouble.is_some(), |begins| told.starts_with(begins));
        notes.holds(
            is_so,
            format!("{name}: they read {told:?}, and its file has {begins:?}"),
        );
        notes.tried.push(format!("{}: {told}", refusal.status));
    }

    /// The row and the settings with this server where the real one is.
    fn moved(&self, server: &StubServer) -> (Provider, Config) {
        let provider = self.provider;
        let address = address_of(provider).unwrap_or("https://their.example/v1");
        let url = server.url(&path_of(address));
        let at = match provider.at {
            At::Web(_) => At::Web(url.clone().leak()),
            elsewhere => elsewhere,
        };
        let mut config = Config {
            env: env(&[(VARIABLE, KEY)]),
            base_urls: [(provider.place().to_owned(), url)].into(),
            choose_in: Where::Settings("dardo"),
            ..Config::default()
        };
        if let (Some(name), Some(_)) = (provider.key_name(), self.key()) {
            config.key_envs.insert(name.into(), vec![VARIABLE.into()]);
        }
        (Provider { at, ..*provider }, config)
    }

    /// None: its makers take none.
    fn key(&self) -> Option<&'static str> {
        let mut headers = self.one.asks.headers.values();
        headers.any(|value| value.contains(KEY)).then_some(KEY)
    }

    fn stream(&self, status: u16, events: &[Value]) -> Answer {
        let is_bare = self.provider.speaks == Speaks::Ollama;
        let written = |event: &Value| match event {
            Value::String(line) => format!("{line}\n"),
            _ if is_bare => format!("{event}\n"),
            _ => format!("data: {event}\n\n"),
        };
        let kind = if is_bare {
            "application/x-ndjson"
        } else {
            "text/event-stream"
        };
        let body: String = events.iter().map(written).collect();
        Answer::status(status, body).header("content-type", kind)
    }

    fn refusal(&self, refusal: &Refusal) -> Answer {
        let status = refusal.status;
        let answer = match &refusal.body {
            Value::Array(events) if status == 200 => self.stream(status, events),
            Value::String(text) => Answer::status(status, text.as_str()),
            body => Answer::status(status, body.to_string()).header("content-type", "application/json"),
        };
        let headers = refusal.headers.iter();
        headers.fold(answer, |answer, (name, value)| answer.header(name, value))
    }
}

/// Where it is, with `<` and `>` around what is only the user's.
fn address_of(provider: &Provider) -> Option<&'static str> {
    match provider.at {
        At::Web(address) | At::Theirs(address) | At::Own { address, .. } => Some(address),
        At::With(other) => address_of(find(other)?),
        At::Program(_) => None,
    }
}

/// What stands behind the name of the server.
fn path_of(address: &str) -> String {
    let path = address.splitn(4, '/').nth(3).unwrap_or_default();
    let path = format!("/{}", path.replace(['<', '>'], ""));
    path.trim_end_matches('/').to_owned()
}

/// Its bytes are no picture: nobody here looks inside.
fn picture(question: &str) -> Rc<Frame> {
    let bytes = [&b"\xff\xd8"[..], question.as_bytes()].concat();
    Rc::new(Frame::new(bytes, 1200, 800, 0.0))
}

fn base64(question: &str) -> String {
    let url = serde_json::to_value(DataUrl(&picture(question))).unwrap();
    let (_, data) = url.as_str().unwrap().split_once(',').unwrap();
    data.to_owned()
}

async fn ask(model: &dyn Model, timing: &StreamTiming) -> Result<String, ModelError> {
    let question = Message::new(Role::User, QUESTIONS[0]).showing(&[picture(QUESTIONS[0])]);
    let messages = [Message::new(Role::System, SYSTEM), question];
    let turn = Turn {
        messages: &messages,
        max_tokens: 4096,
        timing,
    };
    model.stream(turn).try_collect().await
}

/// Those of a body, however deep.
fn texts(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => vec![text],
        Value::Array(all) => all.iter().flat_map(texts).collect(),
        Value::Object(all) => all.values().flat_map(texts).collect(),
        _ => vec![],
    }
}

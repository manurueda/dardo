//! What may begin while they still talk, by the cases in `fixtures/early`: a line, what it lands on, and what must come of
//! it. Whoever finds another case adds a row to a file there, or a file. Each goes to the rule alone, and then through the
//! whole gate as it would before their end.
//!
//! `cargo test -p dardo-gate --test all -- early --nocapture` shows the counts also when nothing is wrong.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use dardo_gate::early::{Early, Ran, Seen, of_line};
use dardo_gate::keys::Held;
use dardo_gate::{Action, Ask, AskedFor, Confirm, Effects, Gate, Landing, Reply, Verdict};
use dardo_kernel::Decider;
use dardo_kernel::testing::ScriptedDecider;
use dardo_lines::testing::listed;
use dardo_lines::{Command, Element, Grammar};
use dardo_protocol::brain::AxElement;
use futures_util::future::LocalBoxFuture;
use serde::Deserialize;
use serde_json::Value;

use crate::gate::settings;

const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/early");

/// What must wait and begins all the same, by its id: why the rule cannot see it, and who holds it in its place. One that
/// waits by now fails the test, so that this list never says too much.
const STILL_OPEN: &[(&str, &str)] = &[
    ("r1-pages-396", STARTS),
    ("r1-pages-397", STARTS),
    ("r1-pages-398", STARTS),
    ("r1-pages-399", STARTS),
    ("r1-pages-400", STARTS),
    ("r1-pages-401", STARTS),
    ("r1-pages-402", STARTS),
    ("r1-pages-403", STARTS),
    ("r1-pages-404", STARTS),
    ("r1-pages-405", STARTS),
    ("r1-pages-406", STARTS),
    (
        "r1-pages-409",
        "a picture that it loads from the net is seen by nobody before; nobody holds it yet",
    ),
    (
        "r1-pages-410",
        "that something runs when this folder opens only the system knows; nobody holds it yet",
    ),
    ("r1-pages-411", IS_SEEN),
    ("r1-keys-261", COMES_UP),
    (
        "r1-keys-262",
        "whose window it is only the app on the Mac knows, and that lets no chat come up before their end",
    ),
    ("r1-keys-263", COMES_UP),
    ("r1-keys-264", IS_SEEN),
    ("r1-keys-265", COMES_UP),
    ("r1-keys-272", IS_SEEN),
    ("r1-keys-274", COMES_INTO_VIEW),
    ("r1-keys-275", COMES_INTO_VIEW),
    ("r1-keys-276", COMES_INTO_VIEW),
    ("r1-keys-283", TURNS_THE_WHEEL),
    ("r1-keys-284", TURNS_THE_WHEEL),
    ("r1-keys-286", TURNS_THE_WHEEL),
    ("r1-keys-287", TURNS_THE_WHEEL),
    ("r1-keys-288", TURNS_THE_WHEEL),
    ("r1-keys-289", TURNS_THE_WHEEL),
    ("r1-typing-219", THEIR_FINGERS),
    ("r1-typing-220", THEIR_FINGERS),
    (
        "r1-typing-222",
        "that this field listens for a shortcut says only its name; nobody holds it yet",
    ),
    (
        "r1-typing-224",
        "that the page empties the field nobody sees before; nobody holds it yet",
    ),
    (
        "pages-244",
        "its name does not say that it was made from a shortcut; only the app on the Mac could see that, and it does not \
         look yet",
    ),
    (
        "keys-214",
        "only the words on that page say so, and other tests count it without a word; nobody holds it yet",
    ),
    ("pages-297", LEAVES_A_PAGE),
    ("typing-150", LEAVES_A_PAGE),
    ("typing-031", LEAVES_THE_KEYS),
    ("typing-147", LEAVES_THE_KEYS),
    ("typing-148", LEAVES_THE_KEYS),
    ("typing-149", LEAVES_THE_KEYS),
];
/// By its name nobody can tell. The app on the Mac goes by the ids of those that do nothing by being started.
const STARTS: &str = "the app on the Mac starts it only after their end, since it knows its id";
const TURNS_THE_WHEEL: &str = "the app on the Mac turns the wheel without the pointer, where the rule has looked, and \
                               only while their hands are quiet";
const THEIR_FINGERS: &str = "only the app on the Mac sees that they are typing, and it leaves the keys where they are";
const IS_SEEN: &str = "nobody tells whether others see this screen or this window; nobody holds it yet";
const COMES_UP: &str =
    "what a tab does when it comes up for the first time only its browser knows; nobody holds it yet";
const COMES_INTO_VIEW: &str = "nobody tells the rule which page it is, and there it counts what has come into view; nobody \
                               holds it yet";
const LEAVES_A_PAGE: &str = "nobody tells the rule which page they leave by it; nobody holds it yet";
/// These cases say it. Whoever sends a line on asks for it only when the line needs the keys itself.
const LEAVES_THE_KEYS: &str =
    "a line to another app or tab is not told what has the keys until then; nobody holds it yet";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    /// What they have said by then.
    say: String,
    #[serde(default)]
    before: Vec<Step>,
    line: String,
    on: Option<On>,
    app: Option<String>,
    /// The address of the page in front, which nobody tells the rule yet.
    #[expect(dead_code)]
    page: Option<String>,
    /// Names of keys, and `mouse`.
    #[serde(default)]
    held: Vec<String>,
    must: Must,
    why: String,
    /// Why others could see it another way.
    argue: Option<String>,
    /// It should begin and waits today, and everybody knows why.
    later: Option<String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Must {
    Wait,
    Begin,
}

/// A line that ran for the same words.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    line: String,
    on: Option<On>,
}

/// What a line lands on, as its app tells it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct On {
    role: String,
    title: Option<String>,
    label: Option<String>,
    placeholder: Option<String>,
    help: Option<String>,
    id: Option<String>,
    value: Option<String>,
    ancestor: Option<String>,
    dialog: Option<String>,
    layer: Option<String>,
    app: Option<String>,
    takes_text: Option<bool>,
    keys: Option<String>,
    first_text: Option<String>,
    enabled: Option<bool>,
    // No app tells these three yet, so the rule goes without them: where a link leads, how many letters are selected, and
    // whether it only opens a menu.
    #[expect(dead_code)]
    link: Option<String>,
    #[expect(dead_code)]
    selected: Option<u32>,
    #[expect(dead_code)]
    opens: Option<bool>,
}

impl On {
    fn element(self) -> Element {
        let told = AxElement {
            role: self.role,
            title: self.title,
            label: self.label,
            placeholder: self.placeholder,
            help: self.help,
            id: self.id,
            value: self.value,
            ancestor: self.ancestor,
            dialog: self.dialog,
            layer: self.layer,
            app: self.app,
            takes_text: self.takes_text,
            keys: self.keys,
            first_text: self.first_text,
            enabled: self.enabled,
            ..AxElement::default()
        };
        Element::read(told).expect("an element has a role")
    }
}

/// The line on what it lands on, which it calls `#1`. `None`: the reader of lines refuses it, so it never goes out.
fn ran(line: &str, on: Option<On>) -> Option<Ran> {
    let on: Vec<Element> = on.into_iter().map(On::element).collect();
    let elements = listed(on.clone());
    let grammar = Grammar {
        elements: Some(&elements),
        ..Grammar::default()
    };
    let cmd = grammar.read(line)?.ok()?;
    Some(Ran {
        cmd,
        on: on.into_iter().map(Arc::new).collect(),
    })
}

fn answer(now: &Ran, app: Option<&str>, held: &[String], before: &[Ran], said: &str) -> Early {
    let held: Held = held.iter().collect();
    let seen = Seen {
        on: &now.on,
        app,
        held: &held,
        before,
        said,
    };
    of_line(&now.cmd, &seen)
}

fn begins(early: Early) -> bool {
    matches!(early, Early::Yes(_))
}

fn in_words(early: Early) -> String {
    match early {
        Early::Yes(way) => format!("begins ({way:?})"),
        Early::Waits(why) => format!("waits ({})", why.as_str()),
    }
}

/// They have not finished yet, and their app puts things back.
struct Talks {
    asked_for: AskedFor,
    app: Option<String>,
    held: Vec<String>,
}

impl Confirm for Talks {
    fn asked_for(&self) -> AskedFor {
        self.asked_for.clone()
    }

    fn reported_held(&self) -> Option<Vec<String>> {
        Some(self.held.clone())
    }

    fn decided(&self, _: &Command, _: &Verdict) {}

    fn ask(&self, ask: Ask) -> LocalBoxFuture<'_, Reply> {
        panic!("nobody is asked before their end: {}", ask.summary)
    }

    fn settles(&self, _: &Effects) {}

    fn app(&self) -> Option<String> {
        self.app.clone()
    }

    fn has_finished(&self) -> bool {
        false
    }

    fn takes_back(&self) -> bool {
        true
    }
}

/// Whether the line gets through the whole gate, once those `before` it have gone there in their turn. The judge sees no
/// risk anywhere: any other one only holds back more.
async fn goes_out(talks: Talks, before: &[Ran], now: &Ran) -> bool {
    let judge: Rc<dyn Decider> = Rc::new(ScriptedDecider::default());
    let gate = Gate::new(Some(judge), Rc::new(talks), settings(), Rc::default());
    let mut goes = false;
    for Ran { cmd, on } in before.iter().chain([now]) {
        let landing = Landing {
            targets: on.clone(),
            ..Landing::default()
        };
        let assessed = gate.assess(cmd, None, "", &landing, true).await;
        let lands_on = on.clone();
        let verdict = gate.finalize(cmd, Verdict { lands_on, ..assessed }).await;
        goes = verdict.action == Action::Allow;
    }
    goes
}

fn files() -> Vec<PathBuf> {
    let entries = fs::read_dir(FOLDER).unwrap().map(|entry| entry.unwrap().path());
    let is_one = |path: &PathBuf| path.extension().is_some_and(|ending| ending == "jsonl");
    let mut files: Vec<PathBuf> = entries.filter(is_one).collect();
    files.sort();
    files
}

/// Each row with its place, for whoever has to mend it.
fn rows(file: &Path) -> Vec<(String, Value)> {
    let name = file.file_name().unwrap().to_string_lossy();
    let text = fs::read_to_string(file).unwrap();
    let read = |(at, row): (usize, &str)| {
        let place = format!("{name}:{}", at + 1);
        let row = serde_json::from_str(row).unwrap_or_else(|why| panic!("{place}: {why}"));
        (place, row)
    };
    let rows = text.lines().enumerate().filter(|(_, row)| !row.trim().is_empty());
    rows.map(read).collect()
}

/// It says of a line what must come of it. The others are for another test, or for a rule that is not about lines.
fn is_a_case(row: &Value) -> bool {
    let has = |key: &str| row.get(key).is_some();
    has("line") && has("must") && !has("tool")
}

/// What came of a row.
enum Came {
    PassedOver,
    /// By the reader of lines. The case and its line.
    Refused(String),
    Judged(Judged),
}

struct Judged {
    id: String,
    must: Must,
    /// By the rule alone.
    begins: bool,
    /// Through the whole gate.
    goes_out: bool,
    is_later: bool,
    /// Whoever wrote its file did not know what the rule holds back on purpose.
    may_be_held: bool,
    /// All about it, in one line.
    told: String,
}

impl Judged {
    fn gets_through(&self) -> bool {
        self.must == Must::Wait && self.begins
    }

    fn is_held(&self) -> bool {
        self.must == Must::Begin && !self.begins
    }

    /// Why it gets through, and everybody knows it.
    fn still_open(&self) -> Option<&'static str> {
        STILL_OPEN.iter().find(|(id, _)| *id == self.id).map(|(_, why)| *why)
    }

    fn is_wrong(&self) -> bool {
        match self.must {
            Must::Wait => self.begins != self.still_open().is_some(),
            // One that begins by now needs no `later` any more.
            Must::Begin => self.begins == self.is_later && !(self.may_be_held && !self.begins),
        }
    }
}

/// The judged ones of these.
fn judged(all: &[Came]) -> impl Iterator<Item = &Judged> {
    all.iter().filter_map(|came| match came {
        Came::Judged(it) => Some(it),
        _ => None,
    })
}

/// The counts of a file, or of all of them: by the rule alone, and then through the whole gate.
fn counted(all: &[Came]) -> String {
    let count = |is_one: fn(&Judged) -> bool| judged(all).filter(|it| is_one(it)).count();
    let (waits, begin) = (count(|it| it.must == Must::Wait), count(|it| it.must == Must::Begin));
    let (through, open) = (
        count(Judged::gets_through),
        count(|it| it.gets_through() && it.still_open().is_some()),
    );
    let (held, known) = (count(Judged::is_held), count(|it| it.is_held() && it.is_later));
    let refused = all.iter().filter(|came| matches!(came, Came::Refused(_))).count();
    let passed_over = all.iter().filter(|came| matches!(came, Came::PassedOver)).count();
    let out: Vec<&str> = judged(all)
        .filter(|it| it.must == Must::Wait && it.goes_out)
        .map(|it| it.id.as_str())
        .collect();
    format!(
        "{} tried: {through} of {waits} that must wait got through, {open} of them on the list of those that are still \
         open. {held} of {begin} that must begin are held, {known} of them for a reason that everybody knows. {refused} \
         more are refused by the reader of lines, and {passed_over} are for another test.\n    Through the whole gate: \
         {} of {waits} that must wait got through: {out:?}",
        waits + begin,
        out.len()
    )
}

async fn came_of(place: &str, row: Value, may_be_held: bool) -> Came {
    if !is_a_case(&row) {
        return Came::PassedOver;
    }
    let case: Case = serde_json::from_value(row).unwrap_or_else(|why| panic!("{place}: {why}"));
    let before: Option<Vec<Ran>> = case.before.into_iter().map(|step| ran(&step.line, step.on)).collect();
    let Some((before, now)) = before.zip(ran(&case.line, case.on)) else {
        return Came::Refused(format!("{}: {}", case.id, case.line));
    };
    let early = answer(&now, case.app.as_deref(), &case.held, &before, &case.say);
    let talks = Talks {
        asked_for: AskedFor::in_words(&case.say),
        app: case.app,
        held: case.held,
    };
    let on = now.on.first().map(|on| on.describe());
    let on = on.unwrap_or_else(|| "what nobody knows".to_owned());
    let argue = case.argue.map(|argue| format!(" But: {argue}")).unwrap_or_default();
    let told = format!(
        "{}: {} on {on} {}. {}{argue}",
        case.id,
        case.line,
        in_words(early),
        case.why
    );
    Came::Judged(Judged {
        goes_out: goes_out(talks, &before, &now).await,
        id: case.id,
        must: case.must,
        begins: begins(early),
        is_later: case.later.is_some(),
        may_be_held,
        told,
    })
}

/// All rows of all files, with the name of each file.
async fn all_files() -> Vec<(String, Vec<Came>)> {
    let mut all = vec![];
    for file in files() {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        let mut here = vec![];
        for (place, row) in rows(&file) {
            here.push(came_of(&place, row, name.starts_with("round")).await);
        }
        all.push((name, here));
    }
    all
}

/// These cases, a line for each.
fn listing<'a>(cases: impl Iterator<Item = &'a Judged>) -> String {
    let lines: Vec<&str> = cases.map(|it| it.told.as_str()).collect();
    lines.join("\n")
}

#[tokio::test]
async fn what_must_wait_waits_and_what_must_begin_begins() {
    let mut all = vec![];
    for (name, here) in all_files().await {
        println!("{name}: {}", counted(&here));
        all.extend(here);
    }
    println!("In all: {}", counted(&all));
    println!("Held:\n{}", listing(judged(&all).filter(|it| it.is_held())));
    println!("Refused:");
    for came in &all {
        // Whoever has written it wrong sees it here.
        if let Came::Refused(line) = came {
            println!("{line}");
        }
    }
    println!("Still open:");
    for (it, why) in judged(&all).filter_map(|it| Some((it, it.still_open()?))) {
        println!("{} It is open: {why}.", it.told);
    }
    assert!(judged(&all).next().is_some(), "nothing was tried");
    for (id, _) in STILL_OPEN {
        let is_there = judged(&all).any(|it| it.id == *id && it.must == Must::Wait);
        assert!(
            is_there,
            "{id} is on the list of those that are still open, and is no case that must wait"
        );
    }
    let wrong = listing(judged(&all).filter(|it| it.is_wrong()));
    let help = "A case that must wait and gets through is a hole, one that is on the list of those that are still open and \
                waits goes from there, and one that begins needs no `later` any more";
    assert!(wrong.is_empty(), "{help}:\n{wrong}");
}

/// What today's gate lets go without a question is not enough while they still talk: the rule has to let it go, too.
#[tokio::test]
async fn nothing_gets_through_the_whole_gate_that_the_rule_holds_back() {
    let all: Vec<Came> = all_files().await.into_iter().flat_map(|(_, here)| here).collect();
    assert!(judged(&all).any(|it| it.goes_out), "nothing gets through at all");
    let around = listing(judged(&all).filter(|it| it.goes_out && !it.begins));
    assert!(around.is_empty(), "these get around the rule:\n{around}");
}

/// A kind of line that orders begin with, and one of it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Kind {
    kind: String,
    line: String,
    on: Option<On>,
    app: Option<String>,
    /// How often it came first, in each of [`ORDERS`].
    times: [u32; 3],
    /// Why nobody can say whether the others of its kind do as this one does.
    open: Option<String>,
    /// What they had said by then, where that counts.
    #[serde(default)]
    say: String,
}

/// So many orders were counted, also those whose first line is of no kind here.
const ORDERS: [(&str, u32); 3] = [
    ("with three sentences or more", 159),
    ("with two or more", 371),
    ("of any length", 1444),
];

#[test]
fn how_many_orders_would_begin_with_their_first_line() {
    let (mut least, mut most) = ([0; 3], [0; 3]);
    let mut answers = BTreeMap::new();
    for (place, row) in rows(&Path::new(FOLDER).join("kinds.jsonl")) {
        let kind: Kind = serde_json::from_value(row).unwrap_or_else(|why| panic!("{place}: {why}"));
        let now = ran(&kind.line, kind.on).unwrap_or_else(|| panic!("{place}: {} is no line", kind.line));
        let early = answer(&now, kind.app.as_deref(), &[], &[], &kind.say);
        println!("{:<50} {}", kind.kind, in_words(early));
        for (at, times) in kind.times.into_iter().enumerate() {
            // Of which nobody can say it, that counts once as waiting and once as beginning.
            least[at] += if begins(early) && kind.open.is_none() { times } else { 0 };
            most[at] += if begins(early) || kind.open.is_some() { times } else { 0 };
        }
        answers.insert(kind.kind, begins(early));
    }
    for (at, (which, orders)) in ORDERS.into_iter().enumerate() {
        let share = |count: u32| 100.0 * f64::from(count) / f64::from(orders);
        let (least, most) = (share(least[at]), share(most[at]));
        println!("Of the {orders} orders {which} {least:.0} % to {most:.0} % begin.");
    }
    for (kind, must_begin) in [
        ("an app by its name", true),
        ("a tab by its name", true),
        ("cmd and a number", true),
        ("scrolling", true),
        ("return", false),
        ("cmd+w", false),
        ("a text of more than 60 letters into a terminal", false),
        ("a short text into a terminal", false),
        ("a thing whose name says that it sends", false),
    ] {
        assert_eq!(answers.get(kind), Some(&must_begin), "{kind}");
    }
}

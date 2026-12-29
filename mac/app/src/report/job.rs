//! What was done for one thing that they wanted, for whoever has to find out what went wrong with it. They talk while
//! Dardo works, so it can be cut into many orders. What it did in an app stands there with the app, the kind of thing and
//! what came of it; what it was asked about, why it did not go on and how long that took stay longest.

use std::fmt::{self, Display, Formatter};
use std::iter::successors;
use std::ptr;

use dardo_language::ENGLISH;
use dardo_lines::itself::part_of;
use dardo_lines::links::is_link;
use dardo_lines::paths::is_path;
use dardo_lines::verb_of;
use dardo_protocol::brain::{Answer, Asks, End, Order, OrderLine, Question};
use dardo_text::pattern::group;
use dardo_text::text::{len, lower, prefix};

use super::sieve::{HIDDEN, QUOTED, Sieve, small};
use super::{ENGLISH as READS, cut};
use crate::words::{Came, came, did, letters_in};

/// A model tells with so many of their first words which order it means, or at least with so many.
const FIRST_WORDS: [usize; 2] = [8, 4];
/// In milliseconds. What they were told so long after it was over is about something else.
const SOON: f64 = 60_000.0;
/// In milliseconds. Nobody wonders why the next line came a little later.
const LONG: i64 = 10_000;
/// In characters, of why something did not work.
const WHY: usize = 90;
/// In characters, of what stood on a card.
const CARD: usize = 160;

/// Whoever mends Dardo knows from the rest that it said something, looked or waited.
const SAYS_NOTHING: [&str; 9] = [
    "say", "answer", "done", "tick", "note", "report", "wait", "show", "inspect",
];
/// It often leaves the screen as it was.
const UNSEEN: [&str; 6] = ["scroll", "move", "hold", "release", "copy", "tab"];

/// As macOS calls them, and as they are told.
const KINDS: [(&str, &str); 22] = [
    ("button", "a button"),
    ("cell", "a cell"),
    ("checkbox", "a checkbox"),
    ("combobox", "a combo box"),
    ("group", "a group"),
    ("heading", "a heading"),
    ("image", "a picture"),
    ("link", "a link"),
    ("menubutton", "a menu button"),
    ("menuitem", "a menu item"),
    ("popupbutton", "a pop-up button"),
    ("radiobutton", "a radio button"),
    ("row", "a row"),
    ("scrollarea", "a scroll area"),
    ("searchfield", "a search field"),
    ("slider", "a slider"),
    ("statictext", "a text"),
    ("tabgroup", "tabs"),
    ("textarea", "a text area"),
    ("textfield", "a text field"),
    ("webarea", "a web page"),
    ("window", "a window"),
];

/// From the first order on.
pub(super) struct Job<'a>(Vec<&'a Order>);

/// Whether anything was done besides talking and looking.
pub(super) fn acts(order: &Order) -> bool {
    const OF_ITS_LIST: [&str; 4] = ["failed", "messages", "plan", "skip"];
    let says_nothing = |verb: &str| SAYS_NOTHING.contains(&verb) || OF_ITS_LIST.contains(&verb);
    !order
        .did
        .iter()
        .all(|line| verb_of(&line.line).is_some_and(|verb| says_nothing(&verb)))
}

impl<'a> Job<'a> {
    /// `orders`: from the last one. `begun`: how they had begun to ask for it, as a model has it. Without that, or when
    /// nobody said so, it is what was done last.
    pub fn find(orders: &'a [Order], begun: &str) -> Option<Job<'a>> {
        let begun = small(begun);
        let said: Vec<Vec<String>> = orders.iter().map(|order| small(&order.said)).collect();
        let found = FIRST_WORDS.into_iter().filter(|_| !begun.is_empty()).find_map(|most| {
            let begun = &begun[..begun.len().min(most)];
            let is_in = |said: &Vec<String>| said.windows(begun.len()).any(|these| these == begun);
            // Whoever complains can say the same words behind others.
            let begins = said.iter().position(|said| said.starts_with(begun));
            begins.or_else(|| said.iter().position(is_in))
        });
        let last = || {
            orders
                .iter()
                .position(|order| acts(order) || order.ended == End::Failed)
        };
        Some(Job::around(orders, &orders[found.or_else(last)?]))
    }

    /// Of what they were told then, in seconds since 1970. `None`: that was about no order.
    pub fn at(orders: &'a [Order], then: f64) -> Option<Job<'a>> {
        let ended = |order: &Order| order.at + (order.took_ms as f64 + SOON) / 1000.0;
        let order = orders.iter().find(|order| order.at <= then)?;
        (ended(order) >= then).then(|| Job::around(orders, order))
    }

    /// With all that they went on from, and what went on from it.
    fn around(orders: &'a [Order], order: &'a Order) -> Job<'a> {
        let mine: Vec<&Order> = orders.iter().filter(|other| other.who == order.who).collect();
        let at = mine.iter().position(|other| ptr::eq(*other, order)).unwrap_or_default();
        // The one after `at` is older.
        let goes_on = |at: usize| mine[at + 1].ended == End::WentOn || mine[at].said.trim().is_empty();
        let first = successors(Some(at), |&at| (at + 1 < mine.len() && goes_on(at)).then(|| at + 1)).last();
        let last = successors(Some(at), |&at| (at > 0 && goes_on(at - 1)).then(|| at - 1)).last();
        Job(mine[last.unwrap_or(at)..=first.unwrap_or(at)]
            .iter()
            .rev()
            .copied()
            .collect())
    }

    pub fn orders(&self) -> impl Iterator<Item = &'a Order> {
        self.0.iter().copied()
    }

    pub fn last(&self) -> &'a Order {
        self.0[self.0.len() - 1]
    }

    /// In milliseconds, from the first word to the end of the last one.
    pub fn took(&self) -> i64 {
        let last = self.last();
        ((last.at - self.0[0].at) * 1000.0) as i64 + last.took_ms
    }

    pub fn steps(&self, sieve: &Sieve) -> Steps {
        let mut steps = Steps::default();
        for order in &self.0 {
            let mut before = 0;
            for (at, line) in order.did.iter().enumerate() {
                if has_only_waited(line, &order.did[at + 1..]) {
                    continue;
                }
                let waited = line.asked.iter().map(|asked| asked.took_ms).sum::<i64>();
                let after = line.after_ms - before - waited;
                before = line.after_ms;
                if let Some(step) = Step::of(line, order.app.as_deref(), after, sieve) {
                    steps.add(step);
                }
            }
        }
        steps
    }

    /// How it was over, when that says something.
    pub fn ended(&self) -> Option<&'static str> {
        Some(match self.last().ended {
            End::ByEsc => "I stopped it with Esc.",
            End::ByVoice => "I stopped it by voice.",
            End::ByHand => "I stopped it by hand.",
            End::Stopped => "It was stopped before it was over.",
            End::Asked => "It ended with a question to me.",
            End::Done | End::Failed | End::Silent | End::WentOn => return None,
        })
    }
}

/// `rest`: what came after it. The same was done soon after that, and nobody wonders why it was not done before.
fn has_only_waited(line: &OrderLine, rest: &[OrderLine]) -> bool {
    let ran = |next: &&OrderLine| next.line == line.line && !next.how.starts_with(NOT_RUN);
    let is_soon = |next: &OrderLine| next.after_ms - line.after_ms < LONG;
    line.asked.is_empty() && line.how.starts_with(NOT_RUN) && rest.iter().find(ran).is_some_and(is_soon)
}

/// Something that was done, or was to be.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    app: Option<String>,
    did: Did,
    /// Nobody knew what was there.
    is_blind: bool,
    /// Why it did not work. `None`: it did.
    came: Option<String>,
    asked: Vec<Asked>,
    /// So long nothing happened before it, in milliseconds.
    after: i64,
    times: usize,
    /// From the first of these times to the last, in milliseconds.
    over: i64,
}

#[derive(Debug, Clone, PartialEq)]
enum Did {
    Typed {
        letters: usize,
        on: Option<&'static str>,
    },
    /// With the sort of it.
    Other(Sort, String),
    /// Of what went well, or was not done for one reason, only how much, in these apps.
    Sum(Vec<String>, [usize; 4]),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sort {
    Click,
    Text,
    Keys,
    Rest,
}

/// The same question, however often it came.
#[derive(Debug, Clone, PartialEq)]
struct Asked {
    how: Asks,
    /// What stood on the card, and the rule.
    about: String,
    answer: Answer,
    /// In milliseconds.
    after: Vec<i64>,
}

impl Step {
    /// `None`: it says nothing of what went wrong. `app`: of the order.
    fn of(line: &OrderLine, app: Option<&str>, after: i64, sieve: &Sieve) -> Option<Step> {
        let verb = verb_of(&line.line)?;
        let asked: Vec<Asked> = line.asked.iter().filter_map(|asked| Asked::of(asked, sieve)).collect();
        let came = why_not(line, &verb, !asked.is_empty(), sieve);
        // Somebody misses what it did not say, and nobody what it did not look at.
        let is_missed = |came: &String| !came.starts_with(NOT_DONE) || matches!(&*verb, "say" | "answer");
        let says_nothing = SAYS_NOTHING.contains(&&*verb) && asked.is_empty();
        if verb == "report" || says_nothing && !came.as_ref().is_some_and(is_missed) {
            return None;
        }
        let has_looked = matches!(came.as_deref(), None | Some(NOTHING_CHANGED)) || !line.asked.is_empty();
        let app = line.app.as_deref().or(app).filter(|_| is_in_an_app(&verb));
        let (did, is_click) = Did::of(line, &verb, sieve);
        // Only the texts that are there are counted together.
        let did = match did {
            Did::Typed { letters, on } if came.is_some() => Did::Other(Sort::Text, typed(1, letters, on)),
            did => did,
        };
        Some(Step {
            app: app.map(|app| sieve.app(app).unwrap_or_else(|| "an app".into())),
            did,
            is_blind: is_click && has_looked && line.on.is_none() && line.kind.is_none(),
            came,
            asked,
            after,
            times: 1,
            over: 0,
        })
    }

    fn went_well(&self) -> bool {
        self.came.is_none() && !self.is_late() && self.asked.iter().all(Asked::is_quiet)
    }

    fn is_late(&self) -> bool {
        self.after >= LONG
    }

    /// Whether it is this one once more. It has taken it in then.
    fn takes_in(&mut self, next: &Step) -> bool {
        let is_there_too = self.app == next.app;
        let asks_the_same = self.asked.len() == next.asked.len()
            && self
                .asked
                .iter()
                .zip(&next.asked)
                .all(|(this, that)| (this.how, &this.about, this.answer) == (that.how, &that.about, that.answer));
        let (has_worked, did_none) = (self.came.is_none(), self.did_not_run() && next.did_not_run());
        let is_alike = did_none || is_there_too && !next.is_late();
        if !is_alike || self.came != next.came || !asks_the_same {
            return false;
        }
        match (&mut self.did, &next.did) {
            (
                Did::Typed { letters, on },
                Did::Typed {
                    letters: more,
                    on: there,
                },
            ) if has_worked && on == there => {
                *letters += more;
            }
            (Did::Other(_, this), Did::Other(_, that))
                if is_there_too && this == that && self.is_blind == next.is_blind => {}
            _ if did_none => (self.app, self.did) = (None, next.sum(Some(&self.sum(None))).did),
            _ => return false,
        }
        self.times += next.times;
        self.over += next.after + next.over;
        self.asked
            .iter_mut()
            .zip(&next.asked)
            .for_each(|(this, that)| this.after.extend(&that.after));
        true
    }

    /// Something else came in between, and the reason says more than the line.
    fn did_not_run(&self) -> bool {
        self.asked.is_empty() && self.came.as_ref().is_some_and(|came| came.starts_with(NOT_DONE))
    }

    /// Only how much it was, with what went well before it.
    fn sum(&self, last: Option<&Step>) -> Step {
        let none = || Did::Sum(vec![], [0; 4]);
        let mut did = last.map_or_else(none, |last| last.did.clone());
        if let Did::Sum(apps, counts) = &mut did {
            let (new, more) = match &self.did {
                Did::Sum(apps, counts) => (apps.clone(), *counts),
                Did::Other(Sort::Click, _) => (vec![], [self.times, 0, 0, 0]),
                Did::Typed { .. } | Did::Other(Sort::Text, _) => (vec![], [0, self.times, 0, 0]),
                Did::Other(Sort::Keys, _) => (vec![], [0, 0, self.times, 0]),
                Did::Other(Sort::Rest, _) => (vec![], [0, 0, 0, self.times]),
            };
            for app in new.iter().chain(&self.app) {
                if !apps.contains(app) {
                    apps.push(app.clone());
                }
            }
            counts.iter_mut().zip(more).for_each(|(count, more)| *count += more);
        }
        Step {
            app: None,
            did,
            is_blind: false,
            came: None,
            asked: vec![],
            after: 0,
            times: 1,
            over: 0,
        }
    }
}

const NOTHING_CHANGED: &str = "nothing changed";
const NOT_DONE: &str = "not done, ";
/// As the record has it.
const NOT_RUN: &str = "not run: ";

/// `is_asked`: what they said to that stands below.
fn why_not(line: &OrderLine, verb: &str, is_asked: bool, sieve: &Sieve) -> Option<String> {
    let says = &ENGLISH.orders.why;
    let why = match came(line, READS) {
        Came::Done => return None,
        Came::NothingChanged => return (!UNSEEN.contains(&verb)).then(|| NOTHING_CHANGED.into()),
        Came::NotDone(why) => why,
    };
    let theirs = [
        (says.you_said_no, "I said no"),
        (says.you_stopped_it, "I stopped it"),
        (says.you_did_not_answer, "I was asked, and did not answer"),
        (says.you_said_something_else, "I was asked, and said something else"),
    ];
    if let Some((_, mine)) = theirs.into_iter().find(|(yours, _)| *yours == why) {
        return (!is_asked).then(|| mine.into());
    }
    let why = shorter(&sieve.of_a_model(&why), WHY);
    let is_skipped = [NOT_RUN, "skipped: "]
        .into_iter()
        .any(|kind| line.how.starts_with(kind));
    Some(if is_skipped { format!("{NOT_DONE}{why}") } else { why })
}

/// To the end of a sentence, or of what stands before a ":".
fn shorter(words: &str, most: usize) -> String {
    /// In characters.
    const ENOUGH: usize = 20;
    if len(words) <= most {
        return words.trim_end_matches('.').into();
    }
    let ends = [". ", ": ", "; "]
        .into_iter()
        .filter_map(|end| prefix(words, most).rfind(end));
    let whole = ends.max().map(|end| &words[..end]).filter(|whole| len(whole) >= ENOUGH);
    whole.map_or_else(|| cut(words, most), str::to_owned)
}

fn is_in_an_app(verb: &str) -> bool {
    const THERE: [&str; 13] = [
        "click", "double", "press", "hold", "release", "type", "focus", "tab", "choose", "cancel", "drag", "scroll",
        "copy",
    ];
    THERE.contains(&verb)
}

impl Did {
    /// And whether it clicked.
    fn of(line: &OrderLine, verb: &str, sieve: &Sieve) -> (Did, bool) {
        let rest = line.line.trim().split_once(' ').map_or("", |(_, rest)| rest.trim());
        let clicks = matches!(verb, "click" | "double") || verb == "press" && rest.starts_with(['#', '@']);
        let on = kind(line).or(line.on.as_ref().map(|_| "something with a name"));
        if let ("type", Some(letters)) = (verb, letters_in(rest)) {
            return (Did::Typed { letters, on }, false);
        }
        let sort = match verb {
            _ if clicks => Sort::Click,
            "press" => Sort::Keys,
            _ => Sort::Rest,
        };
        let told = match verb {
            "theirs" => return (Did::Other(sort, "Left something to me".into()), false),
            "every" => return (Did::Other(sort, "Set something to go on by itself".into()), false),
            "tab" if !rest.starts_with(|sign: char| sign.is_ascii_digit()) && rest != "last" => {
                "tab a tab by its name".into()
            }
            "choose" => "choose a command in the menus".into(),
            "open" => format!("open {}", opened(rest, sieve)),
            _ => QUOTED.replace(&line.line, |_| HIDDEN.into()),
        };
        let line = OrderLine {
            line: told,
            wrote: None,
            on: on.map(String::from),
            ..OrderLine::default()
        };
        (Did::Other(sort, sieve.of_dardo(&did(&line, READS))), clicks)
    }
}

/// What it opened, without its name when that is one of theirs.
fn opened(rest: &str, sieve: &Sieve) -> String {
    let name = QUOTED
        .at_start(rest)
        .map_or(rest, |found| group(&found, 0))
        .trim_matches('"');
    let what = match name {
        name if sieve.is_app(name) => sieve.app(name).unwrap_or_else(|| "an app".into()),
        name if part_of(name).is_some() => name.into(),
        name if lower(name).ends_with(" settings") => "a page of the settings".into(),
        name if is_link(name) => "a page".into(),
        name if is_path(name) => "a file or a folder".into(),
        _ => "something by its name".into(),
    };
    match rest.ends_with("\" to read") {
        true => format!("\"{what}\" to read"),
        false => what,
    }
}

/// `None`: nobody knows. An older record has it only of what has no name.
fn kind(line: &OrderLine) -> Option<&'static str> {
    let named = || line.on.as_deref()?.trim_start_matches("the ").split(' ').next();
    let kind = line.kind.as_deref().or_else(named)?;
    KINDS
        .into_iter()
        .find_map(|(name, told)| (name == kind).then_some(told))
}

impl Asked {
    /// `None`: it went on at once, as they want it.
    fn of(asked: &Question, sieve: &Sieve) -> Option<Asked> {
        /// In milliseconds. Nobody reads anything in less.
        const SEEN: i64 = 1000;
        let &Question {
            how, answer, took_ms, ..
        } = asked;
        if how == Asks::Tells && answer == Answer::Yes && took_ms < SEEN {
            return None;
        }
        let says = Some(shorter(&sieve.of_a_model(&asked.says), CARD)).filter(|says| !says.is_empty());
        let does = match asked.does.is_empty() {
            true => String::new(),
            false => format!(", {}", asked.does.join(", ")),
        };
        let rule = format!("rule: {}{does}", sieve.of_a_model(&asked.rule));
        let about = says.map_or_else(|| rule.clone(), |says| format!("{says} ({rule})"));
        Some(Asked {
            how,
            about,
            answer,
            after: vec![took_ms],
        })
    }

    fn is_quiet(&self) -> bool {
        self.how == Asks::Tells && self.answer == Answer::Yes
    }
}

impl Display for Asked {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let how = match self.how {
            Asks::First => "asked first",
            Asks::Tells => "said what comes",
            Asks::Leaves => "left it to me",
        };
        let answer = match (self.how, self.answer) {
            (Asks::Tells, Answer::Yes) => "I let it go",
            (Asks::Leaves, Answer::Yes) => "I did it",
            (_, Answer::Yes) => "I said yes",
            (_, Answer::YesToAll) => "I said yes to all of it",
            (_, Answer::No) => "I said no",
            (_, Answer::Else) => "I said something else",
            (_, Answer::Nothing) => "I did not answer",
            (_, Answer::Gone) => "It was gone",
        };
        let after = match &self.after[..] {
            [one] => span(*one),
            [one, two] => format!("{} and {}", span(*one), span(*two)),
            all => {
                let [least, most] = [all.iter().min(), all.iter().max()].map(|ms| span(*ms.unwrap_or(&0)));
                format!("{least} to {most}")
            }
        };
        write!(f, "{how}: {}. {answer} after {after}", self.about)
    }
}

impl Display for Step {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let times = self.times;
        match &self.did {
            Did::Typed { letters, on } => f.write_str(&typed(times, *letters, *on))?,
            Did::Other(_, told) => f.write_str(told)?,
            Did::Sum(apps, counts) => {
                let names = [
                    ("click", "clicks"),
                    ("text typed", "texts typed"),
                    ("key pressed", "keys pressed"),
                    ("other step", "other steps"),
                ];
                let counts = counts.iter().zip(names).filter(|(count, _)| **count > 0);
                let counts =
                    counts.map(|(count, (one, more))| format!("{count} {}", if *count == 1 { one } else { more }));
                f.write_str(&counts.collect::<Vec<_>>().join(", "))?;
                if !apps.is_empty() {
                    write!(f, " in {}", apps.join(", "))?;
                }
                if self.came.is_none() {
                    f.write_str(", which went well")?;
                }
            }
        }
        Ok(())
    }
}

/// What was done, one after another.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Steps {
    steps: Vec<Step>,
    /// So many were before these, and there is no room for them.
    left_out: usize,
}

impl Steps {
    fn add(&mut self, step: Step) {
        if !self.steps.last_mut().is_some_and(|last| last.takes_in(&step)) {
            self.steps.push(step);
        }
    }

    pub fn count(&self) -> usize {
        self.steps.len()
    }

    /// Without the least of it. `false`: nothing of it can go.
    pub fn shorten(&mut self) -> bool {
        self.sums(true) || self.sums(false) || self.forgets_a_wait() || self.leaves_out()
    }

    /// The first two side by side that went well become one, which says how much it was. `of_one_app`: only two that
    /// were in the same one.
    pub fn sums(&mut self, of_one_app: bool) -> bool {
        let app = |step: &Step| match &step.did {
            Did::Sum(apps, _) => apps.first().cloned(),
            _ => step.app.clone(),
        };
        let can =
            |these: &[Step]| these.iter().all(Step::went_well) && (!of_one_app || app(&these[0]) == app(&these[1]));
        let Some(at) = self.steps.windows(2).position(can) else {
            return false;
        };
        let sum = self.steps[at + 1].sum(Some(&self.steps[at].sum(None)));
        self.steps.splice(at..=at + 1, [sum]);
        true
    }

    /// Nothing else is wrong with it.
    fn forgets_a_wait(&mut self) -> bool {
        let only_waits = |step: &Step| {
            step.is_late()
                && Step {
                    after: 0,
                    ..step.clone()
                }
                .went_well()
        };
        let late = self.steps.iter_mut().find(|step| only_waits(step));
        late.map(|step| step.after = 0).is_some()
    }

    /// What went well goes first, and the oldest of it. The last few always stay.
    fn leaves_out(&mut self) -> bool {
        const LAST: usize = 3;
        let old = self.steps.len().saturating_sub(LAST);
        if old == 0 {
            return false;
        }
        let at = self.steps[..old].iter().position(Step::went_well).unwrap_or(0);
        let step = self.steps.remove(at);
        self.left_out += match step.did {
            Did::Sum(_, counts) => counts.iter().sum(),
            _ => step.times,
        };
        true
    }

    /// Of the last one that did not work: what it was, and why.
    pub fn failed(&self) -> Option<String> {
        let failed = |step: &&Step| step.came.as_ref().is_some_and(|came| !came.starts_with(NOT_DONE));
        let step = self.steps.iter().rev().find(failed)?;
        Some(format!("{step}: {}", step.came.as_deref()?))
    }

    /// So often it asked them something first.
    pub fn asked(&self) -> usize {
        let all = self.steps.iter().flat_map(|step| &step.asked);
        all.filter(|asked| asked.how == Asks::First)
            .map(|asked| asked.after.len())
            .sum()
    }

    /// Numbered, each with its questions below it.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![];
        if self.left_out > 0 {
            lines.push(format!("({} steps are left out here.)", self.left_out));
        }
        let mut last = None;
        for (n, step) in self.steps.iter().enumerate() {
            let mut told = format!("{}. {step}", n + 1);
            let app = step.app.as_ref();
            if let Some(app) = app.filter(|_| app != last) {
                told += &format!(" in {app}");
            }
            last = match &step.did {
                Did::Sum(apps, _) => apps.first().filter(|_| apps.len() == 1),
                Did::Typed { .. } | Did::Other(..) => app.or(last),
            };
            if step.is_blind {
                told += ", where it knew of nothing";
            }
            if step.is_late() {
                told += &format!(", {} later", span(step.after));
            }
            if step.times > 1 && matches!(step.did, Did::Other(..)) {
                told += &format!(", {} times", step.times);
            }
            if step.over >= LONG {
                told += &format!(", over {}", span(step.over));
            }
            if let Some(came) = &step.came {
                told += &format!(": {came}");
            }
            lines.push(told);
            lines.extend(step.asked.iter().map(|asked| format!("   - {asked}")));
        }
        lines
    }
}

/// "Typed 45 letters in a text area".
fn typed(texts: usize, letters: usize, on: Option<&str>) -> String {
    let what = match texts {
        1 => format!("Typed {letters} letters"),
        _ => format!("Typed {texts} texts with {letters} letters"),
    };
    on.map_or_else(|| what.clone(), |on| format!("{what} in {on}"))
}

/// "0.4 s", "21 s", "3 min 51 s".
pub(super) fn span(ms: i64) -> String {
    if ms < 1000 {
        return format!("{:.1} s", ms.max(0) as f64 / 1000.0);
    }
    let all = (ms + 500) / 1000;
    match (all / 3600, all / 60 % 60, all % 60) {
        (0, 0, s) => format!("{s} s"),
        (0, m, 0) => format!("{m} min"),
        (0, m, s) => format!("{m} min {s} s"),
        (h, m, _) => format!("{h} h {m} min"),
    }
}

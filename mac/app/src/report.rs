//! What went wrong, for who makes the app: an issue on GitHub that is written already, from which somebody can mend it
//! without asking back. It has what went wrong and what they had asked for in a sentence each, the whole job that this is
//! about, with each question that they were asked, and what one needs to do it again. They read it there, and send it
//! themselves or not. Everybody can see it, so nothing of theirs is in it, see [`sieve`].

mod job;
mod setup;
mod sieve;

use std::collections::VecDeque;
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use dardo_language::Written;
use dardo_lines::Fault;
use dardo_protocol::brain::{By, End, Order};
use dardo_stage::plain;
use dardo_system::{Display, Mapping};
use dardo_text::pattern::{Pattern, group};
use dardo_text::text::{len, prefix};
use dardo_update::REPOSITORY;
use url::Url;

use job::{Job, Steps, acts, span};
use sieve::{HIDDEN, Sieve, small};

pub use setup::Setup;
pub(crate) use sieve::without_names;

/// Who makes the app reads it.
const ENGLISH: Option<Written> = Some(Written::ENGLISH);

/// In characters. It stands in a list with many others.
const TITLE: usize = 90;
/// Of each text, and of one in a page that would get too long.
const WHOLE: usize = 400;
const LEAST: usize = 50;
/// Of the lines of what was done. What is older and went well is summed up.
const MOST: usize = 20;
/// Of the texts that were written into apps.
const LAST: usize = 10;
/// There are no more at a time.
const CARDS: usize = 2;

/// Whoever is not signed in at GitHub gets there first, with the page in this address, written once more. From about
/// 7,000 signs on that one fails, where the page alone may have 8,000.
const SIGN_IN: &str = "https://github.com/login";
const LONGEST: usize = 6000;

/// Up to its sign. A dot within a number ends none, and in Chinese and Japanese
/// there is no space behind it.
static SENTENCE: LazyLock<Pattern> = LazyLock::new(|| Pattern::plain(r".*?(?:[.!?؟।۔](?= )|[。！？])"));
/// French has a space before it, too.
static COLON: LazyLock<Pattern> = LazyLock::new(|| Pattern::plain(" ?[:;] "));

/// It is as it was at the time when they send it.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    what: String,
    /// What they had asked for. `None`: nobody says it without their words.
    wanted: Option<String>,
    /// What they were told of it, when somebody else says what went wrong.
    told: Option<String>,
    /// In the words of a model.
    tried: Vec<String>,
    /// How long it took, and what was done.
    job: Option<(String, Steps)>,
    ended: Option<String>,
}

/// They were told that this did not work.
#[derive(Debug, Clone)]
struct Failure {
    what: String,
    /// In the words that they were told.
    tried: Vec<String>,
    /// A model said it, and may have written a name as one does.
    is_of_a_model: bool,
    /// In seconds since 1970.
    at: f64,
}

/// What is known of what went wrong last.
#[derive(Default)]
pub struct Evidence {
    failure: Option<Failure>,
    /// The last ones with a card, by the words on it: its button is about that
    /// one alone.
    on_cards: VecDeque<(String, Failure)>,
    written: VecDeque<String>,
    /// All that they have told Dardo to keep, and their own words.
    pub told: Vec<String>,
    /// The names of the apps on this Mac.
    pub apps: Vec<String>,
    /// What they say now.
    pub says: Option<String>,
}

impl Evidence {
    /// The agent has written this into an app. Who says why something failed may
    /// repeat it.
    pub fn writes(&mut self, text: &str) {
        self.written.truncate(LAST - 1);
        self.written.push_front(text.to_owned());
    }

    /// They were told on a card that this did not work, and what was tried. `is_of_a_model`: in the words of one.
    pub fn fails(&mut self, what: &str, tried: &[String], is_of_a_model: bool) {
        let failure = self.failure(what, tried, is_of_a_model);
        let says = plain(what);
        self.on_cards.retain(|(words, _)| *words != says);
        self.on_cards.truncate(CARDS - 1);
        self.on_cards.push_front((says, failure.clone()));
        self.failure = Some(failure);
    }

    /// The card of the last one says it in these words, which are for their eyes alone: a report keeps the others.
    pub fn is_shown_as(&mut self, says: &str) {
        if let Some((words, _)) = self.on_cards.front_mut() {
            *words = plain(says);
        }
    }

    /// They were told in a line that passes, which has no button.
    pub fn fails_in_passing(&mut self, what: &str) {
        self.failure = Some(self.failure(what, &[], false));
    }

    /// Without what is known to be theirs now: they may delete that later.
    fn failure(&self, what: &str, tried: &[String], is_of_a_model: bool) -> Failure {
        let sieve = self.sieve();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        Failure {
            what: sieve.of_dardo(what),
            tried: tried.iter().map(|step| sieve.of_dardo(step)).collect(),
            is_of_a_model,
            at: now.as_secs_f64(),
        }
    }

    fn sieve(&self) -> Sieve {
        Sieve::new(self.written.iter().cloned(), &self.told, &self.apps)
    }

    /// They pressed the button of the card that `says` so: "this" is what
    /// stands on it, whatever they were told since.
    pub fn is_on_the_card(&mut self, says: &str) {
        if let Some((_, card)) = self.on_cards.iter().find(|(words, _)| words == says) {
            self.failure = Some(card.clone());
        }
    }

    /// They have deleted it. What was written until then is still hidden, should
    /// the next failure repeat it.
    pub fn forget(&mut self) {
        self.failure = None;
        self.on_cards.clear();
    }

    /// Something they asked for is over. What failed before that is not what they
    /// mean by "this" any more.
    pub fn ends(&mut self, order: &Order) {
        if acts(order) && order.ended != End::Failed {
            self.failure = None;
        }
    }

    /// `orders`: from the last one. `fault`: in the words of a model that they told. Empty: it is what they were told
    /// last, or else what was done last. `None`: nothing failed, and nothing was done.
    pub fn report(&self, orders: &[Order], fault: &Fault) -> Option<Report> {
        let mut sieve = self.sieve();
        let failure = self.failure.as_ref();
        let is_said = !fault.what.is_empty();
        let job = match failure {
            Some(failure) if !is_said => Job::at(orders, failure.at),
            _ => Job::find(orders, &fault.said),
        };
        for order in job.iter().flat_map(Job::orders) {
            sieve.knows(order);
        }
        self.says.iter().for_each(|said| sieve.hears(said));
        let steps = job.as_ref().map(|job| job.steps(&sieve)).unwrap_or_default();

        let words = |failure: &Failure, words: &str| match failure.is_of_a_model {
            true => sieve.of_a_model(words),
            false => words.to_owned(),
        };
        let all = |failure: &Failure| words(failure, &failure.what);
        let said = Some(sieve.in_english(&fault.what)).filter(|what| says_something(what));
        // It says no more than the page when nobody was told anything of it.
        let is_of_it = |failure: &&Failure| {
            job.as_ref()
                .is_none_or(|job| Job::at(orders, failure.at).is_some_and(|told| told.last().at == job.last().at))
        };
        let told = failure.filter(|failure| said.is_some() && is_of_it(failure)).map(all);
        let what = said
            .or_else(|| failure.map(all))
            .or_else(|| Some(from_the_facts(job.as_ref()?, &steps, &sieve)))?;
        let tried = failure.filter(|_| !is_said).map_or_else(Vec::new, |failure| {
            failure.tried.iter().map(|step| words(failure, step)).collect()
        });
        let wanted = Some(sieve.of_what_they_asked(&fault.wanted)).filter(|wanted| says_something(wanted));
        let wanted = wanted.map(|wanted| format!("{}: {wanted}", job.as_ref().map_or("I had asked", who_asked)));
        Some(Report {
            what,
            wanted,
            told,
            tried,
            ended: job.as_ref().and_then(Job::ended).map(String::from),
            job: job.as_ref().map(|job| (how_long(job, &steps), steps)),
        })
    }
}

fn who_asked(job: &Job) -> &'static str {
    match job.orders().next() {
        Some(Order { who: Some(_), .. }) => "Another program had asked",
        Some(Order { by: By::Voice, .. }) => "I had asked, by voice",
        Some(Order { by: By::Typed, .. }) => "I had asked, in writing",
        _ => "I had asked",
    }
}

/// It stands above the steps.
fn how_long(job: &Job, steps: &Steps) -> String {
    let requests = match job.orders().count() {
        1 => String::new(),
        all => format!(", over {all} requests that went on from one another"),
    };
    match steps.count() {
        0 => format!("It did nothing in an app, and took {}{requests}.", span(job.took())),
        _ => format!("What it did, in {}{requests}:", span(job.took())),
    }
}

/// What went wrong, when nobody has said it.
fn from_the_facts(job: &Job, steps: &Steps, sieve: &Sieve) -> String {
    // What it asked them is about their things.
    let why = job.last().why.as_ref().filter(|_| job.last().ended == End::Failed);
    let why = why.map(|why| sieve.of_a_model(why)).filter(|why| says_something(why));
    let stopped = || {
        job.last()
            .ended
            .is_stop()
            .then(|| format!("I stopped it after {}", span(job.took())))
    };
    let asked = || match steps.asked() {
        0 => None,
        1 => Some("It asked me first, and did not do what I wanted".into()),
        often => Some(format!("It asked me {often} times, and did not do what I wanted")),
    };
    let what = why.or_else(|| steps.failed()).or_else(stopped).or_else(asked);
    what.unwrap_or_else(|| "It did not do what I asked".into())
}

/// More than the marks of what is hidden.
fn says_something(words: &str) -> bool {
    small(&words.replace(HIDDEN, "")).len() > 1
}

impl Report {
    /// The page where it is written, to be read and sent. `setup`: see [`Setup::lines`].
    pub fn page(&self, setup: &[String]) -> String {
        let (nothing, mut steps) = (
            Steps::default(),
            self.job.as_ref().map(|(_, steps)| steps.clone()).unwrap_or_default(),
        );
        while steps.count() > MOST && (steps.sums(true) || steps.sums(false)) {}
        // In some languages each letter takes the room of fifteen.
        let mut most = WHOLE;
        while most > LEAST && room(&self.address(&nothing, setup, most)) > LONGEST * 2 / 3 {
            most /= 2;
        }
        loop {
            let page = self.address(&steps, setup, most);
            if room(&page) <= LONGEST || most <= 1 {
                return page;
            }
            if !steps.shorten() {
                most /= 2;
            }
        }
    }

    /// `most`: of each text, in characters.
    fn address(&self, steps: &Steps, setup: &[String], most: usize) -> String {
        let title = title(&self.what);
        let text = self.lines(&title, steps, setup, most).join("\n");
        let new = [("title", &*title), ("body", &text)];
        let page = Url::parse_with_params(&format!("{REPOSITORY}/issues/new"), new);
        page.expect("the address of the repository is one").into()
    }

    /// Below the title, what matters most first.
    fn lines(&self, title: &str, steps: &Steps, setup: &[String], most: usize) -> Vec<String> {
        let mut parts: Vec<Vec<String>> = vec![];
        parts.extend((title != self.what).then(|| vec![cut(&self.what, most)]));
        // Whoever has only pressed a button can write it there, and nobody else sees that they could.
        let ask = "<!-- What had you asked for? Write it here, if everybody may read it. -->";
        parts.extend(match (&self.wanted, &self.job) {
            (Some(wanted), _) => Some(vec![cut(wanted, most)]),
            (None, Some(_)) => Some(vec![ask.into()]),
            (None, None) => None,
        });
        parts.extend(
            self.told
                .as_ref()
                .map(|told| vec![format!("It told me: {}", cut(told, most))]),
        );
        if !self.tried.is_empty() {
            let tried = self.tried.iter().take(MOST / 4).enumerate();
            let tried = tried.map(|(n, step)| format!("{}. {}", n + 1, cut(step, most)));
            parts.push(
                [String::from("What it tried, in its words:")]
                    .into_iter()
                    .chain(tried)
                    .collect(),
            );
        }
        if let Some((how_long, _)) = &self.job {
            parts.push([how_long.clone()].into_iter().chain(steps.lines()).collect());
        }
        parts.extend(self.ended.as_ref().map(|ended| vec![ended.clone()]));
        parts.push(setup.to_vec());
        parts.join(&String::new())
    }
}

/// In the longest address that has this page in it.
fn room(page: &str) -> usize {
    Url::parse_with_params(SIGN_IN, [("return_to", page)]).map_or(usize::MAX, |sign_in| sign_in.as_str().len())
}

/// Of their screen, in points, and of the last picture that came of it, in
/// pixels: what goes wrong with a picture does so at some sizes only. `screens`: so
/// many are there. `picture`: none has ever come without it.
pub fn sizes(screen: Option<Display>, screens: usize, picture: Option<Mapping>) -> String {
    let screen = match screen {
        Some(Display { area, scale, .. }) => format!("Screen {} x {} at {scale}x", area.w, area.h),
        None => "No screen".into(),
    };
    let others = if screens > 1 {
        format!(", one of {screens}")
    } else {
        String::new()
    };
    let picture = match picture {
        Some(Mapping { width, height, .. }) => format!("picture {width} x {height}"),
        None => "no picture yet".into(),
    };
    format!("{screen}{others}, {picture}")
}

/// All of it where that is short, or else its first sentence, or what that says
/// before a ":".
fn title(what: &str) -> String {
    /// In characters. "Not verified" and "Lo siento." say nothing alone.
    const SAYS_ENOUGH: usize = 13;

    if len(what) <= TITLE {
        return what.into();
    }
    let sentence = SENTENCE.at_start(what).map_or(what, |found| group(&found, 0));
    let can_be_one = |words: &&str| (SAYS_ENOUGH..=TITLE).contains(&len(words));
    let short = [sentence, COLON.split(sentence)[0]].into_iter().find(can_be_one);
    short.map_or_else(|| cut(what, TITLE), str::to_owned)
}

/// After the last word that leaves room for the "…".
fn cut(what: &str, most: usize) -> String {
    if len(what) <= most {
        return what.into();
    }
    let words = what.match_indices(' ').map(|(end, _)| &what[..end]);
    let words = words.map(|words| words.trim_end_matches([',', ';', ':', '-', '.']));
    let last = words.take_while(|words| len(words) < most).last();
    format!("{}…", last.unwrap_or(prefix(what, most - 1)))
}

#[cfg(test)]
mod tests;

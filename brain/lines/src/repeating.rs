//! What a line says of the things that Dardo does again and again, or once something is over:
//! `every 600 look "…" until "…"`, `watch download`, `repeat r_1 stop`.

use std::fmt::{self, Display, Formatter};

use dardo_protocol::brain::RepeatKind;
use dardo_protocol::ends::WorkKind;
use dardo_text::text::{len, squash, strip};
use serde::{Deserialize, Serialize};

use crate::quotes::{CUT_OFF, quote, quoted_end, unquote};

/// Of what is to be done, in characters, and of anything else that a line says of it.
const MAX_JOB: usize = 500;
const MAX_WORDS: usize = 160;
/// "See whether she has answered, and if not, ask her": written as a look, nothing would go out.
const ONLY_LOOKS: &str =
    "look sends nothing: write do to send it each time until that is so, or then to send it once it is";
const ONLY_WATCHES: &str =
    "watch only tells the user. Write what goes out as what follows: then \"Tell Ada that it is over\"";
/// Whoever is asked about a message has to hear all of it.
const NEEDS_ALL: &str = "a message needs all three: to \"NAME\" by \"APP\" saying \"WORDS\", or about \"WHAT\" in place of \
                         saying when its words are others each time";
/// What a `watch` can go on with.
const AFTER_WATCH: &[&str] = &["until", "then", "as", "in", "of", "to"];
/// In seconds, for `watch`.
const LOOKS_EVERY: u32 = 600;
/// All of them, in place of the id of one.
pub const ALL: &str = "all";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Repeating {
    Begins(Box<Every>),
    /// One that goes on, by the id that the model was told, or [`ALL`].
    Changes {
        id: String,
        to: Change,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Every {
    pub seconds: u32,
    pub kind: RepeatKind,
    /// What is looked at, done or said each time, in the language of the user: "See whether Ada has written".
    pub what: String,
    /// The same in a word or two, for the menu bar: "Looking".
    pub short: Option<String>,
    /// What is looked for: "Ada has written". Once that is so it ends, unless they want it `always`.
    pub is: Option<String>,
    pub always: bool,
    /// What is to be done once it is so. Without it the user is told.
    pub then: Option<String>,
    pub until: Option<Until>,
    /// The app that it is about.
    pub app: Option<String>,
    /// The message that goes out by it. This is no yes to it: only the user gives one.
    pub sends: Option<Message>,
    /// Only of `watch`: what it waits for is one of these.
    pub work: Option<WorkKind>,
    /// Only of `watch`: some words of its name, or its number in the list that
    /// the user was shown.
    pub of: Option<String>,
}

impl Every {
    fn new(seconds: u32, kind: RepeatKind, what: String) -> Every {
        Every {
            seconds,
            kind,
            what,
            short: None,
            is: None,
            always: false,
            then: None,
            until: None,
            app: None,
            sends: None,
            work: None,
            of: None,
        }
    }
}

/// A message that goes out again and again: who gets it, in which app, and what it says.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// A person or a group, by the name that the app shows for it.
    pub to: String,
    pub app: String,
    pub words: Words,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Words {
    /// The same each time, word for word.
    Same(String),
    /// Others each time, and what they are about: "today's sales".
    New(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Until {
    /// The next time that the clock on the wall says so.
    Clock {
        hour: u8,
        minute: u8,
    },
    Times(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Once at once, and then as before.
    Now,
    Stop,
    /// In seconds.
    Every(u32),
    Until(Until),
    /// Until that is so.
    UntilSo(String),
    /// Until they stop it.
    Always,
}

/// What is left of a line, from which one thing after another is taken.
struct Rest<'a>(&'a str);

impl<'a> Rest<'a> {
    fn word(&mut self) -> &'a str {
        let (word, rest) = self.0.split_once(char::is_whitespace).unwrap_or((self.0, ""));
        self.0 = strip(rest);
        word
    }

    fn is_text(&self) -> bool {
        self.0.starts_with(['"', '\''])
    }

    /// The text in quotes that comes after `what`.
    fn text(&mut self, what: &str, most: usize) -> Result<String, String> {
        if !self.is_text() {
            return Err(format!("{what} needs quoted text"));
        }
        let (text, rest) = self.0.split_at(quoted_end(self.0).ok_or(CUT_OFF)?);
        self.0 = strip(rest);
        let text = squash(&unquote(text));
        match len(&text) {
            0 => Err(format!("{what} needs quoted text")),
            long if long > most => Err(format!("{what} takes at most {most} characters")),
            _ => Ok(text),
        }
    }

    /// `600`, `10m`, `10 min` or `2h`, in seconds.
    fn span(&mut self) -> Result<u32, String> {
        let word = self.word();
        let digits = word.trim_end_matches(char::is_alphabetic);
        let mut unit = in_seconds(&word[digits.len()..]);
        if digits.len() == word.len() {
            let next = self.0.split(char::is_whitespace).next().and_then(in_seconds);
            unit = Some(next.unwrap_or(1));
            if next.is_some() {
                self.word();
            }
        }
        let seconds = digits
            .parse()
            .ok()
            .zip(unit)
            .and_then(|(number, unit): (u32, u32)| number.checked_mul(unit));
        seconds.ok_or_else(|| "every needs a number of seconds: every 600".into())
    }

    fn until(&mut self) -> Result<Until, String> {
        let clock = self.word().split_once(':').and_then(|(hour, minute)| {
            let (hour, minute) = (hour.parse().ok()?, minute.parse().ok()?);
            (hour < 24 && minute < 60).then_some(Until::Clock { hour, minute })
        });
        clock.ok_or_else(|| "until needs quoted text or a time: until 22:00".into())
    }

    fn times(&mut self) -> Result<Until, String> {
        let times = self.word().parse().ok().filter(|times| *times > 0);
        times.map(Until::Times).ok_or_else(|| "times needs a number".into())
    }
}

fn in_seconds(unit: &str) -> Option<u32> {
    match &*unit.to_ascii_lowercase() {
        "s" | "sec" | "secs" | "second" | "seconds" => Some(1),
        "m" | "min" | "mins" | "minute" | "minutes" => Some(60),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some(60 * 60),
        "d" | "day" | "days" => Some(24 * 60 * 60),
        _ => None,
    }
}

/// `r_1 stop` and `all stop` are about one or all of them, and "after me" is about nothing.
pub(crate) fn is_of_one(rest: &str) -> bool {
    let id = strip(rest).split(char::is_whitespace).next().unwrap_or_default();
    id == ALL || id.starts_with("r_")
}

/// `every` and what comes after it.
pub(crate) fn every(rest: &str) -> Result<Repeating, String> {
    let mut rest = Rest(strip(rest));
    let seconds = rest.span()?;
    let kind = match rest.word() {
        "look" => RepeatKind::Looks,
        "do" => RepeatKind::Does,
        "tell" => RepeatKind::Tells,
        _ => return Err("every SECONDS needs look|do|tell \"what\"".into()),
    };
    let every = Every::new(seconds, kind, rest.text(name(kind), MAX_JOB)?);
    more(every, rest)
}

/// What comes after that says until when, and what follows. It is the same for all of them.
fn more(mut every: Every, mut rest: Rest<'_>) -> Result<Repeating, String> {
    let kind = every.kind;
    let watches = kind == RepeatKind::Watches;
    let (mut to, mut by, mut words) = (None, None, None);
    while !rest.0.is_empty() {
        match rest.word() {
            word @ ("until" | "as") if watches => {
                rest.text(word, MAX_WORDS)?;
            }
            "until" if rest.is_text() => every.is = Some(rest.text("until", MAX_WORDS)?),
            "until" => every.until = Some(rest.until()?),
            "times" if !watches => every.until = Some(rest.times()?),
            "always" if !watches => every.always = true,
            "of" if watches => every.of = Some(rest.text("of", MAX_WORDS)?),
            "then" => every.then = Some(rest.text("then", MAX_JOB)?),
            "as" => every.short = Some(rest.text("as", MAX_WORDS)?),
            "in" => every.app = Some(rest.text("in", MAX_WORDS)?),
            "to" => to = Some(rest.text("to", MAX_WORDS)?),
            "by" => by = Some(rest.text("by", MAX_WORDS)?),
            "saying" => words = Some(Words::Same(rest.text("saying", MAX_JOB)?)),
            "about" => words = Some(Words::New(rest.text("about", MAX_WORDS)?)),
            other => {
                let takes = match watches {
                    true => "watch takes then|in|of|to|by|saying|about",
                    false => "every takes until|times|then|always|as|in|to|by|saying|about",
                };
                return Err(format!("{takes}, not {other}"));
            }
        }
    }
    every.sends = match (to, by, words) {
        (None, None, None) => None,
        (Some(to), by, Some(words)) => {
            let app = by.or_else(|| every.app.clone()).ok_or(NEEDS_ALL)?;
            Some(Message { to, app, words })
        }
        _ => return Err(NEEDS_ALL.into()),
    };
    match (kind, &every.is, &every.then, &every.sends) {
        (RepeatKind::Watches, _, None, Some(_)) => Err(ONLY_WATCHES.into()),
        (RepeatKind::Watches, ..) => Ok(Repeating::Begins(Box::new(every))),
        (RepeatKind::Looks, None, ..) => Err("look needs what is so then: until \"she has written\"".into()),
        (RepeatKind::Looks, _, None, Some(_)) => Err(ONLY_LOOKS.into()),
        (RepeatKind::Tells, Some(_), ..) => Err("tell looks at nothing: until 22:00 or times 5".into()),
        (RepeatKind::Tells, .., Some(_)) => Err("tell is for the user alone: what goes to others is a do".into()),
        (_, None, Some(_), _) => Err("then needs what has to be so: until \"she has written\"".into()),
        _ => Ok(Repeating::Begins(Box::new(every))),
    }
}

/// "watch", "watch download" and "watch in \"Chrome\"" are lines, and "watch the film until the end" is none. After a kind
/// nobody means words: whoever writes them wrong hears what is missing.
pub(crate) fn is_watch(rest: &str) -> bool {
    let (work, mut rest) = after_work(rest);
    let is_whole = rest.0.is_empty() || rest.is_text();
    is_whole || AFTER_WATCH.contains(&rest.word()) && (work.is_some() || rest.is_text())
}

/// The kind that a `watch` says first, or `None`, and the rest.
fn after_work(rest: &str) -> (Option<WorkKind>, Rest<'_>) {
    let mut rest = Rest(strip(rest));
    let work = work(Rest(rest.0).word());
    if work.is_some() {
        rest.word();
    }
    (work, rest)
}

fn work(word: &str) -> Option<WorkKind> {
    match word {
        "download" => Some(WorkKind::Download),
        "command" => Some(WorkKind::Command),
        _ => None,
    }
}

/// `watch` and what comes after it: until something that is at work is over.
/// Where the computer cannot tell, somebody looks every [`LOOKS_EVERY`].
pub(crate) fn watch(rest: &str) -> Result<Repeating, String> {
    let (work, mut rest) = after_work(rest);
    // As an `every` begins. But what they read of it is Dardo's to say, who knows what it waits for.
    if rest.is_text() {
        rest.text("watch", MAX_JOB)?;
    }
    let watch = Every::new(LOOKS_EVERY, RepeatKind::Watches, String::new());
    more(Every { work, ..watch }, rest)
}

/// `repeat` and what comes after it.
pub(crate) fn changes(rest: &str) -> Result<Repeating, String> {
    let mut rest = Rest(strip(rest));
    let id = rest.word().to_owned();
    let to = match rest.word() {
        "now" => Change::Now,
        "stop" => Change::Stop,
        "always" => Change::Always,
        "every" => Change::Every(rest.span()?),
        "until" if rest.is_text() => Change::UntilSo(rest.text("until", MAX_WORDS)?),
        "until" => Change::Until(rest.until()?),
        "times" => Change::Until(rest.times()?),
        _ => return Err("repeat ID needs now|stop|every SECONDS|until 22:00|times N|always".into()),
    };
    match rest.0.is_empty() {
        true => Ok(Repeating::Changes { id, to }),
        false => Err(format!("repeat ID takes one change, not also {}", rest.0)),
    }
}

fn name(kind: RepeatKind) -> &'static str {
    match kind {
        RepeatKind::Looks => "look",
        RepeatKind::Does => "do",
        RepeatKind::Tells => "tell",
        RepeatKind::Watches => "watch",
    }
}

impl Repeating {
    /// Whoever carries it out may have to ask the user: about a message, or about what changes of one.
    pub fn may_ask(&self) -> bool {
        match self {
            Repeating::Begins(every) => every.sends.is_some(),
            Repeating::Changes { to, .. } => *to != Change::Stop,
        }
    }
}

impl Display for Repeating {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Repeating::Begins(every) => every.fmt(f),
            Repeating::Changes { id, to } => write!(f, "repeat {id} {to}"),
        }
    }
}

impl Display for Every {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match (self.kind, self.work) {
            (RepeatKind::Watches, None) => write!(f, "watch")?,
            (RepeatKind::Watches, Some(WorkKind::Download)) => write!(f, "watch download")?,
            (RepeatKind::Watches, Some(_)) => write!(f, "watch command")?,
            (kind, _) => write!(f, "every {} {} {}", self.seconds, name(kind), quote(&self.what))?,
        }
        let words = [
            ("until", &self.is),
            ("then", &self.then),
            ("as", &self.short),
            ("in", &self.app),
            ("of", &self.of),
        ];
        for (before, words) in words {
            if let Some(words) = words {
                write!(f, " {before} {}", quote(words))?;
            }
        }
        if let Some(message) = &self.sends {
            write!(f, " {message}")?;
        }
        if let Some(until) = self.until {
            write!(f, " {until}")?;
        }
        if self.always { write!(f, " always") } else { Ok(()) }
    }
}

impl Display for Message {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Message { to, app, words } = self;
        write!(f, "to {} by {} {words}", quote(to), quote(app))
    }
}

impl Display for Words {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Words::Same(words) => write!(f, "saying {}", quote(words)),
            Words::New(what) => write!(f, "about {}", quote(what)),
        }
    }
}

impl Display for Until {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Until::Clock { hour, minute } => write!(f, "until {hour}:{minute:02}"),
            Until::Times(times) => write!(f, "times {times}"),
        }
    }
}

impl Display for Change {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Change::Now => write!(f, "now"),
            Change::Stop => write!(f, "stop"),
            Change::Every(seconds) => write!(f, "every {seconds}"),
            Change::Until(until) => until.fmt(f),
            Change::UntilSo(is) => write!(f, "until {}", quote(is)),
            Change::Always => write!(f, "always"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::line;
    use crate::{Command, Grammar, Rejected, Verb};

    fn reads(text: &str) -> Option<Result<Command, Rejected>> {
        Grammar::default().read(text)
    }

    fn begins(text: &str) -> Every {
        match line(text).verb {
            Verb::Repeat(Repeating::Begins(every)) => *every,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn a_line_says_all_of_it_and_comes_back_as_it_was() {
        for text in [
            r#"every 600 look "See whether Ada has written" until "Ada has written""#,
            r#"every 30 look "See how much is used" until "It is 99 % or more" then "Change the account" as "Looking" in "Terminal""#,
            r#"every 600 look "See whether Ada has written" until "Ada has written" always"#,
            r#"every 60 look "See whether it is there" until "It is there" until 22:05"#,
            r#"every 3600 do "Reload the page""#,
            r#"every 60 do "Reload the page" until "There are tickets" times 20"#,
            r#"every 3000 tell "Get up and walk a little" until 9:00"#,
            r#"every 600 do "Ask Ada how it is going" until "Ada has answered" to "Ada" by "WhatsApp" saying "How is it going?""#,
            r#"every 3600 do "Send Ana today's sales" to "Ana" by "Slack" about "today's sales" until 22:00"#,
            r#"every 60 look "See whether it is there" until "It is there" then "Tell Ana" in "Safari" to "Ana" by "Mail" saying "It is there""#,
            "watch",
            r#"watch download in "Chrome""#,
            r#"watch command then "Open the report" in "Terminal" of "cargo test""#,
            r#"watch then "Tell Ada" to "Ada" by "Mail" saying "It is there""#,
            "repeat r_1 now",
            "repeat r_1 stop",
            "repeat all stop",
            "repeat r_2 every 300",
            "repeat r_2 until 22:00",
            r#"repeat r_2 until "Ada has written""#,
            "repeat r_2 times 3",
            "repeat r_2 always",
        ] {
            assert_eq!(line(text).verb.to_string(), text);
        }
    }

    #[test]
    fn a_time_can_have_its_unit() {
        for (said, seconds) in [
            ("45", 45),
            ("45s", 45),
            ("10m", 600),
            ("10 min", 600),
            ("90 minutes", 5400),
            ("2h", 7200),
            ("1 hour", 3600),
            ("1 day", 86_400),
        ] {
            assert_eq!(begins(&format!("every {said} do \"it\"")).seconds, seconds, "{said}");
        }
    }

    #[test]
    fn what_cannot_be_read_says_what_is_missing() {
        for (text, why) in [
            ("every 600", "look|do|tell"),
            ("every 600 watch \"it\"", "look|do|tell"),
            ("every 600 look", "quoted text"),
            ("every 600 look \"it", "unterminated"),
            ("every 600 look \"it\"", "until"),
            ("every 600 tell \"it\" until \"it is so\"", "looks at nothing"),
            ("every 600 do \"it\" then \"that\"", "has to be so"),
            ("every 600 do \"it\" until 24:00", "until 22:00"),
            ("every 600 do \"it\" times 0", "number"),
            ("every 600 do \"it\" quickly", "quickly"),
            ("every 99999999999 do \"it\"", "number of seconds"),
            ("every 9999999h do \"it\"", "number of seconds"),
            // Nobody reads it as an answer.
            ("watch download in Chrome", "quoted text"),
            ("watch command until it stops", "quoted text"),
            ("watch download \"it\" until", "quoted text"),
            ("watch until \"it is so\" always", "always"),
            ("watch \"it\" until 22:00", "quoted text"),
            ("watch \"it\" until \"it is so\" to \"Ada\"", "all three"),
            (
                "watch \"it\" until \"it is so\" to \"Ada\" by \"Mail\" saying \"Hi\"",
                "as what follows",
            ),
            ("repeat r_1", "now|stop"),
            ("repeat r_1 now stop", "one change"),
            // Half of a message is none that anybody can say yes to.
            ("every 600 do \"it\" to \"Ada\"", "all three"),
            ("every 600 do \"it\" to \"Ada\" by \"Mail\"", "all three"),
            ("every 600 do \"it\" to \"Ada\" saying \"Hello\"", "all three"),
            ("every 600 do \"it\" by \"Mail\" saying \"Hello\"", "all three"),
            ("every 600 do \"it\" to \"Ada\" by \"Mail\" saying \"\"", "quoted text"),
            (
                "every 600 look \"it\" until \"it is so\" to \"Ada\" by \"Mail\" saying \"Hello\"",
                "sends nothing",
            ),
            (
                "every 600 tell \"it\" to \"Ada\" by \"Mail\" saying \"Hello\"",
                "for the user alone",
            ),
        ] {
            let said = reads(text).expect("a line").expect_err(text).reason;
            assert!(said.contains(why), "{text}: {said}");
        }
    }

    /// Some write it as they write an `every`. But what they read while it waits, and at its end, is no model's to say.
    #[test]
    fn a_wait_has_no_words_of_its_own() {
        for kind in ["watch", "watch download", "watch command"] {
            let bare = begins(&format!("{kind} in \"Chrome\""));
            let more = begins(&format!(
                "{kind} \"It is here\" until \"It is here\" as \"Hope\" in \"Chrome\""
            ));
            assert_eq!(more, bare);
            assert_eq!((&*bare.what, bare.is), ("", None));
        }
    }

    /// The app that it is about is the one that it is sent with, unless the line says another.
    #[test]
    fn a_message_goes_by_the_app_that_it_is_about() {
        let app = |text: &str| begins(text).sends.unwrap().app;
        let job = "every 600 do \"Ask Ada\" to \"Ada\" saying \"How is it going?\" in \"WhatsApp\"";
        assert_eq!(app(job), "WhatsApp");
        assert_eq!(app(&format!("{job} by \"Mail\"")), "Mail");
    }

    #[test]
    fn words_that_only_begin_so_are_no_line() {
        for text in [
            "every time you click there",
            "Every 10 minutes it is loaded again",
            "repeat after me",
            "watch the film",
            "watch download speeds",
            "watch until the end",
            "watch in silence",
            "Watch \"The Third Man\"",
            "Watch",
            "Repeat r_1 now",
        ] {
            assert!(reads(text).is_none(), "{text}");
        }
    }
}

//! What the user was asked about the lines of an order. A question is there from the moment they read it: whoever asks can
//! be gone before they answer.

use std::mem::take;

use dardo_data::question;
use dardo_gate::{Ask, Effect, Reply};
use dardo_lines::verb_of;
use dardo_protocol::brain::{Answer, Asks, Question};

/// Somebody waits for the user.
pub struct Asking<'a> {
    /// What it is about.
    line: &'a str,
    /// It is not as somebody wrote it: the next one with this verb is meant.
    is_next: bool,
    how: Asks,
    /// Why they are asked.
    rule: &'a str,
    does: Vec<String>,
    /// They read this.
    pub says: &'a str,
    /// It is in the words of a model, or names somebody without a mark.
    hides: bool,
}

impl<'a> Asking<'a> {
    /// `line`: as it was written.
    pub fn of_the_gate(line: &'a str, ask: &'a Ask) -> Asking<'a> {
        let mut does = ask.does.clone();
        // Whoever waits for "yes, pay" may only have a score that says so.
        if ask.pays.is_some() {
            does.insert(Effect::Pays);
        }
        Asking {
            line,
            is_next: false,
            how: if ask.by_itself { Asks::Tells } else { Asks::First },
            rule: &ask.reason,
            does: Effect::names(&does),
            says: &ask.summary,
            hides: false,
        }
    }

    /// For what no line of the gate does.
    pub fn first(line: &'a str, rule: &'a str, says: &'a str) -> Asking<'a> {
        Asking {
            line,
            is_next: true,
            how: Asks::First,
            rule,
            does: vec![],
            says,
            hides: false,
        }
    }

    /// One yes to more than one message.
    pub fn messages(line: &'a str, says: &'a str) -> Asking<'a> {
        Asking {
            does: Effect::names(&[Effect::Sends].into()),
            hides: true,
            ..Asking::first(line, "one yes to more than one message", says)
        }
    }

    /// Only they can do `what`.
    pub fn theirs(what: &'a str) -> Asking<'a> {
        Asking {
            how: Asks::Leaves,
            hides: true,
            ..Asking::first("theirs", "only they can do it", what)
        }
    }

    pub fn is_theirs(&self) -> bool {
        self.how == Asks::Leaves
    }
}

struct Asked {
    line: String,
    is_next: bool,
    question: Question,
    /// They have it before them since then.
    since: Option<f64>,
}

impl Asked {
    fn is_about(&self, line: &str) -> bool {
        self.line == line || self.is_next && verb_of(&self.line) == verb_of(line)
    }
}

/// Those whose line is not over yet.
#[derive(Default)]
pub struct Questions(Vec<Asked>);

impl Questions {
    /// Only one is before them at a time.
    pub fn asks(&mut self, asking: Asking, now: f64) {
        self.answered(None, now);
        let says = if asking.hides { "" } else { asking.says };
        self.0.push(Asked {
            line: asking.line.into(),
            is_next: asking.is_next,
            question: question(asking.line, asking.how, asking.rule, asking.does, says),
            since: Some(now),
        });
    }

    /// This line is not run after all. When they were just asked about it, that is over: they said something else
    /// instead, or it is nobody's question any more.
    pub fn dropped(&mut self, line: &str, why: &str, now: f64) {
        let mut asked = self.0.iter().filter(|asked| asked.since.is_some());
        if asked.any(|asked| asked.is_about(line)) {
            let instead = why.ends_with("said something else");
            self.answered(instead.then(|| Reply::Else(String::new())).as_ref(), now);
        }
    }

    /// `None`: nobody waits for their answer any more. So long somebody did.
    pub fn answered(&mut self, reply: Option<&Reply>, now: f64) -> Option<f64> {
        let asked = self.0.iter_mut().find(|asked| asked.since.is_some())?;
        let took = now - asked.since.take()?;
        asked.question.answer = reply.map_or(Answer::Gone, said);
        asked.question.took_ms = (took * 1000.0).round().max(0.0) as i64;
        Some(took)
    }

    /// Those about this line, which is over.
    pub fn about(&mut self, line: &str) -> Vec<Question> {
        let its = self
            .0
            .extract_if(.., |asked| asked.since.is_none() && asked.is_about(line));
        its.map(|asked| asked.question).collect()
    }

    /// The others, each with its line: that never came.
    pub fn left(&mut self, now: f64) -> Vec<(String, Question)> {
        self.answered(None, now);
        let left = take(&mut self.0).into_iter();
        left.map(|asked| (asked.line, asked.question)).collect()
    }
}

fn said(reply: &Reply) -> Answer {
    match reply {
        Reply::Yes => Answer::Yes,
        Reply::YesToAll(_) => Answer::YesToAll,
        Reply::No => Answer::No,
        Reply::Else(_) => Answer::Else,
        Reply::Nothing => Answer::Nothing,
        Reply::Gone | Reply::Unasked(_) => Answer::Gone,
    }
}

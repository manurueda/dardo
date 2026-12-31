//! One reply of the model, and what came of it so far. Its commands run while it
//! is still writing the rest.

use std::cell::RefCell;
use std::rc::Rc;

use dardo_kernel::{Frame, ModelError, StreamTiming};
use dardo_lines::quote;
use dardo_planner::Came;
use futures_util::StreamExt;
use futures_util::stream::{LocalBoxStream, iter};
use tokio::sync::SetOnce;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::command::{Command, Doer, Outcome};
use crate::eyes::{Act, Eyes};
use crate::failure::Failure;
use crate::line::{Line, Lines};
use crate::plan::End;
use crate::tools::{AFTER_A_FAILURE, Tools};

/// Commands of one reply. A long form needs fewer.
pub const MAX_COMMANDS: usize = 40;
/// Of a command that began and of which nothing more was heard.
pub const BROKEN_OFF: &str = "broken off: it may be done, or a part of it";
/// Of one that points at what may be something else by now, or whose keys would go elsewhere.
const CHANGED: &str = "not run: the screen changed after that screenshot. Here it is now.";
/// What the model is told of a reply that was longer than it may be.
pub const TOO_LONG: &str = "[Dardo note] Your reply was too long and broke off there. What you wrote to the user in it \
                            was not shown to them. Go on from there, with less in each reply.";
/// And of one that ended where the connection did.
pub const CUT_OFF: &str = "[Dardo note] The connection was lost, and your reply broke off there. What you wrote to \
                           the user in it was not shown to them.";

#[derive(Debug, Default)]
pub struct Reply {
    pub written: String,
    /// Each command, and what came of it, if anything did yet.
    pub commands: Vec<(String, Option<Outcome>)>,
    /// One of them acts.
    acts: bool,
    /// For the user, each with how many commands stand before it.
    pub words: Vec<(usize, String)>,
    /// Nothing is for the user: what was said was not for the model.
    pub silent: bool,
    /// The commands finish the request, and then it says this.
    pub done: Option<String>,
    /// It goes on with the request no longer.
    pub failed: Option<Failure>,
    /// It wants to see the screen, and was shown it: something that it waits for
    /// is not there yet.
    pub waits: bool,
    /// Why it has no end.
    pub no_end: Option<NoEnd>,
}

/// Why a reply has no end. Its last line does not run then, and the model goes on from there.
#[derive(Debug)]
pub enum NoEnd {
    /// It was longer than it may be.
    TooLong,
    /// The internet went.
    Offline,
    /// It broke off with this error, while there was internet.
    BrokeOff(ModelError),
}

impl NoEnd {
    /// For the model.
    pub fn told(&self) -> &'static str {
        match self {
            NoEnd::TooLong => TOO_LONG,
            NoEnd::Offline | NoEnd::BrokeOff(_) => CUT_OFF,
        }
    }
}

/// Why a reply was not read to its end.
pub enum Halt {
    /// It needs the screen as it is now, after what it did last. The commands
    /// that are left did not run, because of this.
    Look(&'static str, Option<Act>),
    Failed(ModelError),
}

/// What one reply may do.
pub struct Limits<'a> {
    /// The screenshot it is written with.
    pub shown: Option<&'a Rc<Frame>>,
    /// The model has one already that shows the same.
    pub is_known: bool,
    /// It was sent none, and may ask for one.
    pub may_look: bool,
    /// What it points at may have changed since the screenshot.
    pub recheck: bool,
    /// Set once the user has finished talking. Nothing runs or shows before.
    pub sure: &'a SetOnce<()>,
}

impl Reply {
    /// So many commands did, and as the model wrote them, before one that did not.
    pub fn went_well(&self) -> usize {
        let is_so = |it: &Outcome| it.went_well && !it.is_otherwise;
        let went_well = |(_, outcome): &&(String, Option<Outcome>)| outcome.as_ref().is_some_and(is_so);
        self.commands.iter().take_while(went_well).count()
    }

    /// One of its commands did.
    pub fn has_begun(&self) -> bool {
        self.commands.iter().any(|(_, outcome)| outcome.is_some())
    }

    /// One of them did, and is not over.
    pub fn is_acting(&self) -> bool {
        let mut commands = self.commands.iter();
        commands.any(|(line, outcome)| *outcome == Some(Outcome::new(line, false, BROKEN_OFF)))
    }

    /// The last one that began only waited for a yes: that is none.
    pub fn takes_back_the_last(&mut self) {
        let last = self.commands.iter_mut().rfind(|(_, outcome)| outcome.is_some());
        if let Some((_, outcome)) = last {
            *outcome = None;
        }
    }

    /// What came of those that do something on the screen, when there are any.
    pub fn came(&self) -> Option<Came> {
        let came = || self.commands.iter().filter_map(|(_, outcome)| outcome.as_ref()?.came);
        let got_through = came().any(|came| came.is_ok());
        match came().find_map(Result::err) {
            Some(by) if got_through => Some(Came::InPart(by)),
            Some(by) => Some(Came::Not(by)),
            None => got_through.then_some(Came::Through),
        }
    }

    /// It wants to see something that is not there yet, and does nothing else.
    pub fn only_waits(&self) -> bool {
        self.waits && self.commands.is_empty()
    }

    /// Its commands without those that could not run, when it does something with them. To
    /// wait after them is that, too.
    pub fn did(&self) -> Option<String> {
        let is_undone = |outcome: &Option<Outcome>| outcome.as_ref().is_some_and(|it| it.is_undone);
        let did = self.commands.iter().filter(|(_, outcome)| !is_undone(outcome));
        let lines: Vec<&str> = did.map(|(line, _)| line.as_str()).collect();
        ((self.acts || self.waits) && !lines.is_empty()).then(|| lines.join("\n"))
    }

    /// The user hears something, or that it is done.
    pub fn speaks(&self) -> bool {
        !self.silent && (self.is_last() || !self.words.is_empty())
    }

    /// The model thinks that nothing is left to do for the request.
    fn is_last(&self) -> bool {
        self.done.is_some() || self.failed.is_some()
    }

    /// Nothing is left to do for the request.
    pub fn finishes(&self) -> bool {
        self.commands.is_empty() && !self.waits || self.is_last() && self.went_well() == self.commands.len()
    }

    /// It ends with words for the user, and a command before them did not go as it was written.
    pub fn ends_otherwise(&self) -> bool {
        let is_so = |(_, outcome): &(String, Option<Outcome>)| outcome.as_ref().is_some_and(|it| it.is_otherwise);
        let has_words = self.failed.is_some() || self.done.as_ref().is_some_and(|words| !words.is_empty());
        has_words && self.commands.iter().any(is_so)
    }

    /// To the user.
    pub fn says(&self) -> String {
        let done = self.done.iter().filter(|words| self.finishes() && !words.is_empty());
        let words = self.words.iter().map(|(_, words)| words).chain(done);
        words.map(String::as_str).collect::<Vec<_>>().join("\n")
    }
}

/// Also of Chinese and Japanese, and of Arabic.
const QUESTION_MARKS: [char; 3] = ['?', '？', '؟'];

/// The words ask the user something. Before their end, a question in quotes is
/// somebody else's, and a "?" before a letter is a part of a link.
pub fn asks(words: &str) -> bool {
    let is_after_it = |c: char| !c.is_alphanumeric() && !QUESTION_MARKS.contains(&c);
    if words.trim_end_matches(is_after_it).ends_with(QUESTION_MARKS) {
        return true;
    }
    let mut is_quoted = false;
    let next = words.chars().skip(1).map(Some).chain([None]);
    words.chars().zip(next).any(|(c, next)| {
        is_quoted = match c {
            '"' => !is_quoted,
            '«' | '“' => true,
            '»' | '”' => false,
            _ => is_quoted,
        };
        QUESTION_MARKS.contains(&c) && !is_quoted && !next.is_some_and(char::is_alphanumeric)
    })
}

/// The same, where they may end with a message that goes out by itself. That one can be a question, and none to the user:
/// "Every ten minutes I ask her «How is it going?»". `goes_on`: all that goes on, with its messages.
pub fn asks_beside(words: &str, goes_on: &str) -> bool {
    let bare = words.trim_end_matches(|c: char| !c.is_alphanumeric() && !QUESTION_MARKS.contains(&c));
    let is_a_message = |quoted: &str| goes_on.to_lowercase().contains(&quoted.to_lowercase());
    match bare.rsplit_once(['"', '«', '“']) {
        Some((before, quoted)) if quoted.contains(char::is_alphanumeric) && is_a_message(quoted) => asks(before),
        _ => asks(words),
    }
}

/// Read a reply to its end. Its commands go out as soon as each is written.
pub async fn read(
    pieces: LocalBoxStream<'_, Result<String, ModelError>>,
    timing: &StreamTiming,
    limits: &Limits<'_>,
    reply: &RefCell<Reply>,
    tools: &Tools,
    commands: UnboundedSender<Result<Command, String>>,
) -> Result<(), Halt> {
    let mut lines = Lines::default();
    // The last line may have no end.
    let mut pieces = pieces.map(Some).chain(iter([None]));
    while let Some(piece) = pieces.next().await {
        let piece = piece.transpose().map_err(Halt::Failed)?;
        let mut reply = reply.borrow_mut();
        let whole = match &piece {
            Some(piece) => {
                reply.written.push_str(piece);
                lines.feed(piece)
            }
            None => {
                let last = lines.end();
                let is_command = matches!(last, Some(Line::Do(..)));
                // Words alone are an answer, and need no more than what is there.
                let is_cut = timing.truncated.get() && (is_command || !reply.commands.is_empty());
                reply.no_end = is_cut.then_some(NoEnd::TooLong);
                // Nobody knows what it was going to be.
                last.into_iter().filter(|_| !(is_cut && is_command)).collect()
            }
        };
        for line in whole {
            match line {
                Line::Do(line, command) => {
                    dardo_kernel::slow::computes(dardo_kernel::slow::of("compute-line"));
                    reply.commands.push((line, None));
                    reply.acts |= command.as_ref().is_ok_and(Command::acts);
                    let scale = tools.scale();
                    let points = command.as_ref().is_ok_and(|command| !command.points(scale).is_empty());
                    let blind = points && limits.shown.is_none();
                    let command = match command {
                        _ if blind && limits.may_look && reply.commands.len() == 1 => {
                            let why = "not run: you had no screenshot to point in. Here it is.";
                            return Err(Halt::Look(why, None));
                        }
                        _ if blind => Err("not run: you have no screenshot to point in".into()),
                        _ if reply.commands.len() > MAX_COMMANDS => {
                            Err(format!("not run: at most {MAX_COMMANDS} commands in one reply"))
                        }
                        command => command,
                    };
                    // Nobody takes it when the running of commands was halted.
                    let _ = commands.send(command);
                }
                Line::Look if limits.may_look && reply.commands.is_empty() => return Err(Halt::Look("", None)),
                Line::Look => reply.waits = true,
                Line::Silent => reply.silent = true,
                Line::Done(words) => reply.done = Some(words),
                // One of a list of theirs did, and the others go on.
                Line::Failed(Failure { what, tried, .. }) if tools.is_on_the_list(&what) => {
                    let tried = tried.join("; ");
                    let line = format!("failed {} {}", quote(&what), quote(&tried));
                    reply.commands.push((line, None));
                    let _ = commands.send(Ok(Command::Ends(Some(what), End::Failed(tried))));
                }
                Line::Failed(failure) => reply.failed = Some(failure),
                Line::Said(words) => {
                    let after = reply.commands.len();
                    reply.words.push((after, words));
                }
            }
        }
    }
    Ok(())
}

/// Run the commands one after another, once the user has finished talking. From the list they begin before that: then
/// one that nobody can take back is held here, with all behind it, and tried again when they have finished.
pub async fn run(
    mut commands: UnboundedReceiver<Result<Command, String>>,
    limits: &Limits<'_>,
    reply: &RefCell<Reply>,
    eyes: &Eyes,
    mut doer: Doer<'_>,
) -> Result<Option<Act>, Halt> {
    let mut to_recheck = limits.shown.filter(|_| limits.recheck);
    let mut stuck = false;
    let mut n = 0;
    if dardo_kernel::slow::of("whole") > 0 {
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        while let Some(command) = commands.recv().await {
            let _ = sender.send(command);
        }
        commands = receiver;
    }
    while let Some(command) = commands.recv().await {
        dardo_kernel::slow::waits(dardo_kernel::slow::of("wait-line")).await;
        limits.sure.wait().await;
        let acts = !stuck && command.as_ref().is_ok_and(Command::acts);
        let is_theirs = command.as_ref().is_ok_and(Command::is_theirs);
        if is_theirs {
            // They may be quicker than the lines before it.
            to_recheck = limits.shown.filter(|_| limits.recheck);
        }
        let points = command.as_ref().map(|command| doer.points(command)).unwrap_or_default();
        let line = reply.borrow().commands[n].0.clone();
        let outcome = loop {
            if acts {
                // Before the look: a job would go on changing the screen.
                doer.make_room().await;
            }
            if let Some(shown) = to_recheck.filter(|_| !points.is_empty()) {
                // What it opened covers what is in the screenshot.
                if is_theirs || doer.acted.is_some_and(|act| act.opened) {
                    doer.looks().await;
                }
                if eyes.moved(shown, points.clone()).await {
                    return Err(Halt::Look(CHANGED, doer.acted));
                }
                to_recheck = None;
            }
            // A command before this one can have led the pictures elsewhere, as to an app behind the user's windows.
            let shown = limits.shown.filter(|_| !points.is_empty());
            if shown.is_some_and(|shown| eyes.are_elsewhere(shown)) {
                return Err(Halt::Look(CHANGED, doer.acted));
            }
            reply.borrow_mut().commands[n].1 = Some(Outcome::new(&line, false, BROKEN_OFF));
            let outcome = match &command {
                Err(why) => doer.refused(&line, why),
                Ok(command) if stuck && !command.needs_none() => doer.refused(&line, AFTER_A_FAILURE),
                Ok(command) => doer.run(&line, command).await,
            };
            let Some(why) = outcome.waits else {
                break outcome;
            };
            // Nothing of it ran.
            reply.borrow_mut().commands[n].1 = None;
            let is_elsewhere = doer.holds(why).await;
            if is_elsewhere && acts && points.is_empty() {
                return Err(Halt::Look(CHANGED, doer.acted));
            }
            to_recheck = limits.shown;
        };
        if is_theirs {
            // It was their screen until now.
            to_recheck = limits.shown;
        }
        let is_needed = command.as_ref().map_or(true, Command::is_needed);
        stuck |= !outcome.went_well && is_needed;
        reply.borrow_mut().commands[n].1 = Some(outcome);
        n += 1;
    }
    Ok(doer.acted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_has_its_mark_outside_of_quotes() {
        for (words, is_one) in [
            ("Which Marta?", true),
            ("どれですか？", true),
            ("أي واحد؟", true),
            ("On it.\n¿Se lo mando a Marta (la de \"ventas\")?", true),
            ("Shall I write \"Are you coming?\"", true),
            ("**What time** shall I move it to? It is at nine now.", true),
            (
                "I see no tab \"Matilda\". Which one? There are «Audio» and «Podcast».",
                true,
            ),
            ("It is at example.com/?q=flights", false),
            ("Ana asks: «¿Vienes a la reunión?». The field is empty.", false),
            ("\"Shall we eat at two?\" and “How late?” are from Pablo.", false),
            ("", false),
        ] {
            assert_eq!(asks(words), is_one, "{words}");
        }
    }

    #[test]
    fn a_message_that_goes_out_by_itself_asks_them_nothing() {
        let goes_on = "r_1 every 600 s: \"Ask Marta how it is going\" to \"Marta\" by \"Chat\" saying \"¿Cómo vas?\"";
        for (words, is_one) in [
            ("Le he preguntado a **Marta**: «¿Cómo vas?».", false),
            ("Every ten minutes I ask her **\"¿cómo vas?\"**", false),
            ("¿Se lo mando otra vez? Era «¿Cómo vas?»", true),
            ("Shall I write “Are you coming?”", true),
            ("¿Paro lo de Marta?", true),
            ("Shall I stop \"Ask Marta\"?", true),
            ("Sent.", false),
        ] {
            assert_eq!(asks_beside(words, goes_on), is_one, "{words}");
        }
        assert!(asks_beside("Le escribo «¿Cómo vas?»", ""), "nothing goes on");
    }
}

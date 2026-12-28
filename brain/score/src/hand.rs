//! What Claude writes when it works. Asked with their own words it writes what the order says for the pieces in them.
//! With a list it is told in notes of Dardo which steps are its next ones, and then it writes the lines of those. As
//! the real one it knows what came of its lines, so it writes none again that is done.

use std::collections::{BTreeSet, VecDeque};
use std::mem::take;

use dardo_lines::{all_said, quote, verb_of};
use dardo_text::sentences::ENDS;

use crate::order::{COUGHS, DONE, INSTEAD, LOOKS, Order};

/// Their words stand behind these in a question. They are `SAID` in `history.rs` and `ASKS` in `errand.rs` of
/// `brain/live`, which offers them to nobody.
pub const SAID: &str = "[the user said]";
const ASKS: &str = "[the user asks]";
/// Before each message of the user's, when a model that has just begun hears all of the conversation.
const FROM_THEM: &str = "[user]\n";
/// What Dardo says itself, and what the last lines have come to: `history.rs` and `mind.rs` there.
const NOTE: &str = "[Dardo note] ";
const CAME: &str = "[what came of your commands]";
/// Of a line that nobody did, or that something cut off: the screen was another one by then, it was not clear that it
/// is the right one, or Dardo did something else that they typed. Now Claude sees how it is, so it writes again what is
/// not done, with all that stood behind it. They are in `reply.rs` there, in `refusal.rs` of `brain/planner` and in
/// `workplace.rs` of `brain/server`.
const SEES_IT_NOW: [&str; 3] = [
    "(not run: the screen changed after that screenshot",
    "(refused: ",
    "(interrupted",
];
const NOT_RUN: &str = "(not run: ";
/// That is in `tools.rs`. When the one before it failed, the order says what follows.
const BEHIND_IT: &str = "(not run: the one before it did not finish";
/// Dardo cannot say whether these are done. Claude can, with the picture.
const NOBODY_KNOWS: [&str; 2] = ["(broken off", "(interrupted"];
/// It waited for their yes, and they said something else.
const WAITED: &str = "Your last command was waiting for their yes";
/// They went on before anything came of its last answer, and now it hears all of it.
const ONLY_THE_START: &str = "nothing has run for it";
/// There were no words in the sound that stopped it, so it goes on where it was.
const NOISE: &str = "A noise interrupted you; no words were heard";
/// So often in one order, and then it gives up.
const TRIES: usize = 5;
/// They only begin to talk, and it is to look at the screen.
pub const ONLY_LOOKS: &str = "What they say comes next. Reply with exactly: .";

/// What stands before and behind the steps in a note. The words are those of `operator/told.rs`, `in_hand.rs` and
/// `mind.rs` in `brain/live`. A test says which one is no longer the same there.
const FIRST: [&str; 2] = [
    "Do only this part now, to its end: \"",
    "\". What sends, pays, deletes or closes something waits",
];
const NEXT: [&str; 2] = [". Your next part: \"", "\""];
const ADDS: [&str; 3] = [", and add to \"", "\": \"", "\""];
const THEY_WANT: [&str; 3] = [". Instead of \"", "\" they want: \"", "\""];
const SEVERAL: [&str; 2] = [
    "in this order, all in one reply: ",
    "After the last command of a part cross it off by its number: tick ",
];
const OPEN: [&str; 2] = ["Still on the list: ", ". Cross off by its number what is done"];
const ALL_OF_IT: &str = "All that they said is yours now: do what of it is not done yet.";
const IS_BACK: &str = "\" is not wanted any more, and Dardo has put ";
const RUNS: [&str; 2] = [
    "The first line of your reply is written and runs already: ",
    ". Write what comes after it.",
];
const IS_DONE: &str = "That is done: ";
/// It is to do both then: what is left, and what they say now.
const INTERRUPTED: &str = "Those words interrupted what you were doing.";
const TALK: &str = "They are still talking";
const FINISHED: &str = "They have finished";
/// Before a step that is a question to it.
const QUESTIONS: [&str; 2] = ["answer them: ", "find out: "];

type Steps = Vec<(Option<u32>, String)>;

/// What a note says, as far as it changes what Claude writes.
#[derive(Debug, Clone, PartialEq)]
enum Note {
    /// These steps are to be done now, in this order. One with a number is crossed off by it.
    Now(Steps),
    /// Claude has ended without a word about these.
    AreOpen(Steps),
    /// The step that it has, and what comes to that.
    Adds(String, String),
    /// All that they have said, but for what is done already.
    AllOfIt,
    /// They do not want that step any more, and what was done for it is as before.
    IsBack(String),
    /// Dardo does this line itself while Claude thinks. It counts as the first one of the answer.
    Runs(String),
    /// Dardo has done this line without a question.
    IsDone(String),
}

/// What Claude knows of an order. Each conversation has its own.
#[derive(Default)]
pub struct Hand {
    /// Which one it is of all that were played.
    order: usize,
    /// The pieces that it has heard.
    heard: BTreeSet<usize>,
    /// Those of them that it had not heard before it was asked this.
    news: Vec<usize>,
    missed: Vec<String>,
    /// The steps that it was told to do.
    steps: Vec<Step>,
    /// The answer that is being read.
    now: VecDeque<Line>,
    /// What comes after it, once it has seen what that came to.
    rest: VecDeque<VecDeque<Line>>,
    /// What somebody has read of its last answer, but for the words at its end.
    wrote: Vec<Line>,
    /// All that is done and has not gone back.
    done: Vec<Line>,
    /// All that the Mac has done for this order, whether Claude has heard of it or not.
    seen: Vec<String>,
    /// What it has to write once more: nobody tried it, or read it.
    again: Vec<Line>,
    /// What is left of its last answer, for the case that only a noise cut it off. They may say what they want instead.
    stopped: Vec<Line>,
    /// These two, when it was asked last: nothing may come of its answer.
    had: (Vec<Line>, Vec<Line>),
    /// The words at the end of its last answer.
    end: Option<Line>,
    /// So often it has written something again.
    tries: usize,
}

struct Step {
    /// `None`: it has gone back. When they want it again, it is another one.
    words: Option<String>,
    number: Option<u32>,
    lines: Vec<String>,
    /// The words at its end.
    says: String,
    /// So many of its lines are done.
    done: usize,
    /// Claude did that along with something else, and Dardo cannot know it.
    is_untold: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Line {
    text: String,
    /// The place of its step, and its own among the lines of that. `None`: it comes from their own words.
    of: Option<(usize, usize)>,
}

impl Hand {
    /// What the picture shows that comes with the next question.
    pub fn sees(&mut self, done: Vec<String>) {
        self.seen = done;
    }

    /// `nth`: which order this is of all that were played. The error is for whoever wrote it.
    pub fn answers(&mut self, nth: usize, order: &Order, question: &str) -> Result<Vec<String>, String> {
        if self.order != nth {
            *self = Hand {
                order: nth,
                seen: take(&mut self.seen),
                ..Hand::default()
            };
        }
        // An answer that was taken back has no results, and nobody will ever ask for them.
        let mut wrote = take(&mut self.wrote);
        let unread = take(&mut self.now);
        let (mut said, mut notes, mut without_it) = (String::new(), vec![], vec![]);
        for message in question.split("\n\n") {
            let message = message.strip_prefix(FROM_THEM).unwrap_or(message);
            if let Some(came) = message.strip_prefix(CAME) {
                self.hears_what_came(take(&mut wrote), came, &unread);
            } else if let Some(note) = message.strip_prefix(NOTE) {
                let is_of_this = !self.heard.is_empty() || !those_in(&said, &order.say).is_empty();
                match Note::read(note)? {
                    // Before they said anything of this it was about something else.
                    Some(Note::IsDone(_)) if !is_of_this => {}
                    Some(Note::IsDone(line)) => without_it.push(Line::plain(line)),
                    Some(Note::Adds(step, more)) => {
                        // Nobody tells it what stood between the two: "some music, not too loud".
                        let is_whole = |words: &&String| {
                            let between = words.strip_prefix(&*step).and_then(|rest| rest.strip_suffix(&*more));
                            between.is_some_and(|between| !between.contains(char::is_alphanumeric))
                        };
                        let whole = order.steps.keys().find(is_whole).cloned();
                        let is_theirs = lines_for(order, &format!("{step} {more}")).is_ok();
                        notes.push(match whole {
                            Some(whole) => Note::Now(vec![(None, whole)]),
                            None if is_theirs => Note::Adds(step, more),
                            None => Note::Now(vec![(None, more)]),
                        });
                    }
                    note => notes.extend(note),
                }
            } else {
                said += &new_words(message);
            }
        }
        let new = those_in(&said, &order.say);
        self.news = new.iter().copied().filter(|n| !self.heard.contains(n)).collect();
        self.heard.extend(&new);
        self.misses_halves(order, &new);
        self.done.extend(without_it.iter().cloned());

        let talks_on = question.contains(TALK);
        let (mut lines, mut says, mut first) = (vec![], None, None);
        for note in notes {
            let are_open = matches!(note, Note::AreOpen(_));
            match note {
                Note::Now(steps) | Note::AreOpen(steps) => {
                    for (number, words) in steps {
                        let is_asked = QUESTIONS.iter().any(|mark| words.starts_with(mark));
                        let at = self.step(order, number, words, are_open)?;
                        let step = &self.steps[at];
                        lines.extend(step.left(at));
                        lines.extend(number.map(|number| Line::plain(format!("tick {number}"))));
                        // Until they have finished it has no words for them, unless they ask for some.
                        let words: &str = if talks_on && !is_asked { DONE } else { &step.says };
                        says = Some(words.to_owned()).filter(|words| words != DONE).or(says);
                        says.get_or_insert_with(|| DONE.into());
                    }
                }
                Note::AllOfIt => {
                    let (left, words) = self.what_is_left(order);
                    lines.extend(left);
                    says = Some(words.unwrap_or_else(|| DONE.into()));
                }
                Note::Adds(step, more) => {
                    // What is not done of the first is still to be done, with that.
                    let both = format!("{step} {more}");
                    let pieces = those_in(&both, &order.say);
                    self.misses_halves(order, &pieces);
                    self.heard.extend(pieces);
                    let all = lines_for(order, &both)?;
                    let (mut left, words) = in_one(all.iter(), &mut self.done.clone(), &self.done);
                    self.does_steps_with(&mut left);
                    lines.extend(left);
                    says = Some(words.filter(|_| !talks_on).unwrap_or_else(|| DONE.into()));
                }
                Note::IsBack(step) => self.forgets(order, &step),
                Note::Runs(line) => first = Some(line),
                Note::IsDone(_) => {}
            }
        }
        let known = order.steps.get(said.trim());
        if says.is_none() && (known.is_some() || !new.is_empty()) {
            // Only their own words, as it always was.
            let (left, words) = match known {
                Some(lines) => in_one(lines.iter(), &mut without_it, &self.done),
                None if question.contains(INTERRUPTED) => self.what_is_left(order),
                None => {
                    let lines = new.iter().flat_map(|n| lines_of(order, *n, &self.heard));
                    in_one(lines, &mut without_it, &self.done)
                }
            };
            (lines, says) = (left, Some(words.unwrap_or_default()));
            self.does_steps_with(&mut lines);
        }

        let takes_back = |n: &usize| order.does[*n].iter().any(|line| line == INSTEAD);
        let is_wanted = |line: &Line| line.of.is_none_or(|(step, _)| self.steps[step].words.is_some());
        let (mut again, mut stopped) = (take(&mut self.again), take(&mut self.stopped));
        let before = take(&mut self.had);
        if question.contains(ONLY_THE_START) && again.is_empty() && stopped.is_empty() {
            (again, stopped) = before;
        }
        self.had = (again.clone(), stopped.clone());
        let carries_on = order.carries_on && question.contains(WAITED);
        if again.is_empty() && (carries_on || question.contains(NOISE)) {
            again = stopped.clone();
        }
        again.retain(|line| is_wanted(line) && !lines.contains(line) && !new.iter().any(takes_back));
        match says {
            Some(says) => {
                again.retain(|line| !line.text.starts_with(DONE));
                lines.splice(..0, again);
                lines.extend(Some(says).filter(|says| !says.is_empty()).map(Line::plain));
                let answers = lines.split(|line| line.text == LOOKS);
                let answers = answers.filter(|lines| !lines.is_empty());
                self.rest = answers.map(|lines| lines.to_vec().into()).collect();
                self.now = self.rest.pop_front().unwrap_or_default();
            }
            // Nobody reads what it says then, and what is left comes after that.
            None if question.trim_end().ends_with(ONLY_LOOKS) => (self.again, self.stopped) = (again, stopped),
            None if !again.is_empty() => self.now = again.into(),
            None => self.now = self.rest.pop_front().unwrap_or_default(),
        }
        if let Some(first) = first {
            // The order can have that line, too.
            let is_it = self.now.front().is_some_and(|line| is_same(&line.text, &first));
            let its_own = if is_it { self.now.pop_front() } else { None };
            self.wrote.push(its_own.unwrap_or_else(|| Line::plain(first)));
        }
        if self.now.is_empty() {
            self.now.push_back(Line::plain(DONE.into()));
        }
        self.end = self.now.back().filter(|line| line.text.starts_with(DONE)).cloned();
        Ok(self.now.iter().map(|line| line.text.clone()).collect())
    }

    /// Somebody has read the next line of its answer.
    pub fn wrote(&mut self) {
        let line = self.now.pop_front();
        self.wrote
            .extend(line.filter(|line| line.text.starts_with(char::is_lowercase)));
    }

    /// `came`: a line for each of the commands that it `wrote`, in their order: `press tab (ok)`. Of a part that it
    /// crossed off it hears only when nobody took that. `unread`: the lines behind them.
    fn hears_what_came(&mut self, wrote: Vec<Line>, came: &str, unread: &VecDeque<Line>) {
        let is_one_of = |came: &str, marks: &[&str]| marks.iter().any(|mark| came.contains(mark));
        let (mut left, mut goes_on) = (vec![], false);
        let mut wrote = wrote.into_iter();
        for came in came.lines().filter(|line| !line.is_empty()) {
            let Some(line) = wrote.find(|line| is_command(&line.text) == is_command(came)) else {
                break;
            };
            goes_on |= is_one_of(came, &SEES_IT_NOW);
            let is_known = came.ends_with("(ok)") || came.contains("(ok) ");
            if is_known || is_one_of(came, &NOBODY_KNOWS) && self.sees_it_done(&line) {
                if let Some((step, place)) = line.of {
                    self.steps[step].done = place + 1;
                }
                self.done.push(line);
            } else if goes_on || came.contains(NOT_RUN) && !came.contains(BEHIND_IT) || is_one_of(came, &NOBODY_KNOWS) {
                left.push(line);
            }
        }
        match unread.is_empty() {
            true => left.extend(self.end.clone()),
            false => left.extend(unread.iter().cloned()),
        }
        if !goes_on {
            self.stopped = left;
        } else if self.tries < TRIES {
            self.tries += 1;
            self.again = left;
        }
    }

    /// The Mac has done it once more than Claude has heard.
    fn sees_it_done(&self, line: &Line) -> bool {
        let heard = self.done.iter().filter(|done| is_same(&done.text, &line.text));
        let seen = self.seen.iter().filter(|seen| is_same(seen, &line.text));
        seen.count() > heard.count()
    }

    /// The place of the step that they mean. One that is done to its end is another one when it comes again, but not
    /// when it `is_open`: then only its number is missing. Nor when they have only added something to it.
    fn step(&mut self, order: &Order, number: Option<u32>, words: String, is_open: bool) -> Result<usize, String> {
        let goes_on = |step: &Step| {
            let is_same = number.is_some() && step.number == number;
            is_open || is_same || step.is_untold || step.done < step.lines.len()
        };
        let is_it = |step: &Step| step.words.as_ref() == Some(&words) && goes_on(step);
        if let Some(at) = self.steps.iter().rposition(is_it) {
            let step = &mut self.steps[at];
            step.number = number.or(step.number);
            step.is_untold = false;
            return Ok(at);
        }
        let mut has_grown = false;
        if !order.steps.contains_key(&words) {
            let pieces = those_in(&words, &order.say);
            let is_new = |n: &usize| self.news.contains(n);
            has_grown = pieces.iter().any(is_new) && !pieces.iter().all(is_new);
            self.misses_halves(order, &pieces);
            self.heard.extend(pieces);
        }
        let (lines, says) = in_one(lines_for(order, &words)?.iter(), &mut vec![], &[]);
        let lines: Vec<String> = lines.into_iter().map(|line| line.text).collect();
        // It can have begun with it when these were all their words, or when they had said less of it.
        let is_less = |at: usize| {
            self.steps[at]
                .words
                .as_ref()
                .is_some_and(|before| words.starts_with(&**before))
        };
        let of_their_words = self
            .done
            .iter()
            .filter(|line| line.of.is_none_or(|(at, _)| is_less(at)));
        let mut of_their_words: Vec<Line> = of_their_words.cloned().collect();
        let done = lines
            .iter()
            .take_while(|line| *line == LOOKS || takes_out(&mut of_their_words, line))
            .count();
        self.steps.push(Step {
            words: Some(words),
            number,
            done: match done < lines.len() || is_open || has_grown {
                true => done,
                false => 0,
            },
            lines,
            says: says.unwrap_or_else(|| DONE.into()),
            is_untold: false,
        });
        Ok(self.steps.len() - 1)
    }

    /// Their words ask for these `lines`. What is left of a step that it was told before can be among them.
    fn does_steps_with(&mut self, lines: &mut [Line]) {
        for (at, step) in self
            .steps
            .iter_mut()
            .enumerate()
            .filter(|(_, step)| step.words.is_some())
        {
            let mut left = step.left(at).into_iter().peekable();
            for line in lines.iter_mut().filter(|line| line.of.is_none()) {
                if let Some(next) = left.next_if(|next| is_same(&next.text, &line.text)) {
                    *line = next;
                    step.is_untold = true;
                }
            }
        }
    }

    /// `told`: pieces in their own words. Nobody understands "the mail" when "forget" came before it, and only who
    /// heard that knows it. This one goes on as if it had, and says what it has missed.
    fn misses_halves(&mut self, order: &Order, told: &[usize]) {
        for n in told.iter().filter_map(|n| n.checked_sub(1)) {
            let half = &order.say[n];
            let is_half = !half.ends_with(ENDS) && half != COUGHS;
            if is_half && !told.contains(&n) && self.heard.insert(n) {
                self.missed.push(half.clone());
            }
        }
    }

    /// How sentences began of which it only got the rest, since somebody asked this last.
    pub fn missed(&mut self) -> Vec<String> {
        take(&mut self.missed)
    }

    /// Of all that they have said, and the words at its end.
    fn what_is_left(&self, order: &Order) -> (Vec<Line>, Option<String>) {
        let all = self.heard.iter().flat_map(|n| lines_of(order, *n, &self.heard));
        in_one(all, &mut self.done.clone(), &self.done)
    }

    fn forgets(&mut self, order: &Order, words: &str) {
        self.rest.clear();
        let is_it = |step: &&mut Step| step.words.as_deref() == Some(words);
        let lines = match self.steps.iter_mut().rfind(is_it) {
            Some(step) => {
                step.words = None;
                step.lines[..step.done].to_vec()
            }
            // Dardo had done it alone, or it was all that they had said.
            None => lines_for(order, words).unwrap_or_default(),
        };
        for line in lines {
            takes_out(&mut self.done, &line);
        }
    }
}

impl Step {
    /// What it has still to write for it. `at`: the place of the step.
    fn left(&self, at: usize) -> Vec<Line> {
        let lines = self.lines.iter().enumerate().skip(self.done);
        // It has seen by now what came of the lines before.
        let lines = lines.skip_while(|(n, line)| *n == self.done && *line == LOOKS);
        let line = |(n, line): (usize, &String)| Line {
            text: line.clone(),
            of: Some((at, n)),
        };
        lines.map(line).collect()
    }
}

impl Line {
    fn plain(text: String) -> Line {
        Line { text, of: None }
    }
}

impl Note {
    /// `None`: it changes nothing here. The error: it names steps, and nobody here can read them.
    fn read(note: &str) -> Result<Option<Note>, String> {
        let one = |step: &str| Note::Now(vec![(None, step.to_owned())]);
        let read = if note.contains(ALL_OF_IT) {
            Some(Note::AllOfIt)
        } else if let Some(steps) = between(note, SEVERAL) {
            numbered(steps).map(Note::Now)
        } else if let Some(steps) = between(note, OPEN) {
            numbered(steps).map(Note::AreOpen)
        } else if let Some((step, _)) = note.split_once(IS_BACK) {
            step.strip_prefix('"').map(|step| Note::IsBack(step.into()))
        } else if let Some(line) = between(note, RUNS) {
            Some(Note::Runs(line.into()))
        } else if let Some(line) = note.strip_prefix(IS_DONE) {
            let line = line.trim_end_matches('.');
            Some(Note::IsDone(line.strip_suffix(" (ok)").unwrap_or(line).into()))
        } else {
            let step = between(note, FIRST).or_else(|| last(note, &NEXT));
            let step = step.or_else(|| last(note, &THEY_WANT)).map(one);
            step.or_else(|| {
                let to = between(note, [ADDS[0], ADDS[1]])?;
                Some(Note::Adds(to.into(), last(note, &ADDS)?.into()))
            })
        };
        let names_steps = [TALK, FINISHED].iter().any(|they| note.starts_with(they));
        match read {
            None if names_steps => Err(format!("the stand-in for Claude cannot read this note: {note}")),
            read => Ok(read),
        }
    }
}

/// What stands between the two.
fn between<'a>(note: &'a str, [before, after]: [&str; 2]) -> Option<&'a str> {
    let (_, rest) = note.split_once(before)?;
    rest.split_once(after).map(|(inner, _)| inner)
}

/// What stands behind all of these marks but the last, which is the end of the note.
fn last<'a>(note: &'a str, marks: &[&str]) -> Option<&'a str> {
    let (end, marks) = marks.split_last()?;
    let mut rest = note;
    for mark in marks {
        (_, rest) = rest.split_once(mark)?;
    }
    rest.strip_suffix(end)
}

/// `1. "open the mail" 4. "find the bill"`. Quotes in the words are as they were said.
fn numbered(steps: &str) -> Option<Steps> {
    let begins = |rest: &str| {
        let (number, words) = rest.trim_start().split_once(". \"")?;
        Some((number.parse::<u32>().ok()?, words.len()))
    };
    let mut steps = steps.trim_end_matches([' ', '.']);
    let mut all = vec![];
    while !steps.is_empty() {
        let (number, left) = begins(steps)?;
        let words = &steps[steps.len() - left..];
        let is_the_end = |at: &usize| {
            let rest = &words[at + 1..];
            rest.is_empty() || begins(rest).is_some()
        };
        let end = words.match_indices('"').map(|(at, _)| at).find(is_the_end)?;
        all.push((Some(number), words[..end].to_owned()));
        steps = &words[end + 1..];
    }
    Some(all)
}

/// What they said or typed since the last question.
fn new_words(text: &str) -> String {
    let behind = |line| [SAID, ASKS].iter().find_map(|mark| str::strip_prefix(line, *mark));
    text.lines().filter_map(behind).collect()
}

/// Which of the pieces stand in these words, in their order. "Lamp" is not there when "Lamp river" is: each begins the
/// words or a sentence, or follows on another one, and behind it is the end or the next one. A full stop is lost when
/// another goes on with it.
fn those_in(mut words: &str, pieces: &[String]) -> Vec<usize> {
    let mut found = vec![];
    for (n, piece) in pieces.iter().enumerate() {
        let start = piece.trim_end_matches(ENDS);
        let ends = &piece[start.len()..];
        let after = words.match_indices(start).find_map(|(at, _)| {
            let (before, rest) = (words[..at].trim_end(), &words[at + start.len()..]);
            let begins = before.is_empty() || before.ends_with(ENDS);
            let next = rest.trim_start();
            let is_over = ends.is_empty() && next.is_empty();
            let goes_on = || {
                pieces[n + 1..]
                    .iter()
                    .any(|piece| next.starts_with(piece.trim_end_matches(ENDS)))
            };
            let rest = match rest.strip_prefix(ends).filter(|_| !ends.is_empty()) {
                None => (is_over || goes_on()).then_some(rest),
                rest => rest,
            };
            rest.filter(|_| begins)
        });
        if let Some(after) = after {
            found.push(n);
            words = after;
        }
    }
    found
}

/// What the order says that Claude writes for this step.
fn lines_for(order: &Order, step: &str) -> Result<Vec<String>, String> {
    let asks = QUESTIONS.iter().find_map(|mark| step.strip_prefix(mark));
    let mut known = [Some(step), asks].into_iter().flatten();
    if let Some(lines) = known.find_map(|step| order.steps.get(step)) {
        return Ok(lines.clone());
    }
    // It can be all that they said, word for word.
    let pieces = those_in(step, &order.say);
    let letters = |words: &str| words.replace(ENDS, "").split_whitespace().collect::<String>();
    let all: String = pieces.iter().map(|n| letters(&order.say[*n])).collect();
    match !pieces.is_empty() && all == letters(step) {
        true => {
            let told = pieces.iter().copied().collect();
            let lines = pieces.into_iter().flat_map(|n| lines_of(order, n, &told));
            Ok(lines.cloned().collect())
        }
        false => Err(format!(
            "{}: Claude is told to do a step, and nobody says what it writes for it. Write into \"steps\" the lines \
             for {}",
            order.id,
            quote(step)
        )),
    }
}

/// What the order says for this `piece`, when it was `told` these pieces with it. A piece that takes something back
/// names all that they want by then. What came of others it leaves out: it knows nothing of them, or somebody has them.
fn lines_of<'a>(order: &'a Order, piece: usize, told: &BTreeSet<usize>) -> Vec<&'a String> {
    let is_before = |line: &String, was_told: bool| {
        let mut pieces = (0..piece).filter(|n| told.contains(n) == was_told);
        pieces.any(|n| order.does[n].iter().any(|other| is_command(other) && other == line))
    };
    // "press return" is for what stands before it: nobody can say of whose it is by its name.
    let mut with_a_name = None;
    let is_its = |line: &&String| {
        let is_known = !is_before(line, false) || is_before(line, true);
        match all_said(line).is_empty() {
            true => with_a_name.unwrap_or(is_known),
            false => *with_a_name.insert(is_known),
        }
    };
    order.does[piece].iter().filter(is_its).collect()
}

/// What a right Claude writes when it hears all of this at once, and the last words at its end, if there are any. What
/// is `done` already it leaves out. A piece that takes something back names all that they want by then, so from there
/// on what is done for the pieces `before` it counts, too.
fn in_one<'a>(
    lines: impl Iterator<Item = &'a String>,
    done: &mut Vec<Line>,
    before: &[Line],
) -> (Vec<Line>, Option<String>) {
    let (mut left, mut says) = (vec![], None);
    for line in lines {
        if line == INSTEAD {
            left.clear();
            *done = before.to_vec();
        } else if line.starts_with(DONE) {
            says = Some(line.clone());
        } else if !takes_out(done, line) {
            left.push(Line::plain(line.clone()));
        }
    }
    (left, says)
}

/// Somebody does it, and Claude hears what came of it.
fn is_command(line: &str) -> bool {
    line.starts_with(char::is_lowercase) && verb_of(line).is_some_and(|verb| verb != "tick")
}

/// One that is the same as this, if there is any.
fn takes_out(done: &mut Vec<Line>, line: &str) -> bool {
    let at = done.iter().position(|done| is_same(&done.text, line));
    at.map(|at| done.remove(at)).is_some()
}

/// Dardo names a line with its place, as `click 98 110 on "Friday"`, and an order without: `click @"Friday|Freitag"`.
fn is_same(one: &str, other: &str) -> bool {
    let name = |line: &str| all_said(line).into_iter().next().unwrap_or_default();
    let (first, second) = (name(one), name(other));
    let is_name = || {
        first
            .split('|')
            .any(|name| second.split('|').any(|other| name == other))
    };
    one == other || verb_of(one) == verb_of(other) && !first.is_empty() && is_name()
}

#[cfg(test)]
mod tests;

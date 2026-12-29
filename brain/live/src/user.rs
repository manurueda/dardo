//! The user, as far as the microphone tells: what they say, to what, and what they
//! want with it.

use std::mem::{replace, take};
use std::rc::Rc;

use dardo_gate::{Matter, Question, agrees_to_send, asks_first, is_an_answer, says_to_send_it, to_pay};
use dardo_kernel::{SpeechError, one_text};
use dardo_speech::{is_cancel, is_mute, is_stop, may_be_for_dardo};
use dardo_text::answers::ToSay;
use dardo_text::text::lower;
use dardo_text::tongue::Tongue;

use crate::desk::{Desk, NOT_UNDERSTOOD, News, Note};

/// What the user asks for. It may take them more than one breath: until something
/// came of it, what they say next is a part of it.
pub struct Request {
    pub words: String,
    /// It is about what was under way, or was asked.
    pub goes_on: bool,
    /// They began it while the model was at work: what it is told then.
    pub interrupted: Option<&'static str>,
}

pub struct User {
    desk: Rc<dyn Desk>,
    pub talking: bool,
    /// They said something, or only made a noise, and nobody is through with
    /// that.
    waits: bool,
    /// Until now; they may go on.
    said: Result<String, SpeechError>,
    /// What they want with it, when it is a shortcut of theirs.
    means: Option<String>,
    /// They had finished, and began to talk again before anything came of it.
    pub unanswered: Option<Request>,
    /// They said this before, and nobody could make anything of it yet.
    pub before: String,
    /// They began to talk while the model was at work: what it is told then.
    pub interrupted: Option<&'static str>,
    /// What they said is about what was under way, or was asked.
    pub goes_on: bool,
    /// All that they said is an order to stop.
    pub stops: bool,
    /// The line that waited for them when they began to talk.
    pub asked: Option<Question>,
    /// What they said, or only a noise, is for that line and not for the model.
    answer: Option<String>,
    /// A text of theirs was about to go out when they began to talk, unless they [go on](Desk::may_go_on) with it.
    pub may_go_on: bool,
    /// What they said is only that it goes out now.
    sends: Option<String>,
    /// What they said is only about the steps that they see: neither that line nor the model hears of it.
    about_the_steps: Option<String>,
}

impl User {
    pub fn new(desk: Rc<dyn Desk>) -> User {
        User {
            desk,
            talking: false,
            waits: false,
            said: Ok(String::new()),
            means: None,
            unanswered: None,
            before: String::new(),
            interrupted: None,
            goes_on: false,
            stops: false,
            asked: None,
            answer: None,
            may_go_on: false,
            sends: None,
            about_the_steps: None,
        }
    }

    /// `goes_on`: about what is under way, or was asked.
    pub fn talks(&mut self, goes_on: bool) {
        if !replace(&mut self.talking, true) {
            self.waits = true;
            let asked = self.desk.question().or_else(|| self.desk.just_done());
            (self.said, self.means, self.asked) = (Ok(String::new()), None, asked);
            (self.stops, self.about_the_steps) = (false, None);
            (self.may_go_on, self.sends) = (self.desk.may_go_on(), None);
            if !goes_on {
                self.desk.begins();
            }
            self.desk.tell(News::Talking(true));
        }
    }

    /// They began to talk when something waited that only they can do, or a moment later. There
    /// can be more to it than that it is done: "ya está, pero no lo envíes".
    pub fn is_at_theirs(&self) -> bool {
        self.asked.as_ref().is_some_and(|line| line.matter == Matter::Theirs)
    }

    /// A line waited when they began to talk: for their word, or to see whether they go on. A "cancel" is for that one.
    pub fn held_a_line(&self) -> bool {
        self.asked.is_some() || self.may_go_on
    }

    /// It is for the model, and answers no question about a line. `goes_on`: it is
    /// about what is under way, or was asked. `may_say_for_whom`: so "para Dardo" is
    /// no stop.
    pub fn pauses(&mut self, said: Result<String, SpeechError>, goes_on: bool, may_say_for_whom: bool) {
        let means = said.as_ref().ok().and_then(|words| self.desk.means(words));
        (self.said, self.means, self.answer, self.about_the_steps) = (said, means, None, None);
        self.goes_on = goes_on;
        let words = self.words();
        self.stops = is_stop(words) && !(may_say_for_whom && may_be_for_dardo(words));
        self.show_words(false);
    }

    /// They go on, and a hand has what they said until now.
    pub fn goes_early(&self) {
        if !self.goes_on {
            self.desk.begins_early();
        }
    }

    pub fn finishes(&mut self) {
        (self.talking, self.interrupted) = (false, None);
        self.desk.tell(News::Talking(false));
        let (asked, answer) = (self.asked.take(), self.answer.take());
        if let Some(words) = self.sends.take() {
            self.desk.goes_now();
            return self.desk.tell(News::Answered(words));
        }
        if let Some(words) = answer {
            // As it was when they said that: a yes that it cannot be sure of makes it ask
            // again by itself.
            let line = self.desk.question();
            self.desk.answer(&words, asked.as_ref());
            if !words.is_empty() {
                let is_there = |line: &Question| self.desk.question().is_some_and(|now| now.is_same(line));
                let still_waits = line.filter(|line| asked.is_some_and(|asked| asked.is_same(line)) && is_there(line));
                let again = still_waits.and_then(|line| not_that(&line, &words, self.desk.tongue()));
                self.desk.tell(News::Answered(words));
                if let Some(again) = again {
                    self.desk.tell(News::NotThat(again));
                }
            }
            return;
        }
        let about_the_steps = self.about_the_steps.take();
        match &about_the_steps {
            Some(words) => self.desk.tell(News::AboutTheSteps(words.clone())),
            None => self.show_words(true),
        }
        if let Err(problem) = &self.said {
            self.desk.note(Note::NotHeard(&problem.to_string()));
            let texts = self.desk.tongue().texts();
            self.desk.tell(News::Says(problem.told(&texts.hearing)));
        }
        let words = self.said.as_ref().map_or(NOT_UNDERSTOOD, |_| self.words());
        self.is_no_yes(about_the_steps.as_deref().unwrap_or(words));
    }

    /// What the model hears is no yes to the line of a job, so it does not go by itself any more. A stop ends all.
    fn is_no_yes(&self, words: &str) {
        let goes = self.desk.question().is_some_and(|line| line.by_itself);
        if goes && !self.stops {
            self.desk.answer(words, None);
        }
    }

    /// Nobody hears them any more, in the middle of a sentence. These `words` before it stand. The rest may have been a
    /// "no", so no line gets an answer, and the one that goes by itself does so no more.
    pub fn is_cut_off(&mut self, words: String) {
        (self.talking, self.interrupted) = (false, None);
        (self.said, self.means, self.stops) = (Ok(words), None, false);
        (self.asked, self.answer, self.about_the_steps) = (None, None, None);
        self.sends = None;
        self.desk.tell(News::Talking(false));
        self.show_words(true);
        self.is_no_yes(NOT_UNDERSTOOD);
    }

    /// They have stopped a list for a look at it, and would say this now.
    pub fn would_say(&mut self, words: String) {
        self.waits = true;
        self.desk.begins();
        (self.said, self.means, self.goes_on, self.stops) = (Ok(words.clone()), None, true, false);
        self.desk.tell(News::GoesOn(words));
    }

    /// What they said so far is for nobody.
    pub fn takes_back(&mut self) {
        (self.said, self.means, self.answer) = (Ok(String::new()), None, None);
        (self.stops, self.about_the_steps) = (false, None);
        if self.talking {
            self.finishes();
        }
    }

    /// Nothing is under way any more.
    pub fn rests(&mut self) {
        if !self.talking && take(&mut self.waits) {
            self.desk.tell(News::Through);
        }
    }

    /// What they want, in words: a shortcut is what it stands for.
    pub fn words(&self) -> &str {
        let said = self.said.as_deref().unwrap_or_default();
        self.means.as_deref().unwrap_or(said)
    }

    /// They said something, and nobody could tell what.
    pub fn was_not_understood(&self) -> bool {
        self.said.is_err()
    }

    /// The one that they said, and what it stands for.
    pub fn shortcut(&self) -> Option<(&str, &str)> {
        self.said.as_deref().ok().zip(self.means.as_deref())
    }

    /// All that they ask for, as far as anybody knows.
    pub fn request(&self) -> Request {
        match &self.unanswered {
            None => Request {
                words: one_text(&self.before, self.words()),
                goes_on: self.goes_on,
                interrupted: self.interrupted,
            },
            Some(first) => Request {
                words: format!("{} {}", first.words, self.words()).trim_end().into(),
                ..*first
            },
        }
    }

    fn show_words(&self, complete: bool) {
        let words = self.said.clone().unwrap_or_default();
        if !words.is_empty() {
            self.desk.tell(News::Heard {
                words,
                means: self.means.clone(),
                complete,
                goes_on: self.goes_on,
                stops: self.stops,
            });
        }
    }

    /// Whether that may be all they say to what they were asked. A cough is no
    /// answer, and takes nothing back. Nor does a word that was not understood:
    /// "sí" alone can come out as "Step.".
    pub fn answers(&mut self, said: &Result<String, SpeechError>, is_answer: impl Fn(&str) -> bool) -> bool {
        let is_lost = |words: &str| {
            let waits = self.asked.as_ref().is_some_and(|line| may_be_to(line, words));
            waits && is_a_word_for_nobody(words) && self.desk.order(words).is_none()
        };
        let says = said.as_ref().ok();
        let says = says.map(|words| self.desk.means(words).unwrap_or_else(|| words.clone()));
        let says = says.filter(|words| words.is_empty() || is_answer(words) || is_lost(words));
        self.answer = says.filter(|_| self.asked.is_some());
        self.answer.is_some()
    }

    /// The same while the model is at work. The work goes on without what they do not want
    /// to do themselves, and without the line after an "escape". Any other no is for the
    /// model, too: it may be about the rest of it.
    pub fn answers_at_work(&mut self, said: &Result<String, SpeechError>) -> bool {
        let (line, now) = (self.asked.clone(), self.desk.question());
        let is_answer = |words: &str| {
            let Some(line) = &line else {
                return false;
            };
            let still_waits = now.as_ref().is_some_and(|now| now.is_same(line));
            let stops = is_stop(words) || is_cancel(words) || is_mute(words);
            line.stays_or_goes(words) || still_waits && line.leaves_it(words) && !stops
        };
        self.answers(said, is_answer)
    }

    /// Whether all that they say is that the text goes out that [waited](User::may_go_on) when they began: "envíalo", or a yes.
    /// The work goes on, and so does the text once they have finished.
    pub fn sends_it(&mut self, said: &Result<String, SpeechError>) -> bool {
        let says_so = |words: &&String| says_to_send_it(words) || agrees_to_send(words);
        let words = said.as_ref().ok().filter(|_| self.may_go_on);
        self.sends = words.filter(says_so).cloned();
        self.sends.is_some()
    }

    /// Whether all that they say while the model is at work is about the steps of that, which they see. The work goes on,
    /// and a line that waits for them waits on.
    pub fn is_about_the_steps(&mut self, said: &Result<String, SpeechError>) -> bool {
        let is_it = |words: &&String| {
            let means = self.desk.means(words);
            self.desk.are_about_the_steps(means.as_ref().unwrap_or(words))
        };
        self.about_the_steps = said.as_ref().ok().filter(is_it).cloned();
        let is_it = self.about_the_steps.is_some();
        // "Yes … show me the list": nobody can tell any more what the yes was to.
        self.answer.take_if(|_| is_it);
        is_it
    }
}

/// One alone that answers nothing and asks for nothing.
fn is_a_word_for_nobody(words: &str) -> bool {
    let is_one = words.split_whitespace().nth(1).is_none() && !words.contains(char::is_numeric);
    // A whole sentence is one word where nobody writes spaces: "先问我".
    is_one && !is_an_answer(words) && !is_stop(words) && !is_mute(words) && !asks_first(words)
}

/// Whether one word that nobody understood may have been an answer to that. A list of
/// messages waits while they do something else, and "how many?" is a question.
fn may_be_to(line: &Question, words: &str) -> bool {
    match line.matter {
        Matter::Messages { talked_since } => !talked_since && !words.contains('?'),
        Matter::Line | Matter::Money | Matter::Theirs => !line.by_itself,
    }
}

/// What the `line` asks still waits after that. `None`: whoever said yes and not to what
/// reads in the question itself what to say, and what goes by itself needs nothing.
fn not_that(line: &Question, words: &str, tongue: Tongue) -> Option<String> {
    // After other talk a yes makes it ask them once more, and that is all they need.
    let is_a_yes = || line.reply(words, Some(line)).is_some_and(|reply| reply.is_a_yes());
    if line.by_itself || line.says_too_little(words) || is_a_yes() {
        return None;
    }
    let texts = tongue.texts();
    let heard = texts.writing.quoted(words.trim_matches(|c: char| !c.is_alphanumeric()));
    let &ToSay {
        yes, no, done, leave, ..
    } = tongue.to_say();
    let or = |yes: &str, no: &str| texts.asks.yes_or_no(&lower(no), yes);
    let which = match line.matter {
        Matter::Money => to_pay(tongue),
        Matter::Theirs => or(done, leave),
        Matter::Line | Matter::Messages { .. } => or(yes, no),
    };
    Some(texts.asks.heard(&heard, &which))
}

#[cfg(test)]
mod tests {
    use dardo_gate::Effects;

    use super::*;

    #[test]
    fn a_yes_that_it_still_waits_after_is_not_asked_back() {
        let line = Question {
            name: "c_1".into(),
            by_itself: false,
            matter: Matter::Line,
            does: Effects::new(),
            tongue: Tongue::ENGLISH,
        };
        let told = |words: &str| not_that(&line, words, Tongue::ENGLISH);
        assert_eq!([told("yes"), told("ok")], [None, None]);
        assert!(told("step").is_some_and(|told| told.contains("step")));
    }
}

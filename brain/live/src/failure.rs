//! What did not work of what the user asked for, what was tried, and how they
//! can go on. They read it on a card that stays until they close it.

use std::{fmt, iter};

use dardo_kernel::ModelError;
use dardo_language::Texts;
use dardo_text::sentences::sentences;
use dardo_text::text::on_one_line;
use dardo_text::tongue::Tongue;

use crate::reply::asks;
use crate::way::{MOST_WAYS, Way};

/// More is no list that one takes in with a look.
const MOST: usize = 5;
/// Of the sentence, and of each thing that was tried, in characters.
const SENTENCE: usize = 300;
const LONGEST: usize = 120;
/// Of a sentence, in one script or another.
const ENDS: [char; 9] = ['.', '!', '?', '…', '。', '！', '？', '؟', '।'];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Failure {
    /// In a sentence or two. What they have to choose is a question behind them.
    pub what: String,
    /// How they can go on, the likelier way first.
    pub ways: Vec<Way>,
    /// Each with what came of it. There is none when nobody knows.
    pub tried: Vec<String>,
    /// Nobody is signed in to whoever thinks.
    pub signs_in: Option<SignsIn>,
}

/// For an app with a button that opens their browser for that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignsIn {
    /// Whose plan it is, by its id among those who could think.
    pub to: &'static str,
    /// Over that button, in place of [`Failure::what`].
    pub what: String,
}

impl Failure {
    /// As the model wrote it: the sentence, and then what it tried and how to go
    /// on. `None`: there is no sentence.
    pub fn read(texts: &[String]) -> Option<Failure> {
        let (what, more) = texts.split_first()?;
        let mut failure = Failure::because(what);
        for text in more {
            match Way::read(text) {
                Some(way) => failure.ways.push(way),
                None => failure.tried.push(on_one_line(text, LONGEST)),
            }
        }
        failure.ways.truncate(MOST_WAYS);
        failure.tried.retain(|text| !text.is_empty());
        failure.tried.truncate(MOST);
        (!failure.what.is_empty()).then_some(failure)
    }

    /// With another sentence behind the first. A question stays the last that they read.
    pub fn with(mut self, more: &str, texts: &Texts) -> Failure {
        let over_a_button = self.signs_in.as_mut().map(|it| &mut it.what);
        for what in iter::once(&mut self.what).chain(over_a_button) {
            let (said, question) = before_the_question(what);
            let said = match said.ends_with(ENDS) || said.is_empty() {
                true => said.to_owned(),
                false => format!("{said}."),
            };
            let all = [&*said, more, question].into_iter().filter(|one| !one.is_empty());
            *what = all
                .map(String::from)
                .reduce(|all, one| texts.writing.sentences(&all, &one))
                .unwrap_or_default();
        }
        self
    }

    /// It ended without the model, for this reason.
    pub fn because(why: &str) -> Failure {
        Failure {
            what: on_one_line(why, SENTENCE),
            ..Failure::default()
        }
    }

    /// The model did not answer.
    pub fn of(problem: &ModelError, texts: &Texts) -> Failure {
        Failure {
            ways: Way::after(problem),
            signs_in: SignsIn::of(problem, texts),
            ..Failure::because(&problem.told(texts))
        }
    }
}

impl SignsIn {
    /// `None`: it did not answer for another reason.
    pub fn of(problem: &ModelError, texts: &Texts) -> Option<SignsIn> {
        let (to, what) = problem.trouble()?.signs_in(texts)?;
        Some(SignsIn { to, what })
    }
}

/// What they are told, and what they are asked at the end when that is a sentence of its own.
fn before_the_question(words: &str) -> (&str, &str) {
    let last = sentences(words, Tongue::NEITHER).pop().filter(|last| asks(last));
    let said = last.and_then(|last| Some((words.strip_suffix(last)?.trim_end(), last)));
    said.unwrap_or((words, ""))
}

/// All of it on one line, for a model.
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.what)?;
        if !self.tried.is_empty() {
            write!(f, " Tried: {}", self.tried.join("; "))?;
        }
        let orders: Vec<&str> = self.ways.iter().filter_map(Way::order).collect();
        match &orders[..] {
            [] => Ok(()),
            orders => write!(f, " Proposed: {}", orders.join("; ")),
        }
    }
}

#[cfg(test)]
mod tests {
    use dardo_kernel::model::Cause;
    use dardo_language::ENGLISH;

    use super::*;

    fn read(texts: &[&str]) -> Option<Failure> {
        Failure::read(&texts.iter().map(|&text| text.into()).collect::<Vec<_>>())
    }

    #[test]
    fn is_a_sentence_and_what_was_tried() {
        let failure = read(&["I could not\ncopy it.", "Open it: it is gone", " ", "Load it  again"]).unwrap();
        assert_eq!(failure.what, "I could not copy it.");
        assert_eq!(failure.tried, ["Open it: it is gone", "Load it again"]);
        let told = "I could not copy it. Tried: Open it: it is gone; Load it again";
        assert_eq!(failure.to_string(), told);
        assert_eq!(read(&["No."]).unwrap().to_string(), "No.");
        assert_eq!((read(&[]), read(&[" ", "Load it again"])), (None, None));
    }

    #[test]
    fn has_two_ways_at_most_and_what_is_none_was_tried() {
        let failure = read(&[
            "The budget does not open. Where do I put it?",
            "or file: Another file: Put it in another budget",
            "Open it: it is damaged",
            "or again",
            "or app: Pages: Write it in Pages",
        ]);
        let failure = failure.unwrap();
        let another = Way::Written {
            says: "Another file".into(),
            order: "Put it in another budget".into(),
            icon: "file".into(),
        };
        assert_eq!(failure.ways, [another, Way::Again]);
        assert_eq!(failure.tried, ["Open it: it is damaged"]);
        let told = "The budget does not open. Where do I put it? Tried: Open it: it is damaged Proposed: Put it in \
                    another budget";
        assert_eq!(failure.to_string(), told);
    }

    #[test]
    fn a_question_is_the_last_that_they_read() {
        for (what, both) in [
            (
                "It is gone. Which one do I take?",
                "It is gone. 1 of 2 is done. Which one do I take?",
            ),
            ("It is gone, ¿cojo otra?", "1 of 2 is done. It is gone, ¿cojo otra?"),
            ("Which one?", "1 of 2 is done. Which one?"),
            (
                "“Which one?” does not open.",
                "“Which one?” does not open. 1 of 2 is done.",
            ),
        ] {
            assert_eq!(read(&[what]).unwrap().with("1 of 2 is done.", ENGLISH).what, both);
        }
    }

    #[test]
    fn another_sentence_comes_behind_the_first() {
        for (first, both) in [
            ("No network", "No network. 1 of 2 is done."),
            ("I could not.", "I could not. 1 of 2 is done."),
            ("できませんでした。", "できませんでした。 1 of 2 is done."),
        ] {
            let failure = read(&[first, "Load it"]).unwrap().with("1 of 2 is done.", ENGLISH);
            assert_eq!((&*failure.what, failure.tried.len()), (both, 1));
        }
    }

    /// Who has a button for it reads nothing of a terminal, and what is left of a list either way.
    #[test]
    fn whoever_is_signed_out_is_told_so_over_a_button() {
        let plan = dardo_providers::find("chatgpt").unwrap();
        let signed_out = ModelError::new(Cause::SignedOut, "401").means(plan.bad_key());
        let failure = Failure::of(&signed_out, ENGLISH).with("1 of 2 is done.", ENGLISH);
        assert!(
            failure.what.contains("terminal") && failure.what.ends_with("1 of 2 is done."),
            "{failure}"
        );
        let over = "Dardo thinks with ChatGPT. Sign in with your ChatGPT plan. 1 of 2 is done.";
        let signs_in = SignsIn {
            to: "chatgpt",
            what: over.into(),
        };
        assert_eq!(failure.signs_in, Some(signs_in));
        // Another way to fail has no such button.
        let key = dardo_providers::find("openai").unwrap();
        for other in [
            ModelError::new(Cause::SignedOut, "401").means(key.bad_key()),
            ModelError::other("500"),
        ] {
            assert_eq!(Failure::of(&other, ENGLISH).signs_in, None);
        }
    }

    #[test]
    fn it_stays_short() {
        let long = "é".repeat(500);
        let failure = read(&[&*long; 9]).unwrap();
        let letters = |text: &String| text.chars().count();
        assert_eq!(letters(&failure.what), SENTENCE);
        assert_eq!(failure.tried.iter().map(letters).collect::<Vec<_>>(), [LONGEST; MOST]);
        assert_eq!(letters(&Failure::because(&long).what), SENTENCE);
    }
}

//! Whoever is asked. One stand-in for all of them: Claude in Live, the one that does what they typed, and any model that
//! plans or judges. It writes what the order says that it writes because of their words. Of each question it notes when
//! it came, what it said word for word, and what became of the answer.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use dardo_kernel::{Conversation, Frame, Message, Model, ModelError, Role, StreamTiming, Turn};
use futures_util::StreamExt;
use futures_util::future::{LocalBoxFuture, ready};
use futures_util::stream::{LocalBoxStream, unfold};
use tokio::time::sleep;

use crate::diary::Diary;
use crate::happened::{Question, What};
use crate::order::{LOOKS, Order};

/// Their words stand behind these in a question. They are `SAID` in `history.rs` and `ASKS` in `errand.rs` of
/// `brain/live`, which offers them to nobody.
const SAID: &str = "[the user said]";
const ASKS: &str = "[the user asks]";
/// It has nothing more to do.
const DONE: &str = "DONE";

type Lines = VecDeque<String>;

pub struct Claude {
    diary: Rc<Diary>,
    order: RefCell<Rc<Order>>,
    /// What it writes next, once it has seen what came of its last answer.
    rest: RefCell<VecDeque<Lines>>,
    /// So many questions of this order came until now.
    asked: Cell<usize>,
    /// So many of all are not over.
    open: Cell<usize>,
}

impl Claude {
    pub fn new(diary: Rc<Diary>) -> Rc<Claude> {
        Rc::new(Claude {
            diary,
            order: RefCell::default(),
            rest: RefCell::default(),
            asked: Cell::default(),
            open: Cell::default(),
        })
    }

    pub fn begins(&self, order: Rc<Order>) {
        self.order.replace(order);
        self.rest.take();
        self.asked.set(0);
    }

    /// Somebody still reads an answer.
    pub fn is_asked(&self) -> bool {
        self.open.get() > 0
    }

    /// A conversation, for Live or for what they typed.
    pub fn talks(self: &Rc<Self>, model: &str, system: Box<dyn Fn() -> String>) -> Box<dyn Conversation> {
        Box::new(Talk {
            claude: self.clone(),
            name: format!("claude-code:{model}"),
            system,
            told: String::new(),
            remembers: false,
        })
    }

    /// One that plans or judges.
    pub fn thinks(self: &Rc<Self>, spec: &str) -> Rc<dyn Model> {
        Rc::new(Thinker {
            claude: self.clone(),
            name: spec.into(),
        })
    }

    fn answers(self: &Rc<Self>, question: Question) -> LocalBoxStream<'static, Result<String, ModelError>> {
        let answer = Answer {
            claude: self.clone(),
            order: self.order.borrow().clone(),
            question: self.asked.replace(self.asked.get() + 1),
            left: self.lines(&question.text),
            written: 0,
        };
        self.open.set(self.open.get() + 1);
        self.diary.notes(What::Asks(question));
        unfold(answer, Answer::goes_on).boxed_local()
    }

    /// Of the answer to this question.
    fn lines(&self, text: &str) -> Lines {
        let (order, mut rest) = (self.order.borrow(), self.rest.borrow_mut());
        let pieces = those_in(&new_words(text), &order.say);
        if !pieces.is_empty() {
            let because: Vec<String> = pieces.into_iter().flat_map(|n| order.does[n].clone()).collect();
            let answers = because.split(|line| line == LOOKS).filter(|lines| !lines.is_empty());
            *rest = answers.map(|lines| lines.to_vec().into()).collect();
        }
        rest.pop_front().unwrap_or_else(|| [DONE.to_owned()].into())
    }
}

/// What they said or typed since the last question.
fn new_words(text: &str) -> String {
    let behind = |line| [SAID, ASKS].iter().find_map(|mark| str::strip_prefix(line, *mark));
    text.lines().filter_map(behind).collect()
}

/// Which of the pieces stand in these words, in their order.
fn those_in(mut words: &str, pieces: &[String]) -> Vec<usize> {
    let mut found = vec![];
    for (n, piece) in pieces.iter().enumerate() {
        if let Some((_, after)) = words.split_once(piece) {
            found.push(n);
            words = after;
        }
    }
    found
}

/// While somebody reads it.
struct Answer {
    claude: Rc<Claude>,
    order: Rc<Order>,
    /// Its number in the order.
    question: usize,
    left: Lines,
    written: usize,
}

impl Answer {
    async fn goes_on(mut self) -> Option<(Result<String, ModelError>, Answer)> {
        if self.left.is_empty() {
            return None;
        }
        match self.written {
            0 => {
                sleep(self.order.thinks.nth(self.question)).await;
                self.claude.diary.notes(What::Writes(self.question));
            }
            lines => sleep(self.order.writes.nth(lines - 1)).await,
        }
        let line = self.left.pop_front()?;
        self.written += 1;
        Some((Ok(format!("{line}\n")), self))
    }
}

impl Drop for Answer {
    fn drop(&mut self) {
        self.claude.open.set(self.claude.open.get() - 1);
        self.claude.diary.notes(match self.left.is_empty() {
            true => What::Answered(self.question),
            false => What::Dropped {
                question: self.question,
                lines: self.written,
            },
        });
    }
}

/// It remembers what it was asked. As the real one it begins anew when its instructions are others.
struct Talk {
    claude: Rc<Claude>,
    name: String,
    system: Box<dyn Fn() -> String>,
    /// The instructions that it began with.
    told: String,
    remembers: bool,
}

impl Conversation for Talk {
    fn name(&self) -> &str {
        &self.name
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        let system = (self.system)();
        if system != self.told {
            (self.told, self.remembers) = (system, false);
        }
        Box::pin(ready(Ok(!self.remembers)))
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        _: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        self.remembers = true;
        // Only Live is told that it hears them.
        let who = match self.told.contains(SAID) {
            true => "Live",
            false => self.name.as_str(),
        };
        self.claude.answers(Question {
            who: who.into(),
            instructions: self.told.clone(),
            text: text.into(),
            pictures: images.len(),
        })
    }
}

/// It remembers nothing: each question tells it all.
struct Thinker {
    claude: Rc<Claude>,
    name: String,
}

impl Model for Thinker {
    fn name(&self) -> &str {
        &self.name
    }

    fn stream<'a>(&'a self, turn: Turn<'a>) -> LocalBoxStream<'a, Result<String, ModelError>> {
        let words = |message: Option<&Message>| message.map(|message| message.content.clone()).unwrap_or_default();
        let is_told = |message: &&Message| message.role == Role::System;
        self.claude.answers(Question {
            who: self.name.clone(),
            instructions: words(turn.messages.iter().find(is_told)),
            text: words(turn.messages.last()),
            pictures: turn.images.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::order::Times;

    const LIVE: &str = "You receive \"[the user said] ...\" lines.";

    fn asked_about(order: Order) -> (Rc<Diary>, Rc<Claude>) {
        let diary = Rc::<Diary>::default();
        let claude = Claude::new(diary.clone());
        claude.begins(Rc::new(order));
        (diary, claude)
    }

    fn order() -> Order {
        let lines = |lines: &[&str]| lines.iter().map(|&line| line.into()).collect();
        Order {
            say: ["Open the mail", "and read it.", "No, wait"].map(String::from).into(),
            does: vec![
                lines(&["open \"Mail\""]),
                lines(&["click @\"Ana\"", LOOKS, "click @\"More\"", "DONE It is short."]),
                vec![],
            ],
            ..Order::default()
        }
    }

    async fn all(answer: LocalBoxStream<'_, Result<String, ModelError>>) -> String {
        answer.map(Result::unwrap).collect::<Vec<_>>().await.concat()
    }

    #[tokio::test(start_paused = true)]
    async fn it_answers_to_the_pieces_that_are_new_and_then_with_what_is_left() {
        let (_, claude) = asked_about(order());
        let mut live = claude.talks("m", Box::new(|| LIVE.into()));
        let timing = StreamTiming::start();
        for (text, lines) in [
            (
                "[a note]\n\n[the user said] Open the mail\n[they speak English]",
                "open \"Mail\"\n",
            ),
            (
                "[the user said] Open the mail and read it.\n\n[a picture]",
                "open \"Mail\"\nclick @\"Ana\"\n",
            ),
            ("[what came of your commands]", "click @\"More\"\nDONE It is short.\n"),
            ("[what came of your commands]", "DONE\n"),
            ("[the user said] and read it.", "click @\"Ana\"\n"),
            // What was left is not what they want any more.
            ("[the user said] No, wait", "DONE\n"),
            ("[what came of your commands]", "DONE\n"),
            ("[the user asks] and read it.", "click @\"Ana\"\n"),
        ] {
            assert_eq!(all(live.ask(text, &[], &timing)).await, lines, "{text}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn each_question_is_noted_with_what_became_of_its_answer() {
        let (diary, claude) = asked_about(Order {
            thinks: Times::Each(vec![300, 200]),
            writes: Times::Each(vec![50, 20]),
            ..order()
        });
        let mut live = claude.talks("m", Box::new(|| LIVE.into()));
        assert_eq!(live.ready().await, Ok(true));
        let timing = StreamTiming::start();
        let mut dropped = live.ask("[the user said] Open the mail", &[], &timing);
        assert!(claude.is_asked());
        let in_time = tokio::time::timeout(Duration::from_millis(100), dropped.next());
        assert!(in_time.await.is_err());
        drop(dropped);
        assert!(!claude.is_asked());
        assert_eq!(live.ready().await, Ok(false), "it remembers that");
        let mut read = live.ask("[the user said] Open the mail and read it.", &[], &timing);
        assert!(read.next().await.is_some() && read.next().await.is_some());
        assert!(read.next().await.is_none());
        drop(read);
        let asks = |text: &str| {
            What::Asks(Question {
                who: "Live".into(),
                instructions: LIVE.into(),
                text: text.into(),
                pictures: 0,
            })
        };
        let expected = [
            (0, asks("[the user said] Open the mail")),
            (100, What::Dropped { question: 0, lines: 0 }),
            (100, asks("[the user said] Open the mail and read it.")),
            (300, What::Writes(1)),
            (350, What::Answered(1)),
        ];
        let told = diary.tells("").all.into_iter().map(|moment| (moment.at, moment.what));
        assert_eq!(told.collect::<Vec<_>>(), expected);
    }

    #[tokio::test(start_paused = true)]
    async fn who_asks_is_known_by_what_it_was_told() {
        let (diary, claude) = asked_about(order());
        let system = Rc::new(RefCell::new("Do what they type."));
        let told = system.clone();
        let mut typed = claude.talks("m", Box::new(move || (*told.borrow()).into()));
        let timing = StreamTiming::start();
        assert_eq!(typed.name(), "claude-code:m");
        assert_eq!(typed.ready().await, Ok(true));
        drop(typed.ask("go", &[], &timing));
        assert_eq!(typed.ready().await, Ok(false));
        system.replace("Do it now.");
        assert_eq!(typed.ready().await, Ok(true), "it began anew");

        let messages = [
            Message::new(Role::System, "Is it harmless?"),
            Message::new(Role::User, "press tab"),
        ];
        let turn = Turn {
            messages: &messages,
            images: &[],
            max_tokens: 9,
            timing: &timing,
        };
        assert_eq!(all(claude.thinks("acme:judge").stream(turn)).await, "DONE\n");
        let asked = diary.tells("").all.into_iter().filter_map(|moment| match moment.what {
            What::Asks(question) => Some([question.who, question.instructions, question.text]),
            _ => None,
        });
        let expected = [
            ["claude-code:m", "Do what they type.", "go"],
            ["acme:judge", "Is it harmless?", "press tab"],
        ];
        assert_eq!(asked.collect::<Vec<_>>(), expected);
    }
}

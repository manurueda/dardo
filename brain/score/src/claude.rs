//! Whoever is asked. One stand-in for all of them: Claude in Live, the one that does what they typed, any model that
//! plans or judges, and the Director, which keeps the list while they talk. What each of them writes is in `hand.rs`
//! and in `director.rs`. Of each question this notes when it came, what it said word for word, and what became of the
//! answer.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::future::pending;
use std::rc::Rc;
use std::time::Duration;

use dardo_kernel::model::System;
use dardo_kernel::{Conversation, Frame, Message, Model, ModelError, Role, StreamTiming, Turn};
use futures_util::StreamExt;
use futures_util::future::{LocalBoxFuture, ready};
use futures_util::stream::{LocalBoxStream, unfold};
use tokio::time::sleep;

use crate::diary::Diary;
use crate::director::{self, Comes, Director, NEXT_LINE, Wrong};
use crate::hand::{Hand, SAID};
use crate::happened::{Question, What};
use crate::order::{DONE, Order, Times};

pub struct Claude {
    diary: Rc<Diary>,
    order: RefCell<Rc<Order>>,
    /// So many orders came until now.
    played: Cell<usize>,
    /// So many questions of this order did, and so many of them were for the Director.
    asked: Cell<usize>,
    directed: Cell<usize>,
    /// So many of all are not over.
    open: Cell<usize>,
    /// The only one, however often its conversation begins anew.
    director: Rc<RefCell<Director>>,
    /// The first question that the order has no answer for.
    failed: RefCell<Option<String>>,
}

impl Claude {
    pub fn new(diary: Rc<Diary>) -> Rc<Claude> {
        Rc::new(Claude {
            diary,
            order: RefCell::default(),
            played: Cell::default(),
            asked: Cell::default(),
            directed: Cell::default(),
            open: Cell::default(),
            director: Rc::default(),
            failed: RefCell::default(),
        })
    }

    pub fn begins(&self, order: Rc<Order>) {
        self.order.replace(order);
        self.played.set(self.played.get() + 1);
        self.asked.set(0);
        self.directed.set(0);
        self.director.borrow_mut().begins();
        self.failed.take();
    }

    /// From now on the Director goes wrong in this way.
    pub fn directs(&self, wrong: Option<Wrong>) {
        self.director.borrow_mut().wrong = wrong;
    }

    /// Why this order cannot be played.
    pub fn failed(&self) -> Option<String> {
        self.failed.borrow().clone()
    }

    /// Somebody still reads an answer.
    pub fn is_asked(&self) -> bool {
        self.open.get() > 0
    }

    /// A conversation, for Live or for what they typed.
    pub fn talks(self: &Rc<Self>, spec: &str, system: System) -> Box<dyn Conversation> {
        Box::new(Talk {
            claude: self.clone(),
            name: spec.into(),
            system,
            told: String::new(),
            remembers: false,
            hand: Rc::default(),
        })
    }

    /// One that plans or judges.
    pub fn thinks(self: &Rc<Self>, spec: &str) -> Rc<dyn Model> {
        Rc::new(Thinker {
            claude: self.clone(),
            name: spec.into(),
        })
    }

    /// `hand`: what this conversation knows of the order.
    fn answers<'a>(
        self: &Rc<Self>,
        hand: &Rc<RefCell<Hand>>,
        question: Question,
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        let order = self.order.borrow().clone();
        let nth = self.asked.replace(self.asked.get() + 1);
        let mut missed = vec![];
        let (writer, thinks, writes, comes): (Rc<RefCell<dyn Writer>>, _, _, _) = if question.who == DIRECTOR {
            let nth = self.directed.replace(self.directed.get() + 1);
            let mut director = self.director.borrow_mut();
            let comes = director.answers(&order, &question.text, self.diary.has_run());
            let next = Times::Always(NEXT_LINE.as_millis() as u64);
            (self.director.clone(), director.listens(&order, nth), next, comes)
        } else {
            let mut knows = hand.borrow_mut();
            knows.sees(self.diary.ran());
            let lines = knows.answers(self.played.get(), &order, &question.text);
            missed = knows.missed();
            let comes = lines.map(|lines| lines.into_iter().map(Comes::Line).collect());
            let thinks = order.thinks.nth(nth - self.directed.get());
            (hand.clone(), thinks, order.writes.clone(), comes)
        };
        let left = comes.unwrap_or_else(|why| {
            self.failed.borrow_mut().get_or_insert(why);
            [Comes::Line(DONE.into())].into()
        });
        let answer = Answer {
            claude: self.clone(),
            writer,
            question: nth,
            thinks,
            writes,
            left,
            written: 0,
            directs: question.who == DIRECTOR,
            has_failed: false,
            timing,
        };
        self.open.set(self.open.get() + 1);
        self.diary.notes(What::Asks(question));
        for half in missed {
            self.diary.notes(What::Misses(half));
        }
        unfold(answer, Answer::goes_on).boxed_local()
    }
}

/// The name of whoever keeps the list, in what is noted.
pub const DIRECTOR: &str = "Director";

/// Whoever thinks of the lines has to know which of them somebody has read.
trait Writer {
    fn wrote(&mut self);
}

impl Writer for Hand {
    fn wrote(&mut self) {
        Hand::wrote(self);
    }
}

impl Writer for Director {
    fn wrote(&mut self) {
        Director::wrote(self);
    }
}

/// While somebody reads it.
struct Answer<'a> {
    claude: Rc<Claude>,
    writer: Rc<RefCell<dyn Writer>>,
    /// Its number in the order.
    question: usize,
    /// Until its first letters, and from one line to the next.
    thinks: Duration,
    writes: Times,
    left: VecDeque<Comes>,
    written: usize,
    /// It is of whoever keeps the list.
    directs: bool,
    has_failed: bool,
    timing: &'a StreamTiming,
}

impl<'a> Answer<'a> {
    async fn goes_on(mut self) -> Option<(Result<String, ModelError>, Answer<'a>)> {
        if self.left.is_empty() {
            return None;
        }
        sleep(match self.written {
            0 => self.thinks,
            lines => self.writes.nth(lines - 1),
        })
        .await;
        let piece = match self.left.front()?.clone() {
            Comes::Line(line) => {
                self.writer.borrow_mut().wrote();
                format!("{line}\n")
            }
            // No model stops there by itself: it had no more tokens.
            Comes::Half(line) => {
                self.timing.truncated.set(true);
                line
            }
            Comes::Fails => {
                self.left.clear();
                self.has_failed = true;
                return Some((Err(ModelError::other("it is played that this model fails")), self));
            }
            Comes::Never => return pending().await,
        };
        if self.written == 0 {
            self.claude.diary.notes(What::Writes(self.question));
        }
        if self.directs {
            self.claude.diary.notes(What::Directs(piece.trim_end().into()));
        }
        self.left.pop_front();
        self.written += 1;
        Some((Ok(piece), self))
    }
}

impl Drop for Answer<'_> {
    fn drop(&mut self) {
        self.claude.open.set(self.claude.open.get() - 1);
        self.claude.diary.notes(match self.left.is_empty() {
            true if self.has_failed => What::Fails(self.question),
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
    system: System,
    /// The instructions that it began with.
    told: String,
    remembers: bool,
    hand: Rc<RefCell<Hand>>,
}

impl Conversation for Talk {
    fn name(&self) -> &str {
        &self.name
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        let system = (self.system)(self.space());
        if system != self.told {
            (self.told, self.remembers) = (system, false);
        }
        Box::pin(ready(Ok(!self.remembers)))
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        self.remembers = true;
        let who = if director::is_it(&self.told) {
            DIRECTOR
        } else if self.told.contains(SAID) {
            // Only Live is told that it hears them.
            "Live"
        } else {
            &self.name
        };
        let question = Question {
            who: who.into(),
            instructions: self.told.clone(),
            text: text.into(),
            pictures: images.len(),
        };
        self.claude.answers(&self.hand, question, timing)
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
        let question = Question {
            who: self.name.clone(),
            instructions: words(turn.messages.iter().find(is_told)),
            text: words(turn.messages.last()),
            pictures: turn.messages.iter().map(|message| message.images.len()).sum(),
        };
        self.claude.answers(&Rc::default(), question, turn.timing)
    }
}

#[cfg(test)]
mod tests {
    use dardo_director::INSTRUCTIONS;

    use super::*;
    use crate::order::LOOKS;

    const CLAUDE: &str = "claude-code:m";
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
        let mut live = claude.talks(CLAUDE, Box::new(|_| LIVE.into()));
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
        let mut live = claude.talks(CLAUDE, Box::new(|_| LIVE.into()));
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
    async fn the_director_has_its_own_times_and_says_what_it_owes() {
        let lines = |lines: &[&str]| Some(lines.iter().map(|&line| vec![line.into()]).collect());
        let (diary, claude) = asked_about(Order {
            directs: lines(&["NOW 1 open the mail", "NOW 2 read it", "DONE"]),
            thinks: Times::Each(vec![300, 200]),
            listens: Times::Each(vec![70, 90]),
            ..order()
        });
        let mut director = claude.talks(CLAUDE, Box::new(|_| format!("{INSTRUCTIONS} They speak English.")));
        let mut live = claude.talks(CLAUDE, Box::new(|_| LIVE.into()));
        assert_eq!(director.ready().await, Ok(true));
        assert_eq!(live.ready().await, Ok(true));
        let timing = StreamTiming::start();
        let mut dropped = director.ask("s1: Open the mail\ns2: and read it.", &[], &timing);
        assert_eq!(dropped.next().await, Some(Ok("NOW 1 open the mail\n".into())));
        drop(dropped);
        assert_eq!(
            all(live.ask("[the user said] Open the mail", &[], &timing)).await,
            "open \"Mail\"\n"
        );
        let rest = director.ask("[list] 1 open the mail: done\ns3: No, wait", &[], &timing);
        assert_eq!(all(rest).await, "NOW 2 read it\n");
        let writes = |(at, what)| matches!(what, What::Writes(_)).then_some(at);
        let told = diary.tells("").all.into_iter().map(|moment| (moment.at, moment.what));
        assert_eq!(told.filter_map(writes).collect::<Vec<_>>(), [70, 370, 460]);
        assert!(diary.tells("").to_string().contains("asks Director ("));
        assert_eq!(claude.failed(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_model_can_fail_or_stop_in_the_middle_of_a_line() {
        let (diary, claude) = asked_about(Order {
            directs: Some(vec![vec!["NOW 1 open the mail".into()], vec![], vec![]]),
            ..order()
        });
        let mut director = claude.talks(CLAUDE, Box::new(|_| INSTRUCTIONS.into()));
        assert_eq!(director.ready().await, Ok(true));
        for (wrong, ended, truncated) in [
            (Wrong::FailsAtOnce, "Director fails\n", false),
            (Wrong::StopsInALine, "Director has written all\n", true),
            (Wrong::NeverAnswers, "Director is dropped after no line\n", false),
        ] {
            claude.directs(Some(wrong));
            let timing = StreamTiming::start();
            let mut answer = director.ask("s1: Open the mail", &[], &timing);
            let first = tokio::time::timeout(Duration::from_secs(9), answer.next()).await;
            match wrong {
                Wrong::FailsAtOnce => assert!(matches!(first, Ok(Some(Err(_))))),
                Wrong::StopsInALine => assert_eq!(first, Ok(Some(Ok("NOW 1 ope".into())))),
                _ => assert!(first.is_err()),
            }
            if first.is_ok() {
                assert_eq!(answer.next().await, None);
            }
            drop(answer);
            assert_eq!(timing.truncated.get(), truncated, "{wrong:?}");
            let told = diary.tells("").to_string();
            assert!(told.ends_with(ended), "{told}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_question_without_an_answer_in_the_order_ends_the_play() {
        let (_, claude) = asked_about(order());
        let mut director = claude.talks(CLAUDE, Box::new(|_| INSTRUCTIONS.into()));
        assert_eq!(director.ready().await, Ok(true));
        let timing = StreamTiming::start();
        assert_eq!(all(director.ask("s1: Open the mail", &[], &timing)).await, "DONE\n");
        assert!(claude.failed().unwrap().contains("\"directs\""));
        claude.begins(Rc::default());
        assert_eq!(claude.failed(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn who_asks_is_known_by_what_it_was_told() {
        let (diary, claude) = asked_about(order());
        let system = Rc::new(RefCell::new("Do what they type."));
        let told = system.clone();
        let mut typed = claude.talks(CLAUDE, Box::new(move |_| (*told.borrow()).into()));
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

//! What a hand needs in a test: somebody who talks, the real list with its rules, and a session that notes for which
//! entry each line runs and holds back what nobody can take back.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use dardo_gate::early::{Early, Way};
use dardo_gate::{Question, Reply};
use dardo_kernel::Sentence;
use dardo_kernel::job::{unless, wait_until};
use dardo_kernel::testing::{Reply as Script, ScriptedModel};
use dardo_lines::{Element, LineId, Point};
use dardo_list::{Did, Ended, Given, Hand, Helpers, Id, Line, List, Step, Turn, Work};
use dardo_planner::{Ended as Ran, How};
use dardo_protocol::brain::Unread;
use dardo_text::tongue::Tongue;
use dardo_undo::{Became, Taken, TakesBack, Thing};
use futures_util::future::{LocalBoxFuture, ready};
use tokio::sync::Notify;
use tokio::sync::mpsc::unbounded_channel;
use tokio::time::{Instant, sleep};

use super::Operator;
use crate::desk::{ActingTurn, Before, Delegated, Desk, News, Note, Order, Since};
use crate::finder::Finder;
use crate::mind::Mind;
use crate::plan::Plan;
use crate::targets::Targets;
use crate::testing::{FakeDesk, World};
use crate::thinking::Thinking;
use crate::tools::Tools;

pub const HAND: Hand = Hand::Operator(0);
/// How often a hand that only waits looks whether somebody needs its turn.
pub const SOON: Duration = Duration::from_millis(50);

pub fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Until all that can happen has.
pub async fn a_while() {
    sleep(ms(5_000)).await;
}

/// The Director writes that this may begin.
pub fn now(id: Id, step: &str) -> Line {
    Line::Now(id, Step::Do(step.into()))
}

/// That it waits until they have finished.
pub fn at_the_end(id: Id, step: &str) -> Line {
    Line::Ready(id, Step::Do(step.into()))
}

/// That it is this now.
pub fn change(id: Id, step: &str) -> Line {
    Line::Change(id, Step::Do(step.into()))
}

/// It is done, with these words for them.
pub fn done(id: Id, words: &str) -> (Id, Ended) {
    (id, Ended::Done(words.into()))
}

/// The list of a session, and whoever talks to it.
pub struct Keeper {
    list: RefCell<List>,
    changed: Notify,
    ended: RefCell<Vec<(Id, Ended)>>,
    sentences: Cell<u64>,
    lines: Cell<LineId>,
}

impl Keeper {
    /// They say one more sentence.
    pub fn hears(&self, words: &str) {
        let number = self.sentences.get() + 1;
        self.sentences.set(number);
        self.changes(|list| {
            list.hears(Sentence {
                number,
                words: words.into(),
                goes_on: None,
                replaces: vec![],
                began: Instant::now(),
                ended: Instant::now(),
                may_change: true,
            });
            // Of one alone nobody asks the Director before more comes.
            list.stands(number);
        });
    }

    /// The same, and the Director writes these lines.
    pub fn says(&self, words: &str, lines: impl IntoIterator<Item = Line>) {
        self.hears(words);
        self.changes(|list| {
            list.asks().expect("there is something to ask it");
            for line in lines {
                list.tells(line, |_, _| Early::Yes(Way::Opens));
            }
            list.answered();
        });
    }

    pub fn finishes(&self) {
        self.changes(List::finishes);
    }

    pub fn changes<T>(&self, change: impl FnOnce(&mut List) -> T) -> T {
        let done = change(&mut self.list.borrow_mut());
        self.changed.notify_waiters();
        done
    }

    pub fn states(&self) -> Vec<&'static str> {
        let list = self.list.borrow();
        list.entries().iter().map(|entry| entry.state.name()).collect()
    }

    /// How entries ended since somebody asked last, as the hand said it.
    pub fn ended(&self) -> Vec<(Id, Ended)> {
        self.ended.take()
    }
}

impl Work for Keeper {
    fn next(&self, hand: Hand) -> LocalBoxFuture<'_, Vec<Given>> {
        Box::pin(wait_until(&self.changed, move || {
            let (given, _) = self.list.borrow_mut().next(hand, Instant::now());
            (!given.is_empty()).then_some(given)
        }))
    }

    fn news(&self, id: Id) -> LocalBoxFuture<'_, Turn> {
        Box::pin(wait_until(&self.changed, move || self.list.borrow_mut().turn(id)))
    }

    fn did(&self, id: Id, did: Did) {
        self.changes(|list| list.did(id, did.line));
    }

    fn ends(&self, id: Id, how: Ended) {
        self.ended.borrow_mut().push((id, how.clone()));
        self.changes(|list| list.ends(id, how));
    }

    fn has_finished(&self, id: Id) -> bool {
        self.list.borrow().has_finished(id)
    }

    fn order(&self, id: Id) -> u32 {
        self.list.borrow().get(id).map_or(0, |entry| entry.order)
    }
}

pub struct Session {
    me: Weak<Session>,
    desk: Rc<FakeDesk>,
    keeper: Rc<Keeper>,
    /// The entry that the lines are for.
    pub now: Cell<Option<Id>>,
    ran: RefCell<Vec<(Option<Id>, String)>>,
    held: RefCell<Vec<(&'static str, How)>>,
    /// Each time that the hand said that it only waits, or no longer.
    pub waits: RefCell<Vec<bool>>,
    /// Somebody else needs the turn that the hand has. It hears that within [`SOON`].
    pub wants_the_turn: Cell<bool>,
}

impl Session {
    /// That line goes out only when they have finished. Until then it ends like this.
    pub fn holds(&self, line: &'static str, how: How) {
        self.held.borrow_mut().push((line, how));
    }

    pub fn sends(&self, line: &'static str) {
        self.holds(line, How::Denied("only_after_the_end: sends".into()));
    }

    /// The lines that began since somebody asked last, each after the number of its entry.
    pub fn ran(&self) -> Vec<String> {
        let ran = self.ran.take().into_iter();
        ran.map(|(id, line)| format!("{}: {line}", id.map_or("nobody".into(), |id| id.to_string())))
            .collect()
    }

    fn refuses(&self, line: &str) -> Option<How> {
        let still_talk = self.now.get().is_some_and(|id| !self.keeper.has_finished(id));
        let held = self.held.borrow();
        let how = held.iter().find(|(held, _)| still_talk && *held == line);
        how.map(|(_, how)| how.clone())
    }
}

struct SessionTurn {
    session: Rc<Session>,
    turn: Box<dyn ActingTurn>,
    only_waits: Cell<bool>,
}

impl ActingTurn for SessionTurn {
    fn act<'a>(&'a self, line: &'a str) -> LocalBoxFuture<'a, Result<Ran, String>> {
        assert!(!self.only_waits.get(), "{line}: it says first that it goes on");
        let Session { keeper, now, ran, .. } = &*self.session;
        if let Some(how) = self.session.refuses(line) {
            return Box::pin(ready(Ok(Ran {
                line: line.into(),
                on: None,
                how,
                posted: None,
            })));
        }
        ran.borrow_mut().push((now.get(), line.into()));
        if let Some(id) = now.get() {
            let line = keeper.lines.get() + 1;
            keeper.lines.set(line);
            keeper.did(id, Did { line, on: None });
        }
        self.turn.act(line)
    }

    fn leaves_to_them<'a>(
        &'a self,
        what: &'a str,
        at: Option<Point>,
        done: LocalBoxFuture<'a, ()>,
    ) -> LocalBoxFuture<'a, Reply> {
        self.turn.leaves_to_them(what, at, done)
    }

    fn only_waits(&self, yes: bool) {
        self.only_waits.set(yes);
        self.session.waits.borrow_mut().push(yes);
    }

    fn stopped(&self) -> LocalBoxFuture<'_, ()> {
        Box::pin(async {
            while !self.session.wants_the_turn.take() {
                sleep(SOON).await;
            }
        })
    }
}

/// All but the first two is the desk of any test.
impl Desk for Session {
    fn works_for(&self, id: Option<Id>) {
        self.now.set(id);
    }
    fn take_turn(&self) -> Option<Box<dyn ActingTurn>> {
        let (session, turn) = (self.me.upgrade()?, self.desk.take_turn()?);
        Some(Box::new(SessionTurn {
            session,
            turn,
            only_waits: Cell::default(),
        }))
    }
    fn tell(&self, news: News) {
        self.desk.tell(news);
    }
    fn note(&self, note: Note<'_>) {
        self.desk.note(note);
    }
    fn begins(&self) {
        Desk::begins(&*self.desk);
    }
    fn elements(&self) -> LocalBoxFuture<'_, Option<Vec<Element>>> {
        self.desk.elements()
    }
    fn means(&self, words: &str) -> Option<String> {
        self.desk.means(words)
    }
    fn order(&self, words: &str) -> Option<Order> {
        self.desk.order(words)
    }
    fn named<'a>(&'a self, words: &'a str) -> LocalBoxFuture<'a, Option<Order>> {
        self.desk.named(words)
    }
    fn tab_alone(&self, words: &str) -> Option<u8> {
        self.desk.tab_alone(words)
    }
    fn cancel(&self, words: &str, was_busy: bool) -> Option<Order> {
        self.desk.cancel(words, was_busy)
    }
    fn first_step<'a>(&'a self, words: &'a str) -> LocalBoxFuture<'a, Option<String>> {
        self.desk.first_step(words)
    }
    fn is_ultra_fast(&self) -> bool {
        Desk::is_ultra_fast(&*self.desk)
    }
    fn tongue(&self) -> Tongue {
        Desk::tongue(&*self.desk)
    }
    fn is_dictation(&self, words: &str) -> bool {
        self.desk.is_dictation(words)
    }
    fn is_unfinished(&self, words: &str) -> bool {
        self.desk.is_unfinished(words)
    }
    fn delegate(&self, job: &str) -> Result<Delegated, String> {
        self.desk.delegate(job)
    }
    fn task(&self, what: &str, on: bool) -> Result<String, String> {
        self.desk.task(what, on)
    }
    fn tasks(&self) -> Result<String, String> {
        self.desk.tasks()
    }
    fn learn(&self, word: &str, on: bool) -> Result<(), String> {
        self.desk.learn(word, on)
    }
    fn remember(&self, what: &str, instead: Option<&str>) -> Result<String, String> {
        self.desk.remember(what, instead)
    }
    fn forget<'a>(&'a self, what: Option<&'a str>) -> LocalBoxFuture<'a, Result<String, String>> {
        self.desk.forget(what)
    }
    fn remembered(&self) -> Option<String> {
        Desk::remembered(&*self.desk)
    }
    fn agrees(&self, messages: Plan, before: Before) -> LocalBoxFuture<'_, Result<(), String>> {
        self.desk.agrees(messages, before)
    }
    fn since_their_yes(&self) -> Since {
        self.desk.since_their_yes()
    }
    fn is_paying(&self) -> bool {
        Desk::is_paying(&*self.desk)
    }
    fn paid(&self, why_not: Option<&str>) -> Result<String, String> {
        Desk::paid(&*self.desk, why_not)
    }
    fn shortcut(&self, says: &str, means: Option<&str>) -> Result<(), String> {
        self.desk.shortcut(says, means)
    }
    fn stop(&self) -> LocalBoxFuture<'_, ()> {
        self.desk.stop()
    }
    fn make_room(&self) -> LocalBoxFuture<'_, Option<String>> {
        self.desk.make_room()
    }
    fn unread(&self) -> LocalBoxFuture<'_, Option<Unread>> {
        Desk::unread(&*self.desk)
    }
    fn is_in_a_terminal(&self) -> bool {
        Desk::is_in_a_terminal(&*self.desk)
    }
    fn front_app(&self) -> Option<String> {
        Desk::front_app(&*self.desk)
    }
    fn app_asks(&self) -> LocalBoxFuture<'_, String> {
        Desk::app_asks(&*self.desk)
    }
    fn question(&self) -> Option<Question> {
        self.desk.question()
    }
    fn just_done(&self) -> Option<Question> {
        Desk::just_done(&*self.desk)
    }
    fn answer(&self, words: &str, seen: Option<&Question>) {
        self.desk.answer(words, seen);
    }
}

/// Puts back all that it is asked to, unless a test says otherwise.
pub struct Back {
    desk: Rc<FakeDesk>,
    pub became: Cell<Became>,
    /// The lines of each time, and whether it had the turn to act.
    pub took: RefCell<Vec<(Vec<LineId>, bool)>>,
}

impl TakesBack for Back {
    fn take_back<'a>(&'a self, lines: &'a [LineId]) -> LocalBoxFuture<'a, Vec<Taken>> {
        self.took.borrow_mut().push((lines.to_vec(), self.desk.is_acting()));
        let taken = Taken {
            lines: lines.to_vec(),
            what: Thing::Front,
            became: self.became.get(),
        };
        Box::pin(ready(vec![taken]))
    }
}

/// All of that, a model with its replies, and the hand.
pub struct Stage {
    pub world: Rc<World>,
    pub keeper: Rc<Keeper>,
    pub session: Rc<Session>,
    pub back: Rc<Back>,
    pub model: Rc<ScriptedModel>,
    pub mind: Mind,
    pub hand: Operator,
}

impl Stage {
    pub fn new<R: Into<Script>>(replies: impl IntoIterator<Item = R>) -> Stage {
        let (world, model) = (Rc::new(World::new()), ScriptedModel::new(replies));
        let keeper = Rc::new(Keeper {
            list: RefCell::new(List::new(Helpers::default())),
            changed: Notify::new(),
            ended: RefCell::default(),
            sentences: Cell::default(),
            lines: Cell::default(),
        });
        let session = Rc::new_cyclic(|me| Session {
            me: me.clone(),
            desk: world.desk.clone(),
            keeper: keeper.clone(),
            now: Cell::default(),
            ran: RefCell::default(),
            held: RefCell::default(),
            waits: RefCell::default(),
            wants_the_turn: Cell::default(),
        });
        let back = Rc::new(Back {
            desk: world.desk.clone(),
            became: Cell::new(Became::Back),
            took: RefCell::default(),
        });
        let finder = Finder {
            desk: session.clone(),
            ..world.finder()
        };
        let mind = Mind::new(
            Box::new(model.clone()),
            Tools::new(session.clone(), Targets::new(finder), unbounded_channel().0),
            world.eyes(),
            world.online.clone(),
            Thinking::new(session.clone()),
            20,
        );
        let hand = Operator::new(HAND, keeper.clone(), back.clone(), session.clone());
        Stage {
            world,
            keeper,
            session,
            back,
            model,
            mind,
            hand,
        }
    }

    /// The hand works while this happens, and is stopped where it is after that.
    pub async fn works<T>(&mut self, play: impl Future<Output = T>) -> T {
        let Err(played) = unless(play, self.hand.works(&mut self.mind)).await;
        played
    }

    /// What the user was told since somebody asked last.
    pub fn told(&self) -> Vec<News> {
        self.world.desk.news.take()
    }

    /// The question with that number. When the model has just started, all that it is told comes as what was before.
    pub fn reads(&self, question: usize) -> String {
        let all = self.model.prompt(question);
        let all = all
            .strip_prefix("Earlier in this conversation:\n\n[user]\n")
            .unwrap_or(&all);
        all.replace("\n\n[user]\n", "\n\n")
    }

    /// How many pictures the model got with each question.
    pub fn pictures(&self) -> Vec<usize> {
        self.model.sent.borrow().iter().map(|sent| sent.images).collect()
    }
}

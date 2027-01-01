//! What the tests of Live share: a 320x240 screen, what is on it, and
//! a session that notes what Live asks of it.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::time::Duration;

use dardo_gate::{Looked, Matter, Question, Reply};
use dardo_kernel::config::{Card, Remembered, SpokenShortcut, SpokenShortcuts, ToDo, Words};
use dardo_kernel::job::{unless, wait_until};
use dardo_kernel::online::Online;
use dardo_kernel::{Frame, FrameRing, SessionClock};
use dardo_lines::outline::pixel;
use dardo_lines::repeating::Repeating;
use dardo_lines::{Area, Element, Grammar, Point, Verb};
use dardo_list::{Id, Work};
use dardo_picture::Picture;
use dardo_planner::{Ended, FrameHold, How, Posted};
use dardo_protocol::NotDone;
use dardo_protocol::brain::Unread;
use dardo_text::tongue::Tongue;
use futures_util::future::{LocalBoxFuture, ready};
use tokio::sync::Notify;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::spawn_local;
use tokio::time::{sleep, timeout};

use crate::desk::{ActingTurn, Adds, Before, Delegated, Desk, News, Note, Order, Ordered, Since, Works};
use crate::eyes::Eyes;
use crate::finder::Finder;
use crate::plan::Plan;
use crate::targets::Targets;
use crate::theirs::THEIRS_LASTS;
use crate::tools::Tools;

const WIDTH: usize = 320;
const HEIGHT: usize = 240;
const SPOT: usize = 40;

/// One flat color, `level` bright.
pub fn view(t: f64, width: usize, height: usize, level: u8) -> Frame {
    frame(
        t,
        Picture {
            width,
            height,
            rgb: vec![level; width * height * 3],
        },
    )
}

/// A gray screen with a white square on it, from its left top corner.
pub fn screen(t: f64, square: Option<(usize, usize)>) -> Frame {
    let square = square.map(|(left, top)| Area {
        x: left as i64,
        y: top as i64,
        w: SPOT as i64,
        h: SPOT as i64,
    });
    marked(t, square.as_slice())
}

/// A gray screen where these areas are white.
pub fn marked(t: f64, areas: &[Area]) -> Frame {
    let white: Vec<_> = areas.iter().map(|area| (*area, 255)).collect();
    painted(t, &white)
}

/// The same with areas that are as bright as that, the later ones on top.
pub fn painted(t: f64, areas: &[(Area, u8)]) -> Frame {
    let mut rgb = vec![90; WIDTH * HEIGHT * 3];
    for (area, level) in areas {
        let (left, wide) = (area.x as usize, area.w as usize);
        for y in area.y as usize..(area.y + area.h) as usize {
            rgb[(y * WIDTH + left) * 3..(y * WIDTH + left + wide) * 3].fill(*level);
        }
    }
    frame(
        t,
        Picture {
            width: WIDTH,
            height: HEIGHT,
            rgb,
        },
    )
}

fn frame(t: f64, picture: Picture) -> Frame {
    Frame::new(picture.to_jpeg(90), picture.width as u32, picture.height as u32, t)
}

/// The canvas of [`World::paints`].
const CANVAS: Area = Area {
    x: 60,
    y: 10,
    w: 240,
    h: 180,
};

/// What this line of the pointer makes black there.
fn inked(line: &str) -> Vec<(Area, u8)> {
    let Some(Ok(Verb::Trace(outline))) = Grammar::default().read(line).map(|read| read.map(|cmd| cmd.verb)) else {
        return vec![];
    };
    let marks = outline.0.iter().flat_map(|stroke| stroke.marks(1.0));
    let dot = |(x, y): Point| Area {
        x: x - 1,
        y: y - 1,
        w: 3,
        h: 3,
    };
    marks.map(|mark| (dot(pixel(mark.at)), 0)).collect()
}

/// The box that asks whether one is a person.
pub fn robot(is_on: bool) -> Element {
    Element {
        role: "AXCheckBox".into(),
        title: "I'm not a robot".into(),
        value: i32::from(is_on).to_string(),
        area: Area {
            x: 100,
            y: 50,
            w: 20,
            h: 20,
        },
        ..Element::default()
    }
}

/// A 40x20 button, from its left top corner.
pub fn button(title: &str, x: i64, y: i64) -> Element {
    Element {
        role: "AXButton".into(),
        title: title.into(),
        area: Area { x, y, w: 40, h: 20 },
        ..Element::default()
    }
}

pub struct World {
    pub desk: Rc<FakeDesk>,
    pub ring: Rc<FrameRing>,
    pub hold: Rc<FrameHold>,
    pub clock: SessionClock,
    pub online: Online,
}

impl World {
    /// An app that cannot say what it shows, on an empty screen.
    pub fn new() -> World {
        let world = World {
            desk: Rc::new_cyclic(|me| FakeDesk {
                me: me.clone(),
                ..FakeDesk::default()
            }),
            ring: Rc::new(FrameRing::new(8)),
            hold: Rc::default(),
            clock: SessionClock::start(),
            online: Online::default(),
        };
        world.push_screen(0.0, None);
        world
    }

    pub fn push_screen(&self, t: f64, square: Option<(usize, usize)>) {
        self.ring.push(screen(t, square));
    }

    /// A screen that is like none of the ones before.
    pub fn show_another(&self) {
        let n = 10 * self.ring.changes() as usize;
        self.push_screen(self.clock.now(), Some((n % 250, 60 + n / 250 % 100)));
    }

    /// A paint program is in front from now on: what the pointer draws on its canvas is in the next
    /// picture.
    pub fn paints(&self) {
        let (desk, ring, clock) = (self.desk.clone(), self.ring.clone(), self.clock);
        spawn_local(async move {
            let (mut done, mut shown) = (0, None);
            let mut screen = vec![(CANVAS, 255)];
            loop {
                let lines = desk.lines.borrow()[done..].to_vec();
                done += lines.len();
                screen.extend(lines.iter().flat_map(|line| inked(line)));
                let is_ours = ring
                    .newest()
                    .zip(shown.clone())
                    .is_some_and(|(a, b)| Rc::ptr_eq(&a, &b));
                if !lines.is_empty() || !is_ours {
                    ring.push(painted(clock.now(), &screen));
                    shown = ring.newest();
                }
                sleep(Duration::from_millis(20)).await;
            }
        });
    }

    pub fn eyes(&self) -> Eyes {
        Eyes::new(self.ring.clone(), self.hold.clone(), self.clock)
    }

    pub fn finder(&self) -> Finder {
        Finder {
            desk: self.desk.clone(),
            eyes: self.eyes(),
            judge: None,
            pointer: None,
        }
    }

    pub fn tools(&self, notes: UnboundedSender<String>) -> Tools {
        Tools::new(self.desk.clone(), Targets::new(self.finder()), notes)
    }
}

impl Default for World {
    fn default() -> World {
        World::new()
    }
}

/// While they see steps, this is only about those.
pub const SHOW_THE_STEPS: &str = "show me the list";

/// How long a line takes.
pub type Lasts = fn(&str) -> Duration;

/// Every line runs, unless a test says otherwise.
#[derive(Default)]
pub struct FakeDesk {
    me: Weak<FakeDesk>,
    elements: RefCell<Option<Vec<Element>>>,
    /// How long the app takes to say those.
    pub lists_in: Cell<Duration>,
    /// How many times somebody asked for those.
    pub asked: Cell<usize>,
    /// They see the steps of what is under way.
    pub shows_steps: Cell<bool>,
    /// What the user saw and heard.
    pub news: RefCell<Vec<News>>,
    /// What it was told for a record.
    pub notes: RefCell<Vec<String>>,
    /// How many times the model was through with what they said.
    pub through: Cell<usize>,
    /// Each time that it began to think about it, and that this was over.
    pub thinks: RefCell<Vec<bool>>,
    /// What they are told things in. Like a session, it hears what they said once that
    /// is complete.
    pub tongue: Cell<Tongue>,
    /// How many times something new began.
    pub begins: Cell<usize>,
    /// The lines that got a turn, in order.
    pub lines: RefCell<Vec<String>>,
    /// How the next lines end.
    pub ends: RefCell<VecDeque<Result<How, String>>>,
    /// When the app did the next lines, if it says so.
    pub posted: Cell<Option<Posted>>,
    /// What comes of the next words, which are orders then.
    pub orders: RefCell<VecDeque<Ordered>>,
    /// The same of words that name a control, and how long it takes to find it.
    pub names: RefCell<VecDeque<Ordered>>,
    pub finds_in: Cell<Duration>,
    pub is_harmless: Cell<bool>,
    pub is_ultra_fast: Cell<bool>,
    pub draws: Cell<bool>,
    /// The model that writes the lines, as it says itself.
    pub written_by: RefCell<String>,
    pub works: RefCell<Works>,
    /// They do nothing on the computer.
    pub is_lesson: Cell<bool>,
    /// What the requests begin with that a model reads.
    pub first: RefCell<Option<String>>,
    /// The orders that began.
    pub ordered: Rc<RefCell<Vec<String>>>,
    /// The next line is one that they let pay.
    pub pays: Cell<bool>,
    is_paying: Cell<bool>,
    /// What the model said of that: why it is not paid, or that it is.
    pub paid: RefCell<Vec<Option<String>>>,
    /// What they said to cancel something, and whether that may have been the
    /// work.
    pub cancels: RefCell<Vec<(String, bool)>>,
    /// How long a line takes.
    pub takes: Cell<Duration>,
    /// Or as long as this says of it.
    pub lasts: Cell<Option<Lasts>>,
    /// How long a job takes, unless it is stopped.
    pub jobs_take: Cell<Duration>,
    /// Whoever does it can be told of more.
    pub jobs_take_more: Cell<bool>,
    stopped: Rc<Notify>,
    /// Turns taken so far.
    pub turns: Cell<usize>,
    pub stops: Cell<usize>,
    /// The conversation was, at the last of those.
    pub was_at_work: Cell<bool>,
    /// The words of each, and whether something of the conversation was under way.
    pub said_stop: RefCell<Vec<(String, bool)>>,
    /// How many times somebody had to stop for the user.
    pub rooms: Cell<usize>,
    /// What they had asked for elsewhere, and stops the next time.
    pub elsewhere: RefCell<Option<String>>,
    /// A line waits until the user answers this.
    pub asks: RefCell<Option<Question>>,
    /// What they were to do themselves, and where.
    pub theirs: RefCell<Vec<(String, Option<Point>)>>,
    just_done: RefCell<Option<Question>>,
    /// Who was on each list of messages that they were asked about.
    pub lists: RefCell<Vec<Vec<String>>>,
    /// And on each that went on without a question, since they had said yes to it.
    pub again: RefCell<Vec<Vec<String>>>,
    pub since: RefCell<Since>,
    pub answers: RefCell<Vec<Reply>>,
    /// So often they made a sound to it, and there were no words in that.
    pub heard_nothing: Cell<usize>,
    acting: Rc<Cell<bool>>,
    /// `press enter` sends what they dictate, and waits for so long in case they go on with it. Then it does now.
    pub rests: Cell<Duration>,
    is_resting: Cell<bool>,
    goes_now: Notify,
    /// Once there is one: `press enter` waits as in a session, for their yes when the list is in doubt about it, and until
    /// nothing more comes when they looked for a word.
    pub list: RefCell<Option<Rc<dyn Work>>>,
    works_for: Cell<Option<Id>>,
    /// What was sent waits, for this reason.
    pub unread: Cell<Option<Unread>>,
    /// Until something else comes in front of it.
    pub is_in_a_terminal: Cell<bool>,
    pub front_app: RefCell<Option<String>>,
    /// What the lines land on, by its name.
    pub on: RefCell<Option<String>>,
    /// What an app asks when the next lines have run.
    pub bring_up: RefCell<VecDeque<Option<&'static str>>>,
    app_asks: RefCell<Option<String>>,
    came_up: Notify,
    /// What was handed over, by its number.
    pub jobs: RefCell<Vec<String>>,
    /// What the one at work was told of since.
    pub added: Rc<RefCell<Vec<String>>>,
    /// The user's own.
    pub words: Words,
    pub shortcuts: SpokenShortcuts,
    pub to_do: ToDo,
    /// What goes on by itself: the lines that asked for it.
    pub repeats: RefCell<Vec<String>>,
    /// `None`: they want no memory.
    pub remembered: Remembered,
    /// What they are to be asked: a name, and what else the line says.
    pub offers: RefCell<Vec<Vec<String>>>,
}

impl FakeDesk {
    pub fn shows(&self, elements: impl IntoIterator<Item = Element>) {
        self.elements.replace(Some(elements.into_iter().collect()));
    }

    pub fn is_acting(&self) -> bool {
        self.acting.get()
    }

    /// `None`: the line runs. One that is in doubt waits for half a minute for their yes, and one in which they looked for
    /// a word until nothing more comes.
    async fn is_let_go(&self, line: &str) -> Option<How> {
        let (list, id) = self.list.borrow().clone().zip(self.works_for.get())?;
        if line != "press enter" || !list.has_finished(id) {
            return None;
        }
        if !list.is_in_doubt(id) {
            if list.looked_for_a_word(id) == Looked::Never {
                return None;
            }
            if !list.stay_silent(Duration::from_secs(9)).await {
                return Some(How::Denied(NotDone::OnlyAfterTheEnd.saying("sends")));
            }
            if list.looked_for_a_word(id) != Looked::Last {
                return None;
            }
        }
        self.lines.borrow_mut().push(format!("asks: {line}"));
        self.ask("Shall I?");
        let _asks = Asks(self);
        let is_answered = async {
            while self.question().is_some() {
                sleep(Duration::from_millis(1)).await;
            }
        };
        let is_answered = timeout(Duration::from_secs(30), is_answered).await.is_ok();
        match self.answers.borrow().last().filter(|_| is_answered) {
            Some(reply) if reply.is_a_yes() => {
                list.is_sure(id);
                None
            }
            Some(_) => Some(How::Denied("sends (not confirmed)".into())),
            None => Some(How::Denied("sends (nobody answered)".into())),
        }
    }

    /// As in a session without a list. Whoever hears that they go on drops this.
    async fn may_still_go_on(&self, line: &str) {
        if line == "press enter" && !self.rests.get().is_zero() {
            self.is_resting.set(true);
            let _rests = Rests(&self.is_resting);
            let _ = timeout(self.rests.get(), self.goes_now.notified()).await;
        }
    }

    fn comes_to(&self, words: &str, came: Ordered) -> Order {
        let (ordered, words) = (self.ordered.clone(), words.to_owned());
        Order {
            is_harmless: self.is_harmless.get(),
            acts: !self.is_lesson.get(),
            run: Box::pin(async move {
                ordered.borrow_mut().push(words);
                came
            }),
        }
    }

    /// A job stops. A line of the test has to end by itself.
    fn let_go(&self) -> LocalBoxFuture<'_, ()> {
        self.stopped.notify_waiters();
        Box::pin(async {
            while self.is_acting() {
                sleep(Duration::from_millis(1)).await;
            }
        })
    }

    /// An app does.
    pub fn app_asks(&self, question: &str) {
        self.app_asks.replace(Some(question.into()));
        self.came_up.notify_waiters();
    }

    pub fn ask(&self, question: &str) {
        self.asks(question, false, Matter::Line);
    }

    /// The same, but it runs in a moment, unless they say something else.
    pub fn announce(&self, question: &str) {
        self.asks(question, true, Matter::Line);
    }

    pub fn asks(&self, question: &str, by_itself: bool, matter: Matter) {
        self.asks.replace(Some(Question {
            name: question.into(),
            by_itself,
            matter,
            ..Question::default()
        }));
    }
}

impl Desk for FakeDesk {
    fn works_for(&self, id: Option<Id>) {
        self.works_for.set(id);
    }

    fn written_by(&self, model: &str) {
        self.written_by.replace(model.into());
    }

    fn tell(&self, news: News) {
        if let News::Heard {
            words, complete: true, ..
        } = &news
        {
            self.tongue.set(self.tongue.get().then(Tongue::of(words)));
        }
        match news {
            News::Through => self.through.set(self.through.get() + 1),
            News::Thinks(thinks) => self.thinks.borrow_mut().push(thinks),
            news => self.news.borrow_mut().push(news),
        }
    }

    fn note(&self, note: Note<'_>) {
        if let Note::Asks(Some(_)) = note {
            self.app_asks.take();
            self.is_paying.set(false);
        }
        self.notes.borrow_mut().push(match note {
            Note::Silent(since) => format!("silent for {} ms", since.elapsed().as_millis()),
            Note::Asks(shown) => shown.map_or("asks without a picture", |_| "asks with a picture").into(),
            note => format!("{note:?}"),
        });
    }

    fn begins(&self) {
        self.begins.set(self.begins.get() + 1);
    }

    fn elements(&self) -> LocalBoxFuture<'_, Option<Vec<Element>>> {
        self.asked.set(self.asked.get() + 1);
        Box::pin(async {
            if !self.lists_in.get().is_zero() {
                sleep(self.lists_in.get()).await;
            }
            self.elements.borrow().clone()
        })
    }

    fn means(&self, words: &str) -> Option<String> {
        let own = self.shortcuts.list();
        own.into_iter().find(|own| own.says == words).map(|own| own.means)
    }

    fn is_ultra_fast(&self) -> bool {
        self.is_ultra_fast.get()
    }

    fn works(&self) -> Works {
        self.works.borrow().clone()
    }

    fn draws(&self) -> bool {
        self.draws.get()
    }

    fn tongue(&self) -> Tongue {
        self.tongue.get()
    }

    fn order(&self, words: &str) -> Option<Order> {
        let came = self.orders.borrow_mut().pop_front()?;
        Some(self.comes_to(words, came))
    }

    fn named<'a>(&'a self, words: &'a str) -> LocalBoxFuture<'a, Option<Order>> {
        Box::pin(async move {
            let came = self.names.borrow_mut().pop_front()?;
            sleep(self.finds_in.get()).await;
            Some(self.comes_to(words, came))
        })
    }

    fn tab_alone(&self, words: &str) -> Option<u8> {
        words.parse().ok()
    }

    fn are_about_the_steps(&self, words: &str) -> bool {
        self.shows_steps.get() && words == SHOW_THE_STEPS
    }

    fn cancel(&self, words: &str, was_busy: bool) -> Option<Order> {
        self.cancels.borrow_mut().push((words.into(), was_busy));
        self.order(words)
    }

    fn first_step<'a>(&'a self, _: &'a str) -> LocalBoxFuture<'a, Option<String>> {
        Box::pin(ready(self.first.borrow().clone()))
    }

    fn is_dictation(&self, words: &str) -> bool {
        words.starts_with("type")
    }

    fn is_unfinished(&self, words: &str) -> bool {
        words.trim_end_matches('.').ends_with(" the")
    }

    fn take_turn(&self) -> Option<Box<dyn ActingTurn>> {
        let acts = Acts::begin(&self.acting)?;
        self.turns.set(self.turns.get() + 1);
        Some(Box::new(FakeTurn {
            desk: self.me.upgrade()?,
            _acts: acts,
        }))
    }

    fn delegate(&self, job: &str) -> Result<Delegated, String> {
        let acts = Acts::begin(&self.acting).ok_or("busy")?;
        let (takes, stopped, job) = (self.jobs_take.get(), self.stopped.clone(), job.to_owned());
        self.jobs.borrow_mut().push(job.clone());
        let (added, is_over) = (self.added.clone(), Rc::<Cell<bool>>::default());
        let ends = is_over.clone();
        let adds: Adds = Box::new(move |more| {
            let is_told = !is_over.get();
            added.borrow_mut().extend(is_told.then(|| more.to_owned()));
            is_told
        });
        Ok(Delegated {
            task: self.jobs.borrow().len() as u64,
            adds: self.jobs_take_more.get().then_some(adds),
            ended: Box::pin(async move {
                let ended = timeout(takes, stopped.notified()).await;
                ends.set(true);
                drop(acts);
                format!("{}: {job}", if ended.is_ok() { "stopped" } else { "done" })
            }),
        })
    }

    fn task(&self, what: &str, on: bool) -> Result<String, String> {
        self.to_do.change(|all| match on {
            true => all.push(what.into()),
            false => all.retain(|one| one != what),
        });
        Ok("ok".into())
    }

    fn tasks(&self) -> Result<String, String> {
        Ok(self.to_do.list().join("\n"))
    }

    fn repeat(&self, line: Repeating) -> LocalBoxFuture<'_, Result<String, String>> {
        self.repeats.borrow_mut().push(line.to_string());
        Box::pin(ready(Ok("ok".into())))
    }

    fn goes_on(&self) -> Option<String> {
        let repeats = self.repeats.borrow();
        (!repeats.is_empty()).then(|| repeats.join("; "))
    }

    fn learn(&self, word: &str, on: bool) -> Result<(), String> {
        self.words.learn(word, on)
    }

    fn remember(&self, what: &str, instead: Option<&str>) -> Result<String, String> {
        let kept = self.remembered.change(|all| {
            all.retain(|one| Some(one.as_str()) != instead);
            all.push(what.into());
        });
        kept.map(|()| "ok".into()).ok_or("they want no memory".into())
    }

    fn know(&self, name: &str, parts: &[String]) -> Result<String, String> {
        let kept = self.remembered.change_book(|book| {
            book.cards.retain(|card| card.name != name);
            book.cards.push(Card {
                name: name.into(),
                text: parts.join("\n"),
                ..Card::default()
            });
        });
        kept.map(|()| "ok".into()).ok_or("they want no memory".into())
    }

    fn offer(&self, name: &str, parts: &[String]) -> Result<(), String> {
        self.remembered.book().ok_or("they want no memory")?;
        let offer = [&[name.to_owned()], parts].concat();
        self.offers.borrow_mut().push(offer);
        Ok(())
    }

    /// Like a session, it asks them in a turn of its own.
    fn forget<'a>(&'a self, what: Option<&'a str>) -> LocalBoxFuture<'a, Result<String, String>> {
        Box::pin(async move {
            if what.is_none() && self.is_acting() {
                return Err("busy".into());
            }
            let gone = self
                .remembered
                .change(|all| all.retain(|one| what.is_some_and(|what| one != what)));
            gone.map(|()| "ok".into()).ok_or("they want no memory".into())
        })
    }

    fn remembered(&self) -> Option<String> {
        self.remembered.told()
    }

    /// Like a session, it asks them in a turn of its own.
    fn agrees(&self, messages: Plan, before: Before) -> LocalBoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            if let Before::GoesOn(_) = before {
                self.again.borrow_mut().push(messages.readers());
                return Ok(());
            }
            let _acts = Acts::begin(&self.acting).ok_or("busy")?;
            self.lists.borrow_mut().push(messages.readers());
            self.tell(News::Plan(messages));
            self.ask("messages");
            let _asks = Asks(self);
            while self.question().is_some() {
                sleep(Duration::from_millis(1)).await;
            }
            match self.answers.borrow().last() {
                Some(reply) if reply.is_a_yes() => Ok(()),
                _ => Err("they did not say yes".into()),
            }
        })
    }

    fn since_their_yes(&self) -> Since {
        self.since.borrow().clone()
    }

    fn is_paying(&self) -> bool {
        self.is_paying.get()
    }

    fn paid(&self, why_not: Option<&str>) -> Result<String, String> {
        self.paid.borrow_mut().push(why_not.map(str::to_owned));
        Ok("ok".into())
    }

    fn shortcut(&self, says: &str, means: Option<&str>) -> Result<(), String> {
        let means = means.ok_or("they have none")?;
        let new = SpokenShortcut {
            says: says.into(),
            means: means.into(),
        };
        self.shortcuts.change(|own| own.push(new));
        Ok(())
    }

    fn hears_a_stop(&self, words: &str, was_at_work: bool) {
        self.said_stop.borrow_mut().push((words.into(), was_at_work));
    }

    /// Like a session, it waits until whoever acts has let go.
    fn stop(&self, was_at_work: bool) -> LocalBoxFuture<'_, ()> {
        self.stops.set(self.stops.get() + 1);
        self.was_at_work.set(was_at_work);
        self.let_go()
    }

    fn make_room(&self) -> LocalBoxFuture<'_, Option<String>> {
        self.rooms.set(self.rooms.get() + 1);
        Box::pin(async {
            self.let_go().await;
            self.elsewhere.take()
        })
    }

    fn unread(&self) -> LocalBoxFuture<'_, Option<Unread>> {
        Box::pin(ready(self.unread.take()))
    }

    fn is_in_a_terminal(&self) -> bool {
        self.is_in_a_terminal.get()
    }

    fn front_app(&self) -> Option<String> {
        self.front_app.borrow().clone()
    }

    fn app_asks(&self) -> LocalBoxFuture<'_, String> {
        Box::pin(wait_until(&self.came_up, || self.app_asks.take()))
    }

    fn may_go_on(&self) -> bool {
        self.is_resting.get()
    }

    fn goes_now(&self) {
        self.goes_now.notify_waiters();
    }

    fn question(&self) -> Option<Question> {
        self.asks.borrow().clone()
    }

    fn just_done(&self) -> Option<Question> {
        self.just_done.borrow().clone()
    }

    fn answer(&self, words: &str, seen: Option<&Question>) {
        if words.is_empty() && seen.is_some() {
            self.heard_nothing.set(self.heard_nothing.get() + 1);
        }
        let reply = self.question().and_then(|question| question.reply(words, seen));
        if reply.is_some() {
            self.asks.take();
        }
        self.answers.borrow_mut().extend(reply);
    }
}

/// Somebody has the one turn, until this is dropped.
struct Acts(Rc<Cell<bool>>);

impl Acts {
    fn begin(acting: &Rc<Cell<bool>>) -> Option<Acts> {
        (!acting.replace(true)).then(|| Acts(acting.clone()))
    }
}

impl Drop for Acts {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

struct FakeTurn {
    desk: Rc<FakeDesk>,
    _acts: Acts,
}

impl ActingTurn for FakeTurn {
    fn act<'a>(&'a self, line: &'a str) -> LocalBoxFuture<'a, Result<Ended, String>> {
        Box::pin(async move {
            if let Some(how) = self.desk.is_let_go(line).await {
                let line = line.into();
                return Ok(Ended {
                    line,
                    on: None,
                    how,
                    posted: None,
                    may_have_sent: false,
                });
            }
            self.desk.may_still_go_on(line).await;
            self.desk.lines.borrow_mut().push(line.into());
            let lasts = self.desk.lasts.get().map(|lasts| lasts(line));
            sleep(lasts.unwrap_or(self.desk.takes.get())).await;
            let asks = Asks(&self.desk);
            while self.desk.question().is_some() {
                sleep(Duration::from_millis(1)).await;
            }
            drop(asks);
            if let Some(question) = self.desk.bring_up.borrow_mut().pop_front().flatten() {
                self.desk.app_asks(question);
            }
            if self.desk.pays.take() {
                self.desk.is_paying.set(true);
            }
            let how = self.desk.ends.borrow_mut().pop_front().unwrap_or(Ok(How::Ran));
            how.map(|how| Ended {
                line: line.into(),
                on: self.desk.on.borrow().clone(),
                how,
                posted: self.desk.posted.get(),
                may_have_sent: line == "press enter",
            })
        })
    }

    /// Like a session, for so long at most.
    fn leaves_to_them<'a>(
        &'a self,
        what: &'a str,
        at: Option<Point>,
        done: LocalBoxFuture<'a, ()>,
    ) -> LocalBoxFuture<'a, Reply> {
        Box::pin(async move {
            let desk = &self.desk;
            desk.theirs.borrow_mut().push((what.into(), at));
            desk.asks(what, false, Matter::Theirs);
            let _asks = Asks(desk);
            let answered = async {
                while desk.question().is_some() {
                    sleep(Duration::from_millis(1)).await;
                }
                desk.answers.borrow().last().cloned()
            };
            match timeout(THEIRS_LASTS, unless(done, answered)).await {
                Ok(Ok(reply)) => reply.unwrap_or(Reply::Nothing),
                Ok(Err(())) => {
                    desk.just_done.replace(desk.question());
                    Reply::Yes
                }
                Err(_) => Reply::Nothing,
            }
        })
    }
}

/// A line that waits until this is dropped.
struct Rests<'a>(&'a Cell<bool>);

impl Drop for Rests<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

/// Whoever drops a line has no question any more.
struct Asks<'a>(&'a FakeDesk);

impl Drop for Asks<'_> {
    fn drop(&mut self) {
        self.0.asks.take();
    }
}

/// Somebody talks, as the microphone hears it at 24 kHz.
pub fn speech(ms: usize) -> Vec<i16> {
    let tone = |i: usize| (6_000.0 * (std::f64::consts::TAU * 200.0 * i as f64 / 24_000.0).sin()) as i16;
    (0..24 * ms).map(tone).collect()
}

/// A chair, paper, somebody who breathes: as loud as that, and nobody talks.
pub fn scraping(ms: usize) -> Vec<i16> {
    let next = |last: &u32| Some(last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
    let hiss = std::iter::successors(Some(3), next).map(|it: u32| (it >> 18) as i16 - 8_192);
    hiss.take(24 * ms).collect()
}

/// Nobody does, and a room is never without any sound.
pub fn quiet(ms: usize) -> Vec<i16> {
    vec![1; 24 * ms]
}

/// The microphone is off.
pub fn turned_off(ms: usize) -> Vec<i16> {
    vec![0; 24 * ms]
}

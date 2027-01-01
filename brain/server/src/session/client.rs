//! The app at the other end: the lines it runs and the questions it answers.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::future::pending;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use dardo_gate::{Effect, Effects, Keyboard, Matter, Question, Reply, is_still};
use dardo_instant::Last;
use dardo_kernel::SessionClock;
use dardo_kernel::job::{unless, wait_until};
use dardo_kernel::shared::Shared;
use dardo_lines::outline::lasts;
use dardo_lines::{Command, Element, Grammar, Page, Verb};
use dardo_live::{NOT_UNDERSTOOD, PAST_LASTS, THEIRS_LASTS};
use dardo_planner::LineId;
use dardo_protocol::brain::{
    AxResult, CommandResult, CommandResults, ConfirmReply, DrawEvent, DrawKind, Speaker, Unread,
};
use dardo_protocol::ends::Works;
use dardo_protocol::{AxPlace, AxQuery, Commands, ConfirmRequest, Label, Payment, Say, ToSend, WireCommand, ev};
use dardo_text::tongue::Tongue;
use serde_json::Value;
use tokio::sync::Notify;
use tokio::time::{Instant, sleep, timeout};

use super::app_asks::AppQuestions;
use super::offers::Offers;
use super::paying::Paying;
use super::reported::{Reported, name};
use super::sent::Sent;
use super::told_in::ToldIn;
use super::waiting::Waiting;
use super::ways::Ways;
use super::wire::Wire;

const RUNS_WITHIN: Duration = Duration::from_secs(30);
/// A screen has up to three points for a pixel of its picture, and an app that is busy slows a pen down.
const DRAWS_WITHIN: u32 = 4;
/// How long the user may think about a line. No answer is a no. Money has no such end:
/// whoever looks for their card needs longer, and comes back to it.
const CONFIRMS_WITHIN: Duration = Duration::from_secs(60);
/// The app counts that, and stands still while they talk. When it says nothing so much
/// later either, it is gone.
const ANSWERS_LATER: Duration = Duration::from_secs(60);
pub const LISTS_WITHIN: Duration = Duration::from_secs(2);
/// Of one element only. A line waits for it.
pub const TELLS_WITHIN: Duration = Duration::from_millis(300);
/// Of what a line would press. Nobody is asked about a "Delete" whose name came
/// too late, so an app that is busy, or that reads a list first, gets longer.
pub const NAMES_WITHIN: Duration = Duration::from_millis(1500);
/// So long a browser takes, at most, to tell of a page that has just opened:
/// Chrome did after 13 s, of 10,000 rows on a slow machine.
const HAS_SAID_IT_WITHIN: Duration = Duration::from_secs(15);
/// After an app that never told it. Chrome tells of a page of 3,000 rows after 1 s.
const SAYS_IT_SOON: Duration = Duration::from_secs(2);
/// The app gives up after 5 s.
const LOOKS_WITHIN: Duration = Duration::from_secs(7);
/// It gives a busy app three seconds to say what is in its windows, and reads
/// the programs besides.
const AT_WORK_WITHIN: Duration = Duration::from_secs(6);
/// It only measures its letters, but may be at something else.
const FITS_WITHIN: Duration = Duration::from_secs(2);
/// How often somebody looks whether what they are to pay with is still there.
const LOOKS_EVERY: Duration = Duration::from_secs(3);
/// The same at the page of a field, whose browser is about to tell what was typed.
const LOOKS_AGAIN: Duration = Duration::from_millis(100);
/// Once it was seen that they have done what only they can, they may begin to say so for so long.
const SAY_SO_WITHIN: Duration = Duration::from_secs(2);
/// A message that goes out by their yes to a list waits for so long, at most, to know what they say.
const HEARS_THEM_OUT: Duration = Duration::from_secs(4);
/// So long the app shows what comes to them again and again, and an "OK" may be to that.
const OK_TO_THAT: Duration = Duration::from_secs(20);
/// Whoever spoke over the voice of the app is heard so soon after that is known.
const OVER_VOICE: Duration = Duration::from_secs(3);

pub struct Client {
    pub wire: Rc<Wire>,
    pub reported: Reported,
    pub app_questions: AppQuestions,
    pub offers: Offers,
    /// The buttons under what did not work.
    pub ways: Ways,
    /// What the lines hold down there.
    pub keyboard: Rc<Keyboard>,
    /// For "again", "a bit more" and "close it", whoever did it.
    pub last: RefCell<Option<Last>>,
    /// When the keys are where the last line put them, at the earliest.
    pub settles: Cell<f64>,
    /// What has the keys was waited for in vain, and no app has answered since.
    is_mute: Cell<bool>,
    pub tongue: ToldIn,
    /// How many lines began so far. The next one has the next number.
    lines: Cell<LineId>,
    questions: Cell<u64>,
    results: Waiting<CommandResult>,
    confirms: Waiting<Reply>,
    /// The line that waits for the user goes by itself.
    announced: Cell<bool>,
    matter: Cell<Matter>,
    /// What the line that waits would do, if anybody knows.
    does: RefCell<Effects>,
    /// The same question in other words, for who says yes and not to what.
    again: RefCell<Option<Again>>,
    /// What waits is a [`Silence::NoLater`].
    may_be_away: Cell<bool>,
    /// Then: they said or heard something else since they were asked, and a yes alone may be to that.
    talked_since: Cell<bool>,
    /// When something came to them by itself last, such as a reminder.
    told: Cell<Option<Instant>>,
    /// Whoever has said nothing to it by then says no, as the app counts it.
    until: Cell<Option<Instant>>,
    /// The words of their no to the last one.
    no: RefCell<Option<String>>,
    /// See [`Client::noes`].
    noes: Cell<usize>,
    /// What only they could do, and when it was seen that they had.
    done: RefCell<Option<(Question, Instant)>>,
    /// They were away, and nobody answered: [`Silence::NoLater`].
    unanswered: Notify,
    /// For their ears: whether one waited when they began to talk.
    asked: Arc<AtomicBool>,
    talk: Cell<Talks>,
    /// When the app heard somebody over its own voice, which reads the questions
    /// aloud, and whether that is what they are saying now.
    spoken_over: Cell<Option<Instant>>,
    is_over_voice: Cell<bool>,
    /// It is known what they said.
    understood: Notify,
    /// To a program in a terminal.
    sent: Sent,
    found: Waiting<AxResult>,
}

/// The app that has a place of the screen did not say what is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoAnswer;

/// What they are saying, in the open conversation or with the talk keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Talks {
    /// Nothing, or it is known what.
    #[default]
    No,
    Yes,
    /// They have finished since then. The words can come later, or never when it was a noise.
    Silent(Instant),
}

/// What it is to a question when they say nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silence {
    /// The app says yes for them, unless they say something while it counts down.
    Yes,
    /// They are there. Money waits until they answer, and all else for a minute.
    No,
    /// They may be away. It waits as long as a conversation does, money too: whoever comes back later is not to
    /// find that nothing went on meanwhile.
    NoLater,
}

impl Silence {
    /// Of a question that they are there for.
    pub fn of(by_itself: bool) -> Silence {
        if by_itself { Silence::Yes } else { Silence::No }
    }
}

/// Money that goes out by what they are asked.
#[derive(Default)]
pub struct Money {
    /// What they are asked once they said yes, and not that it pays.
    pub again: String,
    /// `None`: whoever reads that text may pay by it, and nothing says that this is a payment.
    pub payment: Option<Payment>,
    /// For an app that shows what comes of it.
    pub paying: Option<Rc<Paying>>,
}

/// The words of a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wording {
    /// All of it, as somebody says it.
    pub summary: String,
    /// The same in parts, for a card of its own: only where the other card cuts `summary` off.
    pub message: Option<ToSend>,
}

impl From<String> for Wording {
    fn from(summary: String) -> Wording {
        Wording { summary, message: None }
    }
}

impl From<&str> for Wording {
    fn from(summary: &str) -> Wording {
        summary.to_owned().into()
    }
}

/// What they are asked.
struct Asks {
    line: Option<LineId>,
    words: Wording,
    /// The language of `words` and `again`.
    told_in: Tongue,
    silence: Silence,
    matter: Matter,
    does: Effects,
    /// What they are asked once they said yes, and not to what.
    again: Option<String>,
    /// The time that they have, unless it is about money and they are there.
    within: Duration,
    payment: Option<Payment>,
    paying: Option<Rc<Paying>>,
}

struct Again {
    request: ConfirmRequest,
    /// It waits until then.
    until: Instant,
}

impl Client {
    /// `tongue`: see [`Config::tongue`](dardo_kernel::Config::tongue).
    pub fn new(wire: Rc<Wire>, asked: Arc<AtomicBool>, tongue: Shared<Tongue>) -> Client {
        Client {
            offers: Offers::new(wire.clone()),
            ways: Ways::default(),
            wire,
            reported: Reported::default(),
            app_questions: AppQuestions::default(),
            keyboard: Rc::default(),
            last: RefCell::default(),
            settles: Cell::default(),
            is_mute: Cell::default(),
            tongue: ToldIn::new(tongue),
            lines: Cell::default(),
            questions: Cell::default(),
            results: Waiting::default(),
            confirms: Waiting::default(),
            announced: Cell::default(),
            matter: Cell::default(),
            does: RefCell::default(),
            again: RefCell::default(),
            may_be_away: Cell::default(),
            talked_since: Cell::default(),
            told: Cell::default(),
            until: Cell::default(),
            no: RefCell::default(),
            noes: Cell::default(),
            done: RefCell::default(),
            unanswered: Notify::new(),
            asked,
            talk: Cell::default(),
            spoken_over: Cell::default(),
            is_over_voice: Cell::default(),
            understood: Notify::new(),
            sent: Sent::default(),
            found: Waiting::default(),
        }
    }

    /// What it did last is in an app behind their windows, and the next keys go to the one in front of them: "send it"
    /// needs a model, which goes there first.
    pub fn leaves_it_behind(&self) {
        self.last.replace_with(|last| last.take().filter(|last| !last.waits()));
    }

    /// The agent did or showed something, which the next words can be about.
    pub fn did(&self, last: Last) {
        let before = self.last.take();
        self.last.replace(Some(last.after(before)));
    }

    /// Whether that is all about what stays until they close it, which has no
    /// name. It is gone, and no words are about it.
    pub fn closed(&self, event: &DrawEvent) -> bool {
        let has_no_name = event.ids.iter().flatten().next().is_none();
        let goes = match event.kind {
            DrawKind::Cleared => true,
            DrawKind::Dismissed => has_no_name,
            _ => false,
        };
        if goes {
            self.ways.are_gone();
        }
        let open = self.last.borrow_mut().take_if(|last| goes && last.is_open());
        open.is_some() && has_no_name
    }

    /// Nothing acts now. The app lets go of every key when it hears so.
    pub fn rest(&self, label: Label) {
        self.keyboard.restore_held(BTreeSet::new());
        self.wire.show(label);
    }

    pub fn ran(&self, CommandResults { results }: CommandResults) {
        for result in results {
            if is_observed(&result, "unread") {
                self.sent.one_more();
            }
            self.results.answer(&result.cmd_id.clone(), result);
        }
    }

    pub fn confirmed(&self, ConfirmReply { confirm_id, approved }: ConfirmReply) {
        // Their silence is a no, too, and not one that they said.
        let is_in_time = self.until.get().is_some_and(|until| Instant::now() < until);
        self.no.replace((!approved && is_in_time).then(|| "no".into()));
        self.confirms.answer(&confirm_id, approved.into());
    }

    /// What they said to the last question, when that was a no. A click on it says as much as the
    /// word. `None`: they did not say anything.
    pub fn said_no(&self) -> Option<String> {
        self.no.take()
    }

    /// A line that waits for the user, until they have answered.
    pub fn question(&self) -> Option<Question> {
        let name = self.confirms.open()?;
        Some(Question {
            name,
            by_itself: self.announced.get(),
            matter: self.matter.get(),
            does: self.does.borrow().clone(),
            tongue: self.tongue.now(),
        })
    }

    /// What only they could do, when it was seen a moment ago that they had: they may be saying
    /// so just now.
    pub fn just_done(&self) -> Option<Question> {
        let done = self.done.borrow();
        let (question, at) = done.as_ref()?;
        (at.elapsed() < SAY_SO_WITHIN).then(|| question.clone())
    }

    /// The user begins to talk. What they say can be the answer to a line that
    /// waits for them now, and to no later one.
    pub fn begins(&self) -> Option<Question> {
        self.talk.set(Talks::Yes);
        let spoken_over = self.spoken_over.take();
        self.is_over_voice
            .set(spoken_over.is_some_and(|at| at.elapsed() < OVER_VOICE));
        let is_offered = self.offers.begins();
        let question = self.question().or_else(|| self.just_done());
        self.asked.store(question.is_some() || is_offered, Ordering::Relaxed);
        question
    }

    /// What comes next they said before the app was silent. That is no yes: they
    /// had not heard the question to its end, and it could be the voice itself.
    pub fn is_spoken_over(&self) {
        self.spoken_over.set(Some(Instant::now()));
        self.is_over_voice.set(true);
    }

    /// They have finished, and nobody has said yet what it was.
    pub fn falls_silent(&self) {
        if self.talk.get() == Talks::Yes {
            self.talk.set(Talks::Silent(Instant::now()));
        }
    }

    /// Whoever has to know what they said does, or it was nothing.
    pub fn is_understood(&self) {
        self.talk.set(Talks::No);
        self.understood.notify_waiters();
    }

    /// The conversation is through with all that they said. They can be saying more by now.
    pub fn is_through(&self) {
        if self.talk.get() != Talks::Yes {
            self.is_over_voice.set(false);
            self.is_understood();
        }
    }

    /// Nothing waits for them, and they say nothing.
    pub fn is_at_rest(&self) -> bool {
        self.question().is_none() && self.they_talk().is_none()
    }

    /// Ends when it is known what they are saying, and does not wait for long. `None`: they say
    /// nothing.
    pub fn they_talk(&self) -> Option<impl Future<Output = ()>> {
        let within = match self.talk.get() {
            Talks::No => return None,
            Talks::Yes => HEARS_THEM_OUT,
            Talks::Silent(since) => HEARS_THEM_OUT.checked_sub(since.elapsed())?,
        };
        let is_known = move || (self.talk.get() == Talks::No).then_some(());
        Some(async move {
            // Then it goes on without that.
            let _ = timeout(within, wait_until(&self.understood, is_known)).await;
        })
    }

    /// Whether they said that to a line that waits for them. `seen`: the one
    /// that was there when they began.
    pub fn hears(&self, words: &str, seen: Option<&Question>) -> bool {
        let question = self.question();
        let reply = question.as_ref().and_then(|question| question.reply(words, seen));
        // Money goes by no yes that does not say so.
        let may_be_to_another = self.talked_since.get() && self.matter.get() == Matter::Line;
        if may_be_to_another && reply.as_ref().is_some_and(Reply::is_a_yes) {
            self.asks_again();
            return true;
        }
        match question.zip(reply) {
            Some((question, reply)) => {
                self.no.replace((reply == Reply::No).then(|| words.into()));
                self.confirms.answer(&question.name, reply);
                true
            }
            // They clicked on it, too, only say thanks, or do not say to what they say yes.
            None => {
                let still_waits = self.question().filter(|now| seen.is_some_and(|seen| seen.is_same(now)));
                let is_to_it = still_waits.is_some_and(|now| now.says_too_little(words));
                if is_to_it {
                    self.asks_again();
                }
                is_to_it || seen.is_some_and(|seen| seen.stays_or_goes(words))
            }
        }
    }

    /// The same of what they said aloud. A yes over the voice of the app lets nothing
    /// go, and is for nobody else either.
    pub fn hears_said(&self, words: &str, seen: Option<&Question>) -> bool {
        let is_yes = |line: &Question| line.reply(words, seen).is_some_and(|reply| reply.is_a_yes());
        self.is_over_voice.get() && seen.is_some_and(is_yes) || self.hears(words, seen)
    }

    /// They said this, and it may be to something else than what waits for them.
    pub fn overhears(&self, words: &str) {
        self.offers.overhears(words, self.tongue.now());
        let is_to_it = |question: Question| question.stays_or_goes(words);
        if !self.question().is_some_and(is_to_it) {
            self.may_be_to_another();
        }
    }

    /// A few words for the user, and what they say then can be to these.
    pub fn says(&self, said: impl Into<Say>) {
        self.wire.say(said);
        self.talks_on();
    }

    /// Something comes to them by itself just now, such as a reminder. An "OK" may be to that, and to no question that
    /// waits, or that somebody asks a moment later.
    pub fn told(&self) {
        self.told.set(Some(Instant::now()));
        self.talks_on();
    }

    /// They said or heard something else since they were asked, and a yes may be to that.
    pub fn talks_on(&self) {
        self.offers.goes(true);
        self.may_be_to_another();
    }

    fn may_be_to_another(&self) {
        self.talked_since.set(self.may_be_away.get());
        if let Matter::Messages { .. } = self.matter.get() {
            self.matter.set(Matter::Messages { talked_since: true });
        }
    }

    /// It still waits. Of money they hear once what to say, and of messages each time that
    /// they said yes to something else, or so it seems: a yes is to them now.
    fn asks_again(&self) {
        let Some(mut again) = self.again.take() else {
            return;
        };
        if self.matter.get() == Matter::Money {
            return self.wire.tell(ev::CONFIRM_REQUEST, &again.request);
        }
        let left = again.until.saturating_duration_since(Instant::now());
        again.request.countdown_s = left.as_secs_f64();
        self.wire.tell(ev::CONFIRM_REQUEST, &again.request);
        self.talked_since.set(false);
        if let Matter::Messages { .. } = self.matter.get() {
            self.matter.set(Matter::Messages { talked_since: false });
        }
        self.again.replace(Some(again));
    }

    /// Nobody will ever know what they said with the talk keys, and that is no
    /// yes.
    pub fn misheard(&self) {
        self.misses_it();
        self.is_understood();
    }

    /// The same, while what they said before that is still read. That can be about whatever waits.
    pub fn misses_it(&self) {
        self.hears(NOT_UNDERSTOOD, None);
        self.wire.talks(Speaker::User, false);
        self.falls_silent();
    }

    pub fn listed(&self, result: AxResult) {
        self.found.answer(&result.query_id.clone(), result);
    }

    pub fn begin_line(&self) -> LineId {
        self.lines.set(self.lines.get() + 1);
        self.last_line()
    }

    pub fn last_line(&self) -> LineId {
        self.lines.get()
    }

    /// Have the app run a line. It is on its way when this returns; the
    /// answer is what the app says about it, or why it did not run.
    pub fn run(&self, cmd: WireCommand) -> impl Future<Output = Result<CommandResult, String>> {
        let answer = self.results.listen(&cmd.cmd_id);
        let within = RUNS_WITHIN + DRAWS_WITHIN * draws_for(&cmd.line);
        self.wire.tell(ev::COMMANDS, &Commands { cmds: vec![cmd] });
        async move {
            match answer.within(within).await {
                Some(result) if result.ok => Ok(result),
                Some(CommandResult { error: Some(why), .. }) if !why.is_empty() => Err(why),
                _ => Err("no acknowledgement".into()),
            }
        }
    }

    /// What the user says to a line, or to something else that needs their yes.
    /// `by_itself`: the app says yes for them, unless they say something while it
    /// counts down.
    pub async fn confirm(&self, line: Option<LineId>, summary: String, by_itself: bool) -> Reply {
        let summary = (summary.into(), self.tongue.now());
        self.asks(line, summary, Silence::of(by_itself), None, Effects::new(), pending())
            .await
    }

    /// The same. A question about `money` also ends when what it is about is `gone`. `does`: what the line does, if
    /// anybody knows. `told_in`: the language of `summary`, which need not be the one that they talk in by now.
    pub async fn asks(
        &self,
        line: Option<LineId>,
        (words, told_in): (Wording, Tongue),
        silence: Silence,
        money: Option<Money>,
        does: Effects,
        gone: impl Future<Output = ()>,
    ) -> Reply {
        let matter = money.as_ref().map_or(Matter::Line, |_| Matter::Money);
        let (again, payment, paying) = match money {
            Some(Money { again, payment, paying }) => (Some(again), payment, paying),
            None => (None, None, None),
        };
        let again = again.or_else(|| (silence == Silence::NoLater).then(|| words.summary.clone()));
        let within = match silence {
            Silence::Yes | Silence::No => CONFIRMS_WITHIN,
            Silence::NoLater => PAST_LASTS,
        };
        let asks = Asks {
            line,
            words,
            told_in,
            silence,
            matter,
            does,
            again: again.filter(|_| silence != Silence::Yes),
            within,
            payment,
            paying,
        };
        self.waits_for(asks, gone).await
    }

    /// What they say to several messages at once, which they see on a list. They may be
    /// away when it is there, and it waits for them as long as a conversation does. `again`:
    /// what they are asked when they talked of something else, and say yes.
    pub async fn agrees(&self, words: Wording, again: String) -> Reply {
        let asks = Asks {
            line: None,
            words,
            told_in: self.tongue.now(),
            silence: Silence::No,
            matter: Matter::Messages { talked_since: false },
            does: [Effect::Sends].into(),
            again: Some(again),
            within: PAST_LASTS,
            payment: None,
            paying: None,
        };
        self.waits_for(asks, pending()).await
    }

    /// `what` only they can do, and nobody is asked anything. A yes says that they have done it,
    /// and so does it when `done` ends: then that can be seen.
    pub async fn leaves_to_them(&self, what: String, done: impl Future<Output = ()>) -> Reply {
        let done = async {
            done.await;
            self.done
                .replace(self.question().map(|question| (question, Instant::now())));
        };
        let asks = Asks {
            line: None,
            words: what.into(),
            told_in: self.tongue.now(),
            silence: Silence::No,
            matter: Matter::Theirs,
            does: Effects::new(),
            again: None,
            within: THEIRS_LASTS,
            payment: None,
            paying: None,
        };
        match self.waits_for(asks, done).await {
            Reply::Gone => Reply::Yes,
            reply => reply,
        }
    }

    /// `gone`: what it is about is, and nobody has to answer. Only money and what they do
    /// themselves can be.
    async fn waits_for(&self, asks: Asks, gone: impl Future<Output = ()>) -> Reply {
        let Asks {
            line,
            words: Wording { summary, message },
            told_in,
            silence,
            matter,
            does,
            again,
            within,
            payment,
            paying,
        } = asks;
        self.offers.goes(true);
        let by_itself = silence == Silence::Yes;
        let id = self.next_question("ask");
        let answer = self.confirms.listen(&id);
        self.announced.set(by_itself);
        self.matter.set(matter);
        self.may_be_away.set(silence == Silence::NoLater);
        self.talked_since.set(false);
        if self.told.get().is_some_and(|at| at.elapsed() < OK_TO_THAT) {
            self.talks_on();
        }
        self.until.set(Some(Instant::now() + within));
        let names = Effect::names(&does);
        self.does.replace(does);
        self.wire.show(Label::Asking);
        let is_money = matter == Matter::Money;
        let request = ConfirmRequest {
            confirm_id: id,
            cmd_id: line.map(name),
            summary,
            language: Some(told_in.texts().writing.code.into()),
            countdown_s: within.as_secs_f64(),
            by_itself: by_itself.then_some(true),
            pays: is_money.then_some(true),
            payment,
            message,
            theirs: (matter == Matter::Theirs).then_some(true),
            does: Some(names).filter(|names| !names.is_empty()),
        };
        if let Some(paying) = &paying {
            paying.asks(&request.confirm_id, told_in);
        }
        self.wire.tell(ev::CONFIRM_REQUEST, &request);
        self.again.replace(again.map(|summary| Again {
            request: ConfirmRequest { summary, ..request },
            until: Instant::now() + within,
        }));
        let reply = match (matter, silence) {
            (Matter::Money, Silence::No) => unless(gone, answer.comes()).await.unwrap_or(Some(Reply::Gone)),
            // The app counts nothing of these.
            (Matter::Theirs, _) | (Matter::Money, Silence::NoLater) => {
                unless(gone, answer.within(within)).await.unwrap_or(Some(Reply::Gone))
            }
            _ => answer.within(within + ANSWERS_LATER).await,
        };
        self.again.take();
        let reply = reply.unwrap_or(Reply::Nothing);
        // The app says no for them when it has counted down, and they said nothing.
        let is_unanswered = reply == Reply::Nothing || reply == Reply::No && self.no.borrow().is_none();
        if silence == Silence::NoLater && is_unanswered {
            self.unanswered.notify_one();
        }
        if matches!(reply, Reply::No | Reply::Else(_)) {
            self.noes.set(self.noes.get() + 1);
        }
        // Before the label, which says of any other question only that it is answered.
        if let Some(paying) = paying {
            paying.hears(&reply);
        }
        self.wire.show(Label::Working);
        reply
    }

    /// So many questions have come to no yes, since they said no or something else to them.
    pub fn noes(&self) -> usize {
        self.noes.get()
    }

    /// Ends when a question of [that kind](Silence::NoLater) had no answer.
    pub async fn nobody_answers(&self) {
        self.unanswered.notified().await;
    }

    /// What accessibility lists now, in frame pixels. `None`: no answer in that
    /// time.
    pub async fn elements(&self, within: Duration) -> Option<Vec<Element>> {
        self.list(AxQuery::default(), within).await
    }

    /// Of that only the window in front and what is open over it: a list that is
    /// there sooner.
    pub async fn in_front(&self, within: Duration) -> Option<Vec<Element>> {
        let query = AxQuery {
            front: Some(true),
            ..AxQuery::default()
        };
        self.whole(query, within).await
    }

    /// What a click there would press, of an app that can `ax.at`. An error: nobody gave an answer, and it may be
    /// anything.
    pub async fn under(&self, at: AxPlace) -> Result<Option<Element>, NoAnswer> {
        let query = AxQuery {
            at: Some(at),
            ..AxQuery::default()
        };
        self.one(query, NAMES_WITHIN).await
    }

    /// The one that a question is about.
    async fn one(&self, query: AxQuery, within: Duration) -> Result<Option<Element>, NoAnswer> {
        let told = self.ask(query, within).await;
        let told = told.filter(|told| told.silent != Some(true)).ok_or(NoAnswer)?;
        self.is_mute.set(false);
        Ok(read(told).pop())
    }

    /// What is in the closed menus there, also what is dim, of an app that can
    /// `ax.menus`.
    pub async fn commands(&self, within: Duration) -> Option<Vec<Element>> {
        let query = AxQuery {
            menus: Some(true),
            ..AxQuery::default()
        };
        self.whole(query, within).await
    }

    /// The one of them at the end of this way.
    pub async fn command(&self, way: String) -> Option<Element> {
        let query = AxQuery {
            chooses: Some(way),
            ..AxQuery::default()
        };
        self.list(query, NAMES_WITHIN).await?.pop()
    }

    /// Ends once `on` is no longer there, of an app that can `ax.kept`: `at` that place, or
    /// where the keys are. What nobody ever found there does not go away either.
    pub async fn leaves(&self, on: &Element, at: Option<AxPlace>) {
        let (mut was_there, mut is_there) = (false, false);
        loop {
            let before = is_there;
            is_there = before && self.is_kept().await || self.keeps(on, at).await;
            // Twice in a row: a page that draws itself anew has it back in a moment.
            if was_there && !before && !is_there {
                return;
            }
            was_there |= is_there;
            sleep(LOOKS_EVERY).await;
        }
    }

    /// Whether it is there. The app keeps hold of what it found, wherever that goes.
    async fn keeps(&self, on: &Element, at: Option<AxPlace>) -> bool {
        let query = AxQuery {
            at,
            focus: at.is_none().then_some(true),
            keeps: Some(true),
            ..AxQuery::default()
        };
        let found = self.list(query, TELLS_WITHIN).await.and_then(|mut found| found.pop());
        found.is_some_and(|now| is_still(on, &now))
    }

    /// Whether that still exists, also behind a window or in another tab. An app that is
    /// busy says nothing, and has it still as far as anybody knows.
    async fn is_kept(&self) -> bool {
        let query = AxQuery {
            kept: Some(true),
            ..AxQuery::default()
        };
        let kept = self.list(query, TELLS_WITHIN).await;
        kept.is_none_or(|kept| !kept.is_empty())
    }

    /// Whether `open` would bring an app by that name, of an app that can `ax.app`.
    pub async fn has_app(&self, name: &str) -> bool {
        self.app(name).await.is_some()
    }

    /// The one that it would bring: what it is called, and which program it is, if the app says that.
    pub async fn app(&self, name: &str) -> Option<Element> {
        let query = AxQuery {
            opens: Some(name.into()),
            ..AxQuery::default()
        };
        let found = self.list(query, TELLS_WITHIN).await;
        found?.into_iter().next()
    }

    /// The windows of the app of that name and nothing else, also those behind others,
    /// of an app that can `ax.looks`: a JPEG.
    pub async fn looks_at(&self, name: &str) -> Option<Vec<u8>> {
        let query = AxQuery {
            looks: Some(name.into()),
            ..AxQuery::default()
        };
        let picture = self.ask(query, LOOKS_WITHIN).await?.picture?;
        BASE64_STANDARD.decode(picture).ok()
    }

    /// What is at work on the computer and ends by itself, of an app that can say `ends`: a download, a run of tests.
    /// `words`: what the user called it, or nothing. The app may know more by them. `None`: it did not say so in time.
    pub async fn at_work(&self, words: &str) -> Option<Works> {
        let query = AxQuery {
            at_work: Some(words.into()),
            ..AxQuery::default()
        };
        self.ask(query, AT_WORK_WITHIN).await?.at_work
    }

    /// How a card shows all of this question: in one sentence, or else in parts on a card of its own. `None`: it cuts some
    /// of it off either way, and nobody can say yes for good to that. An app that does not know may cut it.
    pub async fn fits(&self, (summary, message): (String, ToSend)) -> Option<Wording> {
        if self.shows_all(&summary).await == Some(true) {
            return Some(summary.into());
        }
        let parts = AxQuery {
            fits_message: Some(message.clone()),
            ..AxQuery::default()
        };
        let fits = self.ask(parts, FITS_WITHIN).await?.fits == Some(true);
        fits.then_some(Wording {
            summary,
            message: Some(message),
        })
    }

    /// Whether the card of a question shows all of these words in one sentence. `None`: an app that does not know.
    pub async fn shows_all(&self, words: &str) -> Option<bool> {
        let query = AxQuery {
            fits: Some(words.into()),
            ..AxQuery::default()
        };
        self.ask(query, FITS_WITHIN).await?.fits
    }

    /// What has the keys once they are where the last line put them, of an app
    /// that can `ax.focus`.
    pub async fn focused(&self, clock: SessionClock, within: Duration) -> Option<Element> {
        self.with_the_keys(clock, within).await.ok().flatten()
    }

    /// The same, asked again until its app has said it: it may be anything. One
    /// that never does is waited for at length once, and then only as a small page needs it.
    pub async fn focused_once_told(&self, clock: SessionClock, within: Duration) -> Option<Element> {
        let looks = async {
            loop {
                match self.with_the_keys(clock, within).await {
                    Ok(found) => return found,
                    Err(NoAnswer) => sleep(LOOKS_AGAIN).await,
                }
            }
        };
        let patience = match self.is_mute.get() {
            true => SAYS_IT_SOON,
            false => HAS_SAID_IT_WITHIN,
        };
        let told = timeout(patience, looks).await;
        self.is_mute.set(told.is_err());
        told.ok().flatten()
    }

    async fn with_the_keys(&self, clock: SessionClock, within: Duration) -> Result<Option<Element>, NoAnswer> {
        let settles_in = self.settles.get() - clock.now();
        sleep(Duration::from_secs_f64(settles_in.max(0.0))).await;
        let query = AxQuery {
            focus: Some(true),
            ..AxQuery::default()
        };
        self.one(query, within).await
    }

    /// Whether what is typed now stays unsent until a Return, of an app that can `ax.focus`. `false`: nobody can say.
    pub async fn stays_unsent(&self, within: Duration) -> bool {
        let query = AxQuery {
            focus: Some(true),
            unsent: Some(true),
            ..AxQuery::default()
        };
        let found = self.ask(query, within).await;
        found.is_some_and(|found| found.unsent == Some(true))
    }

    /// Whether the page of the field that has the keys is such a one, of an app that can `ax.page`. It is looked at until
    /// it is: a browser tells late what was typed. `false`: nobody can say, or it was none by then.
    pub async fn is_on_page(&self, is_one: &dyn Fn(&Page) -> bool, within: Duration) -> bool {
        let looks = async {
            loop {
                let query = AxQuery {
                    focus: Some(true),
                    page: Some(true),
                    ..AxQuery::default()
                };
                let Some(told) = self.ask(query, within).await.and_then(|found| found.page) else {
                    return false;
                };
                if Page::read(*told).is_some_and(|page| is_one(&page)) {
                    return true;
                }
                sleep(LOOKS_AGAIN).await;
            }
        };
        timeout(within, looks).await.unwrap_or(false)
    }

    /// Why the text that a line sent last to a program in a terminal was not
    /// read. `None`: it was, or nobody can say. It is told once.
    pub async fn unread(&self) -> Option<Unread> {
        self.sent.why_unread(|| self.what_was_sent()).await
    }

    /// Waits until a text that was in the queue of such a program has been read.
    pub async fn is_read_at_last(&self) {
        self.sent.is_read_at_last(|| self.what_was_sent()).await;
    }

    async fn what_was_sent(&self) -> Option<AxResult> {
        let query = AxQuery {
            unread: Some(true),
            ..AxQuery::default()
        };
        self.ask(query, TELLS_WITHIN).await
    }

    /// `None` also when there is more than the app lists: whoever looks for the only
    /// one of a name has to know all of them.
    async fn whole(&self, query: AxQuery, limit: Duration) -> Option<Vec<Element>> {
        let found = self.ask(query, limit).await;
        found.filter(|found| found.truncated != Some(true)).map(read)
    }

    async fn list(&self, query: AxQuery, limit: Duration) -> Option<Vec<Element>> {
        self.ask(query, limit).await.map(read)
    }

    async fn ask(&self, query: AxQuery, limit: Duration) -> Option<AxResult> {
        let query_id = self.next_question("ax");
        let answer = self.found.listen(&query_id);
        self.wire.tell(ev::AX_QUERY, &AxQuery { query_id, ..query });
        answer.within(limit).await
    }

    fn next_question(&self, kind: &str) -> String {
        self.questions.set(self.questions.get() + 1);
        format!("{kind}_{}", self.questions.get())
    }
}

/// A maze of one line takes a pen more than a minute.
fn draws_for(line: &str) -> Duration {
    match Grammar::default().read(line) {
        Some(Ok(Command {
            verb: Verb::Trace(outline),
            ..
        })) => lasts(&outline),
        _ => Duration::ZERO,
    }
}

fn read(found: AxResult) -> Vec<Element> {
    found.elements.into_iter().filter_map(Element::read).collect()
}

/// What the app saw while it ran a line.
pub fn observed<'a>(result: &'a CommandResult, what: &str) -> Option<&'a Value> {
    result.observed.as_ref()?.get(what)
}

pub fn is_observed(result: &CommandResult, what: &str) -> bool {
    observed(result, what).is_some_and(|it| *it == true)
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;
    use futures_util::future::{LocalBoxFuture, join};
    use serde_json::{Value, json};
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    use super::*;
    use crate::session::testing::event;
    use dardo_kernel::connection::Message;
    use dardo_lines::testing::element;

    const ANSWERS_WITHIN: Duration = CONFIRMS_WITHIN.saturating_add(ANSWERS_LATER);

    fn client() -> (Client, UnboundedReceiver<Message>) {
        told_in(&Shared::default())
    }

    /// `tongue`: where the app says it.
    fn told_in(tongue: &Shared<Tongue>) -> (Client, UnboundedReceiver<Message>) {
        let (out, app) = unbounded_channel();
        let wire = Wire::new("s".into(), SessionClock::start(), out);
        (Client::new(Rc::new(wire), Arc::default(), tongue.clone()), app)
    }

    fn next(app: &mut UnboundedReceiver<Message>) -> (String, Value) {
        event(app.try_recv().unwrap())
    }

    fn event_of(app: &mut UnboundedReceiver<Message>, kind: &str) -> Value {
        loop {
            let (event, data) = next(app);
            if event == kind {
                return data;
            }
        }
    }

    fn money(again: &str) -> Option<Money> {
        Some(Money {
            again: again.into(),
            ..Money::default()
        })
    }

    fn line(id: LineId) -> WireCommand {
        serde_json::from_value(json!({"cmd_id": name(id), "line": "press tab"})).unwrap()
    }

    fn results(results: Value) -> CommandResults {
        serde_json::from_value(json!({ "results": results })).unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_ends_with_what_the_app_says_about_it() {
        let (client, mut app) = client();
        assert_eq!(
            (client.begin_line(), client.begin_line(), client.last_line()),
            (1, 2, 2)
        );
        let done = client.run(line(2));
        let (event, data) = next(&mut app);
        assert_eq!(
            (event.as_str(), &data["cmds"][0]["line"]),
            ("computer.commands", &json!("press tab"))
        );
        client.ran(results(json!([
            {"cmd_id": name(1), "ok": false, "at": 1.0},
            {"cmd_id": name(2), "ok": true, "at": 2.0},
        ])));
        assert_eq!(done.await.unwrap().at, 2.0);
        for (answer, why) in [
            (
                json!([{"cmd_id": name(2), "ok": false, "at": 1.0, "error": "stale_target"}]),
                "stale_target",
            ),
            (
                json!([{"cmd_id": name(2), "ok": false, "at": 1.0, "error": ""}]),
                "no acknowledgement",
            ),
            (json!([]), "no acknowledgement"),
        ] {
            let done = client.run(line(2));
            client.ran(results(answer));
            assert_eq!(done.await, Err(why.into()));
        }
    }

    /// The app answers when the pen has come to its end, and here that takes a minute.
    #[tokio::test(start_paused = true)]
    async fn a_line_that_a_pen_draws_has_the_time_that_it_takes() {
        let (client, mut app) = client();
        let across = |row: u32| format!("L{} {row}", 1000 * (row % 2));
        let path: String = (1..=60).map(across).collect();
        let cmd = json!({"cmd_id": name(1), "line": format!("drag \"M0 0{path}\"")});
        let done = client.run(serde_json::from_value(cmd).unwrap());
        next(&mut app);
        let ends = async {
            sleep(Duration::from_secs(65)).await;
            client.ran(results(json!([{"cmd_id": name(1), "ok": true, "at": 1.0}])));
        };
        let (done, ()) = join(done, ends).await;
        assert!(done.is_ok(), "{done:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn only_a_yes_is_a_yes() {
        let (client, mut app) = client();
        for approved in [true, false] {
            let (answer, ()) = join(client.confirm(Some(7), "press cmd+q".into(), false), async {
                assert_eq!(next(&mut app).1["label"], "Waiting for you");
                let (event, request) = next(&mut app);
                assert_eq!(
                    (event.as_str(), &request["summary"]),
                    ("confirm.request", &json!("press cmd+q"))
                );
                assert_eq!(
                    (&request["cmd_id"], &request["countdown_s"]),
                    (&json!(name(7)), &json!(60.0))
                );
                let confirm_id = request["confirm_id"].as_str().unwrap().into();
                client.confirmed(ConfirmReply { confirm_id, approved });
            })
            .await;
            assert_eq!(answer, approved.into());
            assert_eq!(next(&mut app).1["label"], "Working");
        }
        // Also when it goes by itself: then it is the app that says yes.
        for by_itself in [false, true] {
            let start = Instant::now();
            assert_eq!(
                client.confirm(Some(8), "press cmd+q".into(), by_itself).await,
                Reply::Nothing
            );
            assert_eq!(start.elapsed(), ANSWERS_WITHIN);
            let asked = event_of(&mut app, "confirm.request");
            assert_eq!(asked.get("by_itself"), by_itself.then_some(&json!(true)));
        }
    }

    /// Nobody hears it who is at lunch, and they answer when they are back.
    #[tokio::test(start_paused = true)]
    async fn a_list_of_messages_waits_as_long_as_a_conversation_does() {
        let (client, mut app) = client();
        let again = "The 4 messages still wait. Shall I send them?";
        let asks = || client.agrees("4 messages. Shall I send them?".into(), again.into());
        let (reply, ()) = join(asks(), async {
            let asked = event_of(&mut app, "confirm.request");
            assert_eq!(asked["countdown_s"], json!(1800.0));
            assert_eq!((asked.get("by_itself"), asked.get("pays")), (None, None));
            sleep(PAST_LASTS - Duration::from_secs(1)).await;
            assert!(client.hears("Sí, envíalos.", client.question().as_ref()));
        })
        .await;
        assert_eq!(reply, Reply::Yes);
        let start = Instant::now();
        assert_eq!(asks().await, Reply::Nothing);
        assert_eq!(start.elapsed(), PAST_LASTS + ANSWERS_LATER);
    }

    /// They were told the time meanwhile, and say "OK" to that.
    #[tokio::test(start_paused = true)]
    async fn a_yes_after_something_else_sends_no_list() {
        let (client, mut app) = client();
        let again = "The 4 messages still wait. Shall I send them?";
        let asks = client.agrees("4 messages. Shall I send them?".into(), again.into());
        let says = |words: &str| client.hears(words, client.question().as_ref());
        let (reply, ()) = join(asks, async {
            let first = event_of(&mut app, "confirm.request");
            for words in ["what time is it", "delete them"] {
                assert!(!says(words), "{words}: that is for somebody else");
                sleep(Duration::from_secs(300)).await;
                client.overhears(words);
                assert!(says("ok"), "{words}: it is no request either");
                let asked = event_of(&mut app, "confirm.request");
                assert_eq!(
                    (&asked["confirm_id"], &asked["summary"]),
                    (&first["confirm_id"], &json!(again))
                );
                assert!(client.question().is_some(), "{words}: nothing went out");
            }
            // What is left of the half hour.
            client.talks_on();
            assert!(says("ok"));
            assert_eq!(event_of(&mut app, "confirm.request")["countdown_s"], json!(1200.0));
            // Thanks, and what was a yes to it already, are no other subject.
            client.overhears("thanks");
            client.overhears("ok");
            assert!(says("ok"), "that is to the question");
        })
        .await;
        assert_eq!(reply, Reply::Yes);
    }

    /// The same of what a job asks by itself, for the same half hour.
    #[tokio::test(start_paused = true)]
    async fn a_yes_after_something_else_lets_nothing_go_that_a_job_asked_by_itself() {
        let (client, mut app) = client();
        let does = Effects::new();
        let says_it = ("Press Send?".into(), Tongue::ENGLISH);
        let asks = client.asks(Some(7), says_it, Silence::NoLater, None, does, pending());
        let says = |words: &str| client.hears(words, client.question().as_ref());
        let (reply, ()) = join(asks, async {
            let first = event_of(&mut app, "confirm.request");
            sleep(Duration::from_secs(300)).await;
            client.overhears("I told him on Monday");
            assert!(says("yes"), "it is no request either");
            assert!(client.question().is_some(), "nothing went out");
            let asked = event_of(&mut app, "confirm.request");
            assert_eq!(
                (&asked["confirm_id"], &asked["summary"]),
                (&first["confirm_id"], &first["summary"])
            );
            assert_eq!(asked["countdown_s"], json!(1500.0));
            assert!(says("yes"), "that is to the question");
        })
        .await;
        assert_eq!(reply, Reply::Yes);
    }

    /// They are reminded of something, and the question of a job comes two seconds later. Their "OK" is to the first.
    #[tokio::test(start_paused = true)]
    async fn an_ok_to_what_they_heard_just_before_lets_nothing_go() {
        for (waited, goes) in [(2, false), (OK_TO_THAT.as_secs(), true)] {
            let (client, _app) = client();
            client.told();
            sleep(Duration::from_secs(waited)).await;
            let says_it = ("Press Send?".into(), Tongue::ENGLISH);
            let asks = client.asks(Some(7), says_it, Silence::NoLater, None, Effects::new(), pending());
            let says = |words: &str| client.hears(words, client.question().as_ref());
            let (reply, ()) = join(asks, async {
                assert!(says("ok"));
                assert_eq!(client.question().is_none(), goes, "{waited} s later");
                if !goes {
                    assert!(says("ok"), "that is to the question");
                }
            })
            .await;
            assert_eq!(reply, Reply::Yes);
        }
    }

    /// They see a wrong one among them, and want them gone.
    #[tokio::test(start_paused = true)]
    async fn a_word_for_something_else_sends_no_list() {
        const YES: &str = "Envíalos y no me preguntes más.";
        let (client, _app) = client();
        let asks = client.agrees("3 messages. Shall I send them?".into(), "Still?".into());
        let says = |words: &str| client.hears(words, client.question().as_ref());
        let (reply, ()) = join(asks, async {
            for words in [
                "Bórralos.",
                "Bórralos y no me preguntes más.",
                "Delete them, and don't ask me again.",
            ] {
                assert!(!says(words), "{words}: that is for the model");
                assert!(client.question().is_some(), "{words}: nothing went out");
            }
            assert!(says(YES));
        })
        .await;
        assert_eq!(reply, Reply::YesToAll(YES.into()));
    }

    /// An app that reads their answer itself has to know it.
    #[tokio::test(start_paused = true)]
    async fn the_app_is_told_what_it_does_when_anybody_knows() {
        use Effect::{Deletes, Sends, SignsIn};
        let (client, mut app) = client();
        for (does, told) in [
            (&[Deletes][..], Some(json!(["deletes"]))),
            (&[SignsIn, Sends], Some(json!(["sends", "signs in"]))),
            (&[], None),
        ] {
            let does = does.iter().copied().collect();
            let says = ("press return".into(), Tongue::ENGLISH);
            let asks = client.asks(Some(7), says, Silence::No, None, does, pending());
            assert_eq!(asks.await, Reply::Nothing);
            assert_eq!(event_of(&mut app, "confirm.request").get("does"), told.as_ref());
        }
        // Also when they are asked again.
        let asks = client.agrees("3 messages. Shall I send them?".into(), "Still?".into());
        let (_, ()) = join(asks, async {
            client.talks_on();
            assert!(client.hears("ok", client.question().as_ref()));
            for summary in ["3 messages. Shall I send them?", "Still?"] {
                let asked = event_of(&mut app, "confirm.request");
                assert_eq!(
                    (&asked["summary"], &asked["does"]),
                    (&json!(summary), &json!(["sends"]))
                );
            }
        })
        .await;
    }

    /// Whoever says what they want is not asked twice.
    #[tokio::test(start_paused = true)]
    async fn a_yes_that_says_what_it_sends_needs_no_second_question() {
        for (words, goes) in [("Sí, envíalos.", Reply::Yes), ("No.", Reply::No)] {
            let (client, mut app) = client();
            let asks = client.agrees(
                "Son 4 mensajes. ¿Los envío?".into(),
                "Siguen esperando. ¿Los envío?".into(),
            );
            let (reply, ()) = join(asks, async {
                event_of(&mut app, "confirm.request");
                client.talks_on();
                assert!(client.hears(words, client.question().as_ref()));
            })
            .await;
            assert_eq!(reply, goes, "{words}");
        }
    }

    /// In Spanish it is a laugh, and somebody may speak that.
    #[tokio::test(start_paused = true)]
    async fn a_ja_alone_is_a_yes_where_nobody_speaks_spanish() {
        for (tongue, is_yes) in [(Tongue::NEITHER, true), (Tongue::UNKNOWN, false)] {
            let (client, _app) = told_in(&tongue.into());
            let (answer, ()) = join(client.confirm(Some(7), "press cmd+q".into(), false), async {
                let question = client.question();
                assert_eq!(client.hears("Ja.", question.as_ref()), is_yes, "{tongue:?}");
                if !is_yes {
                    assert!(client.hears("Ja, bitte.", question.as_ref()));
                }
            })
            .await;
            assert_eq!(answer, Reply::Yes);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_yes_that_is_said_is_for_one_question() {
        let (client, _app) = client();
        assert_eq!(client.question(), None);
        assert!(!client.hears("yes", None), "nothing waits");
        let (answer, first) = join(client.confirm(Some(7), "press cmd+q".into(), false), async {
            let question = client.question();
            assert!(client.hears("yes", question.as_ref()));
            assert_eq!(client.question(), None);
            question
        })
        .await;
        assert_eq!(answer, Reply::Yes);
        for (by_itself, goes_on, other) in [
            (false, true, None),
            (true, false, Some(Reply::Else("save it first".into()))),
        ] {
            let (answer, ()) = join(client.confirm(Some(8), "press cmd+q".into(), by_itself), async {
                assert!(
                    client
                        .question()
                        .is_some_and(|question| question.by_itself == by_itself)
                );
                // They began before it was there.
                assert!(!client.hears("yes", None));
                assert!(!client.hears("thanks", None));
                for words in ["yes", "go on", "thanks"] {
                    assert!(client.hears(words, first.as_ref()), "{words}: it was to the first one");
                }
                assert_eq!(client.hears("save it first", first.as_ref()), other.is_some());
                assert_eq!(client.question().is_some(), goes_on);
            })
            .await;
            assert_eq!(answer, other.unwrap_or(Reply::Nothing));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_yes_over_the_voice_that_asks_is_none_and_a_no_is_one() {
        let (client, _app) = client();
        let says = |words: &str| {
            let seen = client.begins();
            client.hears_said(words, seen.as_ref())
        };
        let (answer, ()) = join(client.confirm(Some(7), "press cmd+q".into(), false), async {
            for words in ["yes", "yes to all"] {
                client.is_spoken_over();
                assert!(says(words) && client.question().is_some(), "{words}: nothing goes");
            }
            // They say it again, now that it is silent.
            assert!(says("yes"));
        })
        .await;
        assert_eq!(answer, Reply::Yes);
        let (answer, ()) = join(client.confirm(Some(8), "press cmd+q".into(), false), async {
            client.is_spoken_over();
            assert!(says("no"));
        })
        .await;
        assert_eq!(answer, Reply::No);
        let (answer, ()) = join(client.confirm(Some(9), "press cmd+q".into(), false), async {
            // It was a noise, and nobody began to speak.
            client.is_spoken_over();
            sleep(OVER_VOICE).await;
            assert!(says("yes"));
        })
        .await;
        assert_eq!(answer, Reply::Yes);
    }

    /// "Yes" pays nothing. They hear once what to say, and it goes on waiting.
    #[tokio::test(start_paused = true)]
    async fn money_waits_for_a_yes_that_says_so() {
        let (client, mut app) = client();
        let pay = |by_itself| {
            let (first, again) = ("Pay $5? Say “yes, pay”", "To pay, say “yes, pay”. Pay $5?");
            let does = Effects::new();
            let first = (first.into(), Tongue::ENGLISH);
            client.asks(Some(7), first, Silence::of(by_itself), money(again), does, pending())
        };
        let (answer, ()) = join(pay(false), async {
            let first = event_of(&mut app, "confirm.request");
            assert_eq!((&first["pays"], first.get("by_itself")), (&json!(true), None));
            let question = client.question();
            let seen = question.as_ref();
            assert!(!client.hears("yes", None), "they began before it was there");
            assert!(app.try_recv().is_err());
            assert!(client.hears("yes", seen));
            let again = event_of(&mut app, "confirm.request");
            assert_eq!(again["summary"], "To pay, say “yes, pay”. Pay $5?");
            assert_eq!(
                (&again["confirm_id"], &again["pays"]),
                (&first["confirm_id"], &json!(true))
            );
            for words in ["ok", "yes", "send it", "thanks"] {
                assert!(client.hears(words, seen), "{words}");
                assert!(app.try_recv().is_err(), "{words}: once is enough");
                assert_eq!(client.question(), question, "{words}: it still waits");
            }
            assert!(client.hears("yes, pay", seen));
        })
        .await;
        assert_eq!(answer, Reply::Yes);
        // It goes by itself: a yes does not stop it, and nothing is asked again.
        let (answer, ()) = join(pay(true), async {
            let told = event_of(&mut app, "confirm.request");
            assert_eq!((&told["pays"], &told["by_itself"]), (&json!(true), &json!(true)));
            let question = client.question();
            assert!(client.hears("ok", question.as_ref()));
            assert!(app.try_recv().is_err());
            assert_eq!(client.question(), question);
            assert!(client.hears("cancel", question.as_ref()));
        })
        .await;
        assert_eq!(answer, Reply::No);
        // They have all the time that they need, and an app that counts down has its own.
        let day = Duration::from_secs(86_400);
        assert!(timeout(day, pay(false)).await.is_err());
        assert_eq!(client.question(), None, "nobody waits for it any more");
        let start = Instant::now();
        assert_eq!(pay(true).await, Reply::Nothing);
        assert_eq!(start.elapsed(), ANSWERS_WITHIN);
    }

    /// Whoever shows it puts words of the same one on its buttons.
    #[tokio::test(start_paused = true)]
    async fn every_question_says_which_language_it_is_in() {
        let (client, mut app) = told_in(&Tongue::SPANISH.into());
        let mut language = |asks: LocalBoxFuture<'_, Reply>| {
            assert_eq!(asks.now_or_never(), None, "it waits");
            event_of(&mut app, ev::CONFIRM_REQUEST)["language"].clone()
        };
        let confirms = client.confirm(None, "¿Lo olvido todo?".into(), false);
        assert_eq!(language(confirms.boxed_local()), "es");
        let agrees = client.agrees("4 mensajes. ¿Los envío?".into(), "¿Los envío?".into());
        assert_eq!(language(agrees.boxed_local()), "es");
        let theirs = client.leaves_to_them("Marca la casilla".into(), pending());
        assert_eq!(language(theirs.boxed_local()), "es");
        // Of a line the gate knows it.
        for (by_itself, pays) in [(false, false), (true, false), (false, true), (true, true)] {
            let pays = pays.then(|| money("To pay, say “yes, pay”. Pay $5?")).flatten();
            let says = ("Pay $5?".into(), Tongue::ENGLISH);
            let asks = client.asks(Some(7), says, Silence::of(by_itself), pays, Effects::new(), pending());
            assert_eq!(language(asks.boxed_local()), "en");
        }
    }

    /// They have talked on in the other one, and its text is still that of before.
    #[tokio::test(start_paused = true)]
    async fn a_question_that_comes_once_more_is_in_the_language_that_it_was_in() {
        let (client, mut app) = told_in(&Tongue::SPANISH.into());
        let again = "Para pagar, di «sí, confirma el pago». ¿Pago 5 €?";
        let says = ("¿Pago 5 €? Di «sí, confirma el pago»".into(), Tongue::SPANISH);
        let pays = client.asks(Some(7), says, Silence::No, money(again), Effects::new(), pending());
        let agrees = client.agrees("4 mensajes. ¿Los envío?".into(), "Siguen ahí. ¿Los envío?".into());
        for asks in [agrees.boxed_local(), pays.boxed_local()] {
            let hears = |words: &str| client.hears(words, client.question().as_ref());
            let (reply, ()) = join(asks, async {
                let first = event_of(&mut app, ev::CONFIRM_REQUEST);
                client.tongue.hears("What time is it?");
                client.talks_on();
                assert!(hears("ok"));
                let again = event_of(&mut app, ev::CONFIRM_REQUEST);
                assert_eq!([&first["language"], &again["language"]], ["es"; 2]);
                assert_eq!(first["confirm_id"], again["confirm_id"]);
                assert!(hears("no"));
            })
            .await;
            assert_eq!(reply, Reply::No);
        }
    }

    /// What the app says each time that it is asked whether it is still there: `at` its
    /// place, or whether it still has it. `None`: it is busy.
    #[tokio::test(start_paused = true)]
    async fn a_payment_is_followed_until_it_is_gone() {
        const PAY: Option<&str> = Some("Pagar 41,20 €");
        const DEARER: Option<&str> = Some("Pagar 43,20 € (3:10)");
        const OTHER: Option<&str> = Some("Cancelar");
        const NOTHING: Option<&str> = Some("");
        for (says, asked, goes) in [
            // It is found once, and then the app has it still, or not any more.
            (&[PAY, PAY, PAY][..], "at kept kept kept", false),
            (&[PAY, PAY, NOTHING, NOTHING, NOTHING], "at kept kept at at", true),
            (&[PAY, NOTHING, OTHER, OTHER], "at kept at at", true),
            // A page that draws itself anew has another one there, a moment later or at once.
            (&[PAY, NOTHING, PAY, PAY], "at kept at kept kept", false),
            (&[PAY, NOTHING, NOTHING, DEARER, PAY], "at kept at at kept kept", false),
            // An app that is busy does not say that it is gone.
            (&[PAY, None, None, None, PAY], "at kept kept kept kept kept", false),
            // Something is in front of it, and nobody has found it yet.
            (&[OTHER, NOTHING, None, OTHER], "at at at at at", false),
            (&[OTHER, OTHER, PAY, NOTHING, OTHER, OTHER], "at at at kept at at", true),
        ] {
            let (client, mut app) = client();
            let was_asked = RefCell::<Vec<&str>>::default();
            let answers = async {
                let mut says = says.iter();
                loop {
                    let query = event(app.recv().await.unwrap()).1;
                    let is_at = query["at"] == json!({"x": 10, "y": 20, "frame_seq": 5});
                    assert_eq!((is_at, !is_at), (query["keeps"] == true, query["kept"] == true));
                    was_asked.borrow_mut().push(if is_at { "at" } else { "kept" });
                    let Some(says) = says.next() else { break };
                    let Some(title) = says else { continue };
                    let button = json!({"role": "AXButton", "title": title, "x": 1, "y": 2, "w": 3, "h": 4});
                    let elements = if title.is_empty() { vec![] } else { vec![button] };
                    let result = json!({"query_id": query["query_id"], "elements": elements});
                    client.listed(serde_json::from_value(result).unwrap());
                }
            };
            let button = element("AXButton", "Pagar 41,20 €");
            let place = AxPlace {
                x: 10,
                y: 20,
                frame_seq: 5,
            };
            let is_gone = unless(answers, client.leaves(&button, Some(place))).await.is_ok();
            assert_eq!(
                (was_asked.borrow().join(" "), is_gone),
                (asked.into(), goes),
                "{says:?}"
            );
        }
    }

    /// They tick the box that asks whether they are a person, say so, or leave it.
    #[tokio::test(start_paused = true)]
    async fn what_only_they_can_do_waits_until_it_is_done() {
        const TICK: &str = "Tick the box “I'm not a robot”";
        let (client, mut app) = client();
        let seconds = Duration::from_secs;
        for (says, sees_it_after, reply, waited) in [
            (Some("ya está"), None, Reply::Yes, 5),
            (Some("vale, voy"), None, Reply::Nothing, 180),
            (Some("déjalo"), None, Reply::No, 5),
            (None, Some(8), Reply::Yes, 8),
            (None, None, Reply::Nothing, 180),
        ] {
            let done = async {
                match sees_it_after {
                    Some(time) => sleep(seconds(time)).await,
                    None => pending().await,
                }
            };
            let start = Instant::now();
            let (came, ()) = join(client.leaves_to_them(TICK.into(), done), async {
                assert_eq!(next(&mut app).1["label"], "Waiting for you", "nothing is at work");
                let asked = next(&mut app).1;
                assert_eq!((&asked["summary"], &asked["theirs"]), (&json!(TICK), &json!(true)));
                assert_eq!((asked.get("by_itself"), asked.get("pays")), (None, None));
                sleep(seconds(5)).await;
                if let Some(words) = says {
                    assert!(client.hears(words, client.question().as_ref()), "{words}");
                }
            })
            .await;
            assert_eq!((came, start.elapsed().as_secs()), (reply, waited), "{says:?}");
            assert_eq!(client.question(), None);
            // Whoever begins to say so now says nothing new.
            let seen = client.begins();
            assert_eq!(seen.is_some(), sees_it_after.is_some(), "{says:?}");
            assert_eq!(client.hears("ya está", seen.as_ref()), seen.is_some());
            assert!(!client.hears("what does it cost?", seen.as_ref()));
            sleep(SAY_SO_WITHIN).await;
            assert_eq!(client.begins(), None);
            assert_eq!(
                event_of(&mut app, ev::LABEL_UPDATED)["label"],
                "Working",
                "the card goes"
            );
        }
        // On the card they press it.
        let (came, ()) = join(client.leaves_to_them(TICK.into(), pending()), async {
            let confirm_id = event_of(&mut app, ev::CONFIRM_REQUEST)["confirm_id"]
                .as_str()
                .unwrap()
                .into();
            client.confirmed(ConfirmReply {
                confirm_id,
                approved: true,
            });
        })
        .await;
        assert_eq!(came, Reply::Yes);
    }

    /// While it waits they choose Swedish, and can answer in that from then on. Dardo has no words
    /// of answer in it, and nobody who speaks it laughs with "ja".
    #[tokio::test(start_paused = true)]
    async fn what_waits_hears_the_language_that_they_choose_meanwhile() {
        let swedish = Tongue::reading(Some("sv"), &[]);
        for (words, reply) in [(swedish.texts().theirs.leave, Reply::No), ("Ja.", Reply::Yes)] {
            let app_says = Shared::default();
            let (client, _app) = told_in(&app_says);
            let hears = || client.hears(words, client.question().as_ref());
            let (came, ()) = join(client.leaves_to_them("Tick the box".into(), pending()), async {
                assert!(!hears(), "{words}: not yet");
                *app_says.lock() = swedish;
                assert!(hears(), "{words}");
            })
            .await;
            assert_eq!(came, reply, "{words}");
        }
    }

    /// It has gone before they came back.
    #[tokio::test(start_paused = true)]
    async fn nobody_has_to_answer_what_is_gone() {
        let (client, mut app) = client();
        let hour = Duration::from_secs(3600);
        for (by_itself, pays, reply) in [
            (false, true, Reply::Gone),
            (true, true, Reply::Nothing),
            (false, false, Reply::Nothing),
        ] {
            let pays = pays.then(|| money("To pay, say “yes, pay”. Pay $5?")).flatten();
            let start = Instant::now();
            let (does, says) = (Effects::new(), ("Pay $5?".into(), Tongue::ENGLISH));
            let asks = client.asks(Some(7), says, Silence::of(by_itself), pays, does, sleep(hour));
            assert_eq!(asks.await, reply);
            let waited = if reply == Reply::Gone { hour } else { ANSWERS_WITHIN };
            assert_eq!(start.elapsed(), waited);
            assert_eq!(client.question(), None);
            assert_eq!(event_of(&mut app, ev::CONFIRM_REQUEST)["summary"], "Pay $5?");
            assert_eq!(event_of(&mut app, ev::LABEL_UPDATED)["label"], "Working");
        }
    }

    /// Whoever comes back within that time finds the question, and nothing waits for them the whole night.
    #[tokio::test(start_paused = true)]
    async fn who_may_be_away_has_half_an_hour_also_for_money() {
        let (client, mut app) = client();
        let asks = |pays: bool| {
            let pays = pays.then(|| money("To pay, say “yes, pay”. Pay $5?")).flatten();
            let says = ("Pay $5?".into(), Tongue::ENGLISH);
            client.asks(Some(7), says, Silence::NoLater, pays, Effects::new(), pending())
        };
        for (pays, lasts) in [(true, PAST_LASTS), (false, PAST_LASTS + ANSWERS_LATER)] {
            let start = Instant::now();
            assert_eq!(asks(pays).await, Reply::Nothing);
            assert_eq!(start.elapsed(), lasts);
            assert!(client.nobody_answers().now_or_never().is_some());
            let asked = event_of(&mut app, ev::CONFIRM_REQUEST);
            assert_eq!((&asked["countdown_s"], asked.get("by_itself")), (&json!(1800.0), None));
        }
        // The app has counted down, and says no for them.
        let says_no = |after: Duration| {
            let client = &client;
            async move {
                sleep(after).await;
                let confirm_id = client.question().unwrap().name;
                let approved = false;
                client.confirmed(ConfirmReply { confirm_id, approved });
            }
        };
        assert_eq!(join(asks(false), says_no(PAST_LASTS)).await.0, Reply::No);
        assert!(client.nobody_answers().now_or_never().is_some());
        // They have clicked on it.
        assert_eq!(join(asks(false), says_no(Duration::from_secs(9))).await.0, Reply::No);
        assert!(client.nobody_answers().now_or_never().is_none());
        assert_eq!(client.confirm(Some(7), "Send it?".into(), false).await, Reply::Nothing);
        assert!(client.nobody_answers().now_or_never().is_none(), "they were there");
    }

    #[tokio::test(start_paused = true)]
    async fn a_yes_is_listened_for_when_a_line_waits_as_they_begin_to_talk() {
        let (client, _app) = client();
        let listens = || (client.begins(), client.asked.load(Ordering::Relaxed));
        assert_eq!(listens(), (None, false));
        let asks = client.confirm(Some(7), "press cmd+q".into(), false);
        let (_, question) = join(asks, async {
            assert!(!client.asked.load(Ordering::Relaxed), "they are talking already");
            let question = client.question();
            assert_eq!(listens(), (question.clone(), true));
            client.hears("no", question.as_ref());
            question
        })
        .await;
        assert!(question.is_some());
        assert_eq!(listens(), (None, false));
    }

    /// It can be about whoever gets the next message.
    #[tokio::test(start_paused = true)]
    async fn it_waits_until_it_is_known_what_they_say_and_not_for_long() {
        let second = Duration::from_secs(1);
        let silent: fn(&Client) = Client::falls_silent;
        let through: fn(&Client) = Client::is_through;
        let understood: fn(&Client) = Client::is_understood;
        let misheard: fn(&Client) = Client::misheard;
        let missed: fn(&Client) = Client::misses_it;
        // What comes once they have begun, a second after each other.
        for (comes, waits) in [
            (&[][..], 4),
            (&[silent], 4),
            (&[silent, understood], 2),
            (&[silent, through], 2),
            (&[misheard], 1),
            // The words that they said before that are still to come.
            (&[missed], 4),
            (&[missed, through], 2),
            // The conversation is through with what they said before that.
            (&[through, through], 4),
        ] {
            let (client, _app) = client();
            client.begins();
            let start = Instant::now();
            let waited = async {
                client.they_talk().unwrap().await;
                start.elapsed()
            };
            let they = async {
                for comes in comes {
                    sleep(second).await;
                    comes(&client);
                }
            };
            let (waited, ()) = join(waited, they).await;
            assert_eq!(waited, second * waits, "{} came", comes.len());
        }
        let (client, _app) = client();
        assert!(client.they_talk().is_none(), "they say nothing");
        client.falls_silent();
        assert!(client.they_talk().is_none(), "nobody had begun");
        client.begins();
        client.falls_silent();
        sleep(second * 3).await;
        let start = Instant::now();
        client.they_talk().unwrap().await;
        assert_eq!(start.elapsed(), second, "it counts from there");
        sleep(second).await;
        assert!(client.they_talk().is_none(), "nobody will ever know it");
    }

    /// "No" can be about whoever would get the message, and "no, espera" about all that goes on.
    #[tokio::test(start_paused = true)]
    async fn it_knows_with_which_words_they_said_no() {
        let (client, mut app) = client();
        let second = Duration::from_secs(1);
        for (says, after, no) in [
            (Some("No."), second, Some("No.")),
            (Some("No, espera."), second, Some("No, espera.")),
            // They click on it.
            (None, second, Some("no")),
            // They have not said anything, and then the app says it.
            (None, CONFIRMS_WITHIN, None),
        ] {
            let asks = client.confirm(Some(7), "Send the message to “Theo”?".into(), false);
            let (reply, ()) = join(asks, async {
                let asked = event_of(&mut app, "confirm.request");
                sleep(after).await;
                match says {
                    Some(words) => assert!(client.hears(words, client.question().as_ref()), "{words}"),
                    None => client.confirmed(ConfirmReply {
                        confirm_id: asked["confirm_id"].as_str().unwrap().into(),
                        approved: false,
                    }),
                }
            })
            .await;
            assert_eq!((reply, client.said_no().as_deref()), (Reply::No, no), "{says:?}");
        }
        let asks = client.confirm(Some(7), "Send the message to “Theo”?".into(), false);
        let (reply, _) = join(asks, async { client.hears("yes", client.question().as_ref()) }).await;
        assert_eq!((reply, client.said_no()), (Reply::Yes, None));
    }

    #[tokio::test(start_paused = true)]
    async fn asks_accessibility_and_does_not_wait_for_long() {
        let (client, mut app) = client();
        let (found, ()) = join(client.elements(LISTS_WITHIN), async {
            let (event, query) = next(&mut app);
            assert_eq!(event, "ax.query");
            let button = json!({"role": "AXButton", "x": 1, "y": 2, "w": 3, "h": 4});
            let result = json!({"query_id": query["query_id"], "elements": [button]});
            client.listed(serde_json::from_value(result).unwrap());
        })
        .await;
        assert_eq!(found.unwrap()[0].role, "AXButton");
        assert_eq!(client.elements(LISTS_WITHIN).await, None);
    }

    #[tokio::test(start_paused = true)]
    async fn what_was_sent_is_followed_until_it_was_read() {
        const SENDING: Option<Unread> = Some(Unread::Sending);
        const ASKING: Option<Unread> = Some(Unread::Asking);
        let (queued, compacting) = (Some(Unread::Queued), Some(Unread::Compacting));
        for (answers, unread) in [
            (&[SENDING, SENDING, None][..], None),
            (&[SENDING, queued], queued),
            (&[compacting], compacting),
            // It takes its time, so somebody has to look.
            (&[SENDING; 71], SENDING),
            (&[ASKING, ASKING, None], None),
            (&[ASKING; 201], ASKING),
        ] {
            let (client, mut app) = client();
            assert_eq!(client.unread().now_or_never(), Some(None), "no line said so");
            client.ran(results(
                json!([{"cmd_id": name(1), "ok": true, "at": 1.0, "observed": {"unread": true}}]),
            ));
            // Whoever asked was interrupted.
            assert_eq!(client.unread().now_or_never(), None);
            app.try_recv().unwrap();
            let answers = async {
                for unread in answers {
                    let query = event(app.recv().await.unwrap()).1;
                    assert_eq!(query["unread"], true);
                    client.listed(AxResult {
                        query_id: query["query_id"].as_str().unwrap().into(),
                        unread: *unread,
                        ..AxResult::default()
                    });
                }
                std::future::pending().await
            };
            let told = tokio::select! {
                told = client.unread() => told,
                () = answers => unreachable!(),
            };
            assert_eq!(told, unread);
            assert_eq!(client.unread().now_or_never(), Some(None), "it is told once");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn what_waits_in_a_queue_is_followed_until_the_app_sees_that_it_was_read() {
        let queued = || json!({"unread": "queued"});
        let nobody_can_say = || json!({});
        let read = || json!({"read": true});
        let (client, mut app) = client();
        let sends = |n| {
            let line = json!([{"cmd_id": name(n), "ok": true, "at": 1.0, "observed": {"unread": true}}]);
            client.ran(results(line));
        };
        let said = RefCell::<Vec<u64>>::default();
        let start = Instant::now();
        let work = async {
            let follows = async {
                loop {
                    client.is_read_at_last().await;
                    said.borrow_mut().push(start.elapsed().as_secs());
                }
            };
            let asks = async {
                sends(1);
                assert_eq!(client.unread().await, Some(Unread::Queued));
                sleep(Duration::from_secs(60)).await;
                assert_eq!(*said.borrow(), [9], "once");
                // Another one goes out while the first still waits.
                sends(2);
                assert_eq!(client.unread().await, Some(Unread::Queued));
                sends(3);
                assert_eq!(client.unread().await, None, "it was read at once");
                sleep(Duration::from_secs(60)).await;
                assert_eq!(*said.borrow(), [9], "it has said so");
            };
            tokio::select! {
                () = asks => {}
                () = follows => {}
            }
        };
        let answers = async {
            let mut answers = [queued(), queued(), nobody_can_say(), read(), queued(), read()].into_iter();
            loop {
                let query = event(app.recv().await.unwrap()).1;
                let mut found = answers.next().unwrap_or_else(read);
                found["query_id"] = query["query_id"].clone();
                found["elements"] = json!([]);
                client.listed(serde_json::from_value(found).unwrap());
            }
        };
        tokio::select! {
            () = work => {}
            () = answers => unreachable!(),
        }
    }

    #[tokio::test]
    async fn an_answer_that_comes_too_late_is_nobodys() {
        let (client, _app) = client();
        assert!(client.run(line(1)).now_or_never().is_none());
        client.ran(results(json!([{"cmd_id": name(1), "ok": true, "at": 1.0}])));
        assert!(client.run(line(2)).now_or_never().is_none());
    }
}

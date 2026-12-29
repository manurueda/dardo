//! The conversation with a list of what they want. The hand works while they talk: what they say changes the list, and
//! only what is for the hand itself breaks that off.
//!
//! What they say goes one of two ways. All their words are one question to the model, exactly as without a list, as long
//! as nothing has begun: [`Next::Whole`]. That is asked already when they go on behind a sentence that is over. Once
//! something has begun the Director makes entries of their sentences, and the hand does those one after another:
//! [`Next::Works`]. Which way it is says the [`Keeper`](dardo_list::Keeper), and for whom the words are says
//! [`Meant`](crate::meant::Meant). Here is only who waits for whom.

mod heeds;

use std::convert::Infallible;
use std::future::pending;
use std::mem::take;
use std::pin::pin;
use std::time::Duration;

use dardo_gate::answers_first;
use dardo_kernel::job::unless;
use dardo_kernel::{Job, SpeechError};
use dardo_list::{Given, Hand, Id, Told};
use futures_util::FutureExt;
use tokio::sync::{SetOnce, oneshot};
use tokio::time::{Instant, sleep, sleep_until};

use self::heeds::{Heeds, Trial};
use super::{Event, Meanwhile, SOON, Talk, Task, Work, counted};
use crate::desk::News;
use crate::directed::directs;
use crate::ears::Heard;
use crate::meant::{Are, Asks, End, Goes, Then};
use crate::operator::{Operator, Whole};
use crate::request::only_goes_on;
use crate::thinking::BLINK;
use crate::user::User;

/// What the model hears of the lines that did not run any more.
const THEY_STOPPED: &str = "not run: the user said stop";
const THEY_PRESSED: &str = "not run: the user stopped it";
const IT_WAITED: &str = "not run: it waited, and comes again";
const IT_ENDED: &str = "not run: the conversation ended";

/// `talk` is the conversation without a list, and what is the same there is done there.
pub(super) struct Alongside {
    talk: Talk,
    operator: Operator,
    heeds: Heeds,
    /// Something was at work when they said stop.
    was_busy: bool,
    /// Nobody hears them any more: whoever waits until all is done and told.
    leaves: Option<oneshot::Sender<()>>,
    /// Who works beside the hand for as long as the conversation lives.
    _others: Vec<Job<Infallible>>,
}

/// What there is to do.
enum Next {
    /// Nothing, and nobody talks.
    Rests,
    /// What nobody has asked for just now: a job has ended, an app asks, or "cancel" is for what an app shows.
    AtOnce(Task),
    /// What stands on the list. As long as there is nothing, the model gets ready.
    Works,
    /// All their words, as one question. `counts`: they have finished.
    Whole { task: Task, counts: bool },
    /// Nothing before they have finished or go on: "stop" can become "stop the music".
    Stands,
}

/// Why the hand has let go of what it did.
enum Left {
    /// This came while nothing was under way, so it goes the way of a conversation without a list.
    Free(Event),
    /// Nothing is left to do.
    Rests,
    /// All their words, as one question, came to this end.
    Came(Whole),
    /// They go on, and all their words had gone out as if they had finished.
    TheyGoOn,
    /// The same behind a sentence that went early, now that more is known of what they say: see [`Heeds::was_too_early`].
    TooEarly(Event),
    /// All their words go to the model, and they may go on.
    Asks,
    /// They have finished, and that is what it means.
    Ends(End),
    /// All their words had gone out, and in the middle of the next one nobody heard them any more.
    CutOff,
    /// It had asked them something or given them time, and this is no answer to that. `asked`: a line waited for their yes
    /// or no.
    Listens {
        said: Result<String, SpeechError>,
        asked: bool,
    },
    Stops,
    /// They have taken the mouse.
    TheirHands,
}

/// What comes first of all that is waited for.
enum Came {
    Event(Event),
    /// They were silent for long enough.
    IsQuiet,
    /// The order does no harm, and nobody has to know whether they go on.
    SaysItAll,
    Untold(Vec<(Id, Told)>),
    IsThrough,
    Worked(Whole),
}

impl Drop for Alongside {
    /// They muted it, or whoever answered is gone. The rest of it is as without a list: see the drop of [`Talk`].
    fn drop(&mut self) {
        self.operator.breaks_off(&mut self.talk.mind, IT_ENDED);
        self.heeds.keeper.leaves();
    }
}

impl Alongside {
    pub fn new(talk: Talk, meanwhile: Meanwhile) -> Alongside {
        let Meanwhile { list, director } = meanwhile;
        let (keeper, desk) = (list.keeper, talk.desk.clone());
        Alongside {
            operator: Operator::new(Hand::Operator(0), keeper.clone(), list.back, desk.clone()),
            _others: vec![Job::spawn(directs(director, keeper.clone(), desk.clone()))],
            heeds: Heeds::new(keeper, desk),
            was_busy: false,
            leaves: None,
            talk,
        }
    }

    pub async fn go_on(mut self) {
        let mut next = Next::Rests;
        loop {
            next = match next {
                Next::Rests => self.rests().await,
                Next::AtOnce(task) => self.does_at_once(task).await,
                next => self.works(next).await,
            };
        }
    }

    async fn rests(&mut self) -> Next {
        while let Some(untold) = self.heeds.keeper.untold().now_or_never() {
            self.heeds.tells_them(untold);
        }
        if let Some(leaves) = self.leaves.take() {
            // Nobody may wait for it any more.
            let _ = leaves.send(());
        }
        self.heeds.rests();
        let talk = &mut self.talk;
        if self.heeds.is_asked() {
            // The hand was at something else since, and they were told the question only now.
            talk.mind.history.asks.get_or_insert_with(Instant::now);
        }
        talk.work.set(self.heeds.at_work(talk.work()));
        let event = talk.rest().await;
        self.reacts(event).await
    }

    /// As without a list: their first sound breaks it off.
    async fn does_at_once(&mut self, task: Task) -> Next {
        self.talk.work.set(Work::IsUnderWay);
        let event = self.talk.answer(task).await;
        // It hears them itself while a line waits for them, and the list has to know what they said.
        let missed = take(&mut self.talk.missed);
        let began = matches!(event, Some(Event::Heard(Heard::Talking)));
        if self.talk.user.talking && !began {
            self.heeds.they_talk();
        }
        for heard in missed {
            let then = self.heeds.hears(heard, self.talk.user.asked.is_some());
            self.heeds.tells(then.list);
        }
        match event {
            Some(event) => self.reacts(event).await,
            None => Next::Works,
        }
    }

    /// Nothing is under way, so all is as without a list, and the list hears of it.
    async fn reacts(&mut self, event: Event) -> Next {
        let (talk, heeds) = (&mut self.talk, &mut self.heeds);
        talk.mind.tongue = talk.desk.tongue();
        match event {
            Event::Heard(Heard::Talking) => {
                talk.user.talks(talk.goes_on());
                heeds.they_talk();
                heeds.is_theirs = false;
                (self.leaves, self.was_busy) = (None, false);
                Next::Works
            }
            Event::Heard(heard @ (Heard::Sentence(_) | Heard::Stands(_))) => {
                let then = heeds.hears(heard, talk.user.asked.is_some());
                self.follows(then)
            }
            Event::Heard(Heard::Paused(said)) => self.they_pause(said, false),
            Event::Heard(Heard::Done) => {
                let end = heeds.they_finish();
                self.ends(end).await
            }
            Event::Finishes(leaves) => {
                self.leaves = Some(leaves);
                let goes_on = talk.goes_on();
                heeds.nobody_hears_them(&mut talk.sounds.ears, &mut talk.user, goes_on);
                Next::Works
            }
            // What they say themselves comes first.
            Event::GoOn(_) if talk.user.talking => Next::Works,
            Event::GoOn(words) => {
                talk.user.would_say(words);
                self.asks(true)
            }
            // Nothing is under way that could make room.
            Event::TheirHands if talk.user.talking => Next::Works,
            Event::TheirHands => Next::Rests,
            Event::Stop => {
                heeds.forgets();
                heeds.stops();
                self.was_busy = false;
                self.talk.react(Event::Stop).await;
                Next::Rests
            }
            Event::Note(_) | Event::AppAsks(_) => {
                let task = self.talk.react(event).await;
                task.map_or(Next::Rests, Next::AtOnce)
            }
        }
    }

    /// `is_for_the_hand`: it had asked them something or given them time, and has let go of its work for these words.
    fn they_pause(&mut self, said: Result<String, SpeechError>, is_for_the_hand: bool) -> Next {
        let (talk, heeds) = (&mut self.talk, &mut self.heeds);
        let is_for_the_model = talk.takes(said, heeds.trial.is_some());
        let request = talk.user.request();
        // A noise can be a reason to go on with what was broken off.
        let is_nothing = request.words.is_empty() && request.interrupted.is_none() && !talk.mind.waits();
        let are = match heeds::are(&talk.user) {
            _ if !is_for_the_model => Are::Nothing,
            None if is_nothing => Are::Nothing,
            are => are.unwrap_or(Are::Words),
        };
        let then = heeds.they_pause(are, is_for_the_hand, &talk.user, &mut talk.sounds.ears);
        self.follows(then)
    }

    /// The same as [`Heeds::follows`], when nothing is under way.
    fn follows(&mut self, then: Then) -> Next {
        self.heeds.tells(then.list);
        match (then.hand, then.asks) {
            (Goes::Stops, _) => Next::Stands,
            (_, Asks::Now) => self.asks(false),
            (_, Asks::At(at)) => {
                self.heeds.asks_at = Some(at);
                Next::Works
            }
            (_, Asks::Not) => Next::Works,
        }
    }

    /// All that they said goes to the model as it is.
    fn asks(&mut self, counts: bool) -> Next {
        self.takes_back();
        self.heeds.asks_at = None;
        self.talk.user.before = self.heeds.what_they_said_before(&self.talk.user);
        let task = self.talk.words();
        self.talk.user.before.clear();
        match task {
            Some(task) => Next::Whole { task, counts },
            None => Next::Works,
        }
    }

    /// Nothing has come of the last question, so it is a part of what they say next. False: there is none like that.
    fn takes_back(&mut self) -> bool {
        let Some(Trial { id, request, before }) = self.heeds.trial.take() else {
            return false;
        };
        self.operator.takes_back(&mut self.talk.mind);
        self.heeds.keeper.not_yet(id);
        let went_early = take(&mut self.heeds.went_early);
        self.talk.user.unanswered = if went_early { before } else { request };
        true
    }

    /// They have finished, and nothing is under way.
    async fn ends(&mut self, end: End) -> Next {
        let was_busy = take(&mut self.was_busy);
        let talk = &mut self.talk;
        // "… and then open the mail. No, stop."
        talk.user.stops |= end == End::Stops;
        let work = if was_busy { Work::IsUnderWay } else { talk.work() };
        let was_asked = talk.user.held_a_line();
        talk.user.finishes();
        match end {
            End::Asks => return self.asks(true),
            End::Stops => self.heeds.stops(),
            End::Counts => self.heeds.counts(&mut self.talk.user),
        }
        match self.talk.nothing_for_the_model(was_asked, work).await {
            Some(task) => Next::AtOnce(task),
            None => Next::Works,
        }
    }

    /// It was dropped with whatever it had. Here it is told so, whatever came: else it would take for done what never
    /// ran, or do it twice. `is_for_it`: what they say is about its work.
    fn tells_the_hand(&mut self, left: &Left, is_out: bool, is_for_it: bool) {
        let is_stop = matches!(left, Left::Stops | Left::Ends(End::Stops));
        // The list hears of a stop when they have finished: they may still go on.
        self.was_busy |= is_stop;
        let mind = &mut self.talk.mind;
        let why = match left {
            // It has ended by itself.
            Left::Came(_) => return,
            // Nothing had come of their question.
            _ if is_out => return mind.take_back(),
            Left::Listens { asked, .. } if is_for_it => {
                self.talk.user.interrupted = self.operator.listens(mind, *asked);
                return;
            }
            Left::TheirHands => {
                // What they had asked for stays on the list, also when nothing had come of it yet.
                self.heeds.came_of();
                return self.operator.their_hands(mind);
            }
            Left::Free(Event::Stop) => THEY_PRESSED,
            Left::Stops | Left::Ends(End::Stops) => THEY_STOPPED,
            Left::Rests | Left::Free(_) | Left::TheyGoOn | Left::TooEarly(_) | Left::Asks => IT_WAITED,
            Left::Ends(_) | Left::CutOff | Left::Listens { .. } => IT_WAITED,
        };
        let is_all_theirs = is_stop || matches!(left, Left::Asks | Left::TooEarly(_) | Left::Ends(_));
        if !is_all_theirs || !self.takes_back() {
            // With nothing in hand this does nothing.
            self.operator.breaks_off(&mut self.talk.mind, why);
        }
    }

    /// The hand works, and hears nothing of what they say but what is for it.
    async fn works(&mut self, next: Next) -> Next {
        let (is_whole, stands) = (matches!(next, Next::Whole { .. }), matches!(next, Next::Stands));
        let (mut order, mut request, mut look, mut counts) = (None, None, false, false);
        if let Next::Whole { task, counts: finished } = next {
            (order, request, look, counts) = (task.order, task.request, task.look, finished);
        }
        let words = request.as_ref().map_or(String::new(), |request| request.words.clone());
        let given = SetOnce::<Given>::new();
        let left = {
            let before = self.talk.work();
            let is_elsewhere = self.talk.is_elsewhere();
            let Alongside {
                talk,
                operator,
                heeds,
                leaves,
                ..
            } = &mut *self;
            let Talk {
                sounds,
                user,
                mind,
                desk,
                work,
                ..
            } = talk;
            let (thinking, gives_time) = (mind.thinking.clone(), mind.gives_time.clone());
            let has_begun = operator.has_begun();
            // They may be set when the last work was dropped.
            gives_time.set(false);
            thinking.waits(false);
            if is_whole {
                // It was about the question before this one, and the hand has not begun with this one yet.
                has_begun.set(false);
            }
            let is_harmless = order.as_ref().is_some_and(|order| order.is_harmless);
            let soon = if desk.is_ultra_fast() { Duration::ZERO } else { SOON };
            let mut soon = pin!(sleep(soon));
            // They have finished: from now on it counts, and stands on the list as one entry.
            let gives = |heeds: &mut Heeds, user: &User| {
                let _ = given.set(heeds.goes_whole(user, &words));
                if only_goes_on(&words) {
                    heeds.resumes();
                }
                thinking.begins(BLINK);
            };
            if counts {
                gives(heeds, user);
            }
            let mut hand = pin!(async {
                if is_whole {
                    operator.whole(mind, order, request.as_ref(), look, &given).await
                } else if stands {
                    pending().await
                } else {
                    match operator.works(mind).await {}
                }
            });
            // They began to talk while they had time to look, or about what only they can do. Nothing goes on until it is
            // known whether that was only a noise, or what they say.
            let mut holds = false;
            loop {
                work.set(match is_whole {
                    true => Work::IsUnderWay,
                    false => heeds.at_work(before),
                });
                let is_out = is_whole && !given.initialized();
                let came = {
                    let event = async { Came::Event(sounds.next().await) };
                    let is_quiet = async {
                        match heeds.asks_at {
                            Some(at) => sleep_until(at).await,
                            None => pending().await,
                        }
                        Came::IsQuiet
                    };
                    let says_it_all = async {
                        match is_harmless && is_out {
                            true => soon.as_mut().await,
                            false => pending().await,
                        }
                        Came::SaysItAll
                    };
                    let untold = async { Came::Untold(heeds.keeper.untold().await) };
                    let is_through = async {
                        if is_out || stands || user.talking {
                            pending::<()>().await;
                        }
                        // With Live on, a line of their question goes on waiting for what they say next, unless that
                        // was to wait: then it stands on the list, and begins again from there.
                        if is_whole && leaves.is_none() {
                            heeds.keeper.is_put_off().await;
                        }
                        // Somebody else can be the last one who does something for them.
                        heeds.keeper.over().await;
                        Came::IsThrough
                    };
                    let worked = async {
                        if holds {
                            pending::<()>().await;
                        }
                        Came::Worked(hand.as_mut().await)
                    };
                    let hears = first(event, first(is_quiet, says_it_all));
                    first(hears, first(untold, first(is_through, worked))).await
                };
                // Before anything else is told to the list.
                if has_begun.get() {
                    heeds.came_of();
                }
                // The list is open from their first sentence on. So that does not say whether anything is under way.
                let is_free = stands || !is_whole && heeds.trial.is_none() && heeds.keeper.may_go_whole();
                let event = match came {
                    Came::Event(event) => event,
                    Came::IsQuiet => {
                        heeds.asks_at = None;
                        let may_go_whole = heeds.may_go_whole(user);
                        let then = heeds.meant.is_quiet(may_go_whole);
                        match heeds.follows(then, is_out) {
                            Some(left) => break left,
                            None => continue,
                        }
                    }
                    Came::SaysItAll => {
                        if let Some(last) = sounds.ears.finish() {
                            let then = heeds.hears(Heard::Sentence(last), user.asked.is_some());
                            heeds.tells(then.list);
                        }
                        Event::Heard(Heard::Done)
                    }
                    Came::Untold(untold) => {
                        heeds.tells_them(untold);
                        continue;
                    }
                    Came::IsThrough => break Left::Rests,
                    Came::Worked(whole) => break Left::Came(whole),
                };
                let left = match event {
                    Event::Heard(heard) if heeds.was_too_early(&heard) => Some(Left::TooEarly(Event::Heard(heard))),
                    Event::Heard(heard @ (Heard::Sentence(_) | Heard::Stands(_))) => {
                        let waits = heeds.is_theirs || user.held_a_line();
                        let then = heeds.hears(heard, waits);
                        heeds.follows(then, is_out)
                    }
                    event if is_free => Some(Left::Free(event)),
                    Event::Heard(Heard::Talking) if is_out && !heeds.ends_a_sentence(user, &words) => {
                        Some(Left::TheyGoOn)
                    }
                    Event::Heard(Heard::Talking) => {
                        if is_out {
                            // They go on behind a sentence that is over. It is on trial, as if they had finished, and what nobody can
                            // take back waits until they have.
                            let _ = given.set(heeds.goes_early(&words));
                            user.goes_early();
                        }
                        user.talks(true);
                        thinking.ends();
                        heeds.they_talk();
                        *leaves = None;
                        sounds.ears.is_patient = gives_time.get();
                        // With that sentence they have said something else than an answer.
                        let is_answer = !heeds.went_early;
                        heeds.is_theirs =
                            is_answer && (user.asked.is_some() || gives_time.get() && heeds.is_about_that());
                        holds = gives_time.get() || user.is_at_theirs();
                        None
                    }
                    Event::Heard(Heard::Paused(said)) => {
                        let was_noise =
                            holds && said.as_ref().is_ok_and(|words| counted(words, false, false).is_empty());
                        holds &= user.is_at_theirs();
                        // A word in doubt answers no line, and is about no steps.
                        let sure = said.clone().map(|words| counted(&words, true, false).to_owned());
                        let is_for_the_hand = if user.is_about_the_steps(&sure) {
                            Some(Are::Steps)
                        } else {
                            let is_for_a_line = user.answers_at_work(&sure) || user.sends_it(&sure);
                            (is_for_a_line || was_noise).then_some(Are::Nothing)
                        };
                        // Before anything has come of the question, the line that waits is one of a job. Words that
                        // nobody understood are no answer, and it goes on waiting.
                        let is_theirs = heeds.is_theirs && heeds.trial.is_none() && said.is_ok();
                        if is_for_the_hand.is_none() && is_theirs {
                            let asked = desk.question().is_some();
                            break Left::Listens { said, asked };
                        }
                        let quiet_since = sounds.ears.quiet_since;
                        let are = is_for_the_hand.unwrap_or_else(|| {
                            let may_say_for_whom = heeds.trial.is_some() && !is_elsewhere && user.asked.is_none();
                            heeds.takes(user, said, quiet_since, may_say_for_whom)
                        });
                        let then = heeds.they_pause(are, false, user, &mut sounds.ears);
                        heeds.follows(then, is_out)
                    }
                    Event::Heard(Heard::Done) => {
                        holds = false;
                        match heeds.they_finish() {
                            End::Counts => {
                                user.finishes();
                                match is_out {
                                    true => gives(heeds, user),
                                    false => heeds.counts(user),
                                }
                                thinking.begins(BLINK);
                                if heeds::are(user) == Some(Are::Mute) {
                                    desk.tell(News::Muted);
                                }
                                None
                            }
                            end => Some(Left::Ends(end)),
                        }
                    }
                    Event::Finishes(over) => {
                        *leaves = Some(over);
                        let goes_on = !is_out || request.as_ref().is_some_and(|request| request.goes_on);
                        let is_cut_off = heeds.nobody_hears_them(&mut sounds.ears, user, goes_on);
                        // Nobody will know what they wanted to say of what it holds for them.
                        holds &= !is_cut_off;
                        if desk.may_go_on() && !is_cut_off {
                            desk.goes_now();
                        }
                        // What has gone out ends in the middle of a sentence, and that is for nobody.
                        (is_cut_off && is_out).then_some(Left::CutOff)
                    }
                    // Their words have gone out, and nobody has done anything for them yet.
                    Event::TheirHands if is_out => None,
                    Event::TheirHands => Some(Left::TheirHands),
                    Event::Stop => Some(Left::Free(Event::Stop)),
                    // Nobody looks for these while something is under way, and what was stopped goes on already.
                    Event::Note(_) | Event::AppAsks(_) | Event::GoOn(_) => None,
                };
                if let Some(left) = left {
                    break left;
                }
            }
        };
        let is_out = is_whole && !given.initialized();
        if is_whole && !is_out {
            // It has the words of the question before it as well, when nothing had come of that one.
            let before = self.talk.user.unanswered.take();
            if let Some(trial) = &mut self.heeds.trial {
                (trial.request, trial.before) = (request, before);
            }
        }
        self.has_let_go(left, is_out).await
    }

    /// The mind is free again. `is_out`: all their words were a question, and nobody knew yet whether they had finished.
    async fn has_let_go(&mut self, left: Left, is_out: bool) -> Next {
        self.talk.mind.thinking.ends();
        self.talk.sounds.ears.is_patient = false;
        // They may have chosen another one in the settings meanwhile.
        self.talk.mind.tongue = self.talk.desk.tongue();
        // If it only waited for the model itself they do not speak of that. Asked now, the model would do these words
        // before what stands on the list already.
        let is_for_the_hand = !(self.talk.mind.waits() && self.heeds.on_the_list);
        self.tells_the_hand(&left, is_out, is_for_the_hand);
        match left {
            Left::Rests => Next::Rests,
            Left::Free(event) | Left::TooEarly(event) => self.reacts(event).await,
            Left::Came(whole) => {
                self.talk.user.unanswered = None;
                match whole {
                    // Something else could begin, or it waits on the list itself: then they may still go on with it.
                    Whole::Overtaken => self.heeds.asks_the_list(),
                    Whole::Ended(news) => {
                        if !self.talk.user.talking {
                            // They have seen how it ended, and what they say next is something new.
                            self.heeds.came_of();
                        }
                        news.into_iter().for_each(|news| self.talk.desk.tell(news));
                    }
                }
                Next::Works
            }
            Left::TheyGoOn => self.reacts(Event::Heard(Heard::Talking)).await,
            Left::Asks => self.asks(false),
            Left::Ends(end) => self.ends(end).await,
            Left::Listens { said, asked } => {
                let goes_on = asked && said.as_ref().is_ok_and(|words| !answers_first(words));
                let next = self.they_pause(said, is_for_the_hand);
                if goes_on {
                    self.heeds.keeper.goes_on_over_a_question();
                }
                next
            }
            Left::Stops => Next::Stands,
            Left::CutOff | Left::TheirHands => Next::Works,
        }
    }
}

/// What comes first. When both are there it is `one`.
async fn first<T>(one: impl Future<Output = T>, other: impl Future<Output = T>) -> T {
    match unless(one, other).await {
        Ok(came) | Err(came) => came,
    }
}

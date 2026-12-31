//! What happens becomes what there is to show.

mod consent;
mod drawings;
mod letter;
mod paying;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dardo_language::texts;
use dardo_protocol::Label;
use dardo_protocol::brain::{DrawEvent, KnowHow, PlanUpdated, StepState};
use dardo_system::Point;
use tokio::sync::watch;

use crate::again::{Again, Moment};
use crate::answer::plain;
use crate::board::Board;
use crate::bubble::{Bubble, Named, Voice};
use crate::choices::Choices;
use crate::copied::Copied;
use crate::keys::Keys;
use crate::list::Part;
use crate::mood::{Mood, Moods};
use crate::notice::{Notice, Stops};
use crate::offer::Offer;
#[cfg(target_os = "macos")]
use crate::paint::fits;
use crate::payment::Paying;
use crate::plan::{Plan, ToDo};
use crate::question::{Asks, Question};
use crate::scene::{Does, Says, Scene, Trip};
use crate::signs::signs;
use crate::their_list::TheirList;
use crate::to_try::{FirstSteps, ToTry, WhatsNew};
use crate::touch::{Touch, Waits};
use crate::wait::Wait;

pub use consent::Asked;

/// The drawing around what only they can do has this name, and goes with its card.
const AROUND_THEIRS: &str = "theirs";

/// What was done behind their windows says it under this name. Only the last of that is there.
const DONE: &str = "done";

/// Everything Dardo shows over the screen. Whoever runs the app tells it
/// what happens; an [`Overlay`](crate::Overlay) paints what follows.
pub struct Stage {
    scene: watch::Sender<Scene>,
    board: Board,
    label: Label,
    thinks: bool,
    microphone: bool,
    rings: u64,
    /// Where the ring of what goes on by itself is in the menu bar. `None`: nobody knows.
    goes_on_at: Option<Point>,
}

impl Stage {
    pub fn new(choices: Choices, now: Instant) -> (Stage, watch::Receiver<Scene>) {
        let (scene, seen) = watch::channel(Scene {
            choices,
            moods: Moods::new(now),
            question: None,
            notice: None,
            letter: None,
            paying: None,
            bubble: None,
            hint: None,
            offer: None,
            plan: None,
            closed_plans: BTreeSet::new(),
            to_do: None,
            is_small_hidden: false,
            first_steps: None,
            whats_new: None,
            copied: None,
            consent: None,
            again: vec![],
            trip: None,
            voice: 0.0,
            rings: Arc::default(),
            marks: Arc::default(),
        });
        let stage = Stage {
            scene,
            board: Board::default(),
            label: Label::Listening,
            thinks: false,
            microphone: false,
            rings: 0,
            goes_on_at: None,
        };
        (stage, seen)
    }

    pub fn choose(&mut self, choices: Choices) {
        self.change(|scene| scene.choices = choices);
    }

    /// What the agent does, as the brain says.
    pub fn label(&mut self, label: Label, now: Instant) {
        self.label = label;
        let microphone = self.microphone;
        self.change(|scene| {
            scene.moods.label(label, microphone, now);
            if let Some(plan) = &mut scene.plan {
                plan.label(label, now);
            }
        });
    }

    /// Whether the model thinks about what they said in the conversation, while nothing acts. It
    /// looks as when a job thinks, but there is nothing to stop: what they touch is theirs.
    pub fn thinks(&mut self, thinks: bool, now: Instant) {
        self.thinks = thinks;
        self.change(|scene| {
            scene.moods.thinks(thinks, now);
            if let Some(plan) = &mut scene.plan {
                plan.thinks(thinks, now);
            }
        });
    }

    /// The parts of what the user asked for, all of them each time.
    pub fn plan(&mut self, plan: &PlanUpdated, now: Instant) {
        let steps = plan.steps.iter().enumerate().map(|(place, says)| ToDo {
            says: signs(&plain(says)),
            is_added: plan.added.contains(&place),
            undone: match plan.state(place) {
                StepState::Skipped(_) => Some(Part::Skipped),
                StepState::Failed(_) => Some(Part::Failed),
                _ => None,
            },
            why: match plan.state(place) {
                StepState::Skipped(why) | StepState::Failed(why) => signs(&plain(why)),
                _ => String::new(),
            },
            to: plan
                .to
                .iter()
                .find(|to| to.step == place)
                .map(|to| signs(&plain(&to.name))),
        });
        let steps: Arc<[ToDo]> = steps.collect();
        let (done, label, thinks) = (plan.done.min(steps.len()), self.label, self.thinks);
        let title = signs(&plain(&plan.title));
        self.change(|scene| {
            let is_back = scene.makes_room_for(&steps, done);
            if steps.is_empty() {
                scene.plan = None;
                return;
            }
            let there = match scene.plan.take() {
                Some(mut there) if there.is_same(done) => {
                    there.go_on(steps, done, now);
                    there
                }
                _ => {
                    scene.is_small_hidden = false;
                    Plan::new(steps, done, label, thinks, now)
                }
            };
            let there = scene.plan.insert(there);
            there.name(&title);
            if is_back && !plan.is_asked_about() {
                there.close(now);
            }
            there.wait(plan.waits, plan.is_asked_about(), now);
            scene.tell_plan(now);
        });
    }

    /// Whether they want to see all the steps of the agent: of a long request under the
    /// strip, and of what is short on its card. Returns whether there are any.
    pub fn unfold(&mut self, is_open: bool, now: Instant) -> bool {
        let mut has_steps = false;
        self.change(|scene| {
            has_steps = scene.plan.is_some();
            scene.unfold_plan(is_open, now);
            // What they said for it is done.
            scene.bubble.take_if(|bubble| bubble.voice == Voice::Heard);
        });
        has_steps
    }

    /// What the user has to do, all of it each time. They see it for a moment when
    /// something on it is another.
    pub fn to_do(&mut self, all: &[String], now: Instant) {
        self.change(|scene| match &mut scene.to_do {
            Some(there) => {
                if there.go_on(all, now) {
                    scene.is_small_hidden = false;
                }
            }
            there => *there = Some(TheirList::new(all, now)),
        });
    }

    /// They want to see it. Returns whether anything is on it.
    pub fn show_to_do(&mut self, now: Instant) -> bool {
        let mut is_shown = false;
        self.change(|scene| is_shown = scene.to_do.as_mut().is_some_and(|there| there.show(now)));
        is_shown
    }

    /// What somebody does who has never used it. It goes once they have done all
    /// of it, or go on without it. `None`: they have no use for it.
    pub fn first_steps(&mut self, steps: Option<&FirstSteps>, now: Instant) {
        let steps = steps.map(|steps| ToTry::first(steps, now));
        self.change(|scene| put(&mut scene.first_steps, steps, now));
    }

    /// What is new, in the middle of the screen. It goes once they have tried all
    /// of it, or after a while. `None`: there is nothing.
    pub fn whats_new(&mut self, new: Option<&WhatsNew>, now: Instant) {
        let new = new.map(|new| ToTry::news(new, now));
        self.change(|scene| put(&mut scene.whats_new, new, now));
    }

    /// Whether the user still sees what is new.
    pub fn shows_whats_new(&self, now: Instant) -> bool {
        self.scene.borrow().news(now).is_some()
    }

    /// The same.
    pub fn shows_first_steps(&self, now: Instant) -> bool {
        let scene = self.scene.borrow();
        scene
            .first_steps
            .as_ref()
            .is_some_and(|first| first.list(now).is_some())
    }

    /// This picture of the screen is in the clipboard now, and they see it for a
    /// moment. It is a file: a PNG or a JPEG.
    pub fn copied(&mut self, picture: &[u8], now: Instant) {
        let copied = Copied::new(picture, now);
        self.change(|scene| scene.copied = Some(copied));
    }

    /// This goes on by itself from now on. They see that for a moment, and then it goes to its ring in the menu bar.
    /// `id`: which one it is. `app`: what it is about, by its name.
    pub fn begins(&mut self, id: &str, what: &str, app: Option<&str>, now: Instant) {
        self.again(id, what, app, Moment::Begins, now);
    }

    /// What goes on by itself has found this. It waits until they put it away, or until the same one finds something
    /// else, with a button for the `app` where they can see it. `goes_on`: it says so anew the next time, and waits for
    /// a while.
    pub fn found(&mut self, id: &str, what: &str, app: Option<&str>, goes_on: bool, now: Instant) {
        let moment = if goes_on { Moment::FoundAndGoesOn } else { Moment::Found };
        self.again(id, what, app, moment, now);
    }

    /// The same, but this is why they do not get what they wait for: "Not to be seen on the screen". What it has found
    /// before stays below it, until they have read that as well.
    pub fn in_trouble(&mut self, id: &str, what: &str, app: Option<&str>, now: Instant) {
        self.again(id, what, app, Moment::Trouble, now);
    }

    /// What they asked for is done, in this app behind their windows, and a button brings that before them. What the
    /// agent has just `said` of it goes on here, and leaves the pill. When it is too long for one line it stays there,
    /// and this says only that it is done, as when nothing was said.
    pub fn done_behind(&mut self, said: Option<&str>, app: &str, now: Instant) {
        let texts = texts(self.scene.borrow().choices.shown_in);
        let line = said.map(one_line).unwrap_or_default();
        let line = Some(without_its_stop(&line)).filter(|line| !line.is_empty() && fits(line, texts.repeats.see));
        let words = line.unwrap_or(texts.orders.ended.done);
        self.again(DONE, words, Some(app), Moment::Done, now);
        if let Some(said) = said.filter(|_| line.is_some()) {
            let is_it = |bubble: &mut Bubble| bubble.voice == Voice::Said && bubble.is_same(said);
            self.change(|scene| drop(scene.bubble.take_if(is_it)));
        }
    }

    /// Dardo has kept this for the user: "Saved: My birthday is 14 March". They see `first` for a moment before, as
    /// "Saving", and all of it goes by itself. A press on it opens `opens`, a window of Dardo by its name.
    pub fn kept(&mut self, first: &str, what: &str, opens: &str, now: Instant) {
        self.again("", what, Some(opens), Moment::Kept(first), now);
    }

    fn again(&mut self, id: &str, what: &str, app: Option<&str>, moment: Moment<'_>, now: Instant) {
        let words = one_line(what);
        if words.is_empty() {
            return;
        }
        let ring = self.goes_on_at;
        self.change(|scene| {
            let mut again = Again::new(words, app, moment, scene.again(now).as_ref(), now);
            again.of = id.into();
            again.ring = ring;
            scene.tell_again(again, now);
        });
    }

    /// The middle of its ring in the menu bar. `None`: nobody can see one.
    pub fn goes_on_at(&mut self, ring: Option<Point>) {
        self.goes_on_at = ring;
        self.change(|scene| {
            for again in &mut scene.again {
                again.ring = ring;
            }
        });
    }

    /// Whether somebody hears the user. In Live it can open while they read.
    pub fn microphone(&mut self, open: bool, now: Instant) {
        if self.microphone != open {
            self.microphone = open;
            let label = if open { Label::Listening } else { self.label };
            self.change(|scene| scene.moods.label(label, open, now));
        }
    }

    /// Whether an open microphone hears by now. Until then the companion is
    /// awake and says nothing, or the user would talk to nobody.
    pub fn hears(&mut self, hears: bool, now: Instant) {
        self.change(|scene| scene.moods.hears(hears, now));
    }

    /// They do not want to be heard. Else it rests only because it cannot hear
    /// them now.
    pub fn mute(&mut self, is_muted: bool) {
        self.change(|scene| scene.moods.mute(is_muted));
    }

    /// Muted like that they want it: they hold the keys to talk, and it does not look
    /// as if something were off.
    pub fn hold_to_talk(&mut self, holds: bool) {
        self.change(|scene| scene.moods.hold_to_talk(holds));
    }

    /// There is no internet, and these words say it for a moment. `None`:
    /// there is.
    pub fn offline(&mut self, words: Option<&str>, now: Instant) {
        self.change(|scene| scene.moods.offline(words, now));
    }

    /// How loud the user speaks, from 0 to 1.
    pub fn level(&mut self, level: f64) {
        let level = level.clamp(0.0, 1.0);
        self.scene.send_if_modified(|scene| {
            let is_heard = (level - scene.voice).abs() > 0.01;
            if is_heard {
                scene.voice = level;
            }
            is_heard
        });
    }

    /// In a few words, which show for a while.
    pub fn error(&mut self, words: &str, now: Instant) {
        self.change(|scene| scene.moods.error(words, now));
    }

    /// A task has ended well.
    pub fn done(&mut self, now: Instant) {
        self.change(|scene| scene.moods.done(now));
    }

    /// What the agent says: all of it so far. Right after an error it is all of
    /// what went wrong.
    pub fn say(&mut self, text: &str, now: Instant) {
        self.speak(text, None, self.voice(now), now);
    }

    /// What it said last is why nothing comes of what they asked yet: see [`Stage::acts`].
    pub fn stays_until_it_acts(&mut self) {
        self.change(|scene| {
            if let Some(words) = &mut scene.bubble {
                words.until_it_acts = true;
            }
        });
    }

    /// The same about keys: what is before them, what they are called, and what
    /// is after that. One sees the keys, and hears what they are called.
    pub fn say_keys(&mut self, text: [&str; 3], keys: Keys, now: Instant) {
        let named = Named::new(text, keys);
        self.speak(&text.concat(), Some(named), self.voice(now), now);
    }

    fn voice(&self, now: Instant) -> Voice {
        match self.scene.borrow().moods.at(now).mood {
            Mood::Error => Voice::Warns,
            _ => Voice::Said,
        }
    }

    /// The user's words, as they are heard: all of them so far.
    pub fn transcript(&mut self, text: &str, now: Instant) {
        let is_known = {
            let scene = self.scene.borrow();
            let heard = scene.bubble.as_ref().filter(|bubble| bubble.voice == Voice::Heard);
            heard.is_some_and(|heard| heard.is_same(text))
        };
        if !text.trim().is_empty() && !is_known {
            self.user_begins();
        }
        self.speak(text, None, Voice::Heard, now);
    }

    /// All that the user has said, once they have finished. They know what it was, so it goes soon.
    pub fn whole_transcript(&mut self, text: &str, now: Instant) {
        self.transcript(text, now);
        self.change(|scene| {
            if let Some(words) = &mut scene.bubble {
                words.ends(now);
            }
        });
    }

    /// Nothing comes of what the user `said`, and `why` stands under it. It goes as their words do while they may go on.
    /// VoiceOver does not say it, or whoever talks with somebody in the room would hear it, too.
    pub fn leaves(&mut self, said: &str, why: &str, now: Instant) {
        let said = said.trim();
        self.change(|scene| {
            let mut left = Bubble::new(&format!("{said}\n{why}"), Voice::Heard, scene.bubble.as_ref(), now);
            left.why = Some(said.chars().count());
            scene.bubble = Some(left);
        });
    }

    /// To talk, or to write what they want: nothing that there was to read
    /// stays. The app says it for what it hears of in another way.
    pub fn user_begins(&mut self) {
        self.board.drop_answers();
        self.show_board();
        self.change(Scene::hush);
    }

    /// The same before anybody has heard a word of them. They may be about to say what stands on
    /// a button under what did not work, so that one stays until then.
    pub fn user_opens_the_microphone(&mut self) {
        self.board.drop_what_is_read();
        self.show_board();
        self.change(Scene::hush);
    }

    /// What they were told does not work does after all: its card goes.
    pub fn works_after_all(&mut self, what: &str) {
        self.board.drop_failure(what);
        self.show_board();
    }

    /// What the agent writes into an app. The app has it before it is here.
    pub fn typing(&mut self, text: &str, now: Instant) {
        self.speak(text, None, Voice::Typed, now);
    }

    /// What the user has to do next, for as long as that is so. All else that
    /// there is to say comes before it.
    pub fn hint(&mut self, text: Option<&str>, now: Instant) {
        let there = self.scene.borrow().hint.as_ref().map(|hint| hint.text.clone());
        if there.as_deref() != text {
            let hint = text.map(|text| Bubble::new(text, Voice::Hints, None, now));
            self.change(|scene| scene.hint = hint);
        }
    }

    /// Whether it has said that, and nothing else is there in its place.
    pub fn says(&self, text: &str, now: Instant) -> bool {
        let scene = self.scene.borrow();
        scene.speech(now).is_some_and(|bubble| bubble.text == text)
    }

    /// Whether the user still has something to read: an answer, what went
    /// wrong, or what it has found by itself.
    pub fn is_read(&self, now: Instant) -> bool {
        let scene = self.scene.borrow();
        scene.read_on_cards(now).next().is_some()
            || scene.letter(now).is_some()
            || scene.speech(now).is_some_and(Bubble::is_to_read)
            || (scene.again.iter()).any(|again| again.is_found && !again.is_gone(now))
    }

    fn speak(&mut self, text: &str, named: Option<Named>, voice: Voice, now: Instant) {
        self.change(|scene| {
            let mut new = Bubble::new(text.trim(), voice, scene.bubble.as_ref(), now);
            new.named = named;
            scene.bubble = (!new.text.is_empty()).then_some(new);
        });
    }

    /// May the agent do that? It waits so long for an answer:
    /// [`Stage::question_left`] says how long still. `None`: until they give one.
    pub fn ask(&mut self, what: impl Into<Asks>, lasts: impl Into<Option<Duration>>, now: Instant) {
        let question = Question::new(what, lasts, now);
        self.change(|scene| {
            scene.leave_payment(now);
            scene.question = Some(question);
            scene.notice = None;
            scene.tell_plan(now);
        });
    }

    /// The agent does that by itself after a while, and nobody has to answer.
    /// The app does it when [`Stage::question_left`] says that nothing is left.
    pub fn notice(&mut self, about: &str, stops: Stops, lasts: Duration, now: Instant) {
        let notice = Notice {
            about: about.to_owned(),
            stops,
            wait: Wait::new(lasts, now),
        };
        self.change(|scene| {
            scene.leave_payment(now);
            scene.notice = Some(notice);
            scene.question = None;
            scene.tell_plan(now);
        });
    }

    /// What goes by itself begins its time again, and from now on they stop it like this.
    pub fn begins_again(&mut self, stops: Stops, lasts: Duration, now: Instant) {
        self.change(|scene| {
            let Some(notice) = &mut scene.notice else {
                return;
            };
            (notice.stops, notice.wait) = (stops.clone(), Wait::new(lasts, now));
            if let Some(paying) = scene.paying.as_mut().filter(|paying| paying.asks()) {
                (paying.stops, paying.since) = (Some(stops), now);
            }
        });
    }

    /// The time of a notice or a question stands still for as long as somebody
    /// talks: they may be saying no.
    pub fn hold(&mut self, talks: bool, now: Instant) {
        self.scene.send_if_modified(|scene| {
            let holds = |scene: &Scene| {
                let letter = scene.letter.as_ref().map(|letter| &letter.wait);
                [scene.wait(), letter].map(|wait| wait.is_some_and(Wait::is_held))
            };
            let was_held = holds(scene);
            let mut is_held = talks;
            if let Some(paying) = &mut scene.paying {
                paying.talk(talks, now);
                is_held |= paying.asks() && paying.is_held();
            }
            if let Some(notice) = &mut scene.notice {
                notice.wait.hold(is_held, now);
            }
            for question in [&mut scene.question, &mut scene.letter].into_iter().flatten() {
                question.talk(talks, now);
            }
            if let Some(offer) = &mut scene.offer {
                offer.talk(talks, now);
            }
            holds(scene) != was_held
        });
    }

    /// Whether to keep what they said: "Is Marta your partner?". It comes once nothing else is beside
    /// the companion, and goes by itself. `yes`: what its button says.
    pub fn offer(&mut self, question: &str, yes: &'static str) {
        let offer = Offer::new(question, yes);
        self.change(|scene| scene.offer = Some(offer));
    }

    /// Until something may become of it, in [`Stage::offer_goes_on`]. `None`: there is none, or its
    /// time stands still.
    pub fn offer_left(&self, now: Instant) -> Option<Duration> {
        let scene = self.scene.borrow();
        let offer = scene.offer.as_ref()?;
        offer.left(scene.has_room_for_offer(now), now)
    }

    /// It comes now, or its time is over. `None`: neither.
    pub fn offer_goes_on(&mut self, now: Instant) -> Option<KnowHow> {
        let is_time = self.offer_left(now)?.is_zero();
        let is_there = self.scene.borrow().offer.as_ref()?.since().is_some();
        self.change(|scene| match &mut scene.offer {
            Some(offer) if is_time && !is_there => offer.comes(now),
            offer if is_time => *offer = None,
            _ => {}
        });
        is_time.then_some(if is_there { KnowHow::Gone } else { KnowHow::Shown })
    }

    /// Nobody asks them that any more.
    pub fn leave_offer(&mut self) {
        self.change(|scene| scene.offer = None);
    }

    /// Nobody heard what they said to the question, and its card says why: nothing else shows
    /// beside it. `false`: there is no such card.
    pub fn not_heard(&mut self, why: &str, now: Instant) -> bool {
        let is_there = matches!(self.scene.borrow().says(now), Some(Says::Question(_)));
        if is_there {
            self.change(|scene| scene.question.iter_mut().for_each(|it| it.not_heard(why, now)));
        }
        is_there
    }

    /// Of a question, or of a notice. `None`: there is neither, it has no end, or its
    /// time stands still. That changes with [`Stage::hold`], and for a question with
    /// [`Touch::Over`], too.
    pub fn question_left(&self, now: Instant) -> Option<Duration> {
        let scene = self.scene.borrow();
        let wait = scene.wait().filter(|wait| !wait.is_held())?;
        match scene.notice {
            Some(_) => wait.left_to_talk(now),
            None => wait.left(now),
        }
    }

    /// What it means when nobody says anything until then: a notice goes, and a
    /// question does not.
    pub fn in_silence(&self) -> Touch {
        match self.scene.borrow().notice.is_some() {
            true => Touch::Yes,
            false => Touch::No,
        }
    }

    /// Whether something waits for the user, to say yes or to say no.
    pub fn waits(&self) -> bool {
        self.scene.borrow().wait().is_some()
    }

    /// By the user, or by nobody in time: a no to a question, and a yes to a
    /// notice. It is a no when nobody needs the answer any more. What would have
    /// gone by itself is seen to be stopped.
    pub fn answered(&mut self, yes: bool, now: Instant) {
        let done = {
            let scene = self.scene.borrow();
            // The card of a payment says it.
            let notice = scene.notice.as_ref().filter(|_| !scene.asks_to_pay());
            notice.map(|notice| notice.stops.done)
        };
        if yes {
            self.answer_payment(Paying::pays, now);
        } else {
            self.answer_payment(Paying::cancelled, now);
        }
        self.waits_no_more(yes, now);
        if let Some(done) = done.filter(|_| !yes) {
            self.say(done, now);
        }
    }

    /// The user, aloud. Whoever heard them tells what comes of it.
    pub fn answered_aloud(&mut self, now: Instant) {
        self.answer_payment(Paying::was_heard, now);
        self.waits_no_more(false, now);
    }

    fn waits_no_more(&mut self, yes: bool, now: Instant) {
        if !self.waits() {
            return;
        }
        if !yes {
            self.cancel_preview(now);
        }
        let is_theirs = |question: &Question| question.asks.is_theirs;
        if self.scene.borrow().question.as_ref().is_some_and(is_theirs) {
            self.board.erase(AROUND_THEIRS);
            self.show_board();
        }
        // The brain says it too, a moment later.
        self.label = if yes { Label::Working } else { Label::Listening };
        let (label, microphone) = (self.label, self.microphone);
        self.change(|scene| {
            scene.question = None;
            scene.notice = None;
            scene.moods.label(label, microphone, now);
            scene.tell_plan(now);
        });
    }

    /// The agent acts there.
    pub fn fly(&mut self, to: Point, now: Instant) {
        self.acts();
        self.go(Some(to), Does::Act, Duration::ZERO, now);
    }

    /// Something comes of what they asked, so nobody has to read why it takes long.
    pub fn acts(&mut self) {
        self.change(|scene| drop(scene.bubble.take_if(|words| words.until_it_acts)));
    }

    /// It would act there, and it is being checked whether it may.
    pub fn preview(&mut self, to: Point, now: Instant) {
        self.go(Some(to), Does::Wait, Duration::ZERO, now);
    }

    /// It does not. By the card of a payment it stays until that has gone.
    pub fn cancel_preview(&mut self, now: Instant) {
        let is_preview = |trip: &Trip| trip.does == Does::Wait && trip.to.is_some();
        let goes_back = {
            let scene = self.scene.borrow();
            scene.trip.as_ref().is_some_and(is_preview) && scene.paying(now).is_none()
        };
        if goes_back {
            self.go(None, Does::Wait, Duration::ZERO, now);
        }
    }

    fn go(&mut self, to: Option<Point>, does: Does, stays: Duration, now: Instant) {
        let trip = Trip {
            since: now,
            to,
            does,
            stays,
        };
        self.change(|scene| scene.trip = Some(trip));
    }

    /// What the user did there. The rest of it, such as stopping the agent, is
    /// up to who runs the app.
    pub fn touched(&mut self, touch: &Touch, now: Instant) -> Option<DrawEvent> {
        self.board.forget_gone(now);
        let event = match touch {
            Touch::Dismiss(number) => self.board.dismiss(*number),
            Touch::DismissWindow(number) => self.board.dismiss_window_of(*number),
            Touch::Clear => return self.clear(now),
            Touch::DismissPlan => {
                self.change(|scene| scene.unfold_plan(false, now));
                None
            }
            Touch::DismissWhatsNew => {
                self.change(Scene::close_whats_new);
                None
            }
            Touch::DismissFirstSteps => {
                self.change(Scene::close_first_steps);
                None
            }
            Touch::DismissToDo => {
                self.change(Scene::close_to_do);
                None
            }
            Touch::DismissFound | Touch::See(_) | Touch::SeeDone => {
                self.change(|scene| scene.close_again(now));
                None
            }
            Touch::OpenPlan => {
                self.change(|scene| scene.unfold_plan(true, now));
                None
            }
            Touch::OpenToDo => {
                self.show_to_do(now);
                None
            }
            Touch::HideSmall => {
                self.change(|scene| scene.is_small_hidden = true);
                None
            }
            Touch::Yes | Touch::No => {
                self.answered(*touch == Touch::Yes, now);
                None
            }
            Touch::Send(_) => {
                self.change(|scene| scene.letter = None);
                None
            }
            Touch::Tick(is_on) => {
                self.change(|scene| scene.consent.iter_mut().for_each(|consent| consent.tick(*is_on, now)));
                None
            }
            Touch::Offer(_) => {
                self.leave_offer();
                None
            }
            Touch::Over(on) => {
                let answer = match on {
                    Some(Waits::Answer(number)) => Some(*number),
                    _ => None,
                };
                self.board.point(answer, now);
                self.change(|scene| scene.point(*on, now));
                None
            }
            // The page has all of that. What else did not work they may not have read yet.
            Touch::Report(says) => {
                self.board.drop_failure(says);
                None
            }
            Touch::Stop | Touch::Copy(_) | Touch::SignIn | Touch::Agree(_) => None,
            // The app knows what comes of it, and says when the cards go.
            Touch::GoesOn(_) | Touch::OpenSettings => None,
        };
        self.show_board();
        event
    }

    /// Wakes the painter only for what looks different.
    fn change(&self, change: impl FnOnce(&mut Scene)) {
        self.scene.send_if_modified(|scene| {
            let before = scene.clone();
            change(scene);
            *scene != before
        });
    }
}

/// Without the stars of the model.
fn one_line(words: &str) -> String {
    signs(&plain(words)).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A single sentence, as the other lines there: they have no full stop.
fn without_its_stop(line: &str) -> &str {
    const STOPS: [char; 3] = ['.', '。', '।'];
    match line.strip_suffix(STOPS) {
        Some(one) if !one.contains(STOPS) => one,
        _ => line,
    }
}

/// Only a Mac measures letters. Elsewhere so many of them are one line.
#[cfg(not(target_os = "macos"))]
fn fits(found: &str, _see: &str) -> bool {
    found.chars().count() <= 30
}

/// What is there goes on when that is the same.
fn put(there: &mut Option<ToTry>, new: Option<ToTry>, now: Instant) {
    match (there, new) {
        (Some(there), Some(new)) if there.is_same(&new) => there.go_on(new, now),
        (there, new) => *there = new,
    }
}

#[cfg(test)]
mod tests {
    use dardo_system::testing::FakeDesk;
    use dardo_system::{Handle, Mapping, Rect};

    use super::*;
    use crate::keys::Cap;
    use crate::landing::Landing;
    use crate::mood::Mood;
    use crate::scene::Says;
    use crate::testing::{SAY_CANCEL, line, to_do};

    /// macOS shows nobody what it copies.
    #[test]
    fn what_was_copied_of_the_screen_is_seen_for_a_moment() {
        let mut world = World::new();
        let seen = |world: &World, ms: u64| world.scene.borrow().read(world.at(ms)).copied;
        world.stage.copied(b"one", world.start);
        assert_eq!(seen(&world, 5000), Some(b"one".into()));
        assert_eq!(seen(&world, 5900), None);
        world.stage.copied(b"one", world.at(6000));
        assert_eq!(seen(&world, 11_000), Some(b"one".into()), "the same once more");
        world.stage.copied(b"two", world.at(11_000));
        assert_eq!(seen(&world, 11_100), Some(b"two".into()));
        world.stage.clear(world.at(11_200));
        assert_eq!(seen(&world, 11_300), None, "they pressed Esc");
    }

    #[test]
    fn what_begins_by_itself_is_seen_for_a_moment_and_what_it_finds_waits_for_them() {
        let mut world = World::new();
        let seen = |world: &World, ms: u64| {
            let read = world.scene().read(world.at(ms));
            (read.begins, read.found)
        };
        world.stage.begins(
            "r_1",
            "Every 10 min: See\nwhether Ada has said \"yes\"",
            None,
            world.start,
        );
        let begins = Some(("Every 10 min: See whether Ada has said “yes”".to_owned(), None));
        assert_eq!(seen(&world, 2999), (begins, None), "on one line");
        assert!(!world.stage.is_read(world.at(1000)), "nobody has to wait for that");
        assert_eq!(seen(&world, 3000), (None, None));
        world.stage.found("r_1", " \n", Some("Messages"), true, world.at(8000));
        assert_eq!(seen(&world, 8000), (None, None), "it says nothing");

        world
            .stage
            .found("r_1", "**Ada** has written", Some("Messages"), true, world.at(9000));
        let found = Some(("Ada has written".to_owned(), Some("Messages".to_owned())));
        assert_eq!(seen(&world, 29_000), (None, found));
        assert!(world.stage.is_read(world.at(29_000)));
        let over = Touch::Over(Some(Waits::Found(world.at(9000))));
        world.stage.touched(&over, world.at(29_000));
        assert!(world.stage.is_read(world.at(90_000)), "the pointer is on it");
        world.stage.touched(&Touch::Over(None), world.at(90_000));
        assert_eq!(seen(&world, 93_400), (None, None));
    }

    /// The app looks as often as the stage wants it to, and hears what becomes of the line.
    #[test]
    fn they_are_asked_whether_to_keep_something_once_they_have_read_the_rest() {
        let mut world = World::new();
        let offer = |world: &World, ms: u64| world.scene().read(world.at(ms)).offer;
        let ms = |ms: u64| Some(Duration::from_millis(ms));
        assert_eq!(world.stage.offer_left(world.start), None);
        world.stage.say("Done.", world.start);
        world.stage.offer("Is Marta your partner?", "Remember it");
        assert_eq!(world.stage.offer_left(world.at(1000)), ms(250));
        assert_eq!(world.stage.offer_goes_on(world.at(1250)), None, "they still read that");
        assert_eq!(offer(&world, 1250), None);
        // Whoever has to do something reads that all the time.
        world.stage.hint(Some("Turn on Dardo"), world.start);
        assert_eq!(world.stage.offer_left(world.at(5000)), ms(0));
        assert_eq!(world.stage.offer_goes_on(world.at(5000)), Some(KnowHow::Shown));
        let there = Some(("Is Marta your partner?".to_owned(), "Remember it"));
        assert_eq!(offer(&world, 5000), there);
        assert_eq!(world.stage.offer_left(world.at(6000)), ms(7000));
        assert_eq!(world.stage.offer_goes_on(world.at(6000)), None);
        // What they say stands in its place while it is heard, and may be their yes.
        world.stage.hold(true, world.at(12_000));
        world.stage.transcript("mm-hmm", world.at(12_500));
        assert_eq!(offer(&world, 12_500), None);
        assert_eq!(world.stage.offer_left(world.at(40_000)), None);
        world.stage.hold(false, world.at(40_000));
        assert_eq!(offer(&world, 40_000), there);
        assert_eq!(world.stage.offer_left(world.at(40_000)), ms(1000));
        assert_eq!(world.stage.offer_goes_on(world.at(41_000)), Some(KnowHow::Gone));
        assert_eq!(
            (offer(&world, 41_000), world.stage.offer_left(world.at(41_000))),
            (None, None)
        );
    }

    #[test]
    fn whoever_answers_the_line_or_is_asked_something_else_sees_it_no_more() {
        let mut world = World::new();
        let offer = |world: &World, ms: u64| world.scene().read(world.at(ms)).offer.is_some();
        world.stage.offer("Is Marta your partner?", "Remember it");
        assert_eq!(world.stage.offer_goes_on(world.start), Some(KnowHow::Shown));
        world.stage.touched(&Touch::Offer(KnowHow::Yes), world.at(1000));
        assert!(!offer(&world, 1000));
        world.stage.offer("Is Marta your partner?", "Remember it");
        world.stage.ask("Press Send?", Duration::from_secs(5), world.at(2000));
        assert_eq!(world.stage.offer_goes_on(world.at(2000)), None, "one thing at a time");
        world.stage.answered(false, world.at(3000));
        assert_eq!(world.stage.offer_goes_on(world.at(3000)), Some(KnowHow::Shown));
        world.stage.ask("Press Send?", Duration::from_secs(5), world.at(4000));
        assert!(!offer(&world, 4000));
        world.stage.leave_offer();
        world.stage.answered(false, world.at(5000));
        assert!(!offer(&world, 5000));
    }

    #[test]
    fn what_it_has_found_goes_when_they_close_it_or_want_to_see_it() {
        let ways: [fn(&mut World); 3] = [
            |world| drop(world.stage.touched(&Touch::DismissFound, world.at(1000))),
            |world| drop(world.stage.touched(&Touch::See("Messages".into()), world.at(1000))),
            |world| drop(world.stage.clear(world.at(1000))),
        ];
        for close in ways {
            let mut world = World::new();
            world
                .stage
                .found("r_1", "Ada has written", Some("Messages"), false, world.start);
            close(&mut world);
            let found = |ms: u64| world.scene().read(world.at(ms)).found.is_some();
            assert_eq!([1399, 1400].map(found), [true, false]);
        }
    }

    /// They read it once, where the button is.
    #[test]
    fn what_was_done_behind_their_windows_has_the_words_of_the_pill() {
        let long = "The note has milk, eggs and bread, and I left out the tea since you still have some.";
        for (said, reads, stays) in [
            (Some("Note **created**."), "Note created", None),
            (Some("Done. It is 1.5 km."), "Done. It is 1.5 km.", None),
            (Some("¿Algo más?"), "¿Algo más?", None),
            (Some(long), "Done", Some(long)),
            (None, "Done", None),
        ] {
            let mut world = World::new();
            said.into_iter().for_each(|said| world.stage.say(said, world.start));
            world.stage.done_behind(said, "Notes", world.at(700));
            let read = world.scene().read(world.at(1000));
            assert_eq!(read.found, Some((reads.into(), Some("Notes".into()))), "{said:?}");
            assert_eq!(read.bubble.as_deref(), stays, "{said:?}");
            assert_eq!(world.scene().read(world.at(22_000)).found, None, "it goes by itself");
        }
    }

    #[test]
    fn what_was_done_behind_their_windows_leaves_what_they_read_of_something_else() {
        let mut world = World::new();
        world.stage.done_behind(Some("Note created."), "Notes", world.start);
        world.stage.say("It is ten.", world.at(500));
        world
            .stage
            .done_behind(Some("List sorted."), "Reminders", world.at(1000));
        let read = world.scene().read(world.at(1500));
        assert_eq!(read.bubble.as_deref(), Some("It is ten."));
        let last = Some(("List sorted".to_owned(), Some("Reminders".to_owned())));
        assert_eq!(read.found, last);
        world.stage.touched(&Touch::SeeDone, world.at(2000));
        assert_eq!(
            world.scene().read(world.at(2500)).found,
            None,
            "the one before it is over, too"
        );
    }

    #[test]
    fn nothing_that_it_has_found_is_lost_to_what_comes_after_it() {
        let mut world = World::new();
        let hour = 60 * 60 * 1000;
        let found = |world: &World, ms: u64| world.scene().read(world.at(ms)).found.map(|(words, _)| words);
        let of = |who: &str| Some(format!("{who} has written"));
        world.stage.found("r_1", "Ada has written", None, false, world.start);
        assert_eq!(found(&world, hour), of("Ada"));
        world
            .stage
            .found("r_2", "Grace has written", None, false, world.at(hour));
        world
            .stage
            .begins("r_3", "Every 10 min: Get up", None, world.at(hour + 1000));
        assert_eq!(found(&world, hour + 3999), None, "one sees that begin");
        assert!(world.stage.is_read(world.at(hour + 3999)), "and they wait below it");
        assert_eq!(found(&world, hour + 4000), of("Grace"));
        // What comes again leaves by itself, and they put away the others one by one.
        world.stage.found("r_3", "Get up", None, true, world.at(hour + 5000));
        assert_eq!(found(&world, hour + 25_399), Some("Get up".into()));
        assert_eq!(found(&world, hour + 25_400), of("Grace"));
        // Those are the same words, and they close them once.
        world
            .stage
            .found("r_4", "Ada has written", None, false, world.at(hour + 26_000));
        for (closed, then) in [(27_000, of("Grace")), (28_000, None)] {
            world.stage.touched(&Touch::DismissFound, world.at(hour + closed));
            assert_eq!(found(&world, hour + closed + 400), then, "after {closed} ms");
        }
        assert!(!world.stage.is_read(world.at(hour + 28_400)));
    }

    #[test]
    fn what_dardo_has_kept_is_there_for_a_moment_and_covers_nothing_for_good() {
        const ALL: &str = "Dardo knows";
        let mut world = World::new();
        let seen = |world: &World, ms: u64| {
            let read = world.scene().read(world.at(ms));
            [read.kept, read.found.or(read.begins).map(|(words, _)| words)]
        };
        let [walks, runs, ada] = ["Saved: I walk", "Saved: I run", "Ada has written"].map(|says| Some(says.to_owned()));
        world.stage.found("r_1", "Ada has written", None, false, world.start);
        world.stage.kept("Saving", "Saved: I walk", ALL, world.at(1000));
        assert_eq!(seen(&world, 5899), [walks, None]);
        assert_eq!(seen(&world, 5900), [None, ada.clone()]);
        world.stage.touched(&Touch::DismissFound, world.at(6000));
        world.stage.kept("Saving", "Saved: I walk", ALL, world.at(7000));
        assert!(!world.stage.is_read(world.at(7500)), "nobody has to wait for that");
        world.stage.kept("Saving", "Saved: I run", ALL, world.at(8000));
        assert_eq!(seen(&world, 8000), [runs, None], "the next one takes its place");
        assert_eq!(seen(&world, 12_900), [None, None], "and nothing comes after it");
    }

    /// They are back after hours, close what is true, and nothing older comes down below it.
    #[test]
    fn what_the_same_one_says_last_takes_the_place_of_what_it_said_before() {
        let mut world = World::new();
        let found = |world: &World, ms: u64| world.scene().read(world.at(ms)).found.map(|(words, _)| words);
        let not_there = "Not to be seen on the screen: whether Ada has written";
        for (ms, id, says) in [
            (0, "r_1", not_there),
            (300, "r_2", "Grace has written"),
            (600, "r_1", "Ada has written"),
        ] {
            world.stage.found(id, says, None, false, world.at(ms));
            assert_eq!(found(&world, ms).as_deref(), Some(says));
        }
        for (closed, then) in [(1000, Some("Grace has written")), (2000, None)] {
            world.stage.touched(&Touch::DismissFound, world.at(closed));
            assert_eq!(found(&world, closed + 400).as_deref(), then);
        }
    }

    /// She has written, and later her app is closed.
    #[test]
    fn what_it_has_found_is_still_there_when_it_sees_nothing_any_more() {
        let mut world = World::new();
        let found = |world: &World, ms: u64| world.scene().read(world.at(ms)).found.map(|(words, _)| words);
        let (not_there, fails) = ("Not to be seen on the screen", "It fails each time");
        world.stage.found("r_1", "Ada has written", None, false, world.start);
        for (ms, says) in [(1000, not_there), (2000, fails)] {
            world.stage.in_trouble("r_1", says, None, world.at(ms));
            assert_eq!(found(&world, ms).as_deref(), Some(says));
        }
        for (closed, then) in [(3000, Some("Ada has written")), (4000, None)] {
            world.stage.touched(&Touch::DismissFound, world.at(closed));
            assert_eq!(found(&world, closed + 400).as_deref(), then, "they close each once");
        }
        // It is not true any more.
        world.stage.in_trouble("r_1", not_there, None, world.at(5000));
        world
            .stage
            .found("r_1", "Ada has written again", None, false, world.at(6000));
        world.stage.touched(&Touch::DismissFound, world.at(7000));
        assert_eq!(found(&world, 7400), None);
    }

    #[test]
    fn what_it_found_stays_when_they_press_esc_and_goes_when_they_say_so() {
        let mut world = World::new();
        world
            .stage
            .found("r_1", "Ada has written", Some("Messages"), false, world.start);
        world.stage.escaped(world.at(1000));
        assert!(world.scene().read(world.at(60_000)).found.is_some());
        world.draw_at("clear", 60_000).unwrap();
        assert!(world.scene().read(world.at(60_400)).found.is_none());
    }

    /// The app hears where that is once it goes on.
    #[test]
    fn what_begins_goes_to_the_ring_that_comes_after_it() {
        let mut world = World::new();
        let ring = |world: &World| world.scene().again.last().and_then(|again| again.ring);
        world.stage.begins("r_1", "Get up", None, world.start);
        assert_eq!(ring(&world), None);
        world.stage.goes_on_at(Some(HERE));
        assert_eq!(ring(&world), Some(HERE));
        world.stage.begins("r_2", "Drink", None, world.at(9000));
        assert_eq!(ring(&world), Some(HERE), "it is there still");
        world.stage.goes_on_at(None);
        assert_eq!(ring(&world), None);
    }

    const WINDOW: Rect = Rect::new(100.0, 50.0, 500.0, 250.0);
    pub const PICTURE: Mapping = Mapping {
        width: 1000,
        height: 500,
        display: 1,
        area: WINDOW,
    };
    const HERE: Point = Point::new(400.0, 300.0);

    pub struct World {
        pub stage: Stage,
        scene: watch::Receiver<Scene>,
        pub desk: FakeDesk,
        pub start: Instant,
    }

    impl World {
        pub fn new() -> World {
            let start = Instant::now();
            let (stage, scene) = Stage::new(Choices::default(), start);
            let desk = FakeDesk::new();
            desk.open_window(9, 50, WINDOW);
            World {
                stage,
                scene,
                desk,
                start,
            }
        }

        pub fn at(&self, ms: u64) -> Instant {
            self.start + Duration::from_millis(ms)
        }

        pub fn draw_at(&mut self, text: &str, ms: u64) -> Result<(), String> {
            let landing = Landing::find(&self.desk, &line(text), Some(PICTURE), None, None, |_: &Handle| {
                Vec::new()
            });
            self.stage.draw(landing, self.at(ms))
        }

        pub fn draw(&mut self, text: &str) -> Result<(), String> {
            self.draw_at(text, 0)
        }

        pub fn scene(&self) -> Scene {
            self.scene.borrow().clone()
        }

        /// What the drawings say, or their names.
        pub fn drawn(&self) -> Vec<String> {
            let marks = self.scene().marks;
            let say = |mark: &Arc<crate::board::Mark>| match &mark.drawing.name {
                Some(name) => format!("@{name}"),
                None => mark.drawing.words.clone(),
            };
            marks.iter().map(say).collect()
        }

        fn notice(&mut self, ms: u64) {
            let lasts = Duration::from_secs(3);
            let now = self.at(ms);
            self.stage.notice("Send “Hi” to Ana", SAY_CANCEL, lasts, now);
        }

        pub fn mood(&self, ms: u64) -> Mood {
            self.scene().moods.at(self.at(ms)).mood
        }
    }

    #[test]
    fn it_flies_to_where_the_agent_acts() {
        let mut world = World::new();
        world.stage.preview(HERE, world.start);
        let trip = world.scene().trip.unwrap();
        assert_eq!((trip.to, trip.does), (Some(HERE), Does::Wait), "no click yet");
        world.stage.fly(HERE, world.at(100));
        let trip = world.scene().trip.unwrap();
        assert_eq!((trip.to, trip.does, trip.since), (Some(HERE), Does::Act, world.at(100)));
        assert_eq!(trip.stays, Duration::ZERO);
        world.stage.cancel_preview(world.at(200));
        assert_eq!(
            world.scene().trip.unwrap().to,
            Some(HERE),
            "it acted: there is nothing to take back"
        );
    }

    #[test]
    fn a_line_that_does_not_run_takes_it_back() {
        let ways: [fn(&mut World); 2] = [
            |world| world.stage.cancel_preview(world.at(10)),
            |world| world.stage.answered(false, world.at(10)),
        ];
        for end in ways {
            let mut world = World::new();
            world.stage.preview(HERE, world.start);
            world.stage.ask("Press Send", Duration::from_secs(3), world.start);
            end(&mut world);
            assert_eq!(world.scene().trip.and_then(|trip| trip.to), None);
        }
        let mut world = World::new();
        world.stage.cancel_preview(world.start);
        assert_eq!(world.scene().trip, None, "nothing to take back");
    }

    /// Whoever whispers a yes in an office would look at a card that says nothing.
    #[test]
    fn the_card_of_a_question_says_that_nobody_heard_them() {
        let mut world = World::new();
        let why = "No speech heard";
        assert!(!world.stage.not_heard(why, world.start), "nothing is asked");
        world.stage.ask("Press Send?", Duration::from_secs(10), world.start);
        let card = |world: &World, ms: u64| match world.scene().says(world.at(ms)) {
            Some(Says::Question(question)) => [question.unheard.clone(), question.asks.about.clone()],
            says => panic!("{says:?}"),
        };
        world.stage.error(why, world.at(1000));
        assert_eq!(
            card(&world, 1000),
            ["", "Press Send?"],
            "it comes before what went wrong"
        );
        assert!(world.stage.not_heard(why, world.at(2000)));
        assert_eq!(card(&world, 2000), [why, "Press Send?"]);
        let left = world.stage.question_left(world.at(2000));
        assert_eq!(left, Some(Duration::from_secs(8)), "as long as before");
        let takes_yes = |world: &World, ms: u64| world.scene().question.unwrap().takes_yes(world.at(ms));
        assert!(!takes_yes(&world, 2400), "a click on its way was for another place");
        let once = world.scene();
        assert!(world.stage.not_heard(why, world.at(3000)));
        assert!(
            world.scene() == once && takes_yes(&world, 3000),
            "a keyboard makes many noises"
        );
    }

    #[test]
    fn a_question_waits_for_an_answer() {
        let mut world = World::new();
        assert_eq!(world.stage.question_left(world.start), None);
        world.stage.label(Label::Asking, world.start);
        world.stage.ask("Press Send", Duration::from_secs(3), world.start);
        assert_eq!(world.stage.question_left(world.at(1000)), Some(Duration::from_secs(2)));
        let over = Touch::Over(Some(Waits::Question(world.start)));
        world.stage.touched(&over, world.at(1000));
        assert_eq!(
            world.stage.question_left(world.at(1000)),
            None,
            "it waits for the user now"
        );
        world.stage.touched(&Touch::Over(None), world.at(5000));
        assert_eq!(world.stage.question_left(world.at(5000)), Some(Duration::from_secs(2)));
        world.stage.error("No connection", world.at(5000));
        assert!(world.scene().question.is_some(), "what else happens does not answer it");
        world.stage.touched(&Touch::Yes, world.at(5500));
        assert!(world.scene().question.is_none());
        assert_eq!(world.mood(5500), Mood::Working, "at once, before the brain says so");
        world.stage.answered(false, world.at(6000));
        assert_eq!(world.mood(6000), Mood::Working, "an answer to nothing changes nothing");
    }

    #[test]
    fn a_question_without_an_end_waits_until_they_answer() {
        let mut world = World::new();
        let hour = 3_600_000;
        world.stage.ask("Pay $41.20", None::<Duration>, world.start);
        assert_eq!(
            (world.stage.question_left(world.at(hour)), world.stage.waits()),
            (None, true)
        );
        world.stage.touched(&Touch::Yes, world.at(hour));
        assert!(!world.stage.waits());
    }

    /// Nobody needs it once they have done it, or do not want to.
    #[test]
    fn the_ring_around_what_only_they_can_do_goes_with_its_card() {
        let ends: [fn(&mut World); 3] = [
            |world| drop(world.stage.touched(&Touch::Yes, world.at(9000))),
            |world| world.stage.answered_aloud(world.at(9000)),
            |world| world.stage.answered(false, world.at(9000)),
        ];
        for (is_theirs, left) in [(true, &["@mine"][..]), (false, &["@mine", "@theirs"])] {
            for end in ends {
                let mut world = World::new();
                world.draw("box 100 100 200 100 @mine keep").unwrap();
                world.draw("circle 300 200 24 @theirs keep").unwrap();
                let asks = Asks {
                    is_theirs,
                    ..Asks::from("Tick the box")
                };
                world.stage.ask(asks, None::<Duration>, world.start);
                assert_eq!((world.drawn().len(), world.stage.waits()), (2, true));
                end(&mut world);
                assert_eq!(
                    (world.drawn(), world.stage.waits()),
                    (left.iter().map(ToString::to_string).collect(), false)
                );
            }
        }
    }

    #[test]
    fn a_no_ends_the_waiting() {
        for no in [Some(Touch::No), None] {
            let mut world = World::new();
            world.stage.label(Label::Asking, world.start);
            world.stage.ask("Press Send", Duration::from_secs(3), world.start);
            match no {
                Some(no) => assert_eq!(world.stage.touched(&no, world.at(100)), None),
                None => world.stage.answered(false, world.at(3000)),
            }
            assert_eq!((world.scene().question, world.mood(3000)), (None, Mood::Idle));
        }
    }

    #[test]
    fn listening_shows_only_with_the_microphone_open() {
        let mut world = World::new();
        world.stage.label(Label::Listening, world.start);
        assert_eq!(world.mood(0), Mood::Idle, "the brain rests, and nobody hears");
        world.stage.label(Label::Working, world.start);
        world.stage.microphone(true, world.start);
        assert_eq!(world.mood(0), Mood::Listening, "the user speaks now");
        world.stage.label(Label::Listening, world.start);
        assert_eq!(world.mood(0), Mood::Listening);
        world.stage.microphone(false, world.start);
        assert_eq!(world.mood(0), Mood::Idle);
        world.stage.label(Label::Thinking, world.start);
        world.stage.microphone(true, world.start);
        world.stage.microphone(false, world.start);
        assert_eq!(world.mood(0), Mood::Thinking, "back to what the agent does");
        world.stage.hears(false, world.start);
        world.stage.microphone(true, world.start);
        assert_eq!(world.mood(0), Mood::Waking, "the keys are not dead");
        world.stage.hears(true, world.start);
        assert_eq!(world.mood(0), Mood::Listening);
    }

    #[test]
    fn a_bubble_holds_the_last_words() {
        let mut world = World::new();
        let holds = |world: &World, text: &str, voice: Voice, ms: u64| {
            let bubble = world.scene().bubble.unwrap();
            assert_eq!((&*bubble.text, bubble.voice, bubble.up), (text, voice, world.at(ms)));
        };
        world.stage.transcript("open the ", world.at(10));
        holds(&world, "open the", Voice::Heard, 10);
        world.stage.say("Opening it", world.at(20));
        holds(&world, "Opening it", Voice::Said, 20);
        world.stage.typing("Hi Ana,\n", world.at(30));
        holds(&world, "Hi Ana,", Voice::Typed, 30);
        for nothing in ["  ", "**"] {
            world.stage.say(nothing, world.at(50));
            assert_eq!(world.scene().bubble, None, "nothing said");
        }
    }

    #[test]
    fn why_nothing_comes_is_not_said_any_more_once_something_does() {
        let mut world = World::new();
        let says = |world: &World| world.scene().bubble.map(|bubble| bubble.text);
        for (n, waits) in [(0, false), (1, true)] {
            world.stage.say("I heard you.", world.at(100 * n));
            if waits {
                world.stage.stays_until_it_acts();
            }
            world.stage.preview(HERE, world.at(100 * n + 10));
            assert_eq!(says(&world).as_deref(), Some("I heard you."), "no click yet");
            world.stage.fly(HERE, world.at(100 * n + 20));
            assert_eq!(says(&world).is_none(), waits);
        }
        world.stage.say("I heard you.", world.at(300));
        world.stage.stays_until_it_acts();
        world.stage.say("It is Tuesday.", world.at(310));
        world.stage.acts();
        assert_eq!(says(&world).as_deref(), Some("It is Tuesday."), "only that one goes");
    }

    #[test]
    fn what_is_left_is_seen_under_their_words_and_goes_with_them() {
        let mut world = World::new();
        world.stage.transcript("open the in voice", world.start);
        world.stage.leaves("open the in voice", "I did nothing", world.at(2000));
        let bubble = world.scene().bubble.unwrap();
        let there = (bubble.known, bubble.why, bubble.up);
        assert_eq!(there, (17, Some(17), world.start), "their words stay as they are");
        let all = ["Heard: open the in voice\nI did nothing"];
        assert_eq!(read(&world, 8100), all);
        assert!(read(&world, 8200).is_empty(), "6 seconds after it came");
        assert!(!world.stage.is_read(world.at(2100)), "nothing waits for that");
    }

    #[test]
    fn only_what_the_model_has_marked_stands_out() {
        let mut world = World::new();
        for (text, all) in [
            (" Done. ", &[][..]),
            ("**Done.**", &["Done"]),
            ("It is at **four**", &["four"]),
        ] {
            world.stage.say(text, world.start);
            let bubble = world.scene().bubble.unwrap();
            let parts = bubble.stressed.iter().map(|part| &bubble.text[part.letters.clone()]);
            assert_eq!(parts.collect::<Vec<_>>(), all, "{text}");
        }
    }

    #[test]
    fn keys_are_seen_and_what_they_are_called_is_heard() {
        let mut world = World::new();
        let keys = Keys::Twice(Cap {
            sign: Some('⌃'),
            name: "control".into(),
        });
        let text = ["Muted. Press ", "Control twice", " to unmute."];
        for (failed, voice) in [(false, Voice::Said), (true, Voice::Warns)] {
            if failed {
                world.stage.error("No connection", world.at(10));
            }
            world.stage.say_keys(text, keys.clone(), world.at(20));
            assert_eq!(world.scene().bubble.unwrap().voice, voice);
            let read = world.scene().read(world.at(20));
            assert_eq!(read.bubble.as_deref(), Some("Muted. Press Control twice to unmute."));
            assert_eq!(read.keys.as_ref(), Some(&keys));
        }
        world.stage.say("It is Tuesday.", world.at(30));
        assert_eq!(world.scene().read(world.at(30)).keys, None);
    }

    #[test]
    fn one_thing_at_a_time_is_by_the_companion() {
        let mut world = World::new();
        assert_eq!(world.scene().says(world.start), None);
        world.stage.error("No connection", world.start);
        let words = |world: &World| match world.scene().says(world.at(3700)) {
            Some(Says::Bubble(bubble)) => Some(bubble.text.clone()),
            Some(Says::Question(question)) => Some(question.asks.about.clone()),
            Some(Says::Notice(notice)) => Some(notice.about.clone()),
            Some(Says::Letter(letter)) => Some(letter.asks.about.clone()),
            Some(Says::Payment(..) | Says::Offer(_)) | None => None,
        };
        assert_eq!(words(&world).as_deref(), Some("No connection"));
        world.stage.say("I cannot reach the brain. Is it on?", world.start);
        assert_eq!(words(&world).as_deref(), Some("I cannot reach the brain. Is it on?"));
        world.stage.letter("The list stays", "Send to Dardo", world.start);
        assert_eq!(words(&world).as_deref(), Some("The list stays"));
        world.stage.ask("Press Send", Duration::from_secs(3), world.start);
        assert_eq!(words(&world).as_deref(), Some("Press Send"));
        world.notice(0);
        assert_eq!(words(&world).as_deref(), Some("Send “Hi” to Ana"));
        world.stage.ask("Press Send", Duration::from_secs(3), world.start);
        assert_eq!(
            words(&world).as_deref(),
            Some("Press Send"),
            "one takes the place of the other"
        );
    }

    #[test]
    fn a_notice_waits_only_for_who_talks() {
        let mut world = World::new();
        world.stage.hold(true, world.start);
        world.notice(0);
        // Whoever begins to talk at the end is heard a moment later.
        let left = |world: &World, ms: u64| world.stage.question_left(world.at(ms)).map(|left| left.as_millis());
        assert_eq!(left(&world, 1000), Some(2300));
        let over = Touch::Over(Some(Waits::Question(world.start)));
        world.stage.touched(&over, world.at(1000));
        assert_eq!(left(&world, 1000), Some(2300), "not for the pointer");
        world.stage.hold(true, world.at(1000));
        assert_eq!(left(&world, 4000), None);
        world.stage.hold(false, world.at(4000));
        assert_eq!(left(&world, 4000), Some(2300));
        assert_eq!(
            (left(&world, 6200), left(&world, 9000)),
            (Some(100), Some(0)),
            "the app does it now"
        );
        world.stage.answered(true, world.at(6000));
        assert_eq!(left(&world, 6000), None);
    }

    #[test]
    fn what_goes_by_itself_is_told_until_it_went() {
        for (yes, mood) in [(true, Mood::Working), (false, Mood::Idle)] {
            let mut world = World::new();
            world.stage.label(Label::Working, world.start);
            world.notice(0);
            let scene = world.scene();
            assert!(
                !scene.follows_pointer(Mood::Idle, world.start),
                "it stands still to be read"
            );
            assert_eq!(scene.stops(), None, "it says how to stop it");
            world.stage.answered(yes, world.at(3000));
            assert_eq!((world.scene().notice, world.mood(3000)), (None, mood));
        }
    }

    /// Else nobody could tell it from what went.
    #[test]
    fn what_they_have_stopped_says_so() {
        let bubble = |world: &World, ms: u64| world.scene().speech(world.at(ms)).map(|bubble| bubble.text.clone());
        let mut world = World::new();
        world.notice(0);
        world.stage.answered(false, world.at(1000));
        assert_eq!(bubble(&world, 1100).as_deref(), Some("Canceled"));
        world.stage.answered(false, world.at(9000));
        assert_eq!(bubble(&world, 9100), None, "once");

        world.notice(10_000);
        world.stage.answered(true, world.at(13_000));
        assert_eq!(bubble(&world, 13_100), None, "it went");
        world.notice(20_000);
        world.stage.answered_aloud(world.at(21_000));
        assert_eq!((world.scene().notice, bubble(&world, 21_100)), (None, None));
        world.stage.ask("Press Send", Duration::from_secs(3), world.at(30_000));
        world.stage.answered(false, world.at(31_000));
        assert_eq!(bubble(&world, 31_100), None, "they know what they have answered");
    }

    /// What there is to read, by what it is.
    fn read(world: &World, ms: u64) -> Vec<String> {
        let now = world.at(ms);
        let scene = world.scene();
        let there = scene.marks.iter().filter(|mark| !mark.life.is_gone(now));
        let mut all: Vec<String> = there.map(|mark| mark.drawing.words.clone()).collect();
        if let Some(Says::Bubble(bubble)) = scene.says(now) {
            all.push(format!("{:?}: {}", bubble.voice, bubble.text));
        }
        all
    }

    #[test]
    fn a_new_answer_takes_the_place_of_the_old_one() {
        let mut world = World::new();
        world.draw_at("answer \"It is Tuesday.\"", 0).unwrap();
        world.draw_at("answer \"It is here.\" @b keep", 1000).unwrap();
        assert_eq!(read(&world, 1000), ["It is here."]);
        // 3 seconds, 11 letters, and it fades.
        assert_eq!(read(&world, 5459), ["It is here."]);
        assert!(read(&world, 5460).is_empty(), "by itself");
        world.draw_at("answer \"It is Tuesday.\"", 6000).unwrap();
        let number = world.scene().marks[0].number;
        world
            .stage
            .touched(&Touch::Over(Some(Waits::Answer(number))), world.at(7000));
        assert_eq!(read(&world, 90_000), ["It is Tuesday."], "the pointer is on it");
        world.stage.touched(&Touch::Over(None), world.at(90_000));
        assert_eq!(read(&world, 93_000), ["It is Tuesday."]);
        assert!(read(&world, 93_800).is_empty());
    }

    #[test]
    fn nothing_to_read_stays_when_the_user_begins() {
        let ways: [fn(&mut World); 3] = [
            |world| world.stage.transcript("open Notes", world.at(500)),
            |world| world.stage.user_begins(),
            |world| {
                world.stage.clear(world.at(500));
            },
        ];
        for (n, begin) in ways.iter().enumerate() {
            for tell in [
                |world: &mut World| world.stage.say("It is Tuesday.", world.at(10)),
                |world: &mut World| world.stage.error("No connection", world.at(10)),
                |world: &mut World| world.stage.offline(Some("No internet"), world.at(10)),
            ] {
                let mut world = World::new();
                world.draw("answer \"It is Tuesday.\"").unwrap();
                tell(&mut world);
                assert_eq!(read(&world, 500).len(), 2);
                begin(&mut world);
                let heard: &[&str] = if n == 0 { &["Heard: open Notes"] } else { &[] };
                assert_eq!(read(&world, 500), heard);
                assert!(![Mood::Error, Mood::Offline].contains(&world.mood(500)));
            }
        }
    }

    #[test]
    fn what_to_do_next_shows_while_there_is_nothing_else_to_say() {
        let mut world = World::new();
        world.stage.hint(Some("Turn on Dardo"), world.start);
        let hint = ["Hints: Turn on Dardo"];
        assert_eq!(read(&world, 86_400_000), hint, "for as long as it takes");
        world.stage.error("No connection", world.at(100));
        assert_eq!(read(&world, 200), ["Warns: No connection"]);
        world.stage.transcript("open", world.at(300));
        assert_eq!(read(&world, 400), ["Heard: open"]);
        // 6 seconds after what they said.
        assert_eq!(read(&world, 6600), hint, "it is still so");

        world.scene.mark_unchanged();
        world.stage.hint(Some("Turn on Dardo"), world.at(7000));
        assert!(!world.scene.has_changed().unwrap(), "it does not come in again");
        world.stage.hint(None, world.at(7000));
        assert!(read(&world, 7000).is_empty());
    }

    #[test]
    fn that_there_is_no_internet_is_said_when_there_is_no_more_to_say() {
        let mut world = World::new();
        world.stage.hint(Some("Turn on Dardo"), world.start);
        world.stage.offline(Some("No internet"), world.start);
        assert_eq!(read(&world, 3600), ["Warns: No internet"]);
        world.stage.say("It is Tuesday.", world.at(100));
        assert_eq!(read(&world, 3600), ["Said: It is Tuesday."]);
        assert_eq!(read(&world, 6000), ["Hints: Turn on Dardo"], "it was said for a moment");
        assert!(world.scene().read(world.at(6000)).is_offline);
        world.stage.offline(None, world.at(7000));
        assert!(!world.scene().read(world.at(7000)).is_offline);
    }

    #[test]
    fn it_knows_whether_there_is_something_to_read() {
        let mut world = World::new();
        let is_read = |world: &World, ms: u64| world.stage.is_read(world.at(ms));
        world.stage.transcript("what day is it", world.start);
        world.stage.hint(Some("Turn on Dardo"), world.start);
        assert!(!is_read(&world, 100));
        world.stage.say("It is Tuesday.", world.at(200));
        // 14 letters take 196 ms to come, and 3840 to read.
        assert_eq!([200, 4235, 4236].map(|ms| is_read(&world, ms)), [true, true, false]);
        world.draw_at("answer \"It is Tuesday.\"", 6000).unwrap();
        assert_eq!([6000, 12_000].map(|ms| is_read(&world, ms)), [true, false]);
    }

    #[test]
    fn what_there_is_to_read_stays_while_they_only_could_speak() {
        let mut world = World::new();
        world.stage.error("No connection", world.start);
        world.stage.microphone(true, world.at(100));
        world.stage.label(Label::Listening, world.at(200));
        assert_eq!(read(&world, 500), ["Warns: No connection"]);
        world.stage.transcript("open Notes", world.at(500));
        assert_eq!(
            (read(&world, 500), world.mood(500)),
            (vec!["Heard: open Notes".into()], Mood::Listening)
        );
    }

    #[test]
    fn what_they_said_before_the_answer_takes_nothing_away() {
        let mut world = World::new();
        world.stage.transcript("what day is it", world.start);
        world.draw("answer \"It is Tuesday.\"").unwrap();
        world.stage.transcript("What day is it?", world.at(100));
        assert_eq!(read(&world, 500), ["It is Tuesday.", "Heard: What day is it?"]);
        world.stage.transcript(" ", world.at(200));
        world.stage.microphone(false, world.at(200));
        assert_eq!(read(&world, 500), ["It is Tuesday."]);
        world.stage.transcript("What", world.at(300));
        assert_eq!(read(&world, 500), ["Heard: What"]);
    }

    #[test]
    fn what_goes_wrong_is_no_answer() {
        let mut world = World::new();
        world.stage.say("It is Tuesday.", world.start);
        assert_eq!(read(&world, 100), ["Said: It is Tuesday."]);
        world.stage.error("No connection", world.at(200));
        world.stage.say("I cannot reach the brain. Is it on?", world.at(200));
        assert_eq!(read(&world, 300), ["Warns: I cannot reach the brain. Is it on?"]);
        world.stage.label(Label::Thinking, world.at(400));
        world.stage.say("It is Tuesday.", world.at(500));
        assert_eq!(read(&world, 600), ["Said: It is Tuesday."]);
    }

    #[test]
    fn what_went_wrong_waits_for_the_pointer_too() {
        for full in [None, Some("I cannot reach the brain. Is it on?")] {
            let mut world = World::new();
            world.stage.error("No connection", world.start);
            if let Some(full) = full {
                world.stage.say(full, world.start);
            }
            let over = Touch::Over(Some(Waits::Words(world.start)));
            world.stage.touched(&over, world.at(1000));
            assert_eq!(read(&world, 90_000).len(), 1, "{full:?}");
            world.stage.touched(&Touch::Over(None), world.at(90_000));
            assert_eq!(read(&world, 92_999).len(), 1);
            assert!(read(&world, 93_000).is_empty());
        }
    }

    #[test]
    fn a_question_has_its_own_way_to_stop() {
        let mut world = World::new();
        world.stage.label(Label::Working, world.start);
        assert_eq!(world.scene().stops(), Some(world.at(800)));
        world.stage.ask("Press Send", Duration::from_secs(3), world.start);
        assert_eq!(world.scene().stops(), None);
    }

    /// The parts of what the agent does, under the bar or on the card in the corner.
    fn list(world: &World, ms: u64) -> Option<(Vec<String>, usize)> {
        let (scene, now) = (world.scene(), world.at(ms));
        let large = scene.large(now).map(|large| large.list);
        let list = large.or_else(|| scene.list(now))?;
        let done = list.steps.iter().filter(|step| step.part == Part::Done).count();
        Some((list.says().map(String::from).collect(), done))
    }

    fn plan(world: &mut World, done: usize, ms: u64) {
        let steps = ["Find **“the invoice”**", "Copy the total"];
        world.stage.plan(&to_do(&steps, done), world.at(ms));
    }

    #[test]
    fn the_user_sees_what_the_agent_goes_through() {
        let mut world = World::new();
        world.stage.label(Label::Working, world.start);
        plan(&mut world, 0, 0);
        let steps = ["Find “the invoice”", "Copy the total"].map(String::from).to_vec();
        assert_eq!(list(&world, 90_000), Some((steps.clone(), 0)), "in plain words");
        plan(&mut world, 7, 90_000);
        assert_eq!(list(&world, 90_000), Some((steps, 2)), "no more than there are");
        assert_eq!(list(&world, 94_800), None, "all of it is done");
        world.stage.plan(&to_do(&[], 0), world.at(95_000));
        assert_eq!(world.scene().plan, None, "there is nothing to do");
    }

    #[test]
    fn the_bar_says_that_it_waits_for_them_only_while_a_question_is_there() {
        const STEP: &str = "Find “the invoice”";
        let mut world = World::new();
        world.stage.label(Label::Working, world.start);
        plan(&mut world, 0, 0);
        let says = |world: &World, ms: u64| {
            let scene = world.scene();
            let large = scene.large(world.at(ms)).expect("one sees it");
            large.strip.says.into_owned()
        };
        world.stage.label(Label::Asking, world.at(1000));
        assert_eq!(says(&world, 1000), STEP, "nobody has asked them yet");
        world.notice(1010);
        assert_eq!(says(&world, 1500), STEP, "it does that by itself");
        world.stage.ask("Press Send?", None, world.at(2000));
        assert_eq!(says(&world, 2500), "Waits for your yes");
        plan(&mut world, 0, 2600);
        assert_eq!(says(&world, 2700), "Waits for your yes", "the list came once more");
        let theirs = Asks {
            is_theirs: true,
            ..Asks::from("Tick “I am not a robot”")
        };
        world.stage.ask(theirs, None, world.at(3000));
        assert_eq!(says(&world, 3500), "Waits for your answer");
        world.stage.answered(true, world.at(4000));
        assert_eq!(says(&world, 4005), STEP, "the brain has not said so yet");
        world.stage.label(Label::Working, world.at(4010));
        world.stage.label(Label::Asking, world.at(5000));
        assert_eq!(says(&world, 5000), STEP, "that was the question before");
    }

    #[test]
    fn what_they_said_to_see_the_list_goes_when_it_opens() {
        let mut world = World::new();
        world.stage.label(Label::Working, world.start);
        plan(&mut world, 0, 0);
        world.stage.transcript("Show me the list", world.at(100));
        assert!(world.scene().bubble.is_some());
        world.stage.unfold(true, world.at(200));
        assert!(world.scene().bubble.is_none());
        world.stage.say("It is the second one", world.at(300));
        world.stage.unfold(false, world.at(400));
        assert!(world.scene().bubble.is_some(), "that is no order of theirs");
    }

    #[test]
    fn what_is_left_of_the_list_waits_for_the_user_until_they_clear_it() {
        let says: [fn(&mut World); 2] = [
            |world| world.stage.transcript("the blue one", world.at(500)),
            |world| world.stage.user_begins(),
        ];
        for say in says {
            let mut world = World::new();
            world.stage.label(Label::Working, world.start);
            plan(&mut world, 1, 0);
            world.stage.label(Label::Listening, world.at(100));
            say(&mut world);
            assert!(list(&world, 50_000).is_some());
            world.stage.label(Label::Working, world.at(50_000));
            assert!(list(&world, 90_000).is_some(), "the agent goes on with it");
            world.stage.clear(world.at(90_000));
            assert!(list(&world, 90_100).is_some(), "it is at work");
            world.stage.label(Label::Listening, world.at(90_200));
            world.stage.clear(world.at(90_300));
            assert_eq!(list(&world, 90_300), None);
            plan(&mut world, 0, 90_400);
            assert!(list(&world, 90_400).is_some(), "that is another list");
        }
    }

    #[test]
    fn the_user_can_close_the_list_and_keep_it() {
        let mut world = World::new();
        world.stage.label(Label::Working, world.start);
        plan(&mut world, 0, 0);
        world.stage.touched(&Touch::Over(Some(Waits::Steps)), world.at(100));
        plan(&mut world, 2, 200);
        assert!(list(&world, 90_000).is_some(), "the pointer is on it");
        world.stage.touched(&Touch::Over(None), world.at(90_000));
        assert!(list(&world, 93_800).is_none());

        let short = |world: &mut World, done: usize, ms: u64| {
            let steps = ["Write to Ana", "+Book the court"];
            world.stage.plan(&to_do(&steps, done), world.at(ms));
        };
        for close in CLOSES {
            short(&mut world, 0, 100_000);
            assert!(list(&world, 100_000).is_some());
            closed(&mut world, close, 100_100);
            short(&mut world, 1, 100_200);
            assert_eq!(list(&world, 100_300), None, "{close}");
        }
    }

    const CLOSES: [&str; 3] = ["clear", "the X", "aloud"];

    fn closed(world: &mut World, close: &str, ms: u64) {
        match close {
            "clear" => world.draw_at("clear", ms).unwrap(),
            "the X" => drop(world.stage.touched(&Touch::DismissPlan, world.at(ms))),
            _ => assert!(world.stage.unfold(false, world.at(ms))),
        }
    }

    #[test]
    fn without_steps_there_is_nothing_to_unfold() {
        let mut world = World::new();
        assert!(!world.stage.unfold(true, world.at(0)));
        assert_eq!(unfolded(&world, 1000), None);
    }

    /// How much of the list is out from under the bar then, and whether it stays.
    fn unfolded(world: &World, ms: u64) -> Option<(f64, bool)> {
        let scene = world.scene();
        let large = scene.large(world.at(ms))?;
        Some((large.unfolded, large.is_kept))
    }

    #[test]
    fn of_a_long_request_they_fold_the_list_and_open_it_again() {
        for close in CLOSES {
            let mut world = World::new();
            world.stage.label(Label::Working, world.start);
            plan(&mut world, 0, 0);
            assert_eq!(unfolded(&world, 1000), Some((1.0, false)), "it begins open");
            closed(&mut world, close, 1000);
            plan(&mut world, 1, 1100);
            assert_eq!(unfolded(&world, 90_000), Some((0.0, false)), "{close}");
            world.stage.touched(&Touch::OpenPlan, world.at(90_000));
            assert_eq!(unfolded(&world, 900_000), Some((1.0, true)), "{close}");
            assert!(world.stage.unfold(false, world.at(900_000)));
            assert_eq!(unfolded(&world, 900_220), Some((0.0, false)), "{close}");
        }
    }

    #[test]
    fn the_list_does_not_fold_under_the_pointer() {
        let mut world = World::new();
        world.stage.label(Label::Working, world.start);
        plan(&mut world, 0, 0);
        world.stage.touched(&Touch::Over(Some(Waits::Steps)), world.at(1000));
        assert_eq!(unfolded(&world, 90_000), Some((1.0, false)));
        world.stage.touched(&Touch::Over(None), world.at(90_000));
        assert_eq!(unfolded(&world, 90_400), Some((1.0, false)));
        assert_eq!(unfolded(&world, 90_620), Some((0.0, false)));
    }

    /// In a conversation the label rests all the while.
    #[test]
    fn a_list_knows_whether_the_model_thinks() {
        let mut world = World::new();
        world.stage.thinks(true, world.start);
        plan(&mut world, 0, 0);
        let goes_on = |world: &World, ms: u64| {
            let scene = world.scene();
            scene.large(world.at(ms)).is_some_and(|large| large.list.is_going_on)
        };
        assert!(goes_on(&world, 90_000), "also one that comes meanwhile");
        world.stage.thinks(false, world.at(90_000));
        assert!(!goes_on(&world, 90_000));
        world.stage.thinks(true, world.at(91_000));
        assert!(goes_on(&world, 900_000));
    }

    /// They say yes to all that is on it.
    #[test]
    fn a_list_that_they_are_asked_about_is_there_whatever_they_closed() {
        let messages = PlanUpdated {
            waits: true,
            ..to_do(&["1. Nora: her talk", "2. Theo: his photo"], 0)
        };
        let mut world = World::new();
        world.stage.label(Label::Working, world.start);
        plan(&mut world, 0, 0);
        world.stage.touched(&Touch::DismissPlan, world.at(100));
        plan(&mut world, 0, 200);
        assert_eq!(unfolded(&world, 400), Some((0.0, false)));
        world.stage.plan(&messages, world.at(400));
        assert_eq!(unfolded(&world, 90_000), Some((1.0, false)));
        assert_eq!(list(&world, 90_000).unwrap().0, messages.steps);
        assert!(world.scene().large(world.at(90_000)).unwrap().is_asked_about);

        // Only what they have added to something short.
        let court = PlanUpdated {
            waits: true,
            ..to_do(&["+Book the court", "Write to Ana"], 0)
        };
        let mut world = World::new();
        world.stage.label(Label::Working, world.start);
        world.stage.plan(&court, world.start);
        world.stage.touched(&Touch::DismissPlan, world.at(100));
        assert_eq!(list(&world, 300), None);
        world.stage.plan(&court, world.at(400));
        assert_eq!(list(&world, 90_000).unwrap().0, ["Book the court"]);
    }

    const SHOP: [&str; 4] = [
        "1. Lock the back door",
        "2. Write to all three",
        "3. Lights off",
        "4. Go home",
    ];
    const MESSAGES: [&str; 3] = ["1. Nora: her talk", "2. Theo: his photo", "3. Ada: her post"];
    const TRAIN: [&str; 2] = ["Find a train", "Write to Ana"];

    fn asks_about(steps: &[&str]) -> PlanUpdated {
        PlanUpdated {
            waits: true,
            ..to_do(steps, 0)
        }
    }

    /// They closed the list of the shop when so many of it were done, and see messages now.
    fn closed_before_messages(done: usize) -> World {
        let mut world = World::new();
        world.stage.label(Label::Working, world.start);
        world.stage.plan(&to_do(&SHOP, done), world.start);
        world.stage.touched(&Touch::DismissPlan, world.at(100));
        world.stage.plan(&asks_about(&MESSAGES), world.at(200));
        assert_eq!(list(&world, 90_000).unwrap().0, MESSAGES, "they say yes to these");
        world
    }

    #[test]
    fn a_list_that_they_closed_stays_closed_when_messages_came_in_between() {
        let ways: [fn(&mut World); 3] = [
            |world| {
                world.stage.transcript("yes", world.at(300));
                for done in 0..=3 {
                    world.stage.plan(&to_do(&MESSAGES, done), world.at(400));
                }
            },
            |world| world.stage.transcript("no", world.at(300)),
            // They close these too, and then only two of them are to go out.
            |world| {
                world.stage.touched(&Touch::DismissPlan, world.at(300));
                world.stage.plan(&asks_about(&MESSAGES[1..]), world.at(400));
            },
        ];
        for (n, way) in ways.iter().enumerate() {
            for (before, after) in [(1, 1), (1, 2), (0, 0)] {
                let mut world = closed_before_messages(before);
                way(&mut world);
                world.stage.plan(&to_do(&SHOP, after), world.at(500));
                assert_eq!(unfolded(&world, 90_000), Some((0.0, false)), "{n}: {after}");
                assert_eq!(list(&world, 90_000).unwrap().1, after, "{n}: its bar goes on");
            }
        }
    }

    #[test]
    fn what_is_new_or_asked_about_is_there_after_the_messages() {
        type Case = (&'static str, fn(&mut World), PlanUpdated);
        let cases: [Case; 4] = [
            ("another one", |_| {}, to_do(&TRAIN, 0)),
            ("they are asked about it", |_| {}, asks_about(&SHOP)),
            (
                "they ask for it once more",
                |world| world.stage.user_begins(),
                to_do(&SHOP, 0),
            ),
            (
                "the same, after nobody went on with it",
                |world| world.stage.plan(&to_do(&[], 0), world.at(400)),
                to_do(&SHOP, 0),
            ),
        ];
        for (why, happens, plan) in cases {
            let mut world = closed_before_messages(1);
            world.stage.plan(&to_do(&MESSAGES, 3), world.at(300));
            happens(&mut world);
            world.stage.plan(&plan, world.at(500));
            assert!(list(&world, 90_000).is_some(), "{why}");
            let next = PlanUpdated {
                done: 1,
                waits: false,
                ..plan
            };
            world.stage.plan(&next, world.at(600));
            assert!(list(&world, 90_000).is_some(), "{why}, and it goes on");
        }
    }

    /// Only one that they closed in the middle of it can be back.
    #[test]
    fn a_list_that_begins_once_more_is_there() {
        let ways: [fn(&mut World); 5] = [
            |world| drop(world.stage.touched(&Touch::DismissPlan, world.at(100))),
            // Another one came after it, and nobody has finished that.
            |world| {
                world.stage.touched(&Touch::DismissPlan, world.at(100));
                world.stage.plan(&to_do(&TRAIN, 0), world.at(200));
            },
            // Before that one there were messages, which are still there.
            |world| {
                world.stage.touched(&Touch::DismissPlan, world.at(100));
                world.stage.plan(&asks_about(&MESSAGES), world.at(200));
                world.stage.plan(&to_do(&TRAIN, 0), world.at(200));
            },
            // All of it is done by then, and another one came after it.
            |world| {
                world.stage.touched(&Touch::DismissPlan, world.at(100));
                world.stage.plan(&to_do(&SHOP, 4), world.at(200));
                world.stage.plan(&to_do(&TRAIN, 0), world.at(200));
            },
            // What did not work took it away, and not they.
            |world| {
                let failed = Landing::of_failure(&world.desk, "It is gone.", vec![]);
                world.stage.draw(failed, world.at(100)).unwrap();
                world.stage.plan(&to_do(&TRAIN, 0), world.at(200));
            },
        ];
        for (n, way) in ways.iter().enumerate() {
            let mut world = World::new();
            world.stage.label(Label::Working, world.start);
            world.stage.plan(&to_do(&SHOP, 1), world.start);
            way(&mut world);
            world.stage.user_begins();
            for done in 0..=1 {
                world.stage.plan(&to_do(&SHOP, done), world.at(300));
                assert!(list(&world, 90_000).is_some(), "{n}: {done}");
            }
        }
    }

    fn first_steps(waits: Option<&str>, tried: bool) -> FirstSteps {
        FirstSteps {
            waits: waits.map(String::from),
            tries: vec![("Say “open Notes”".into(), tried), ("Mute me".into(), false)],
        }
    }

    #[test]
    fn what_somebody_does_first_has_time() {
        let first = |done: usize| Some((vec!["Say “open Notes”".to_owned(), "Mute me".to_owned()], done));
        let mut world = World::new();
        world
            .stage
            .first_steps(Some(&first_steps(Some("62%"), false)), world.start);
        assert_eq!(list(&world, 0).unwrap().0, ["62%", "Say “open Notes”", "Mute me"]);
        world.stage.first_steps(Some(&first_steps(None, false)), world.start);
        assert_eq!(list(&world, 0), first(0));
        world.stage.label(Label::Working, world.at(1000));
        plan(&mut world, 1, 1000);
        assert_eq!(list(&world, 1000).unwrap().1, 1, "first what the agent does");
        assert!(list(&world, 1000) != first(1));
        world.stage.first_steps(Some(&first_steps(None, true)), world.at(2000));
        plan(&mut world, 2, 3000);
        assert_eq!(list(&world, 9000), first(1), "and then that again");
        assert!(world.stage.shows_first_steps(world.at(9000)));

        // Esc is for something else.
        world.stage.clear(world.at(9500));
        assert_eq!(list(&world, 9600), first(1));
        world.stage.touched(&Touch::DismissFirstSteps, world.at(9700));
        world.stage.first_steps(Some(&first_steps(None, true)), world.at(9800));
        assert_eq!(list(&world, 9800), None);
        assert!(!world.stage.shows_first_steps(world.at(9800)));
    }

    #[test]
    fn what_is_new_is_apart_from_what_the_agent_does() {
        fn new(tried: bool) -> WhatsNew {
            WhatsNew {
                title: "What’s new".into(),
                tries: vec![("Say “one”".into(), tried), ("Say “two”".into(), false)],
                talk: None,
            }
        }
        let seen = |world: &World, ms: u64| world.scene.borrow().read(world.at(ms)).whats_new;
        let tried = |tried: bool| Some(new(tried).tries);

        let mut world = World::new();
        world.stage.whats_new(Some(&new(false)), world.start);
        world.stage.label(Label::Working, world.at(1000));
        plan(&mut world, 1, 1000);
        assert_eq!(seen(&world, 1000), tried(false));
        assert_eq!(list(&world, 1000).unwrap().1, 1, "one sees both");
        world.stage.whats_new(Some(&new(true)), world.at(2000));
        assert_eq!(seen(&world, 2000), tried(true));

        world.stage.transcript("open Notes", world.at(10_000));
        world.stage.user_begins();
        assert!(world.stage.shows_whats_new(world.at(10_000)));
        world.stage.whats_new(None, world.at(11_000));
        assert_eq!(seen(&world, 11_000), None);
        world.stage.whats_new(Some(&new(false)), world.at(12_000));
        assert_eq!(seen(&world, 12_000), tried(false), "they want to see it once more");
        assert!(!world.stage.shows_whats_new(world.at(73_000)), "that was a minute");

        for close in ["Esc", "the X"] {
            let mut world = World::new();
            world.stage.whats_new(Some(&new(false)), world.start);
            match close {
                "Esc" => drop(world.stage.clear(world.at(100))),
                _ => drop(world.stage.touched(&Touch::DismissWhatsNew, world.at(100))),
            }
            world.stage.whats_new(Some(&new(true)), world.at(200));
            assert_eq!(seen(&world, 200), None, "{close}");
        }
    }

    #[test]
    fn nobody_is_woken_for_nothing() {
        let mut world = World::new();
        world.scene.mark_unchanged();
        world.stage.choose(Choices::default());
        world.stage.level(0.0);
        world.stage.level(0.004);
        world.stage.label(Label::Listening, world.start);
        world.stage.microphone(false, world.start);
        world.stage.cancel_preview(world.start);
        world.stage.answered(false, world.start);
        assert!(!world.scene.has_changed().unwrap());
        world.stage.level(0.4);
        assert!(world.scene.has_changed().unwrap());
        assert_eq!(world.scene().voice, 0.4);
        world.stage.level(7.0);
        assert_eq!(world.scene().voice, 1.0);
        world.stage.label(Label::Working, world.start);
        plan(&mut world, 1, 0);
        world.scene.mark_unchanged();
        plan(&mut world, 1, 1000);
        assert!(!world.scene.has_changed().unwrap());
    }
}

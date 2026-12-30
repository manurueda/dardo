//! What there is to show, as a value.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dardo_language::texts;
use dardo_system::{Display, Point, Rect};

use crate::again::Again;
use crate::board::Mark;
use crate::bubble::{Bubble, Voice};
use crate::choices::Choices;
use crate::consent::Consent;
use crate::copied::Copied;
use crate::life::Life;
use crate::list::List;
use crate::mood::{Mood, Moods};
use crate::notice::Notice;
use crate::offer::Offer;
use crate::payment::Paying;
use crate::plan::{Plan, ToDo, Wants, ends};
use crate::question::Question;
use crate::shape::Shape;
use crate::small::{Sight, Small};
use crate::strip::Large;
use crate::their_list::TheirList;
use crate::to_try::ToTry;
use crate::touch::Waits;
use crate::wait::Wait;

/// Between where the companion lands and the first of its ink.
pub(crate) const BREATH: Duration = Duration::from_millis(50);

/// What the [`Overlay`](crate::Overlay) paints. The [`Stage`](crate::Stage)
/// makes a new one each time something happens; what changes with time alone
/// follows from the moments in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub(crate) choices: Choices,
    pub(crate) moods: Moods,
    pub(crate) question: Option<Question>,
    /// Never together with a question.
    pub(crate) notice: Option<Notice>,
    /// What they say is wrong, for who makes the app. The last one, also when its time is over.
    pub(crate) letter: Option<Question>,
    /// The payment that either of them is about, and then what came of it. The last one, also
    /// when nobody sees it any more.
    pub(crate) paying: Option<Paying>,
    pub(crate) bubble: Option<Bubble>,
    pub(crate) hint: Option<Bubble>,
    /// Whether to keep what they said. It waits until nothing of the above is there, but for the hint.
    pub(crate) offer: Option<Offer>,
    /// The last one, also when nobody sees it any more.
    pub(crate) plan: Option<Plan>,
    /// The first and the last words of those that they had closed when another one took their
    /// place.
    pub(crate) closed_plans: BTreeSet<[String; 2]>,
    /// What the user has to do. `None`: nobody has said it yet.
    pub(crate) to_do: Option<TheirList>,
    /// They do not want to see now what is small in the corner.
    pub(crate) is_small_hidden: bool,
    /// The last one, also when nobody sees it any more.
    pub(crate) first_steps: Option<ToTry>,
    /// The same.
    pub(crate) whats_new: Option<ToTry>,
    /// The same.
    pub(crate) copied: Option<Copied>,
    /// Whether they were asked for their data, and what they have done with that so far.
    pub(crate) consent: Option<Consent>,
    /// What goes on by itself and has begun, or has found something that they have not put away. The newest is the last.
    pub(crate) again: Vec<Again>,
    pub(crate) trip: Option<Trip>,
    /// How loud the user speaks, from 0 to 1.
    pub(crate) voice: f64,
    pub(crate) rings: Arc<[Ring]>,
    pub(crate) marks: Arc<[Arc<Mark>]>,
}

/// What is by the companion: one thing at a time.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Says<'a> {
    /// May the agent do that?
    Question(&'a Question),
    /// It does that after a while.
    Notice(&'a Notice),
    /// Do they send that?
    Letter(&'a Question),
    /// What there is to say to a payment. All else of it is on its card.
    Payment(&'a Paying, Option<&'a Wait>),
    /// Words, also a few about what went wrong.
    Bubble(Cow<'a, Bubble>),
    /// May it keep that?
    Offer(&'a Offer),
}

impl Scene {
    /// A question comes first, and an error is often told in full too.
    pub(crate) fn says(&self, now: Instant) -> Option<Says<'_>> {
        let paying = self.paying(now);
        if let Some(paying) = paying.filter(|paying| paying.is_asked(now)) {
            return Some(Says::Payment(paying, self.wait()));
        }
        if let Some(question) = &self.question {
            return Some(Says::Question(question));
        }
        if let Some(notice) = &self.notice {
            return Some(Says::Notice(notice));
        }
        if let Some(paying) = paying.filter(|paying| paying.says(now).is_some()) {
            return Some(Says::Payment(paying, None));
        }
        if let Some(letter) = self.letter(now) {
            return Some(Says::Letter(letter));
        }
        if let Some(bubble) = self.speech(now) {
            return Some(Says::Bubble(Cow::Borrowed(bubble)));
        }
        if let Some(state) = self.moods.warns(now) {
            let words = Bubble::new(&state.words, Voice::Warns, None, state.since);
            return Some(Says::Bubble(Cow::Owned(words)));
        }
        if let Some(offer) = self.offer.as_ref().filter(|offer| offer.since().is_some()) {
            return Some(Says::Offer(offer));
        }
        self.hint.as_ref().map(|hint| Says::Bubble(Cow::Borrowed(hint)))
    }

    /// Nobody has pressed it, and its time is not over.
    pub(crate) fn letter(&self, now: Instant) -> Option<&Question> {
        let waits = |letter: &&Question| letter.wait.left(now).is_some_and(|left| !left.is_zero());
        self.letter.as_ref().filter(waits)
    }

    /// What its light tells. It waits for them while they have something to send.
    pub(crate) fn mood(&self, now: Instant) -> Mood {
        match self.letter(now) {
            Some(_) => Mood::Asking,
            None => self.moods.at(now).mood,
        }
    }

    /// The payment whose card is there.
    pub(crate) fn paying(&self, now: Instant) -> Option<&Paying> {
        self.paying.as_ref().filter(|paying| !paying.is_gone(now))
    }

    /// Whether what it wants to do is a payment.
    pub(crate) fn asks_to_pay(&self) -> bool {
        self.paying.as_ref().is_some_and(Paying::asks)
    }

    /// Something else comes in its place.
    pub(crate) fn leave_payment(&mut self, now: Instant) {
        if let Some(paying) = self.paying.as_mut().filter(|paying| paying.asks()) {
            paying.leaves(now);
        }
    }

    /// The line that asks them whether to keep something, while they see it.
    pub(crate) fn offered(&self, now: Instant) -> Option<&Offer> {
        match self.says(now) {
            Some(Says::Offer(offer)) => Some(offer),
            _ => None,
        }
    }

    /// It would be seen, if it came now, and nothing else asks them something. A hint is there all the time, and makes room.
    pub(crate) fn has_room_for_offer(&self, now: Instant) -> bool {
        let is_a_hint = |says: Says| matches!(says, Says::Bubble(bubble) if bubble.voice == Voice::Hints);
        self.says(now).is_none_or(is_a_hint) && self.consent(now).is_none()
    }

    /// `None`: nobody says anything now.
    pub(crate) fn speech(&self, now: Instant) -> Option<&Bubble> {
        self.bubble.as_ref().filter(|bubble| !bubble.is_over(now))
    }

    /// The answer that has a window of its own.
    pub(crate) fn card(&self, now: Instant) -> Option<&Arc<Mark>> {
        self.read_on_cards(now)
            .find(|mark| mark.drawing.shape != Shape::Failure)
    }

    /// What did not work, each on a card of its own, from the top.
    pub(crate) fn failures(&self, now: Instant) -> impl Iterator<Item = &Arc<Mark>> {
        self.read_on_cards(now)
            .filter(|mark| mark.drawing.shape == Shape::Failure)
    }

    /// All of these.
    pub(crate) fn read_on_cards(&self, now: Instant) -> impl Iterator<Item = &Arc<Mark>> {
        let is_there = move |mark: &&Arc<Mark>| mark.drawing.is_answer() && !mark.life.is_gone(now);
        self.marks.iter().filter(is_there)
    }

    /// A long request: what the agent is at in it, on the strip at the top of the display,
    /// and the list of all its steps. `None`: there is none to see.
    pub(crate) fn large(&self, now: Instant) -> Option<Large<'_>> {
        let plan = self.plan.as_ref()?;
        let unfolding = plan.unfolding();
        Some(Large {
            strip: plan.strip(&texts(self.choices.shown_in).list, now)?,
            list: plan.list(now)?,
            title: plan.title(),
            is_asked_about: unfolding.is_asked_about(),
            unfolded: unfolding.share(now),
            is_kept: unfolding.is_kept(),
            changes: unfolding.changes(now),
        })
    }

    /// What is on the card in the corner: what they add to something short, or else what
    /// somebody does first. That has time, and waits while there is a strip.
    pub(crate) fn list(&self, now: Instant) -> Option<List<'_>> {
        let plan = self.plan.as_ref();
        if plan.is_some_and(|plan| plan.has_strip(now)) {
            return None;
        }
        let plan = plan.and_then(|plan| plan.list(now));
        plan.or_else(|| self.first_steps.as_ref()?.list(now))
    }

    pub(crate) fn news(&self, now: Instant) -> Option<List<'_>> {
        self.whats_new.as_ref()?.list(now)
    }

    /// The one thing about their data that they are asked. It is in the way of nothing: it goes
    /// while there is something else.
    pub(crate) fn consent(&self, now: Instant) -> Option<&Consent> {
        let consent = self.consent.as_ref().filter(|consent| consent.is_up(now));
        consent.filter(|_| !self.is_in_use(now))
    }

    /// Whether there is something to read or to answer. What is small in the corner is neither.
    pub(crate) fn is_in_use(&self, now: Instant) -> bool {
        let lists = [self.list(now), self.news(now), self.to_do(now)];
        self.says(now).is_some()
            || self.paying(now).is_some()
            || self.large(now).is_some()
            || lists.iter().any(Option::is_some)
            || self.again(now).is_some()
            || self.copied.as_ref().is_some_and(|copied| !copied.life.is_gone(now))
            || self.marks.iter().any(|mark| !mark.life.is_gone(now))
    }

    /// Where the agent acts, or is about to. What it did there last does not count once it
    /// rests, or has ended.
    pub(crate) fn acts_at(&self, now: Instant) -> Option<Point> {
        let mood = self.moods.does(now).mood;
        let is_at_it = matches!(mood, Mood::Thinking | Mood::Working | Mood::Asking);
        self.trip.as_ref().filter(|_| is_at_it)?.to
    }

    /// All that the user has to do, while they see the card of it.
    pub(crate) fn to_do(&self, now: Instant) -> Option<List<'_>> {
        self.to_do.as_ref()?.list(now)
    }

    /// What goes on by itself, while there is something to see of it: the newest that they have not put away, and then
    /// the one before it.
    pub(crate) fn again(&self, now: Instant) -> Option<Again> {
        let at = self.again.iter().rposition(|again| !again.is_gone(now))?;
        let covered = self.again[at + 1..].iter().filter_map(Again::gone).max();
        Some(self.again[at].uncovered(covered))
    }

    /// This is what they see of that now.
    pub(crate) fn tell_again(&mut self, new: Again, now: Instant) {
        self.again
            .retain(|there| !there.is_gone(now) && !there.is_replaced_by(&new));
        self.again.push(new);
    }

    /// What is small in the corner: the step that the agent is at when they have closed the
    /// card of what is short, or else the first thing that they have to do.
    pub(crate) fn small(&self, sight: Sight, now: Instant) -> Option<Small<'_>> {
        if !self.choices.list_in_corner || self.is_small_hidden || !sight.has_room() {
            return None;
        }
        let words = &texts(self.choices.shown_in).list;
        let step = self.plan.as_ref().and_then(|plan| plan.small(words, now));
        step.or_else(|| self.to_do.as_ref()?.small(now))
    }

    /// What the pointer is on waits for it.
    pub(crate) fn point(&mut self, on: Option<Waits>, now: Instant) {
        if let Some(question) = &mut self.question {
            let is_on = on == Some(Waits::Question(question.wait.since));
            question.point(is_on, now);
        }
        if let Some(letter) = &mut self.letter {
            letter.point(on == Some(Waits::Question(letter.wait.since)), now);
        }
        let words = match on {
            Some(Waits::Words(up)) => Some(up),
            _ => None,
        };
        let is_asked = self.wait().is_some_and(|wait| on == Some(Waits::Question(wait.since)));
        if let Some(paying) = &mut self.paying {
            paying.point(is_asked || words.is_some(), now);
            if let Some(notice) = self.notice.as_mut().filter(|_| paying.asks()) {
                notice.wait.hold(paying.is_held(), now);
            }
        }
        if let Some(bubble) = &mut self.bubble {
            bubble.point(words == Some(bubble.up), now);
        }
        self.moods.point(words, now);
        if let Some(plan) = &mut self.plan {
            plan.point(matches!(on, Some(Waits::Steps | Waits::List)), now);
        }
        if let Some(first) = &mut self.first_steps {
            first.point(on == Some(Waits::List), now);
        }
        if let Some(new) = &mut self.whats_new {
            new.point(on == Some(Waits::News), now);
        }
        if let Some(to_do) = &mut self.to_do {
            to_do.point(on == Some(Waits::ToDo), now);
        }
        if let Some(consent) = &mut self.consent {
            consent.point(on == Some(Waits::Consent), now);
        }
        if let Some(offer) = &mut self.offer {
            let since = offer.since();
            offer.point(since.is_some() && on == since.map(Waits::Offer), now);
        }
        for again in &mut self.again {
            again.point(on == Some(Waits::Found(again.since)), now);
        }
    }

    /// Nobody reads any more what the agent said, what went wrong and what it
    /// has left off.
    pub(crate) fn hush(&mut self) {
        self.bubble.take_if(|bubble| bubble.is_to_read());
        self.letter = None;
        self.moods.forget();
        if let Some(plan) = &mut self.plan {
            plan.user_begins();
        }
    }

    /// Whether they want to see all the steps of the agent.
    pub(crate) fn unfold_plan(&mut self, is_open: bool, now: Instant) {
        match &mut self.plan {
            Some(plan) if is_open => plan.open(now),
            Some(plan) => plan.close(now),
            None => {}
        }
    }

    /// This list comes now, with so many of it done. One that they have closed is remembered
    /// when it makes room for another: messages are open for their yes, and that is no wish to
    /// see the first one again. Returns whether this is such a one, and is back.
    pub(crate) fn makes_room_for(&mut self, steps: &[ToDo], done: usize) -> bool {
        let Some(ends) = ends(steps) else {
            return false;
        };
        let there = self.plan.as_ref();
        // One with nothing done can be what they ask for now, once more. That they see.
        let goes_on = done > 0 || there.is_some_and(Plan::came_between);
        let was_closed = self.closed_plans.remove(&ends);
        let closed = there.filter(|plan| plan.is_put_away()).and_then(Plan::ends);
        self.closed_plans.extend(closed.filter(|closed| *closed != ends));
        was_closed && goes_on
    }

    /// They want to see less of it.
    pub(crate) fn clear_plan(&mut self, now: Instant) {
        if let Some(plan) = &mut self.plan {
            plan.clear(now);
        }
    }

    /// Something of it did not work.
    pub(crate) fn give_up_plan(&mut self) {
        if let Some(plan) = &mut self.plan {
            plan.give_up();
        }
    }

    pub(crate) fn close_to_do(&mut self) {
        if let Some(to_do) = &mut self.to_do {
            to_do.close();
        }
    }

    pub(crate) fn close_first_steps(&mut self) {
        if let Some(first) = &mut self.first_steps {
            first.close();
        }
    }

    pub(crate) fn close_whats_new(&mut self) {
        if let Some(new) = &mut self.whats_new {
            new.close();
        }
    }

    pub(crate) fn close_again(&mut self, now: Instant) {
        if let Some(again) = self.again.iter_mut().rfind(|again| !again.is_gone(now)) {
            again.put_away(now);
        }
    }

    /// The list says that it waits for them only while there is a question.
    pub(crate) fn tell_plan(&mut self, now: Instant) {
        let asks = |question: &Question| match question.asks.is_theirs {
            true => Wants::Theirs,
            false => Wants::Yes,
        };
        let wants = self.question.as_ref().map(asks);
        if let Some(plan) = &mut self.plan {
            plan.asks(wants, now);
        }
    }

    /// How long it waits with what it wants to do. `None`: it wants nothing.
    pub(crate) fn wait(&self) -> Option<&Wait> {
        let asks = self.question.as_ref().map(|question| &question.wait);
        asks.or_else(|| self.notice.as_ref().map(|notice| &notice.wait))
    }

    fn wants(&self) -> bool {
        self.wait().is_some()
    }

    /// From when on there is a button that stops the agent. What it wants to
    /// do has its own way to stop it.
    pub(crate) fn stops(&self) -> Option<Instant> {
        self.moods.stops().filter(|_| !self.wants())
    }

    /// From when on there is a sign that there is no internet.
    pub(crate) fn offline(&self) -> Option<Instant> {
        self.moods.without_internet().map(|state| state.since)
    }

    /// Whether the companion has something to tell or to do. Who does not want
    /// it beside the pointer all the time has it then: nobody else would tell
    /// them.
    pub(crate) fn is_called(&self, now: Instant) -> bool {
        self.says(now).is_some() || self.paying(now).is_some() || !self.moods.rests(now)
    }

    /// At work it stays where it acts, a question does not run away from the
    /// pointer that is about to answer it, nor does an offer, and a notice stands
    /// still to be read. The card of a payment lies where it does until that has gone.
    pub(crate) fn follows_pointer(&self, mood: Mood, now: Instant) -> bool {
        let waits = self.wants() || self.paying(now).is_some();
        let has_buttons = waits || self.letter(now).is_some() || self.offered(now).is_some();
        let is_busy = has_buttons || matches!(mood, Mood::Working | Mood::Asking);
        self.choices.follows_pointer && !is_busy
    }
}

/// The companion goes somewhere by itself.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Trip {
    pub since: Instant,
    /// `None`: back to the pointer.
    pub to: Option<Point>,
    pub does: Does,
    /// How long it waits there for the user to see it.
    pub stays: Duration,
}

/// What it does there.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Does {
    /// It lands with a ripple, as a click does.
    Act,
    /// Nothing yet: whether it may act is being checked.
    Wait,
    /// It draws along these points from then on.
    Ink {
        points: Arc<[Point]>,
        since: Instant,
        lasts: Duration,
    },
}

/// Around what the brain looks at.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ring {
    pub number: u64,
    /// A frame if not.
    pub is_round: bool,
    pub area: Rect,
    pub home: Display,
    /// Only inside of these.
    pub clip: Option<Arc<[Rect]>>,
    pub life: Life,
}

impl Trip {
    /// Where it is while it draws, and a while after that.
    pub fn still_at(&self, now: Instant) -> Option<Point> {
        match &self.does {
            Does::Ink { points, since, lasts } if now < *since + *lasts + self.stays => points.last().copied(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use dardo_protocol::Label;
    use tokio::sync::watch;

    use super::*;
    use crate::list::Kind;
    use crate::stage::Stage;
    use crate::testing::to_do;
    use crate::to_try::FirstSteps;
    use crate::touch::Touch;

    struct World {
        stage: Stage,
        scene: watch::Receiver<Scene>,
        start: Instant,
    }

    impl World {
        fn new() -> World {
            let start = Instant::now();
            let (mut stage, scene) = Stage::new(Choices::default(), start);
            stage.label(Label::Working, start);
            World { stage, scene, start }
        }

        fn at(&self, ms: u64) -> Instant {
            self.start + Duration::from_millis(ms)
        }

        fn plan(&mut self, steps: &[&str], ms: u64) {
            self.stage.plan(&to_do(steps, 0), self.at(ms));
        }

        /// Whether there is a bar, what is on the card in the corner, and what is small in
        /// the other one.
        fn seen(&self, ms: u64) -> (bool, Option<bool>, bool) {
            let (scene, now) = (self.scene.borrow(), self.at(ms));
            let is_short = scene.list(now).map(|list| list.kind == Kind::Short);
            let small = scene.small(Sight::default(), now);
            (scene.large(now).is_some(), is_short, small.is_some())
        }
    }

    const LONG: [&str; 3] = ["Find the train", "Buy the ticket", "Write to Ana"];
    const SHORT: [&str; 2] = ["Write to Ana", "+Book the court"];

    #[test]
    fn a_long_request_has_a_bar_and_a_short_one_a_card_or_a_line() {
        let mut world = World::new();
        world.plan(&LONG, 0);
        assert_eq!(world.seen(1000), (true, None, false));
        world.stage.touched(&Touch::DismissPlan, world.at(1000));
        assert_eq!(world.seen(2000), (true, None, false), "its list is folded");

        let mut world = World::new();
        world.plan(&SHORT, 0);
        assert_eq!(world.seen(1000), (false, Some(true), false));
        world.stage.touched(&Touch::DismissPlan, world.at(1000));
        assert_eq!(world.seen(2000), (false, None, true), "one line of it is left");
        world.stage.touched(&Touch::OpenPlan, world.at(2000));
        assert_eq!(world.seen(3000), (false, Some(true), false));
    }

    #[test]
    fn what_somebody_does_first_waits_while_there_is_a_bar() {
        let mut world = World::new();
        let first = FirstSteps {
            waits: None,
            tries: vec![("Say “open Notes”".into(), false)],
        };
        world.stage.first_steps(Some(&first), world.start);
        assert_eq!(world.seen(500), (false, Some(false), false));
        world.plan(&LONG, 1000);
        assert_eq!(world.seen(9000), (true, None, false), "also while its list is folded");
        world.plan(&[], 9000);
        assert_eq!(world.seen(9000), (false, Some(false), false));
        world.plan(&SHORT, 10_000);
        assert_eq!(world.seen(11_000), (false, Some(true), false));
    }

    #[test]
    fn it_acts_somewhere_only_while_it_is_at_work() {
        let mut world = World::new();
        let (there, now) = (Point::new(1200.0, 50.0), world.at(9000));
        let acts = |world: &World| world.scene.borrow().acts_at(now);
        assert_eq!(acts(&world), None);
        world.stage.fly(there, world.at(100));
        assert_eq!(acts(&world), Some(there), "as long as it is there");
        for (label, thinks, place) in [
            (Label::Asking, false, Some(there)),
            (Label::Listening, true, Some(there)),
            (Label::Listening, false, None),
            (Label::Paused, false, None),
            (Label::Working, false, Some(there)),
        ] {
            world.stage.label(label, world.at(200));
            world.stage.thinks(thinks, world.at(200));
            assert_eq!(acts(&world), place, "{label:?}, {thinks}");
        }
        world.stage.done(world.at(8000));
        assert_eq!(acts(&world), None, "that was all");
    }
}

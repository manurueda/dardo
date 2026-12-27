//! What is done again and again for the user: what begins it, whose turn it is, and what comes of that.
//!
//! One app has all of the turns, that of this program. Two would do the same thing twice.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::convert::Infallible;
use std::rc::Rc;
use std::time::Duration;

use dardo_data::{By, KeptRepeats, Moment};
use dardo_gate::AskedFor;
use dardo_kernel::Frame;
use dardo_kernel::decider::{NOT_SHOWN, Observation, SHOWN, is_so};
use dardo_lines::quote;
use dardo_lines::repeating::{ALL, Change, Repeating};
use dardo_protocol::brain::{RepeatChange, RepeatFound, RepeatKind};
use dardo_protocol::{Origin, ev};
use dardo_repeat::{Came as Turned, Over, Refused, Repeat, Repeats, Wish, change};
use futures_util::future::{join, pending};
use tokio::time::{sleep, timeout};

use super::asked::{Asked, Cause};
use super::board::Ending;
use super::planning::{Planning, Wanted};
use super::trace::{Came, Trace, changed};
use super::workplace::Workplace;

/// While something is in the way it looks so often whether it is gone.
const IN_THE_WAY: Duration = Duration::from_secs(2);
/// It never sleeps longer at once: the timers stand still while the computer sleeps, and the time goes on.
const NAP: Duration = Duration::from_secs(20);
/// When so many seconds have gone by in a nap, the computer slept.
const SLEPT: f64 = 60.0;
/// So long it waits for an answer to a picture.
const ANSWER: Duration = Duration::from_secs(60);
/// An app that comes to the front has so long to draw itself.
const SHOWS_WITHIN: Duration = Duration::from_secs(1);

/// What a line of a model begins or changes, for what the user `said`. The answer is for the model, and so is the error.
pub fn wants(place: &Workplace, line: Repeating, said: &str) -> Result<String, String> {
    if !place.terms.ours {
        return Err("only the app of this program can do something again and again".into());
    }
    let repeats = place.services.repeats();
    let refused = |why: Refused| why.to_string();
    match line {
        Repeating::Begins(every) => {
            let wish = Wish::of(every, said, Moment::next);
            let id = repeats.change(|all| all.begin(wish, now()).map(|one| one.id.clone()));
            id.map(|id| format!("{id} goes on by itself from now on"))
                .map_err(refused)
        }
        Repeating::Changes { id, to: Change::Stop } if id == ALL => {
            Ok(format!("{} stopped", repeats.change(Repeats::stop_all).len()))
        }
        Repeating::Changes { id, to } => {
            let to = change(to, Moment::next);
            let stopped = repeats.change(|all| all.change(&id, &to, now())).map_err(refused)?;
            Ok(format!(
                "{id} {}",
                if stopped.is_some() { "stopped" } else { "changed" }
            ))
        }
    }
}

/// What goes on, for the model. `None`: nothing.
pub fn told(place: &Workplace) -> Option<String> {
    let told = place.services.repeats().read(Repeats::told);
    (place.terms.ours && !told.is_empty()).then(|| told.join("; "))
}

/// What the user changes in the app, with the mouse.
pub fn changes(place: &Workplace, RepeatChange { id, to }: &RepeatChange) -> Result<(), String> {
    if !place.terms.ours {
        return Err("only the app of this program changes what is done again and again".into());
    }
    let repeats = place.services.repeats();
    let done = repeats.change(|all| all.change(id, to, now()));
    done.map(drop).map_err(|why| why.to_string())
}

/// Tells the app of all of them, and takes one turn after another. `is_at_work`: whether something goes on for the user.
pub async fn follow(place: &Rc<Workplace>, planning: &Rc<Planning>, is_at_work: impl Fn() -> bool) -> Infallible {
    if !place.terms.ours {
        return pending().await;
    }
    let turns = Turns {
        place,
        planning,
        repeats: place.services.repeats(),
        is_at_work: &is_at_work,
        is_held: Cell::default(),
        seen: RefCell::default(),
    };
    // A turn that the last app did not end begins again.
    turns.repeats.change(|all| all.woke(now()));
    join(turns.tell(), turns.take()).await.0
}

struct Turns<'a> {
    place: &'a Rc<Workplace>,
    planning: &'a Rc<Planning>,
    repeats: Rc<KeptRepeats>,
    is_at_work: &'a dyn Fn() -> bool,
    /// The time of one has come, and something is in the way.
    is_held: Cell<bool>,
    /// What the screen showed at the last look of each.
    seen: RefCell<HashMap<String, Rc<Frame>>>,
}

/// What a picture says of what is looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    IsSo,
    IsNot,
    /// The place where it would be seen is not in the picture.
    Elsewhere,
}

impl Turns<'_> {
    /// The app hears of all of them at the start, and each time that something of them changes.
    async fn tell(&self) -> Infallible {
        if !self.place.terms.can("repeats") {
            return pending().await;
        }
        let mut news = self.repeats.follow();
        let mut told = None;
        loop {
            news.borrow_and_update();
            let all = self.repeats.read(|all| all.shown(self.is_held.get(), now()));
            if told.as_ref() != Some(&all) {
                self.place.client.wire.tell(ev::REPEATS_NOW, &all);
                told = Some(all);
            }
            // Whoever follows them holds them, too.
            let _ = news.changed().await;
        }
    }

    async fn take(&self) -> Infallible {
        let mut news = self.repeats.follow();
        let mut before = now();
        loop {
            news.borrow_and_update();
            let at = now();
            if at - before > SLEPT {
                self.repeats.change(|all| all.woke(at));
            }
            if self.repeats.read(|all| all.has_ended(at)) {
                let over = self.repeats.change(|all| all.ended(at));
                over.iter().for_each(|one| self.ends(one, Over::Enough));
            }
            let due = self
                .repeats
                .read(|all| all.due_of(at, |one| !self.is_in_the_way(one)).cloned());
            let is_held = due.is_none() && self.repeats.read(|all| all.due(at).is_some());
            if self.is_held.replace(is_held) != is_held {
                self.repeats.stir();
            }
            if let Some(one) = due {
                self.turn(&one).await;
                before = now();
                continue;
            }
            before = at;
            let waits = self.repeats.read(|all| all.wakes(at)).map(|then| then - at);
            match waits {
                None => drop(news.changed().await),
                Some(waits) if waits > 0.0 => {
                    let _ = timeout(NAP.min(Duration::from_secs_f64(waits)), news.changed()).await;
                }
                Some(_) => sleep(IN_THE_WAY).await,
            }
            // Where nothing went on, nobody looked at the clock.
            if waits.is_none() {
                before = now();
            }
        }
    }

    /// What goes on for them comes first. What is only said needs neither the screen nor the internet, and a look takes
    /// nothing out of their hands.
    fn is_in_the_way(&self, one: &Repeat) -> bool {
        let place = self.place;
        let can_see = || place.config.online.is() && place.screen.is_seen();
        let is_in_the_way = match one.wish.kind {
            RepeatKind::Tells => false,
            RepeatKind::Looks => !can_see(),
            RepeatKind::Does => !can_see() || self.are_at_something(),
        };
        is_in_the_way || (self.is_at_work)()
    }

    /// They type, click or talk.
    fn are_at_something(&self) -> bool {
        let client = &self.place.client;
        client.reported.acts() || client.they_talk().is_some()
    }

    /// Whether they still want it once they rest their hands and nothing goes on for them: what they type meanwhile
    /// would go to where Dardo works.
    async fn may_act(&self, id: &str) -> bool {
        let is_wanted = || self.repeats.read(|all| all.has(id));
        while is_wanted() && ((self.is_at_work)() || self.are_at_something()) {
            sleep(IN_THE_WAY).await;
        }
        is_wanted()
    }

    async fn turn(&self, one: &Repeat) {
        if !self.repeats.change(|all| all.start(&one.id, now()).is_some()) {
            return;
        }
        let wish = &one.wish;
        let mut came = match wish.kind {
            RepeatKind::Tells => Turned::Done,
            RepeatKind::Does => self.does(&wish.what, wish).await,
            RepeatKind::Looks => self.looks(one).await,
        };
        // "Reload the page until there are tickets."
        if wish.kind == RepeatKind::Does && came == Turned::Done && wish.is.is_some() {
            came = self.looks(one).await;
        }
        let (is_so, is_done) = (came == Turned::IsSo, came == Turned::Done);
        // They may have stopped it meanwhile, and then nobody wants to hear of it.
        let is_wanted = match is_so && wish.then.is_some() {
            true => self.may_act(&one.id).await,
            false => self.repeats.read(|all| all.has(&one.id)),
        };
        let over = self.repeats.change(|all| all.came(&one.id, came, now()));
        if !self.repeats.read(|all| all.has(&one.id)) {
            self.seen.borrow_mut().remove(&one.id);
        }
        if let Some((one, why)) = over {
            self.ends(&one, why);
        }
        match (&wish.then, &wish.is) {
            _ if !is_wanted => {}
            _ if is_done && wish.kind == RepeatKind::Tells => self.tells(one, &wish.what),
            (Some(then), _) if is_so => drop(self.does(then, wish).await),
            (None, Some(is)) if is_so => self.tells(one, is),
            _ => {}
        }
    }

    /// They still count on it. So they hear when it goes on no more and has not come to what they wanted.
    fn ends(&self, one: &Repeat, why: Over) {
        let texts = &self.place.texts().repeats;
        match (why, &one.wish.is) {
            (Over::InVain, _) => self.tells(one, &texts.in_vain(&one.wish.what)),
            (Over::Enough, Some(is)) if !one.wish.always => self.tells(one, &texts.not_so(is)),
            _ => {}
        }
    }

    fn tells(&self, one: &Repeat, what: &str) {
        let found = RepeatFound {
            id: one.id.clone(),
            what: what.into(),
            app: one.wish.app.clone(),
        };
        match self.place.terms.can("repeats") {
            true => self.place.client.wire.tell(ev::REPEAT_FOUND, &found),
            false => self.place.client.says(what),
        }
    }

    /// As if they had asked for it just now. What it sends, pays or deletes waits for their yes each time: they are not
    /// there, or do something else.
    async fn does(&self, job: &str, wish: &Wish) -> Turned {
        let trace = self.place.orders(job, By::Again, Came::now(self.place.clock));
        let wanted = Wanted {
            asked: Some(AskedFor::default().in_the_tongue_of(&wish.said)),
            trace: trace.clone(),
            ..Wanted::new(job, Origin::Model)
        };
        let started = match self.planning.start(wanted) {
            Ok(started) => started,
            Err(refusal) => {
                trace.fails(&refusal.told(self.place.texts()));
                return Turned::Nothing;
            }
        };
        let _ = started.work.await;
        match self.place.board.ending(started.task) {
            Some(Ending::Done) => Turned::Done,
            Some(Ending::Stopped | Ending::MadeRoom) => Turned::Stopped,
            _ => Turned::Nothing,
        }
    }

    /// Whether it is so now. The same picture as the last time says the same, and nobody is asked.
    async fn looks(&self, one: &Repeat) -> Turned {
        let Some(is) = one.wish.is.as_deref() else {
            return Turned::Done;
        };
        let app = one.wish.app.as_deref();
        let alone = match app {
            Some(app) => self.alone(app).await,
            None => None,
        };
        let is_alone = alone.is_some();
        let picture = match alone {
            Some(picture) => Some(picture),
            None => self.picture().await,
        };
        let Some(picture) = picture else {
            return Turned::Nothing;
        };
        let before = self.seen.borrow().get(&one.id).cloned();
        if let Some(before) = before
            && changed(&before, &picture).await == Some(0)
        {
            return Turned::NotYet(None);
        }
        let look = match (self.asks(is, &picture).await, app) {
            // In front that app shows the same.
            (Some(Look::Elsewhere), Some(app)) if !is_alone => {
                if !self.may_act(&one.id).await {
                    return Turned::Stopped;
                }
                self.goes_there(app, is).await
            }
            (look, _) => look,
        };
        match look {
            Some(Look::IsSo) => Turned::IsSo,
            Some(Look::IsNot | Look::Elsewhere) => {
                self.seen.borrow_mut().insert(one.id.clone(), picture);
                Turned::NotYet(None)
            }
            None => Turned::Nothing,
        }
    }

    /// The app that it is about comes to the front for a moment, and then the one that they had there.
    async fn goes_there(&self, app: &str, is: &str) -> Option<Look> {
        let place = self.place;
        let turn = Rc::new(place.floor.take_for(Trace::default())?);
        let had = place.app();
        let opens = |name: &str| {
            let line = format!("open {}", quote(name));
            place.act(turn.clone(), Asked::once(Cause::this_line()), vec![line])
        };
        opens(app).await.ok()?;
        sleep(SHOWS_WITHIN).await;
        let picture = self.picture().await;
        // Nobody has answered yet: what they type meanwhile would go to that app, and what they ask for would wait.
        if let Some(had) = had.filter(|had| had != app) {
            // It is where they were, and nothing is lost when that does not work.
            let _ = opens(&had).await;
        }
        drop(turn);
        self.asks(is, &picture?).await
    }

    /// The windows of that app and nothing else, also behind theirs: nothing comes to the front for it, and what changes
    /// in the others is no news. `None`: it shows none, or nobody can tell.
    async fn alone(&self, app: &str) -> Option<Rc<Frame>> {
        let place = self.place;
        if !place.terms.can("ax.looks") {
            return None;
        }
        let jpeg = place.client.looks_at(app).await?;
        place.screen.read(&jpeg).ok().map(Rc::new)
    }

    /// `None`: the app keeps it back, or sends none.
    async fn picture(&self) -> Option<Rc<Frame>> {
        let screen = &self.place.screen;
        screen.fresh().await.ok()?;
        screen.ring.newest().filter(|frame| screen.hold.trusts(frame))
    }

    /// `None`: nobody answered, or nobody can see.
    async fn asks(&self, is: &str, picture: &Rc<Frame>) -> Option<Look> {
        let judge = self.planning.looker().ok()??;
        let (questions, images) = ([is_so()], [picture.clone()]);
        let about = Observation {
            text: is,
            images: &images,
            state: None,
        };
        let answers = timeout(ANSWER, judge.decide(&questions, about)).await.ok()?.ok()?;
        Some(match answers.first()?.choice()? {
            SHOWN => Look::IsSo,
            NOT_SHOWN => Look::IsNot,
            _ => Look::Elsewhere,
        })
    }
}

/// In seconds since 1970.
#[cfg(not(test))]
fn now() -> f64 {
    Moment::now().since_1970()
}

/// In a test the clock on the wall goes as the timers do.
#[cfg(test)]
fn now() -> f64 {
    use tokio::time::Instant;
    thread_local! {
        static BEGAN: Instant = Instant::now();
    }
    1_800_000_000.0 + BEGAN.with(|began| began.elapsed().as_secs_f64())
}

#[cfg(test)]
mod tests;

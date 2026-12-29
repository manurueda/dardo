//! Whether they want something kept that nobody asked for: one line beside the pointer, once, that goes by itself. It
//! comes when all that they wanted is done and nothing else waits for them, and it goes before anything else is asked.
//! So a yes of theirs is to the one or to the other, and never to both.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use dardo_gate::{Question, Reply, agrees, approves, is_neither};
use dardo_live::{Ordered, asks};
use dardo_protocol::brain::{KnowHow, KnowOffer, KnowOver, KnowReply};
use dardo_protocol::ev;
use dardo_speech::{is_cancel, is_stop};
use dardo_text::tongue::Tongue;

use super::remembered::{self, Offer, says_to_keep_it};
use super::trace::Trace;
use super::wire::Wire;
use super::workplace::Workplace;

/// For the model.
const ONE: &str = "they are asked one thing for each request, and that is there already";

pub struct Offers {
    wire: Rc<Wire>,
    /// For when the request under way is done.
    next: RefCell<Option<Offer>>,
    due: Cell<Option<Due>>,
    /// Something that they were told in this request asks them, and waits for an answer.
    asks: Cell<bool>,
    /// The last one that the app was given.
    asked: RefCell<Option<Asked>>,
    count: Cell<u64>,
}

/// The request is answered, and this comes before they are asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// The conversation is through with all that they said.
    Through,
    /// Whoever did the task lets go of the mouse.
    AtRest,
}

struct Asked {
    id: String,
    offer: Offer,
    /// They see it.
    is_there: bool,
    /// They did when they began to say what they say now.
    began: bool,
    /// The app shows it no more, or was told so.
    is_over: bool,
}

impl Offers {
    pub fn new(wire: Rc<Wire>) -> Offers {
        Offers {
            wire,
            next: RefCell::default(),
            due: Cell::default(),
            asks: Cell::default(),
            asked: RefCell::default(),
            count: Cell::default(),
        }
    }

    /// A model would have it asked after the request that it is at.
    pub fn wants(&self, offer: Offer) -> Result<(), String> {
        let mut next = self.next.borrow_mut();
        match next.is_some() {
            true => Err(ONE.into()),
            false => {
                *next = Some(offer);
                Ok(())
            }
        }
    }

    /// They are told that. Whoever is asked something there answers that, and nothing beside it.
    pub fn tells(&self, words: &str) {
        self.asks.set(self.asks.get() || asks(words));
    }

    /// The request is answered.
    pub fn falls_due(&self, due: Due) {
        self.due.set(self.next.borrow().is_some().then_some(due));
    }

    /// Nothing comes of it: the request ended in another way, or they want something new.
    pub fn leaves_it(&self) {
        self.next.take();
        self.due.take();
        self.asks.take();
    }

    /// They are asked now, if it only waited for that. `is_free`: nothing else acts or asks, and they do not talk.
    pub fn comes(&self, due: Due, is_free: bool) {
        if self.due.get() != Some(due) {
            return;
        }
        let offer = self.next.take().filter(|_| is_free && !self.asks.get());
        self.leaves_it();
        let Some(offer) = offer else { return };
        self.goes(false);
        self.count.set(self.count.get() + 1);
        let id = format!("offer_{}", self.count.get());
        let told = KnowOffer {
            offer_id: id.clone(),
            name: offer.name.clone(),
            question: offer.question.clone(),
        };
        self.wire.tell(ev::KNOW_OFFER, &told);
        self.asked.replace(Some(Asked {
            id,
            offer,
            is_there: false,
            began: false,
            is_over: false,
        }));
    }

    /// The line goes, if it is there. `again`: that is no no of theirs, so they may be asked this another time.
    pub fn goes(&self, again: bool) {
        let mut asked = self.asked.borrow_mut();
        let Some(asked) = asked.as_mut().filter(|asked| !asked.is_over) else {
            return;
        };
        (asked.is_there, asked.began, asked.is_over) = (false, false, true);
        let told = KnowOver {
            offer_id: asked.id.clone(),
            again,
        };
        self.wire.tell(ev::KNOW_OVER, &told);
    }

    /// They begin to talk: what they say is to this only when they see it by then. The answer: whether they do.
    pub fn begins(&self) -> bool {
        self.leaves_it();
        let mut sees_it = false;
        if let Some(asked) = self.asked.borrow_mut().as_mut() {
            asked.began = asked.is_there;
            sees_it = asked.is_there;
        }
        if !sees_it {
            self.goes(true);
        }
        sees_it
    }

    /// They said that, and it is to something else.
    pub fn overhears(&self, words: &str, tongue: Tongue) {
        if says(words, tongue).is_none() && !is_neither(words) {
            self.goes(false);
        }
    }

    /// Whether they want it kept. `None`: nobody asks them, or they speak of something else. `is_heard`: it is known when
    /// they began to say it. Else it counts as said now.
    fn answered(&self, words: &str, is_heard: bool, tongue: Tongue) -> Option<bool> {
        let asked = self.asked.borrow();
        let counts = asked.as_ref().is_some_and(|asked| match is_heard {
            true => asked.began,
            false => asked.is_there,
        });
        says(words, tongue).filter(|_| counts)
    }

    /// They have answered it.
    fn take(&self, keeps: bool) -> Option<Offer> {
        self.goes(keeps);
        self.asked.take().map(|asked| asked.offer)
    }

    /// What became of it in the app. The answer: they pressed its button. `they_talk`: nobody knows yet what they say.
    fn became(&self, KnowReply { offer_id, how }: &KnowReply, they_talk: bool) -> Option<Offer> {
        let mut last = self.asked.borrow_mut();
        let asked = last.as_mut().filter(|asked| asked.id == *offer_id)?;
        match how {
            KnowHow::Shown => asked.is_there = !asked.is_over,
            KnowHow::Gone => {
                (asked.is_there, asked.is_over) = (false, true);
                // It was there when they began.
                asked.began &= they_talk;
            }
            // They saw it when they pressed, whatever has begun to wait for them since.
            KnowHow::Yes => return last.take().map(|asked| asked.offer),
        }
        None
    }
}

/// Whether they want it kept, when that is all they say.
fn says(words: &str, tongue: Tongue) -> Option<bool> {
    if says_to_keep_it(words) {
        return Some(true);
    }
    // "Para" is for whatever goes on, and "cancela" for what asks them.
    if is_stop(words) {
        return is_cancel(words).then_some(false);
    }
    let line = Question {
        tongue,
        ..Question::default()
    };
    match line.reply(words, Some(&line))? {
        // "Sigue" is for what they were at.
        Reply::Yes | Reply::YesToAll(_) => (approves(words) || !agrees(words)).then_some(true),
        Reply::No => Some(false),
        _ => None,
    }
}

/// What they said to the line that they see.
pub struct Answered {
    pub keeps: bool,
}

impl Answered {
    /// `None`: they want something else. `is_heard`: see [`Offers::answered`].
    pub fn read(words: &str, is_heard: bool, place: &Workplace) -> Option<Answered> {
        let keeps = place.client.offers.answered(words, is_heard, place.tongue())?;
        Some(Answered { keeps })
    }

    /// It can be gone by then: they may have pressed its button as well.
    pub fn run(self, place: &Workplace, trace: &Trace) -> Ordered {
        match place.client.offers.take(self.keeps).filter(|_| self.keeps) {
            Some(offer) => keep(&offer, place, trace),
            None => Ordered::Nothing,
        }
    }
}

/// The app says what became of the line.
pub fn replied(reply: &KnowReply, place: &Workplace) {
    let they_talk = place.client.they_talk().is_some();
    let Some(offer) = place.client.offers.became(reply, they_talk) else {
        return;
    };
    if let Ordered::Failed(why) = keep(&offer, place, &Trace::default()) {
        place.says(why);
    }
}

fn keep(offer: &Offer, place: &Workplace, trace: &Trace) -> Ordered {
    match remembered::take(&place.config, offer) {
        Ok(line) => {
            trace.did_itself(&line);
            Ordered::Done(line)
        }
        Err(why) => {
            crate::log(&format!("not kept: {why}"));
            Ordered::Failed(place.texts().knows.not_kept.into())
        }
    }
}

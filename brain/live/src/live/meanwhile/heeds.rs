//! What they say while there is a list, as far as that needs no model: it goes on while the hand has it. The list hears
//! what is for it, and whoever runs the conversation hears what becomes of the hand.

use std::future::pending;
use std::mem::take;
use std::rc::Rc;

use dardo_kernel::{Sentence, SpeechError};
use dardo_list::{How, Id, Keeper, Shown, Told, Work};
use dardo_speech::is_mute;
use tokio::time::Instant;

use super::Left;
use crate::desk::{Desk, News, Note};
use crate::ears::Heard;
use crate::live::is_noise;
use crate::meant::{Are, Asks, At, End, Goes, Meant, Pause, Tell, Then};
use crate::user::{Request, User};

pub struct Heeds {
    pub keeper: Rc<Keeper>,
    desk: Rc<dyn Desk>,
    pub meant: Meant,
    /// All their words go to the model then, unless they say something before.
    pub asks_at: Option<Instant>,
    /// Nothing has come of the last question yet.
    pub trial: Option<Trial>,
    /// A line waited for them when they began to talk, or the model had given them time.
    pub is_theirs: bool,
    /// The sentences of this go.
    said: Vec<Sentence>,
    /// They were told a question of the model that came up while they talked.
    has_asked: bool,
}

/// All their words went out as one question, as if they had finished. If they go on before anything comes of it, it is as
/// if the model had not been asked.
pub struct Trial {
    pub id: Id,
    pub request: Option<Request>,
}

impl Heeds {
    pub fn new(keeper: Rc<Keeper>, desk: Rc<dyn Desk>) -> Heeds {
        Heeds {
            keeper,
            desk,
            meant: Meant::default(),
            asks_at: None,
            trial: None,
            is_theirs: false,
            said: vec![],
            has_asked: false,
        }
    }

    /// They have seen a question of the model, and it still waits for what they say.
    pub fn is_asked(&self) -> bool {
        self.has_asked && self.keeper.shown().iter().any(|it| matches!(it.how, How::Asks(_)))
    }

    /// Whether all that they say now can be one question to the model. The list speaks of the order that it had last, which
    /// may be over since long.
    pub fn may_go_whole(&self) -> bool {
        !self.keeper.is_open() || self.keeper.may_go_whole()
    }

    /// They begin to talk, or go on.
    pub fn they_talk(&mut self) {
        self.asks_at = None;
        let then = self.meant.talks();
        self.tells(then.list);
        self.keeper.speaks(self.desk.tongue());
        self.keeper.talks();
    }

    /// A sentence, or that one stands. `waits`: a line waits for them.
    pub fn hears(&mut self, heard: Heard, waits: bool) -> Then {
        match heard {
            Heard::Sentence(sentence) => {
                self.said.retain(|it| !sentence.replaces.contains(&it.number));
                self.said.push(sentence.clone());
                self.meant.hears(sentence, waits)
            }
            Heard::Stands(number) => self.meant.stands(number),
            Heard::Talking | Heard::Paused(_) | Heard::Done => Then::default(),
        }
    }

    /// They pause while the hand is at work, and it goes on. What are all their words of this go?
    pub fn takes(
        &mut self,
        user: &mut User,
        said: Result<String, SpeechError>,
        quiet_since: Instant,
        may_say_for_whom: bool,
    ) -> Are {
        let is_asked = user.asked.is_some() || self.is_asked();
        let said = said.map(|words| match is_noise(&words) && !is_asked {
            true => String::new(),
            false => words,
        });
        self.desk.note(Note::Silent(quiet_since));
        user.pauses(said, true, may_say_for_whom);
        are(user).unwrap_or(Are::Nothing)
    }

    pub fn they_pause(&mut self, are: Are, is_for_the_hand: bool, user: &User, quiet_since: Instant) -> Then {
        self.asks_at = None;
        // Something before these words is a part of the same question. The list also has what they had said before that
        // was answered, and the first words after an answer go out at once, as ever.
        let has_heard = self.trial.is_some() || user.unanswered.is_some() || !self.said.is_empty();
        let may_go_whole = self.may_go_whole();
        // The list is open from their first sentence on, so that does not say whether anything is at work.
        let at = match self.trial {
            Some(_) => At::Trial,
            None if may_go_whole => At::Rest,
            None => At::Work,
        };
        self.meant.pauses(Pause {
            are,
            at,
            is_for_the_hand,
            may_go_whole,
            has_heard,
            quiet_since,
        })
    }

    /// The list hears what is for it. `None`: the hand goes on. `is_out`: all their words have gone to the model.
    pub fn follows(&mut self, then: Then, is_out: bool) -> Option<Left> {
        self.tells(then.list);
        match (then.hand, then.asks) {
            (Goes::Stops, _) => Some(Left::Stops),
            (_, Asks::Now) if !is_out => Some(Left::Asks),
            (_, Asks::At(at)) if !is_out => {
                self.asks_at = Some(at);
                None
            }
            _ => None,
        }
    }

    pub fn tells(&self, list: Vec<Tell>) {
        for tell in list {
            match tell {
                Tell::Hears(sentence) => self.keeper.hears(sentence),
                Tell::Stands(number) => self.keeper.stands(number),
                Tell::LeavesOut(number) => self.keeper.leaves_out(number),
            }
        }
    }

    /// Waits until nobody has anything to do for them. The list stays open while they were asked something, and what they
    /// say to that is another go.
    pub async fn is_through(&self) {
        let mut changes = self.keeper.follow();
        while !self.has_nothing_to_do() {
            if changes.recv().await.is_none() {
                pending::<()>().await;
            }
        }
    }

    fn has_nothing_to_do(&self) -> bool {
        // Before the Director has answered, more can come of what they have said.
        let only_asks = |it: &Shown| match it.how {
            How::Asks(_) => self.keeper.has_finished(it.id),
            How::Done | How::Failed(_) | How::Dropped | How::WentBack(_) | How::FromBefore => true,
            How::Waits | How::ForTheEnd(_) | How::UnderWay | How::LooksUp | How::GoesBack => false,
        };
        let shown = self.keeper.shown();
        let asks = shown.iter().any(|it| matches!(it.how, How::Asks(_)));
        !self.keeper.is_open() || asks && shown.iter().all(only_asks)
    }

    /// Something has come of the last question, so it is on trial no longer.
    pub fn came_of(&mut self) {
        if let Some(Trial { id, .. }) = self.trial.take() {
            self.keeper.came_of(id);
        }
    }

    /// Nobody hears them any more. The middle of a sentence is for nobody, and those that are over stand. `Counts`: the
    /// list has them, and knows that nothing more comes.
    pub fn nobody_hears_them(&mut self, user: &mut User, goes_on: bool) -> End {
        let said = take(&mut self.said);
        if self.they_finish() == End::Stops {
            return End::Stops;
        }
        let words = said.iter().fold(String::new(), |before, it| it.after(&before));
        if words.is_empty() {
            user.takes_back();
        } else if self.may_go_whole() {
            user.pauses(Ok(words), goes_on, false);
            return End::Asks;
        } else {
            user.finishes();
        }
        self.keeper.finishes();
        End::Counts
    }

    /// They have finished, and what they say next is another go.
    pub fn they_finish(&mut self) -> End {
        self.asks_at = None;
        self.said.clear();
        self.meant.finishes()
    }

    /// What they have said in this go is for nobody.
    pub fn forgets(&mut self) {
        self.asks_at = None;
        self.trial = None;
        self.said.clear();
        self.meant.forgets();
    }

    /// With which words entries ended while they talked, and what went back.
    pub fn tells_them(&mut self, untold: Vec<(Id, Told)>) {
        let mut all: Option<String> = None;
        for (_, told) in untold {
            self.has_asked |= matches!(told, Told::Asks(_));
            match told {
                Told::Done(words) | Told::Failed(words) | Told::Asks(words) => {
                    let joined = all.map(|before| self.desk.tongue().texts().writing.sentences(&before, &words));
                    all = Some(joined.unwrap_or(words));
                }
                Told::Undone(taken) => self.desk.tell(News::Undone(taken)),
            }
        }
        all.into_iter().for_each(|words| self.desk.tell(News::Says(words)));
    }
}

/// What all their words of this go are. `None`: there are none.
pub fn are(user: &User) -> Option<Are> {
    match user.words() {
        _ if user.stops => Some(Are::Stop),
        "" => None,
        words if is_mute(words) => Some(Are::Mute),
        _ => Some(Are::Words),
    }
}

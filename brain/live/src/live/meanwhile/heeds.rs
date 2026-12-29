//! What they say while there is a list, as far as that needs no model: it goes on while the hand has it. The list hears
//! what is for it, and whoever runs the conversation hears what becomes of the hand.

use std::rc::Rc;

use dardo_kernel::{Sentence, SpeechError};
use dardo_list::{Given, How, Id, Keeper, Told};
use dardo_speech::is_mute;
use dardo_text::sentences::ENDS;
use tokio::time::Instant;

use super::Left;
use crate::desk::{Desk, News, Note};
use crate::ears::{Ears, Heard};
use crate::history::PAST_LASTS;
use crate::live::{Work, counted};
use crate::meant::{Are, Asks, At, End, Goes, Meant, Pause, Tell, Then};
use crate::request::only_goes_on;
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
    /// The entries whose question they were told only when they had finished.
    asked: Vec<Id>,
    /// Something that they said is an entry of its own, and no question to the model.
    pub on_the_list: bool,
    /// They stopped everything then, and have not said "go on" since.
    stopped: Option<Instant>,
    /// The microphone went off in the middle of their last sound.
    broke_off: bool,
    /// A hand has the first sentences of this go already. The words of the next pause have them, too.
    pub went_early: bool,
}

/// All their words went out as one question, as if they had finished. If they go on before anything comes of it, it is as
/// if the model had not been asked.
pub struct Trial {
    pub id: Id,
    pub request: Option<Request>,
    /// What was unanswered before this go. The words of the go itself come again with the next pause, if they go on in it.
    pub before: Option<Request>,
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
            asked: vec![],
            on_the_list: false,
            stopped: None,
            broke_off: false,
            went_early: false,
        }
    }

    /// What the conversation does for them. `talk`: beside the list.
    pub fn at_work(&self, talk: Work) -> Work {
        match self.keeper.is_open() {
            true => Work::IsUnderWay,
            false => talk,
        }
    }

    /// They were told a question of the model that came up while they talked, and it still waits for what they say.
    pub fn is_asked(&self) -> bool {
        self.asks(|id, _| self.asked.contains(&id))
    }

    /// Whether all that they say now can be one question to the model. To the list it can also be when the model has just
    /// asked them something. While they talk they have not seen that, so nothing that they say answers it, unless it was
    /// asked about the first part of the same question.
    pub fn may_go_whole(&self, user: &User) -> bool {
        let is_unseen = |id, question: &str| !question.is_empty() && !self.asked.contains(&id);
        let goes_on = self.trial.is_some() || user.unanswered.is_some();
        self.keeper.may_go_whole() && (goes_on || !self.asks(is_unseen))
    }

    /// The beginning of what they say now, when nobody could make anything of that yet. What Dardo does by itself does not
    /// need it, unless they had asked for something there.
    pub fn what_they_said_before(&self, user: &User) -> String {
        let (before, words) = (self.keeper.nobodys_words(), user.words());
        let is_all = || only_goes_on(words) || self.desk.order(words).is_some();
        match before.is_empty() || !self.keeper.has_refused_words() && is_all() {
            true => String::new(),
            false => before,
        }
    }

    /// Whether a question like that waits for them. One without words they have seen when it came.
    fn asks(&self, is_it: impl Fn(Id, &str) -> bool) -> bool {
        let shown = self.keeper.shown();
        shown
            .iter()
            .any(|it| matches!(&it.how, How::Asks(question) if is_it(it.id, question)))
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
                // The list hears "show me the list" only when more comes behind it.
                let waits = waits || self.desk.are_about_the_steps(&sentence.words);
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
        let (line, model) = (user.asked.is_some(), self.is_asked());
        let said = said.map(|words| counted(&words, line, model).to_owned());
        self.desk.note(Note::Silent(quiet_since));
        // What they add to a sentence of the same go is as new as that one was.
        let goes_on = !self.went_early || user.goes_on;
        user.pauses(said, goes_on, may_say_for_whom);
        are(user).unwrap_or(Are::Nothing)
    }

    pub fn they_pause(&mut self, are: Are, is_for_the_hand: bool, user: &User, ears: &mut Ears) -> Then {
        (self.asks_at, self.broke_off) = (None, ears.broke_off);
        let may_go_whole = self.may_go_whole(user);
        // The list is open from their first sentence on, so that does not say whether anything is at work.
        let at = match self.trial {
            Some(_) => At::Trial,
            None if may_go_whole => At::Rest,
            None => At::Work,
        };
        let mut then = self.meant.pauses(Pause {
            are,
            at,
            is_for_the_hand,
            may_go_whole,
            has_heard: self.keeper.has_heard(),
            quiet_since: ears.quiet_since,
        });
        self.on_the_list |= are == Are::Words && !may_go_whole && then.hand == Goes::On;
        if are == Are::Words && self.look_for_a_word(user) {
            // As without a list. They can go on later than that, so what goes out has to know.
            ears.wait();
            then.list.push(Tell::LooksForAWord);
        }
        then
    }

    /// The model has given them time, and they begin to talk. It is about that, unless they only go on with what is on the
    /// list already: then nobody may ask the model about it as well.
    pub fn is_about_that(&self) -> bool {
        self.said.is_empty() || !self.on_the_list
    }

    /// They have seen how all of it ended, and what they say next is something new.
    pub fn rests(&mut self) {
        self.came_of();
        self.on_the_list = false;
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
                Tell::LooksForAWord => self.keeper.looks_for_a_word(),
            }
        }
    }

    /// What they said needs more behind it, and no word of theirs was lost.
    fn look_for_a_word(&self, user: &User) -> bool {
        self.hears_all(user) && self.desk.is_unfinished(user.words())
    }

    /// No word of theirs was lost, whether or not they had more to say.
    fn hears_all(&self, user: &User) -> bool {
        // Of a word that has only begun the speech model hears as much as of a cough, whatever they said before it.
        !self.broke_off && !user.was_not_understood()
    }

    /// They have finished, and what they said is on the list. What only waited for that goes out now. When nobody knows
    /// what they said last, they are asked first.
    pub fn counts(&mut self, user: &mut User) {
        self.is_all(user, self.hears_all(user));
        self.tells_how_it_ends(user);
    }

    /// They have finished, and all of it is one question to a hand, as these `words`.
    pub fn goes_whole(&mut self, user: &User, words: &str) -> Given {
        let given = self.keeper.goes_whole(words.to_owned());
        if !self.hears_all(user) {
            self.keeper.misses_the_end();
        }
        self.tells_how_it_ends(user);
        self.is_tried(given)
    }

    fn is_tried(&mut self, given: Given) -> Given {
        self.trial = Some(Trial {
            id: given.id,
            request: None,
            before: None,
        });
        given
    }

    /// They pause no longer than one does between two sentences, and what they said until then can be begun with: no word of
    /// it was lost, and it ends as a sentence does. Without a mark it never does. "Go on" is about what was there before, and
    /// "tell her that." needs its rest.
    pub fn ends_a_sentence(&self, user: &User, words: &str) -> bool {
        let trails_off = words.ends_with('…') || words.ends_with("..");
        let has_its_mark = words.ends_with(ENDS) && !trails_off;
        let is_whole = self.hears_all(user) && !self.desk.is_unfinished(user.words());
        self.meant.ends && has_its_mark && is_whole && !only_goes_on(words)
    }

    /// They go on behind it, and all of it until there is one question to a hand, as these `words`.
    pub fn goes_early(&mut self, words: &str) -> Given {
        self.went_early = true;
        let given = self.keeper.goes_early(words.to_owned());
        self.is_tried(given)
    }

    /// There is more of what they want by now, and nothing has come of the sentence that [went early](Heeds::goes_early):
    /// all of it is one question, as if that had never gone.
    pub fn was_too_early(&mut self, heard: &Heard) -> bool {
        let is_more = matches!(heard, Heard::Sentence(_) | Heard::Stands(_) | Heard::Paused(_));
        if !self.went_early || !is_more {
            return false;
        }
        self.asks_the_list();
        self.trial.is_some()
    }

    /// Half a sentence is no reason to ask them about something that does no harm. What goes out waits for the rest of
    /// it. The last sentence can come late, and then the list had another one at the pause.
    fn tells_how_it_ends(&self, user: &User) {
        if self.look_for_a_word(user) {
            self.keeper.looks_for_a_word();
        }
    }

    /// `is_heard`: to their last word.
    fn is_all(&mut self, user: &mut User, is_heard: bool) {
        match is_heard {
            true => self.keeper.finishes(),
            false => self.keeper.misses_the_end(),
        }
        self.asks_the_list();
        // It has the words of a question that was taken back, too, and nobody is to do them twice.
        user.unanswered.take_if(|_| self.keeper.is_open());
    }

    /// Only the list knows whether the last question is still on trial once its hand has let go of it.
    pub fn asks_the_list(&mut self) {
        self.trial.take_if(|trial| !self.keeper.is_on_trial(trial.id));
    }

    /// Something has come of the last question, so it is on trial no longer.
    pub fn came_of(&mut self) {
        if let Some(Trial { id, .. }) = self.trial.take() {
            self.keeper.came_of(id);
        }
    }

    pub fn stops(&mut self) {
        self.stopped = Some(Instant::now());
        self.keeper.stops();
    }

    /// They want that it goes on, after a stop or a look at its steps. Whatever the model was at it goes on with itself.
    /// The list knows what else there was, and whether they have said more since. Much later "go on" is about something
    /// else.
    pub fn resumes(&mut self) {
        let stopped = self.stopped.take();
        if stopped.is_some_and(|at| at.elapsed() <= PAST_LASTS) {
            self.keeper.resumes();
            self.asks_the_list();
        }
    }

    /// Nobody hears them any more. In a pause they have finished, and the ears say so next. True: they were cut off in
    /// the middle of a sentence. That one is for nobody, and those before it stand, on the list. Nobody takes it for a
    /// yes: it may have been "no, not that", so what waits for their last word asks them first.
    pub fn nobody_hears_them(&mut self, ears: &mut Ears, user: &mut User, goes_on: bool) -> bool {
        let is_unfinished = user.talking && self.desk.is_unfinished(user.words());
        if !is_unfinished && ears.closes() {
            return false;
        }
        ears.forget();
        // They may have begun just now, and nobody has heard of it.
        user.talks(goes_on);
        self.they_talk();
        let words = self.said.iter().fold(String::new(), |before, it| it.after(&before));
        self.they_finish();
        user.is_cut_off(words);
        self.is_all(user, false);
        true
    }

    /// They have finished, and what they say next is another go.
    pub fn they_finish(&mut self) -> End {
        (self.asks_at, self.went_early) = (None, false);
        self.said.clear();
        self.meant.finishes()
    }

    /// What they have said in this go is for nobody.
    pub fn forgets(&mut self) {
        (self.asks_at, self.went_early) = (None, false);
        self.trial = None;
        self.said.clear();
        self.meant.forgets();
    }

    /// With which words entries ended while they talked, and what went back.
    pub fn tells_them(&mut self, untold: Vec<(Id, Told)>) {
        let mut all: Option<String> = None;
        for (id, told) in untold {
            if matches!(told, Told::Asks(_)) {
                self.asked.push(id);
            }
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
        _ if user.was_not_understood() => Some(Are::NotUnderstood),
        _ if user.stops => Some(Are::Stop),
        "" => None,
        words if is_mute(words) => Some(Are::Mute),
        _ => Some(Are::Words),
    }
}

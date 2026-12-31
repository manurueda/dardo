//! The user wants somebody else to think: whose key they pressed, what they gave for that so far, and what came of it.
//! Whoever thinks goes on until the other one has said a word.

use dardo_app::{Brings, Thinks, View, Wish};
use dardo_providers::{Offer, Pick, Provider, Trouble, Where};

use crate::own::Own;

/// Nobody types so many letters at once: they have pasted them, and there is nothing to add.
const PASTED: usize = 8;

/// A key of the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seat {
    Claude,
    ChatGpt,
    Gemini,
    ThisMac,
    Server,
    Others,
}

#[derive(Clone)]
pub struct Choosing {
    pub seat: Seat,
    /// Whom they want, with what they gave. `None`: they look for somebody among the others.
    pub pick: Option<Pick>,
    /// The name that they look for there.
    pub find: String,
    pub stage: Stage,
    /// Something was missing when the app spoke last.
    lacked: bool,
}

/// `u32`: so many they had taken before.
#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    /// Something is missing first.
    Asks,
    /// It comes, or they sign in in their browser. Then the app takes that one by itself.
    Comes(u32),
    /// Whom they want is asked for a word.
    Tried(u32),
    Failed(Trouble),
}

/// Who thinks once a key is pressed.
#[derive(Clone)]
pub struct Whom {
    pub pick: Pick,
    /// The app knows that something is missing.
    pub lacks: bool,
    /// They are asked for something, though nothing is missing.
    pub asks: bool,
}

fn offer<'a>(view: &'a View, provider: &Provider) -> Option<&'a Offer> {
    view.offers.iter().find(|offer| offer.provider.id == provider.id)
}

/// What is missing for somebody, as far as the app has looked.
pub fn lacks(view: &View, provider: &Provider) -> Option<Trouble> {
    offer(view, provider)?.trouble(Where::Here)
}

/// The same, and only they can bring it. An app that is closed is opened for them.
pub fn waits_for_them(view: &View, provider: &Provider) -> bool {
    let opens = offer(view, provider).and_then(Offer::closed) == Some(true);
    let _ = opens;
    lacks(view, provider).is_some()
}

/// Its program is on this Mac, and does not run.
pub fn is_closed(view: &View, provider: &Provider) -> bool {
    offer(view, provider).and_then(Offer::closed).is_some()
}

/// What is on its way for them, or did not come.
pub fn brings<'a>(view: &'a View, provider: &Provider) -> Option<&'a Brings> {
    view.brings.iter().find(|one| one.provider.id == provider.id)
}

/// So many they have taken.
pub fn taken(view: &View) -> u32 {
    view.taken.as_ref().map_or(0, |taken| taken.nth)
}

/// They see it in the field for a key, and not in that for an address.
fn is_about_the_key(trouble: &Trouble) -> bool {
    matches!(
        trouble,
        Trouble::NoKey { .. } | Trouble::IsNoKey | Trouble::BadKey { .. }
    )
}

impl Choosing {
    /// They want this one. `None`: they look for somebody.
    pub fn of(seat: Seat, whom: Option<Whom>) -> Choosing {
        Choosing {
            seat,
            lacked: whom.as_ref().is_some_and(|whom| whom.lacks),
            pick: whom.map(|whom| whom.pick),
            find: String::new(),
            stage: Stage::Asks,
        }
    }

    /// Somebody is asked for them, or something is on its way.
    fn is_busy(&self) -> bool {
        matches!(self.stage, Stage::Comes(_) | Stage::Tried(_))
    }
}

impl Own {
    /// `whom`: `None`, they look for somebody. Once more on the same key, and it is all as before. `taken`: so many they
    /// have taken.
    pub fn press_key(&mut self, seat: Seat, whom: Option<Whom>, taken: u32) {
        self.unopened = None;
        let before = self.choosing.take();
        if before.as_ref().is_some_and(Choosing::is_busy) {
            self.wish(Wish::Stay);
        }
        if before.is_none_or(|before| before.seat != seat) {
            match whom {
                Some(whom) => self.choose(seat, whom, taken),
                None => self.choosing = Some(Choosing::of(seat, None)),
            }
        }
    }

    pub fn choose(&mut self, seat: Seat, whom: Whom, taken: u32) {
        let is_ready = !whom.lacks && !whom.asks;
        self.choosing = Some(Choosing::of(seat, Some(whom)));
        if is_ready {
            self.try_it(taken);
        }
    }

    /// With all that they gave for it.
    pub fn try_it(&mut self, taken: u32) {
        let Some(choosing) = &mut self.choosing else { return };
        let Some(pick) = &mut choosing.pick else { return };
        // Another one of theirs may be there.
        if matches!(choosing.stage, Stage::Failed(Trouble::NoModel { .. })) {
            pick.model.clear();
        }
        let pick = pick.clone();
        choosing.stage = Stage::Tried(taken);
        self.wish(Wish::Take(pick));
    }

    /// What it lacks is for the app to bring.
    pub fn bring(&mut self, taken: u32) {
        let Some(choosing) = &mut self.choosing else { return };
        let Some(pick) = &choosing.pick else { return };
        let provider = pick.provider;
        choosing.stage = Stage::Comes(taken);
        self.wish(Wish::Bring(provider));
    }

    pub fn look_for(&mut self, name: String) {
        if let Some(choosing) = &mut self.choosing {
            choosing.find = name;
        }
    }

    pub fn give_key(&mut self, key: String, taken: u32) {
        let give = |pick: &mut Pick| std::mem::replace(&mut pick.key, key.clone());
        self.give(&key, give, taken);
    }

    pub fn give_address(&mut self, address: String, taken: u32) {
        // Another one is not wrong yet.
        if let Some(choosing) = &mut self.choosing
            && matches!(choosing.stage, Stage::Failed(_))
        {
            choosing.stage = Stage::Asks;
        }
        let give = |pick: &mut Pick| std::mem::replace(&mut pick.address, address.clone());
        self.give(&address, give, taken);
    }

    pub fn give_model(&mut self, model: String, taken: u32) {
        if let Some(pick) = self.wanted().filter(|_| !model.is_empty()) {
            pick.model = model;
            self.try_it(taken);
        }
    }

    /// `puts`: into what they gave, and hands back what stood there.
    fn give(&mut self, new: &str, puts: impl FnOnce(&mut Pick) -> String, taken: u32) {
        let Some(pick) = self.wanted() else { return };
        let before = puts(pick);
        if new.trim().chars().count() >= before.trim().chars().count() + PASTED {
            self.try_it(taken);
        }
    }

    /// Return: there is nothing to try with nothing in the field.
    pub fn enter(&mut self, given: fn(&Pick) -> &str, taken: u32) {
        if self.wanted().is_some_and(|pick| !given(pick).trim().is_empty()) {
            self.try_it(taken);
        }
    }

    fn wanted(&mut self) -> Option<&mut Pick> {
        self.choosing.as_mut()?.pick.as_mut()
    }

    /// The app has spoken: whom they want may think now, or it is known what is missing.
    pub(crate) fn hear_of_whom_they_want(&mut self, view: &View) {
        let Some(choosing) = &mut self.choosing else { return };
        let Some(pick) = &mut choosing.pick else { return };
        // They gave it in another way, as in a terminal, and that one thinks already.
        let is_it = |now: &Thinks| {
            now.can && now.provider.id == pick.provider.id && now.address == pick.address && pick.key.is_empty()
        };
        let is_asked = choosing.lacked && matches!(choosing.stage, Stage::Asks);
        if is_asked && view.thinker.as_ref().is_some_and(is_it) {
            self.choosing = None;
            return;
        }
        let lacks = lacks(view, pick.provider).is_some();
        let has_come = std::mem::replace(&mut choosing.lacked, lacks) && !lacks;
        let taken = view.taken.as_ref();
        let end = match choosing.stage {
            Stage::Comes(before) | Stage::Tried(before) => taken.filter(|taken| taken.nth > before),
            Stage::Asks | Stage::Failed(_) => None,
        };
        let Some(end) = end else {
            // They have brought by themselves what was missing.
            let is_asked = matches!(choosing.stage, Stage::Tried(_));
            if has_come && !is_asked && brings(view, pick.provider).is_none() {
                self.try_it(taken.map_or(0, |taken| taken.nth));
            }
            return;
        };
        match &end.end {
            None => choosing.stage = Stage::Tried(end.nth - 1),
            Some(Ok(())) => self.choosing = None,
            Some(Err(trouble)) => {
                if is_about_the_key(trouble) {
                    // They paste another one. The address stays: they see there what is wrong with it.
                    pick.key.clear();
                }
                choosing.stage = Stage::Failed(trouble.clone());
            }
        }
    }
}

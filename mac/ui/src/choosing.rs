//! The user wants somebody else to think: whose key they pressed, what they gave for that so far, and what came of it.
//! Whoever thinks goes on until the other one has said a word.

use dardo_app::{View, Wish};
use dardo_providers::{Pick, Provider, Trouble, Where};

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

#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    /// Something is missing first.
    Asks,
    /// Whom they want is asked for a word. They had taken so many before.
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

/// What is missing for somebody, as far as the app has looked.
pub fn lacks(view: &View, provider: &Provider) -> Option<Trouble> {
    let offer = view.offers.iter().find(|offer| offer.provider.id == provider.id)?;
    offer.trouble(Where::Here)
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

impl Own {
    /// `whom`: `None`, they look for somebody. Once more on the same key, and it is all as before. `taken`: so many they
    /// have taken.
    pub fn press_key(&mut self, seat: Seat, whom: Option<Whom>, taken: u32) {
        let before = self.choosing.take();
        if let Some(Choosing {
            stage: Stage::Tried(_), ..
        }) = &before
        {
            self.wish(Wish::Stay);
        }
        if before.is_some_and(|before| before.seat == seat) {
            return;
        }
        match whom {
            Some(whom) => self.choose(seat, whom, taken),
            None => {
                self.choosing = Some(Choosing {
                    seat,
                    pick: None,
                    find: String::new(),
                    stage: Stage::Asks,
                    lacked: false,
                });
            }
        }
    }

    pub fn choose(&mut self, seat: Seat, whom: Whom, taken: u32) {
        self.choosing = Some(Choosing {
            seat,
            pick: Some(whom.pick),
            find: String::new(),
            stage: Stage::Asks,
            lacked: whom.lacks,
        });
        if !whom.lacks && !whom.asks {
            self.try_it(taken);
        }
    }

    /// With all that they gave for it.
    pub fn try_it(&mut self, taken: u32) {
        let Some(choosing) = &mut self.choosing else { return };
        let Some(pick) = choosing.pick.clone() else { return };
        choosing.stage = Stage::Tried(taken);
        self.wish(Wish::Take(pick));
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
        let give = |pick: &mut Pick| std::mem::replace(&mut pick.address, address.clone());
        self.give(&address, give, taken);
        // Another one is not wrong yet.
        if let Some(choosing) = &mut self.choosing
            && matches!(choosing.stage, Stage::Failed(_))
        {
            choosing.stage = Stage::Asks;
        }
    }

    pub fn give_model(&mut self, model: String, taken: u32) {
        if let Some(pick) = self.wanted() {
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
        let lacks = lacks(view, pick.provider).is_some();
        let has_come = std::mem::replace(&mut choosing.lacked, lacks) && !lacks;
        let Stage::Tried(before) = choosing.stage else {
            // They have brought what was missing.
            if has_come {
                self.try_it(taken(view));
            }
            return;
        };
        let end = view.taken.as_ref().filter(|taken| taken.nth > before);
        match end.and_then(|taken| taken.end.as_ref()) {
            None => {}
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

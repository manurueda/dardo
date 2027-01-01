//! What they look at on that page, and what they have written there and not kept. Nothing of it is kept, changed or thrown
//! away before they press Return or a button.

use dardo_app::View;
use dardo_kernel::config::{Card, SpokenShortcut};
use dardo_knows::{Fields, Wrong};
use dardo_language::Texts;

use super::super::capital;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Which {
    /// How they like things.
    Me,
    /// Names and words that it hears wrong.
    Words,
    /// Somebody or something, by the name.
    Card(String),
    /// What they say in place of an order, by that.
    Shortcut(String),
    New,
}

/// All of one, as it stands in their files.
#[derive(Debug, Clone, PartialEq)]
pub enum Whole {
    Sentences(Vec<String>),
    Words(Vec<String>),
    Card(Card),
    Shortcut(SpokenShortcut),
    /// There is nothing yet.
    New,
}

/// What they have written in its fields.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub fields: Fields,
    /// As it was when they began.
    pub was: Whole,
    /// The same, in its fields.
    stood: Fields,
    /// They have kept it, and it comes there in a moment.
    pub kept: Option<Which>,
}

/// Why it cannot stay like that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    Card(Wrong),
    /// These words are an order by themselves.
    Order(String),
}

#[derive(Debug, Clone, Default)]
pub struct Knows {
    /// What they look for.
    pub search: String,
    /// `None`: they see all of it, on tiles.
    pub open: Option<Which>,
    /// It asks whether to delete the one that is open.
    pub asks: bool,
    /// What is wrong with what they wanted to keep. It goes once they write on.
    pub wrong: Option<Refused>,
    /// They stay while they look at something else.
    drafts: Vec<(Which, Draft)>,
}

impl Whole {
    /// `None`: it is gone.
    pub fn of(which: &Which, view: &View) -> Option<Whole> {
        match which {
            Which::Me => Some(Whole::Sentences(view.known.book.sentences.clone())),
            Which::Words => Some(Whole::Words(view.settings.words.clone())),
            Which::Card(name) => {
                let cards = &view.known.book.cards;
                cards.iter().find(|card| card.name == *name).cloned().map(Whole::Card)
            }
            Which::Shortcut(says) => {
                let shortcuts = &view.settings.shortcuts;
                shortcuts
                    .iter()
                    .find(|one| one.says == *says)
                    .cloned()
                    .map(Whole::Shortcut)
            }
            Which::New => Some(Whole::New),
        }
    }

    pub fn fields(&self, texts: &Texts) -> Fields {
        let text = |text: String| Fields {
            text,
            ..Fields::default()
        };
        match self {
            Whole::Sentences(all) => text(all.join("\n")),
            Whole::Words(all) => text(all.join(", ")),
            Whole::Card(card) => Fields::of(card),
            Whole::Shortcut(one) => Fields {
                name: texts.writing.quoted(&capital(&one.says)),
                ..text(capital(&one.means))
            },
            Whole::New => Fields::default(),
        }
    }
}

impl Knows {
    /// With nothing that waits for an answer.
    pub fn look_at(&mut self, which: Option<Which>) {
        self.turn_away();
        self.open = which;
    }

    pub fn draft(&self, which: &Which) -> Option<&Draft> {
        self.drafts.iter().find(|(of, _)| of == which).map(|(_, draft)| draft)
    }

    /// Something that they have written stands nowhere else yet.
    pub fn has_draft(&self) -> bool {
        let is_only_here = |draft: &Draft| draft.kept.is_none() && draft.fields != draft.stood;
        self.drafts.iter().any(|(_, draft)| is_only_here(draft))
    }

    /// They write on it: whatever was wrong or asked, this is an answer to that. `was` and `fields`: what stands there now.
    pub fn write(&mut self, which: &Which, (was, fields): (&Whole, &Fields), write: impl FnOnce(&mut Fields)) {
        self.turn_away();
        let at = self.drafts.iter().position(|(of, _)| of == which);
        let at = at.unwrap_or_else(|| {
            let draft = Draft {
                fields: fields.clone(),
                was: was.clone(),
                stood: fields.clone(),
                kept: None,
            };
            self.drafts.push((which.clone(), draft));
            self.drafts.len() - 1
        });
        let draft = &mut self.drafts[at].1;
        draft.kept = None;
        write(&mut draft.fields);
    }

    /// It stands there from now on as they wrote it, by this name.
    pub fn has_kept(&mut self, which: &Which, now: Which) {
        if let Some((_, draft)) = self.drafts.iter_mut().find(|(of, _)| of == which) {
            draft.kept = Some(now);
        }
    }

    pub fn drop_draft(&mut self, which: &Which) {
        self.turn_away();
        self.drafts.retain(|(of, _)| of != which);
    }

    /// What it asked and what was wrong go, and what they wrote stays. Whether there was any of that.
    pub fn turn_away(&mut self) -> bool {
        std::mem::take(&mut self.asks) | self.wrong.take().is_some()
    }

    /// What they kept has come, and what they look at may be gone.
    pub fn hear(&mut self, view: &View) {
        let Knows { open, drafts, .. } = self;
        drafts.retain(|(which, draft)| {
            let Some(kept) = &draft.kept else { return true };
            let has_come = Whole::of(kept, view).is_some_and(|there| there != draft.was);
            if has_come && open.as_ref() == Some(which) {
                *open = Some(kept.clone());
            }
            !has_come
        });
        let is_gone = |which: &Which| Whole::of(which, view).is_none() && !drafts.iter().any(|(of, _)| of == which);
        if open.as_ref().is_some_and(is_gone) {
            self.look_at(None);
        }
    }
}
